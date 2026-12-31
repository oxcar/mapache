use mapache_core::measure::path_length_partial;
use mapache_core::restriction::{is_from_via_to, via_nodes};
use mapache_core::{Command, DataSet, Edit, Member, NodeIdx, Prim, RelIdx, WayIdx};
use rustc_hash::{FxHashMap, FxHashSet};

pub type Piece = (WayIdx, Vec<NodeIdx>);

pub fn cut(ds: &mut DataSet, cmd: &mut Command, w: WayIdx, at: &FxHashSet<NodeIdx>) -> Vec<Piece> {
    let nodes = ds.way(w).nodes.clone();
    let cuts: Vec<usize> = (1..nodes.len().saturating_sub(1)).filter(|&i| at.contains(&nodes[i])).collect();
    if cuts.is_empty() || ds.way(w).is_closed() {
        return vec![(w, nodes)];
    }
    divide(ds, cmd, w, &nodes, &cuts)
}

pub(super) fn divide(ds: &mut DataSet, cmd: &mut Command, w: WayIdx, nodes: &[NodeIdx], cuts: &[usize]) -> Vec<Piece> {
    let bounds: Vec<usize> = std::iter::once(0).chain(cuts.iter().copied()).chain([nodes.len() - 1]).collect();
    let pieces: Vec<&[NodeIdx]> = bounds.windows(2).map(|b| &nodes[b[0]..=b[1]]).collect();
    let kept = longest(ds, &pieces);
    let tags = mapache_core::Tags::from(ds.tags(Prim::Way(w)));
    cmd.push(Edit::WayNodes { way: w, nodes: pieces[kept].to_vec() });
    let mut made = Vec::with_capacity(pieces.len());
    for (i, piece) in pieces.into_iter().enumerate() {
        let way = if i == kept {
            w
        } else {
            let new = cmd.add_way(ds, piece.to_vec());
            cmd.push(Edit::Tags { prim: Prim::Way(new), tags: tags.clone() });
            new
        };
        made.push((way, piece.to_vec()));
    }
    made
}

fn longest(ds: &DataSet, pieces: &[&[NodeIdx]]) -> usize {
    let metres: Vec<(f64, bool)> = pieces.iter().map(|p| path_length_partial(ds, p)).collect();
    let partial = metres.iter().any(|m| m.1);
    let size = |i: usize| if partial { pieces[i].len() as u64 } else { (metres[i].0 * 100.0).round() as u64 };
    (0..pieces.len()).min_by_key(|&i| std::cmp::Reverse(size(i))).unwrap_or(0)
}

#[derive(Default)]
pub struct Splitter {
    members: FxHashMap<RelIdx, Vec<Member>>,
    pieces: FxHashMap<WayIdx, Vec<Piece>>,
}

impl Splitter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pieces(&self, w: WayIdx) -> Option<&Vec<Piece>> {
        self.pieces.get(&w)
    }

    pub fn split(&mut self, ds: &mut DataSet, cmd: &mut Command, w: WayIdx, at: &FxHashSet<NodeIdx>) -> Vec<Piece> {
        if let Some(p) = self.pieces.get(&w) {
            return p.clone();
        }
        let pieces = cut(ds, cmd, w, at);
        if pieces.len() < 2 {
            return pieces;
        }
        self.place_all(ds, w, &pieces);
        pieces
    }

    pub(super) fn place_all(&mut self, ds: &DataSet, w: WayIdx, pieces: &[Piece]) {
        for &r in ds.relations_of(Prim::Way(w)) {
            self.place(ds, r, w, pieces);
        }
        self.pieces.insert(w, pieces.to_vec());
    }

    fn place(&mut self, ds: &DataSet, r: RelIdx, w: WayIdx, pieces: &[Piece]) {
        let from_via_to = is_from_via_to(ds, r);
        let via = if from_via_to { via_nodes(ds, r) } else { FxHashSet::default() };
        let route = ds.tag(Prim::Relation(r), "type") == Some("route");
        let ends = |nodes: &[NodeIdx]| (nodes.first().copied(), nodes.last().copied());
        let (first, last) = (pieces.first().and_then(|p| p.1.first().copied()), pieces.last().and_then(|p| p.1.last().copied()));
        let list = self.members.entry(r).or_insert_with(|| ds.relation(r).members.clone()).clone();
        let way_ends = |m: &Member| -> Option<(Option<NodeIdx>, Option<NodeIdx>)> {
            let Prim::Way(x) = m.prim else { return None };
            if mapache_core::route_roles::place(ds.str(m.role)) {
                return None;
            }
            let split = self.pieces.values().flatten().find(|p| p.0 == x).map(|p| p.1.as_slice());
            Some(ends(split.unwrap_or(&ds.way(x).nodes)))
        };
        let backwards = |i: usize| -> bool {
            let touches = |e: (Option<NodeIdx>, Option<NodeIdx>), n: Option<NodeIdx>| n.is_some() && (e.0 == n || e.1 == n);
            if let Some(prev) = list[..i].iter().rev().find_map(way_ends) {
                if touches(prev, first) {
                    return false;
                }
                if touches(prev, last) {
                    return true;
                }
            }
            if let Some(next) = list[i + 1..].iter().find_map(way_ends) {
                return touches(next, first) && !touches(next, last);
            }
            false
        };
        let mut out = Vec::with_capacity(list.len() + pieces.len());
        for (i, m) in list.iter().enumerate() {
            if m.prim != Prim::Way(w) {
                out.push(*m);
                continue;
            }
            let role = ds.str(m.role);
            if from_via_to && (role == "from" || role == "to") {
                let keep = pieces.iter().find(|p| p.1.first().is_some_and(|n| via.contains(n)) || p.1.last().is_some_and(|n| via.contains(n))).map_or(w, |p| p.0);
                out.push(Member { prim: Prim::Way(keep), role: m.role });
            } else if route && backwards(i) {
                out.extend(pieces.iter().rev().map(|p| Member { prim: Prim::Way(p.0), role: m.role }));
            } else {
                out.extend(pieces.iter().map(|p| Member { prim: Prim::Way(p.0), role: m.role }));
            }
        }
        self.members.insert(r, out);
    }

    pub fn members_mut(&mut self, ds: &DataSet, r: RelIdx) -> &mut Vec<Member> {
        self.members.entry(r).or_insert_with(|| ds.relation(r).members.clone())
    }

    pub fn finish(self, ds: &DataSet, cmd: &mut Command) {
        let mut rels: Vec<_> = self.members.into_iter().collect();
        rels.sort_unstable_by_key(|x| x.0);
        for (r, members) in rels {
            if members != ds.relation(r).members {
                cmd.push(Edit::Members { rel: r, members });
            }
        }
    }
}
