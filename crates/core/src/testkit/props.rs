#![cfg(any(test, feature = "testkit-proptest"))]

use crate::{DataSet, Meta};
use proptest::prelude::*;
use proptest::test_runner::Config;

pub fn config() -> Config {
    let cases = std::env::var("PROPTEST_CASES").ok().and_then(|n| n.parse().ok()).unwrap_or(64);
    Config { cases, ..Config::default() }
}

pub fn from_pieces(pieces: &'static [&'static str], max: usize) -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(pieces), 0..=max).prop_map(|v| v.concat())
}

pub fn text(pieces: &'static [&'static str], max: usize) -> impl Strategy<Value = String> {
    prop_oneof![any::<String>(), from_pieces(pieces, max)]
}

pub fn broken(valid: impl Strategy<Value = String>, pieces: &'static [&'static str]) -> impl Strategy<Value = String> {
    (valid, prop::option::of((any::<prop::sample::Index>(), prop::sample::select(pieces)))).prop_map(|(mut v, piece)| {
        if let Some((at, piece)) = piece {
            let at = v.char_indices().map(|(i, _)| i).nth(at.index(v.chars().count() + 1)).unwrap_or(v.len());
            v.insert_str(at, piece);
        }
        v
    })
}

pub fn tags() -> impl Strategy<Value = Vec<(String, String)>> {
    const KEYS: &[&str] = &["highway", "name", "oneway", "access", "name:es", "addr:street", "a b", "k=v", "é", ""];
    const VALUES: &[&str] = &[
        "residential", "yes", "", "a&b<c>\"d'", "tab\there", "line\nbreak", "\r", "ctl\u{1}x", "\u{7f}", "🙂", "  spaced  ", "x;y",
    ];
    let key = prop_oneof![3 => prop::sample::select(KEYS).prop_map(String::from), 1 => any::<String>()]
        .prop_map(|k| k.chars().filter(|c| !c.is_ascii_control() || *c == '\u{7f}').collect::<String>());
    let value = prop_oneof![3 => prop::sample::select(VALUES).prop_map(String::from), 1 => any::<String>()];
    prop::collection::btree_map(key, value, 0..5).prop_map(|m| m.into_iter().collect())
}

pub fn coord() -> impl Strategy<Value = (i32, i32)> {
    prop_oneof![
        8 => (194_300_000i32..194_400_000, -991_400_000i32..-991_300_000),
        1 => (-900_000_000i32..=900_000_000, -1_800_000_000i32..=1_800_000_000),
        1 => (prop::sample::select(&[-900_000_000, 0, 900_000_000][..]), prop::sample::select(&[-1_800_000_000, 0, 1_800_000_000][..])),
    ]
}

#[derive(Clone, Debug)]
pub struct OsmData {
    pub nodes: Vec<(Obj, (i32, i32))>,
    pub ways: Vec<(Obj, Vec<Target>)>,
    pub relations: Vec<(Obj, Vec<(Target, String)>)>,
    pub bounds: Vec<[(i32, i32); 2]>,
    pub server: Option<String>,
    pub upload_never: bool,
}

#[derive(Clone, Debug)]
pub struct Obj {
    pub id: i64,
    pub timestamp: i64,
    pub version: u32,
    pub changeset: u32,
    pub user: (&'static str, Option<u32>),
    pub flags: u8,
    pub tags: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub enum Target {
    Node(usize),
    Way(usize),
    Relation(usize),
    Missing(crate::OsmType, i64),
}

fn ids(n: std::ops::Range<usize>) -> impl Strategy<Value = Vec<i64>> {
    let id = prop_oneof![8 => 1i64..1000, 4 => -1000i64..=-1, 1 => prop::sample::select(&[0, i64::MAX, -(1 << 53)][..])];
    prop::collection::btree_set(id, n).prop_map(|s| s.into_iter().collect())
}

fn obj(id: i64) -> impl Strategy<Value = Obj> {
    const USERS: &[(&str, Option<u32>)] = &[("", None), ("Ana & Co", Some(42)), ("b", Some(2)), ("é<x>\"'", Some(7)), ("c\u{1}d", Some(9)), ("no uid", None)];
    let flags = prop::sample::select(&[0, crate::flags::MODIFIED, crate::flags::DELETED, crate::flags::MODIFIED | crate::flags::DELETED][..]);
    let version = prop_oneof![6 => 0u32..5, 1 => Just(crate::Meta::MAX_VERSION)];
    (prop_oneof![1 => Just(0i64), 4 => 0..=u32::MAX as i64], version, any::<u32>(), prop::sample::select(USERS), flags, tags())
        .prop_map(move |(timestamp, version, changeset, user, flags, tags)| Obj { id, timestamp, version, changeset, user, flags, tags })
}

fn target() -> impl Strategy<Value = Target> {
    let kind = prop::sample::select(&[crate::OsmType::Node, crate::OsmType::Way, crate::OsmType::Relation][..]);
    prop_oneof![
        4 => any::<usize>().prop_map(Target::Node),
        2 => any::<usize>().prop_map(Target::Way),
        1 => any::<usize>().prop_map(Target::Relation),
        1 => (kind, 5000i64..5010).prop_map(|(k, id)| Target::Missing(k, id)),
    ]
}

pub fn osm_data() -> impl Strategy<Value = OsmData> {
    let nodes = ids(0..10).prop_flat_map(|ids| ids.into_iter().map(|id| (obj(id), coord())).collect::<Vec<_>>());
    let ways = ids(0..5).prop_flat_map(|ids| {
        ids.into_iter()
            .map(|id| {
                let nds = prop::collection::vec(prop_oneof![6 => any::<usize>().prop_map(Target::Node), 1 => (5000i64..5010).prop_map(|id| Target::Missing(crate::OsmType::Node, id))], 0..6);
                (obj(id), nds, any::<bool>()).prop_map(|(o, mut nds, closed)| {
                    if closed && nds.len() > 2 {
                        nds.push(nds[0].clone());
                    }
                    (o, nds)
                })
            })
            .collect::<Vec<_>>()
    });
    let roles = prop::sample::select(&["", "outer", "inner", "stop", "a&b<\"'>", "x\u{1}y"][..]).prop_map(String::from);
    let relations = ids(0..4)
        .prop_flat_map(move |ids| ids.into_iter().map(|id| (obj(id), prop::collection::vec((target(), roles.clone()), 0..5))).collect::<Vec<_>>());
    let bounds = prop::collection::vec((coord(), coord()).prop_map(|(a, b)| [(a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1))]), 0..2);
    let server = prop::option::of(prop::sample::select(&["https://api.openstreetmap.org", "https://master.apis.dev.openstreetmap.org", "https://x.org/a&b'"][..]).prop_map(String::from));
    (nodes, ways, relations, bounds, server, any::<bool>())
        .prop_map(|(nodes, ways, relations, bounds, server, upload_never)| OsmData { nodes, ways, relations, bounds, server, upload_never })
}

impl OsmData {
    pub fn build(&self) -> DataSet {
        use crate::{LatLon, Member, OsmType, Prim};
        let mut ds = DataSet::new();
        for (o, _) in &self.nodes {
            ds.load_node_ref(o.id);
        }
        for (o, _) in &self.ways {
            ds.load_way_ref(o.id);
        }
        for (o, _) in &self.relations {
            ds.load_relation_ref(o.id);
        }
        let pick = |ds: &mut DataSet, t: &Target| -> Prim {
            let (kind, id) = match *t {
                Target::Node(i) if !self.nodes.is_empty() => (OsmType::Node, self.nodes[i % self.nodes.len()].0.id),
                Target::Way(i) if !self.ways.is_empty() => (OsmType::Way, self.ways[i % self.ways.len()].0.id),
                Target::Relation(i) if !self.relations.is_empty() => (OsmType::Relation, self.relations[i % self.relations.len()].0.id),
                Target::Missing(kind, id) => (kind, id),
                Target::Node(_) => (OsmType::Node, 5000),
                Target::Way(_) => (OsmType::Way, 5000),
                Target::Relation(_) => (OsmType::Relation, 5000),
            };
            match kind {
                OsmType::Node => Prim::Node(ds.load_node_ref(id)),
                OsmType::Way => Prim::Way(ds.load_way_ref(id)),
                OsmType::Relation => Prim::Relation(ds.load_relation_ref(id)),
            }
        };
        let meta = |ds: &mut DataSet, o: &Obj| {
            let user = ds.intern(o.user.0);
            if let Some(uid) = o.user.1 {
                ds.set_uid(user, uid);
            }
            let tags = ds.make_tags(o.tags.iter().map(|(k, v)| (k.as_str(), v.as_str())));
            (Meta { id: o.id, timestamp: o.timestamp, version: o.version, changeset: o.changeset, user, flags: o.flags }, tags)
        };
        for (o, (lat, lon)) in &self.nodes {
            let (m, t) = meta(&mut ds, o);
            ds.load_node(m, t, LatLon { lat: *lat, lon: *lon });
        }
        for (o, nds) in &self.ways {
            let nodes = nds.iter().map(|t| match pick(&mut ds, t) {
                Prim::Node(n) => n,
                _ => unreachable!("way nodes are nodes"),
            });
            let nodes: Vec<_> = nodes.collect();
            let (m, t) = meta(&mut ds, o);
            ds.load_way(m, t, nodes);
        }
        for (o, members) in &self.relations {
            let members: Vec<Member> = members.iter().map(|(t, role)| Member { prim: pick(&mut ds, t), role: ds.intern(role) }).collect();
            let (m, t) = meta(&mut ds, o);
            ds.load_relation(m, t, members);
        }
        ds.bounds = self.bounds.iter().map(|[a, b]| crate::BBox { min: LatLon { lat: a.0, lon: a.1 }, max: LatLon { lat: b.0, lon: b.1 } }).collect();
        ds.server = self.server.clone();
        ds.upload_never = self.upload_never;
        ds.finish_load();
        ds
    }
}

#[derive(Clone, Debug)]
pub struct ServerCopy {
    newer: u32,
    tags: Option<Vec<(String, String)>>,
    coord: Option<(i32, i32)>,
    reversed: bool,
    deleted: bool,
}

fn server_copy() -> impl Strategy<Value = Option<ServerCopy>> {
    let copy = (prop_oneof![2 => Just(0u32), 3 => 1u32..3], prop::option::of(tags()), prop::option::of(coord()), any::<bool>(), prop::bool::weighted(0.15))
        .prop_map(|(newer, tags, coord, reversed, deleted)| ServerCopy { newer, tags, coord, reversed, deleted });
    prop::option::weighted(0.7, copy)
}

pub fn osm_data_and_download() -> impl Strategy<Value = (OsmData, OsmData)> {
    osm_data().prop_flat_map(|base| {
        let copies = |n: usize| prop::collection::vec(server_copy(), n);
        let new_nodes = prop::collection::vec(coord(), 0..3);
        (Just(base.clone()), copies(base.nodes.len()), copies(base.ways.len()), copies(base.relations.len()), new_nodes)
            .prop_map(|(base, n, w, r, new)| {
                let download = base.download(&n, &w, &r, &new);
                (base, download)
            })
    })
}

impl OsmData {
    fn download(&self, n: &[Option<ServerCopy>], w: &[Option<ServerCopy>], r: &[Option<ServerCopy>], new: &[(i32, i32)]) -> OsmData {
        use crate::OsmType;
        let place = |copies: &[Option<ServerCopy>], ids: Vec<i64>| -> Vec<Option<usize>> {
            let mut k = 0;
            copies.iter().zip(ids).map(|(c, id)| (c.is_some() && id > 0).then(|| { k += 1; k - 1 })).collect()
        };
        let (np, wp, rp) = (
            place(n, self.nodes.iter().map(|(o, _)| o.id).collect()),
            place(w, self.ways.iter().map(|(o, _)| o.id).collect()),
            place(r, self.relations.iter().map(|(o, _)| o.id).collect()),
        );
        let retarget = |t: &Target| -> Option<Target> {
            let at = |len: usize, i: usize| (len > 0).then(|| i % len);
            match *t {
                Target::Node(i) => match at(self.nodes.len(), i) {
                    None => Some(Target::Missing(OsmType::Node, 5000)),
                    Some(j) => np[j].map(Target::Node).or_else(|| (self.nodes[j].0.id > 0).then(|| Target::Missing(OsmType::Node, self.nodes[j].0.id))),
                },
                Target::Way(i) => match at(self.ways.len(), i) {
                    None => Some(Target::Missing(OsmType::Way, 5000)),
                    Some(j) => wp[j].map(Target::Way).or_else(|| (self.ways[j].0.id > 0).then(|| Target::Missing(OsmType::Way, self.ways[j].0.id))),
                },
                Target::Relation(i) => match at(self.relations.len(), i) {
                    None => Some(Target::Missing(OsmType::Relation, 5000)),
                    Some(j) => rp[j].map(Target::Relation).or_else(|| (self.relations[j].0.id > 0).then(|| Target::Missing(OsmType::Relation, self.relations[j].0.id))),
                },
                Target::Missing(k, id) => Some(Target::Missing(k, id)),
            }
        };
        let obj = |o: &Obj, c: &ServerCopy| {
            let newer = c.newer > 0;
            Obj {
                version: o.version.saturating_add(c.newer).min(Meta::MAX_VERSION),
                tags: if newer { c.tags.clone().unwrap_or_else(|| o.tags.clone()) } else { o.tags.clone() },
                flags: if newer && c.deleted { crate::flags::DELETED } else { 0 },
                ..o.clone()
            }
        };
        let kept = |copies: &[Option<ServerCopy>], places: &[Option<usize>], i: usize| places[i].and(copies[i].clone());
        let mut nodes: Vec<(Obj, (i32, i32))> = (0..self.nodes.len())
            .filter_map(|i| kept(n, &np, i).map(|c| {
                let (o, at) = &self.nodes[i];
                (obj(o, &c), if c.newer > 0 { c.coord.unwrap_or(*at) } else { *at })
            }))
            .collect();
        let user = ("server", Some(1));
        nodes.extend(new.iter().enumerate().map(|(k, &at)| (Obj { id: 1000 + k as i64, timestamp: 0, version: 1, changeset: 1, user, flags: 0, tags: Vec::new() }, at)));
        let ways = (0..self.ways.len())
            .filter_map(|i| kept(w, &wp, i).map(|c| {
                let (o, nds) = &self.ways[i];
                let mut nds: Vec<Target> = nds.iter().filter_map(retarget).collect();
                if c.newer > 0 && c.reversed {
                    nds.reverse();
                }
                (obj(o, &c), nds)
            }))
            .collect();
        let relations = (0..self.relations.len())
            .filter_map(|i| kept(r, &rp, i).map(|c| {
                let (o, ms) = &self.relations[i];
                let mut ms: Vec<(Target, String)> = ms.iter().filter_map(|(t, role)| Some((retarget(t)?, role.clone()))).collect();
                if c.newer > 0 && c.reversed {
                    ms.reverse();
                }
                (obj(o, &c), ms)
            }))
            .collect();
        OsmData { nodes, ways, relations, bounds: Vec::new(), server: None, upload_never: false }
    }
}

#[derive(Clone, Debug)]
pub enum EditOp {
    Move(usize, (i32, i32)),
    Tag(usize, Vec<(String, String)>),
    WayNodes(usize, Vec<usize>),
    Members(usize, Vec<(usize, &'static str)>),
    Delete(usize),
    Undelete(usize),
    Version(usize, u32),
    NewNode((i32, i32)),
    NewWay(Vec<usize>),
    NewRelation(Vec<(usize, &'static str)>),
}

pub fn edits() -> impl Strategy<Value = Vec<Vec<EditOp>>> {
    let pick = || 0usize..1000;
    let role = || prop::sample::select(&["", "outer", "inner", "stop"][..]);
    let op = prop_oneof![
        3 => (pick(), coord()).prop_map(|(p, c)| EditOp::Move(p, c)),
        3 => (pick(), tags()).prop_map(|(p, t)| EditOp::Tag(p, t)),
        2 => (pick(), prop::collection::vec(pick(), 2..6)).prop_map(|(p, n)| EditOp::WayNodes(p, n)),
        2 => (pick(), prop::collection::vec((pick(), role()), 0..4)).prop_map(|(p, m)| EditOp::Members(p, m)),
        2 => pick().prop_map(EditOp::Delete),
        1 => pick().prop_map(EditOp::Undelete),
        1 => (pick(), 0u32..5).prop_map(|(p, v)| EditOp::Version(p, v)),
        2 => coord().prop_map(EditOp::NewNode),
        1 => prop::collection::vec(pick(), 2..5).prop_map(EditOp::NewWay),
        1 => prop::collection::vec((pick(), role()), 1..4).prop_map(EditOp::NewRelation),
    ];
    prop::collection::vec(prop::collection::vec(op, 1..5), 1..8)
}

pub fn command(ds: &mut DataSet, ops: &[EditOp]) -> crate::Command {
    use crate::{Edit, LatLon, Member, NodeIdx, Prim};
    let pick_where = |ds: &DataSet, i: usize, keep: fn(&Prim) -> bool| -> Option<Prim> {
        let all: Vec<Prim> = ds.prims().filter(|&p| !ds.meta(p).is_incomplete()).filter(keep).collect();
        (!all.is_empty()).then(|| all[i % all.len()])
    };
    let pick = |ds: &DataSet, i| pick_where(ds, i, |_| true);
    let node = |ds: &DataSet, i| pick_where(ds, i, |p| matches!(p, Prim::Node(_))).and_then(|p| p.node());
    let nodes = |ds: &DataSet, is: &[usize]| -> Option<Vec<NodeIdx>> { is.iter().map(|&i| node(ds, i)).collect() };
    let members = |ds: &mut DataSet, ms: &[(usize, &str)]| -> Vec<Member> {
        ms.iter().filter_map(|&(i, role)| Some(Member { prim: pick(ds, i)?, role: ds.intern(role) })).collect()
    };
    let at = |(lat, lon): (i32, i32)| LatLon { lat, lon };
    let mut cmd = crate::Command::new("edits");
    for op in ops {
        match op {
            EditOp::Move(i, c) => {
                if let Some(n) = node(ds, *i) {
                    cmd.push(Edit::Coord { node: n, coord: at(*c) });
                }
            }
            EditOp::Tag(i, t) => {
                if let Some(p) = pick(ds, *i) {
                    let tags = ds.make_tags(t.iter().map(|(k, v)| (k.as_str(), v.as_str())));
                    cmd.push(Edit::Tags { prim: p, tags });
                }
            }
            EditOp::WayNodes(i, ns) => {
                if let (Some(Prim::Way(way)), Some(nodes)) = (pick_where(ds, *i, |p| matches!(p, Prim::Way(_))), nodes(ds, ns)) {
                    cmd.push(Edit::WayNodes { way, nodes });
                }
            }
            EditOp::Members(i, ms) => {
                if let Some(Prim::Relation(rel)) = pick_where(ds, *i, |p| matches!(p, Prim::Relation(_))) {
                    let members = members(ds, ms);
                    cmd.push(Edit::Members { rel, members });
                }
            }
            EditOp::Delete(i) => {
                if let Some(p) = pick(ds, *i) {
                    cmd.push(ds.delete_edit(p));
                }
            }
            EditOp::Undelete(i) => {
                if let Some(p) = pick(ds, *i) {
                    cmd.push(ds.create_edit(p));
                }
            }
            EditOp::Version(i, v) => {
                if let Some(p) = pick(ds, *i) {
                    cmd.push(Edit::Version { prim: p, version: *v });
                }
            }
            EditOp::NewNode(c) => {
                cmd.add_node(ds, at(*c));
            }
            EditOp::NewWay(ns) => {
                if let Some(nodes) = nodes(ds, ns) {
                    cmd.add_way(ds, nodes);
                }
            }
            EditOp::NewRelation(ms) => {
                let members = members(ds, ms);
                cmd.add_relation(ds, members);
            }
        }
    }
    cmd
}

#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    nodes: Vec<(bool, String)>,
    ways: Vec<(bool, String)>,
    relations: Vec<(bool, String)>,
}

pub fn content(ds: &DataSet) -> Content {
    use crate::Prim;
    let line = |p: Prim, what: String| {
        let m = ds.meta(p);
        let tags: Vec<(&str, &str)> = ds.tag_pairs(p).collect();
        (m.is_deleted(), format!("{m:?} {} tags {tags:?} {what}", ds.str(m.user)))
    };
    Content {
        nodes: ds.node_indices().map(|n| line(Prim::Node(n), format!("at {:?}", ds.node(n).coord))).collect(),
        ways: ds.way_indices().map(|w| line(Prim::Way(w), format!("nodes {:?}", ds.way(w).nodes))).collect(),
        relations: ds
            .relation_indices()
            .map(|r| {
                let members: Vec<_> = ds.relation(r).members.iter().map(|m| (m.prim, ds.str(m.role))).collect();
                line(Prim::Relation(r), format!("members {members:?}"))
            })
            .collect(),
    }
}

pub fn same_content(now: &Content, then: &Content) -> Result<(), TestCaseError> {
    for (kind, now, then) in [("node", &now.nodes, &then.nodes), ("way", &now.ways, &then.ways), ("relation", &now.relations, &then.relations)] {
        prop_assert!(now.len() >= then.len(), "fewer {kind}s than before");
        for (i, (a, b)) in now.iter().zip(then).enumerate() {
            prop_assert_eq!(a, b, "{} {}", kind, i);
        }
        if let Some((i, (_, line))) = now.iter().enumerate().skip(then.len()).find(|(_, (hidden, _))| !hidden) {
            prop_assert!(false, "{kind} {i}, made since, is shown: {line}");
        }
    }
    Ok(())
}

fn boxes() -> [crate::BBox; 5] {
    let b = crate::BBox::from_degrees;
    [b(-90.0, -180.0, 90.0, 180.0), b(19.43, -99.14, 19.44, -99.13), b(19.43, -99.14, 19.435, -99.135), b(19.435, -99.135, 19.44, -99.13), b(0.0, 0.0, 90.0, 180.0)]
}

pub fn indexes_as_rebuilt(ds: &mut DataSet) -> Result<(), TestCaseError> {
    let kept = super::derived(ds, &boxes());
    ds.finish_load();
    let rebuilt = super::derived(ds, &boxes());
    prop_assert_eq!(kept, rebuilt);
    Ok(())
}

pub fn walk_history(ds: &mut DataSet, commands: impl IntoIterator<Item = Box<dyn FnOnce(&mut DataSet) -> Option<crate::Command>>>, stops: &[usize]) -> Result<(), TestCaseError> {
    let mut history = crate::History::default();
    let mut states = vec![content(ds)];
    indexes_as_rebuilt(ds)?;
    for make in commands {
        let Some(cmd) = make(ds) else { continue };
        if history.commit(ds, cmd) {
            indexes_as_rebuilt(ds)?;
            states.push(content(ds));
        }
    }
    for &stop in stops.iter().chain(&[0, usize::MAX]) {
        let n = if stop == usize::MAX { states.len() - 1 } else { stop % states.len() };
        history.go_to(ds, n);
        prop_assert_eq!(history.len_done(), n);
        same_content(&content(ds), &states[n]).map_err(|e| TestCaseError::fail(format!("after going to step {n}: {e}")))?;
        indexes_as_rebuilt(ds)?;
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct RouteData {
    pub ways: Vec<(usize, bool)>,
    pub closed: bool,
    pub shuffled: Vec<usize>,
}

pub fn route() -> impl Strategy<Value = RouteData> {
    (prop::collection::vec((0usize..3, any::<bool>()), 1..8), any::<bool>()).prop_flat_map(|(ways, closed)| {
        let order: Vec<usize> = (0..ways.len()).collect();
        (Just(ways), Just(closed), Just(order).prop_shuffle()).prop_map(|(ways, closed, shuffled)| RouteData { ways, closed, shuffled })
    })
}

pub struct Route {
    pub ds: DataSet,
    pub rel: crate::RelIdx,
    pub ways: Vec<crate::WayIdx>,
    pub start: crate::NodeIdx,
    pub end: crate::NodeIdx,
    pub closed: bool,
}

impl RouteData {
    pub fn build(&self) -> Route {
        use crate::Prim;
        let mut b = super::Builder::new();
        let n = self.ways.len();
        let closed = self.closed && n >= 3;
        let at = |k: f64| (19.43 + 0.001 * (k * std::f64::consts::TAU).cos(), -99.13 + 0.001 * (k * std::f64::consts::TAU).sin());
        let mut joints: Vec<crate::NodeIdx> = (0..n + usize::from(!closed)).map(|i| {
            let (lat, lon) = at(i as f64 / (n + 1) as f64);
            b.point(lat, lon)
        }).collect();
        if closed {
            joints.push(joints[0]);
        }
        let ways: Vec<crate::WayIdx> = self
            .ways
            .iter()
            .enumerate()
            .map(|(i, &(between, against))| {
                let mut nodes = vec![joints[i]];
                for k in 0..between {
                    let (lat, lon) = at((i as f64 + (k + 1) as f64 / (between + 1) as f64) / (n + 1) as f64);
                    nodes.push(b.point(lat + 0.0001, lon));
                }
                nodes.push(joints[i + 1]);
                if against {
                    nodes.reverse();
                }
                b.way(&nodes, &[("highway", "path")])
            })
            .collect();
        let members: Vec<(Prim, &str)> = ways.iter().map(|&w| (Prim::Way(w), "")).collect();
        let rel = b.rel(&members, &[("type", "route"), ("route", "hiking")]);
        Route { ds: b.done(), rel, ways, start: joints[0], end: joints[n], closed }
    }
}
