use mapache_core::edit::EDIT_NOTE_KEYS;
use mapache_core::{Command, DataSet, Edit, Member, NodeIdx, Prim, RelIdx, WayIdx};
use rustc_hash::FxHashSet;
use serde_json::Value;

use crate::util::{new_node, nodes, remove_nodes_from_way, ways, PendingWays};
use crate::{Category, Output, Tool, ToolInfo};

pub(crate) fn merge_tags(ds: &DataSet, prims: &[Prim]) -> Result<Vec<(String, String)>, String> {
    merge_tag_lists(prims.iter().map(|&p| ds.tag_vec(p)))
}

fn merge_tag_lists(lists: impl IntoIterator<Item = Vec<(String, String)>>) -> Result<Vec<(String, String)>, String> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut conflicts = Vec::new();
    for list in lists {
        for (k, v) in list {
            match out.iter().find(|(kk, _)| *kk == k) {
                Some((_, vv)) if *vv != v => conflicts.push(k),
                Some(_) => {}
                None => out.push((k, v)),
            }
        }
    }
    if conflicts.is_empty() {
        Ok(out)
    } else {
        conflicts.sort();
        conflicts.dedup();
        Err(format!("Conflicting tags: {}", conflicts.join(", ")))
    }
}

fn oldest(ds: &DataSet, prims: &[Prim]) -> Prim {
    prims
        .iter()
        .copied()
        .filter(|&p| ds.meta(p).id > 0)
        .min_by_key(|&p| ds.meta(p).id)
        .unwrap_or(prims[0])
}

fn replace_members(ds: &DataSet, removed: &[(Prim, Option<Prim>)]) -> Vec<Edit> {
    let mut rels: Vec<RelIdx> = removed.iter().flat_map(|(p, _)| ds.relations_of(*p).iter().copied()).collect();
    rels.sort_unstable();
    rels.dedup();
    rels.into_iter()
        .map(|r| {
            let old = &ds.relation(r).members;
            let mut placed: FxHashSet<Prim> = FxHashSet::default();
            let members = old
                .iter()
                .filter_map(|m| match removed.iter().find(|(p, _)| *p == m.prim) {
                    None => Some(*m),
                    Some((_, None)) => None,
                    Some((_, Some(to))) => {
                        let already = old.iter().any(|o| o.prim == *to) || !placed.insert(*to);
                        (!already).then_some(Member { prim: *to, role: m.role })
                    }
                })
                .collect();
            Edit::Members { rel: r, members }
        })
        .collect()
}

pub struct Split;

fn split_plan(ds: &DataSet, w: WayIdx, at: &FxHashSet<NodeIdx>) -> Option<(Vec<NodeIdx>, Vec<usize>)> {
    let way = ds.way(w);
    if way.is_closed() {
        let ring = way.ring();
        let s = ring.iter().position(|n| at.contains(n))?;
        let mut seq: Vec<NodeIdx> = ring[s..].iter().chain(&ring[..s]).copied().collect();
        seq.push(seq[0]);
        let cuts: Vec<usize> = (1..seq.len() - 1).filter(|&i| at.contains(&seq[i])).collect();
        (!cuts.is_empty()).then_some((seq, cuts))
    } else {
        let cuts: Vec<usize> = (1..way.nodes.len().saturating_sub(1)).filter(|&i| at.contains(&way.nodes[i])).collect();
        (!cuts.is_empty()).then(|| (way.nodes.clone(), cuts))
    }
}

impl Tool for Split {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "split_way",
            icon: "scissors",
            name: "Split way",
            description: "Split ways at the selected nodes",
            category: Category::Topology,
            shortcut: Some("P"),
            params: vec![],
        }
    }
    fn check(&self, ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        let at: FxHashSet<NodeIdx> = nodes(sel).into_iter().collect();
        if at.is_empty() {
            return Err("Select the node to split at".into());
        }
        let any = at.iter().any(|&n| ds.parent_ways(n).into_iter().any(|w| split_plan(ds, w, &at).is_some()));
        if any {
            Ok(())
        } else {
            Err("The node is not in the middle of any way (closed ways need two)".into())
        }
    }
    fn run(&self, ds: &mut DataSet, sel: &[Prim], _: &Value) -> Result<Output, String> {
        self.check(ds, sel)?;
        let at: FxHashSet<NodeIdx> = nodes(sel).into_iter().collect();
        let selected_ways = ways(sel);
        let mut targets: Vec<WayIdx> = if selected_ways.is_empty() {
            at.iter().flat_map(|&n| ds.parent_ways(n)).collect()
        } else {
            selected_ways
        };
        targets.sort_unstable();
        targets.dedup();

        let mut cmd = Command::new("Split way");
        let mut result = Vec::new();
        let mut splitter = super::split::Splitter::new();
        for w in targets {
            let Some((seq, cuts)) = split_plan(ds, w, &at) else { continue };
            if !ds.way(w).is_closed() {
                result.extend(splitter.split(ds, &mut cmd, w, &at).into_iter().map(|p| Prim::Way(p.0)));
                continue;
            }
            let pieces = super::split::divide(ds, &mut cmd, w, &seq, &cuts);
            splitter.place_all(ds, w, &pieces);
            result.extend(pieces.into_iter().map(|p| Prim::Way(p.0)));
        }
        splitter.finish(ds, &mut cmd);
        cmd.name = format!("Split way into {} parts", result.len());
        Ok(Output::selecting(cmd, result))
    }
}

pub struct Combine;

fn chain(ds: &DataSet, ws: &[WayIdx]) -> Result<(Vec<NodeIdx>, Vec<WayIdx>), String> {
    let mut seq = ds.way(ws[0]).nodes.clone();
    let mut rest: Vec<WayIdx> = ws[1..].to_vec();
    let mut reversed = Vec::new();
    while !rest.is_empty() {
        let (first, last) = (seq[0], *seq.last().unwrap());
        let found = rest.iter().position(|&w| {
            let n = &ds.way(w).nodes;
            [n[0], *n.last().unwrap()].iter().any(|&x| x == first || x == last)
        });
        let Some(i) = found else {
            return Err("The ways do not form a continuous chain".into());
        };
        let w = rest.remove(i);
        let mut n = ds.way(w).nodes.clone();
        if n[0] == last {
            seq.extend_from_slice(&n[1..]);
        } else if *n.last().unwrap() == last {
            n.reverse();
            seq.extend_from_slice(&n[1..]);
            reversed.push(w);
        } else if *n.last().unwrap() == first {
            n.extend_from_slice(&seq[1..]);
            seq = n;
        } else {
            n.reverse();
            n.extend_from_slice(&seq[1..]);
            seq = n;
            reversed.push(w);
        }
    }
    if reversed.len() * 2 > ws.len() {
        seq.reverse();
        reversed = ws.iter().copied().filter(|w| !reversed.contains(w)).collect();
    }
    Ok((seq, reversed))
}

fn reversed_tags(ds: &DataSet, w: WayIdx) -> Vec<(String, String)> {
    use crate::geometry::{oneway_key, reverse_key, reverse_value};
    ds.tag_pairs(Prim::Way(w))
        .map(|(k, v)| {
            let v = match v {
                "yes" | "true" | "1" if oneway_key(k) => "-1".to_string(),
                _ => reverse_value(k, v),
            };
            (reverse_key(k), v)
        })
        .collect()
}

impl Tool for Combine {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "combine_ways",
            icon: "git-merge",
            name: "Combine ways",
            description: "Join ways that share end nodes into one",
            category: Category::Topology,
            shortcut: Some("C"),
            params: vec![],
        }
    }
    fn check(&self, ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        let ws = ways(sel);
        if ws.len() < 2 {
            return Err("Select at least two ways".into());
        }
        if ws.iter().any(|&w| ds.way(w).nodes.len() < 2) {
            return Err("Each way needs two nodes or more".into());
        }
        chain(ds, &ws).map(|_| ())
    }
    fn run(&self, ds: &mut DataSet, sel: &[Prim], _: &Value) -> Result<Output, String> {
        let ws = ways(sel);
        self.check(ds, sel)?;
        let (seq, reversed) = chain(ds, &ws)?;
        let prims: Vec<Prim> = ws.iter().map(|&w| Prim::Way(w)).collect();
        let tags = merge_tag_lists(ws.iter().map(|&w| {
            if reversed.contains(&w) { reversed_tags(ds, w) } else { ds.tag_vec(Prim::Way(w)) }
        }))?;
        let keep = oldest(ds, &prims);
        let Prim::Way(kw) = keep else { unreachable!() };
        let mut cmd = Command::new(format!("Combine {} ways", ws.len()));
        let tags = ds.make_tags(tags.iter());
        cmd.push(Edit::Tags { prim: keep, tags });
        let removed: Vec<(Prim, Option<Prim>)> = prims.iter().filter(|&&p| p != keep).map(|&p| (p, Some(keep))).collect();
        cmd.edits.extend(replace_members(ds, &removed));
        for &p in &prims {
            if p != keep {
                cmd.push(ds.delete_edit(p));
            }
        }
        cmd.push(Edit::WayNodes { way: kw, nodes: seq });
        Ok(Output::selecting(cmd, vec![keep]))
    }
}

pub struct Merge;

impl Tool for Merge {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "merge_nodes",
            icon: "combine",
            name: "Merge nodes",
            description: "Merge the nodes into one, at the position of the last selected",
            category: Category::Topology,
            shortcut: Some("M"),
            params: vec![],
        }
    }
    fn check(&self, _: &DataSet, sel: &[Prim]) -> Result<(), String> {
        if nodes(sel).len() < 2 {
            Err("Select at least two nodes".into())
        } else {
            Ok(())
        }
    }
    fn run(&self, ds: &mut DataSet, sel: &[Prim], _: &Value) -> Result<Output, String> {
        self.check(ds, sel)?;
        let ns = nodes(sel);
        let prims: Vec<Prim> = ns.iter().map(|&n| Prim::Node(n)).collect();
        let tags = merge_tags(ds, &prims)?;
        let keep = oldest(ds, &prims);
        let Prim::Node(kn) = keep else { unreachable!() };
        let others: FxHashSet<NodeIdx> = ns.iter().copied().filter(|&n| n != kn).collect();
        let pos = ds.coord(*ns.last().unwrap());

        let mut cmd = Command::new(format!("Merge {} nodes", ns.len()));
        cmd.push(Edit::Coord { node: kn, coord: pos });
        let tags = ds.make_tags(tags.iter());
        cmd.push(Edit::Tags { prim: keep, tags });

        let mut parent_ways: Vec<WayIdx> = others.iter().flat_map(|&n| ds.parent_ways(n)).collect();
        parent_ways.sort_unstable();
        parent_ways.dedup();
        let mut delete = Vec::new();
        for w in parent_ways {
            let replaced: Vec<NodeIdx> = ds.way(w).nodes.iter().map(|n| if others.contains(n) { kn } else { *n }).collect();
            match remove_nodes_from_way(&replaced, &|_| false) {
                Some(nodes) => {
                    cmd.push(Edit::WayNodes { way: w, nodes });
                }
                None => delete.push(Prim::Way(w)),
            }
        }
        let mut removed: Vec<(Prim, Option<Prim>)> = delete.iter().map(|&p| (p, None)).collect();
        for &n in &others {
            removed.push((Prim::Node(n), Some(keep)));
            delete.push(Prim::Node(n));
        }
        cmd.edits.extend(replace_members(ds, &removed));
        for p in delete {
            cmd.push(ds.delete_edit(p));
        }
        Ok(Output::selecting(cmd, vec![keep]))
    }
}

pub struct Unglue;

fn stands_alone(ds: &DataSet, n: NodeIdx) -> bool {
    let p = Prim::Node(n);
    ds.tag_pairs(p).any(|(k, _)| !EDIT_NOTE_KEYS.contains(&k)) || !ds.relations_of(p).is_empty()
}

fn ways_left(ds: &DataSet, n: NodeIdx, from: &FxHashSet<WayIdx>) -> (Vec<WayIdx>, bool) {
    let parents = ds.parent_ways(n);
    let mut left: Vec<WayIdx> = parents.iter().copied().filter(|w| from.is_empty() || from.contains(w)).collect();
    let mut free = !left.is_empty() && left.len() == parents.len();
    if free && !stands_alone(ds, n) {
        left.remove(0);
        free = false;
    }
    (left, free)
}

impl Tool for Unglue {
    fn info(&self) -> ToolInfo {
        ToolInfo {
            id: "unglue",
            icon: "unlink",
            name: "Disconnect",
            description: "Free the selected nodes from their ways, or only from the ways selected with them (each way gets its own node)",
            category: Category::Topology,
            shortcut: Some("G"),
            params: vec![],
        }
    }
    fn check(&self, ds: &DataSet, sel: &[Prim]) -> Result<(), String> {
        let (ns, from) = (nodes(sel), ways(sel));
        let only_these = ns.len() + from.len() == sel.len();
        let from: FxHashSet<WayIdx> = from.into_iter().collect();
        if only_these && !ns.is_empty() && ns.iter().all(|&n| !ways_left(ds, n, &from).0.is_empty()) {
            Ok(())
        } else {
            Err("Select nodes shared by several ways, or nodes of a way that have tags or are in a relation".into())
        }
    }
    fn run(&self, ds: &mut DataSet, sel: &[Prim], _: &Value) -> Result<Output, String> {
        self.check(ds, sel)?;
        let from: FxHashSet<WayIdx> = ways(sel).into_iter().collect();
        let mut cmd = Command::new("Disconnect");
        let mut pending = PendingWays::default();
        let mut select = Vec::new();
        for n in nodes(sel) {
            let (left, free) = ways_left(ds, n, &from);
            if free || from.is_empty() {
                select.push(Prim::Node(n));
            }
            for w in left {
                let copy = new_node(ds, &mut cmd, ds.coord(n), None);
                for x in pending.nodes(ds, w).iter_mut().filter(|x| **x == n) {
                    *x = copy;
                }
                if !free {
                    select.push(Prim::Node(copy));
                }
            }
        }
        pending.finish(&mut cmd);
        Ok(Output::selecting(cmd, select))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    #[test]
    fn ways_with_no_nodes_are_refused_not_a_crash() {
        let mut b = B::new();
        let (x, y) = (b.point(0.0, 0.0), b.point(0.0, 0.001));
        let (empty, line) = (b.way(&[], &[]), b.way(&[x, y], &[]));
        let mut ds = b.done();
        for sel in [[w(empty), w(line)], [w(line), w(empty)]] {
            assert!(Combine.run(&mut ds, &sel, &Value::Null).is_err());
        }
        let ext = crate::geometry::Extrude;
        assert!(ext.run(&mut ds, &[n(x), n(y), w(empty)], &Value::Null).is_err());
    }

    #[test]
    fn split_open_way_in_two() {
        let mut b = B::new();
        let ns: Vec<NodeIdx> = (0..4).map(|i| b.point(0.0, i as f64 * 0.001)).collect();
        let w1 = b.way(&ns, &[("highway", "residential")]);
        let mut ds = b.done();
        let out = Split.run(&mut ds, &[n(ns[2])], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        let sel = out.select.unwrap();
        assert_eq!(sel.len(), 2);
        assert_eq!(ds.way(w1).nodes, ns[..3].to_vec());
        let Prim::Way(w2) = sel[1] else { panic!() };
        assert_eq!(ds.way(w2).nodes, ns[2..].to_vec());
        assert_eq!(ds.tag(Prim::Way(w2), "highway"), Some("residential"));
        assert!(ds.meta(Prim::Way(w2)).is_new());
    }

    fn split_at(ds: &mut DataSet, at: &[NodeIdx], kept: WayIdx) -> (Vec<Vec<NodeIdx>>, usize) {
        let sel: Vec<Prim> = at.iter().map(|&x| n(x)).collect();
        let out = Split.run(ds, &sel, &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        let sel = out.select.unwrap();
        let nodes = sel.iter().map(|p| if let Prim::Way(x) = p { ds.way(*x).nodes.clone() } else { panic!() }).collect();
        (nodes, sel.iter().position(|&p| p == w(kept)).unwrap())
    }

    #[test]
    fn the_longest_piece_keeps_the_way() {
        let mut b = B::new();
        let ns: Vec<NodeIdx> = [0.0, 0.001, 0.002, 0.003, 0.009].iter().map(|&x| b.point(0.0, x)).collect();
        let road = b.way(&ns, &[("highway", "residential")]);
        let mut ds = b.done();
        assert_eq!(split_at(&mut ds, &[ns[1], ns[3]], road), (vec![ns[..2].to_vec(), ns[1..4].to_vec(), ns[3..].to_vec()], 2));
        let mut b = B::new();
        let ns: Vec<NodeIdx> = (0..3).map(|i| b.point(0.0, i as f64 * 0.001)).collect();
        let road = b.way(&ns, &[]);
        let mut ds = b.done();
        assert_eq!(split_at(&mut ds, &[ns[1]], road).1, 0);
        let mut b = B::new();
        let c: Vec<NodeIdx> = [(0.0, 0.0), (0.0, 0.001), (0.004, 0.001), (0.004, 0.0)].iter().map(|&(y, x)| b.point(y, x)).collect();
        let ring = b.way(&[c[0], c[1], c[2], c[3], c[0]], &[]);
        let mut ds = b.done();
        assert_eq!(split_at(&mut ds, &[c[0], c[1]], ring), (vec![vec![c[0], c[1]], vec![c[1], c[2], c[3], c[0]]], 1));
    }

    #[test]
    fn with_nodes_not_downloaded_the_piece_with_most_nodes_keeps_the_way() {
        let mut b = B::new();
        let known: Vec<NodeIdx> = (0..3).map(|i| b.point(0.0, i as f64 * 0.001)).collect();
        let mut ds = b.done();
        let mut ns = known;
        ns.extend((901..904).map(|id| ds.load_node_ref(id)));
        let road = ds.load_way(mapache_core::Meta { id: 900, version: 1, ..Default::default() }, Default::default(), ns.clone());
        ds.finish_load();
        assert_eq!(split_at(&mut ds, &[ns[2]], road), (vec![ns[..3].to_vec(), ns[2..].to_vec()], 1));
    }

    #[test]
    fn a_road_split_with_the_ring_it_leads_to_keeps_the_route_s_order() {
        let mut b = B::new();
        let c: Vec<NodeIdx> = [(0.0, 0.0), (0.001, 0.0), (0.001, 0.001), (0.0, 0.001)].iter().map(|&(y, x)| b.point(y, x)).collect();
        let (mid, far) = (b.point(0.0, 0.002), b.point(0.0, 0.003));
        let ring = b.way(&[c[0], c[1], c[2], c[3], c[0]], &[("highway", "residential")]);
        let road = b.way(&[c[3], mid, far], &[("highway", "residential")]);
        let bus = b.rel(&[(w(road), ""), (w(ring), "")], &[("type", "route"), ("route", "bus")]);
        let mut ds = b.done();
        let out = Split.run(&mut ds, &[n(c[1]), n(c[3]), n(mid)], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        let first = ds.relation(bus).members[0].prim;
        let Prim::Way(first) = first else { panic!() };
        assert_eq!(ds.way(first).nodes, vec![mid, far], "the far piece comes first");
    }

    #[test]
    fn split_keeps_restrictions_valid() {
        let mut b = B::new();
        let ns: Vec<NodeIdx> = (0..5).map(|i| b.point(0.0, i as f64 * 0.001)).collect();
        let a = b.way(&ns[..4], &[("highway", "residential")]);
        let c = b.way(&ns[3..], &[("highway", "residential")]);
        let turn = b.rel(&[(w(a), "from"), (n(ns[3]), "via"), (w(c), "to")], &[("type", "restriction"), ("restriction", "no_u_turn")]);
        let bus = b.rel(&[(w(a), ""), (w(c), "")], &[("type", "route"), ("route", "bus")]);
        let mut ds = b.done();
        let out = Split.run(&mut ds, &[n(ns[1])], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        let Prim::Way(a2) = out.select.unwrap()[1] else { panic!() };
        let from: Vec<Prim> = ds.relation(turn).members.iter().map(|m| m.prim).collect();
        assert_eq!(from, vec![w(a2), n(ns[3]), w(c)]);
        assert_eq!(ds.relation(bus).members.len(), 3);
    }

    #[test]
    fn split_follows_the_route_s_direction() {
        let mut b = B::new();
        let ns: Vec<NodeIdx> = (0..5).map(|i| b.point(0.0, i as f64 * 0.001)).collect();
        let a = b.way(&ns[..4], &[("highway", "residential")]);
        let c = b.way(&ns[3..], &[("highway", "residential")]);
        let back = b.rel(&[(w(c), ""), (w(a), "")], &[("type", "route"), ("route", "bus")]);
        let fwd = b.rel(&[(w(a), ""), (w(c), "")], &[("type", "route"), ("route", "bus")]);
        let lanes = b.rel(&[(w(a), "from"), (n(ns[3]), "via"), (w(c), "to")], &[("type", "connectivity"), ("connectivity", "1:1")]);
        let mut ds = b.done();
        let out = Split.run(&mut ds, &[n(ns[1])], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        let Prim::Way(a1) = out.select.unwrap()[0] else { panic!() };
        let members = |r| ds.relation(r).members.iter().map(|m| m.prim).collect::<Vec<_>>();
        assert_eq!(members(back), vec![w(c), w(a), w(a1)]);
        assert_eq!(members(fwd), vec![w(a1), w(a), w(c)]);
        assert_eq!(members(lanes), vec![w(a), n(ns[3]), w(c)]);
    }

    #[test]
    fn combine_reverses_as_needed_and_detects_conflicts() {
        let mut b = B::new();
        let ns: Vec<NodeIdx> = (0..5).map(|i| b.point(0.0, i as f64 * 0.001)).collect();
        let w1 = b.way(&ns[..3], &[("highway", "path")]);
        let w2 = b.way(&[ns[4], ns[3], ns[2]], &[("highway", "path"), ("name", "A")]);
        let w3 = b.way(&[ns[4], ns[0]], &[("highway", "track")]);
        let mut ds = b.done();
        let out = Combine.run(&mut ds, &[w(w2), w(w1)], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        assert_eq!(out.select, Some(vec![w(w1)]), "oldest kept");
        assert!(!ds.is_live(w(w2)));
        assert_eq!(ds.way(w1).nodes.len(), 5);
        assert_eq!(ds.tag(w(w1), "name"), Some("A"));
        let err = Combine.check(&ds, &[w(w1), w(w3)]);
        assert!(err.is_ok());
        assert!(Combine.run(&mut ds, &[w(w1), w(w3)], &Value::Null).is_err(), "highway conflict");
    }

    #[test]
    fn combine_turns_the_tags_of_reversed_ways() {
        let mut b = B::new();
        let ns: Vec<NodeIdx> = (0..5).map(|i| b.point(0.0, i as f64 * 0.001)).collect();
        let a = b.way(&ns[..3], &[("highway", "residential"), ("oneway", "yes")]);
        let c = b.way(&[ns[4], ns[3], ns[2]], &[("highway", "residential"), ("oneway", "yes")]);
        let d = b.way(&[ns[4], ns[3], ns[2]], &[("highway", "residential"), ("oneway", "-1"), ("sidewalk", "left"), ("cycleway:right", "lane")]);
        let mut ds = b.done();
        let err = Combine.run(&mut ds, &[w(a), w(c)], &Value::Null).err().unwrap();
        assert!(err.contains("oneway"), "{err}");
        let out = Combine.run(&mut ds, &[w(a), w(d)], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        assert_eq!(ds.way(a).nodes, ns);
        assert_eq!(ds.tag(w(a), "oneway"), Some("yes"));
        assert_eq!(ds.tag(w(a), "sidewalk"), Some("right"));
        assert_eq!(ds.tag(w(a), "cycleway:left"), Some("lane"));
        assert_eq!(ds.tag(w(a), "cycleway:right"), None);
    }

    #[test]
    fn combine_three_ways_of_one_route() {
        let mut b = B::new();
        let ns: Vec<NodeIdx> = (0..4).map(|i| b.point(0.0, i as f64 * 0.001)).collect();
        let w1 = b.way(&ns[..2], &[("highway", "path")]);
        let w2 = b.way(&ns[1..3], &[("highway", "path")]);
        let w3 = b.way(&ns[2..], &[("highway", "path")]);
        let route = b.rel(&[(w(w1), ""), (w(w2), ""), (w(w3), "")], &[("type", "route")]);
        let other = b.rel(&[(w(w2), "a"), (w(w3), "b")], &[("type", "route")]);
        let mut ds = b.done();
        let out = Combine.run(&mut ds, &[w(w1), w(w2), w(w3)], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        let members = |ds: &DataSet, r| ds.relation(r).members.iter().map(|m| (m.prim, ds.str(m.role).to_string())).collect::<Vec<_>>();
        assert_eq!(members(&ds, route), vec![(w(w1), String::new())]);
        assert_eq!(members(&ds, other), vec![(w(w1), "a".to_string())]);
    }

    #[test]
    fn merge_three_nodes_of_one_relation() {
        let mut b = B::new();
        let (a, c, d, e) = (b.point(0.0, 0.0), b.point(0.0, 0.001), b.point(0.0, 0.002), b.point(0.0, 0.003));
        let short = b.way(&[c, d], &[]);
        let r = b.rel(&[(n(c), "stop"), (n(d), "stop"), (n(e), "stop"), (w(short), "")], &[("type", "route")]);
        let mut ds = b.done();
        let out = Merge.run(&mut ds, &[n(c), n(d), n(e), n(a)], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        assert!(!ds.is_live(w(short)));
        let Some(keep) = out.select.as_ref().map(|s| s[0]) else { panic!() };
        assert_eq!(ds.relation(r).members.iter().map(|m| m.prim).collect::<Vec<_>>(), vec![keep]);
    }

    #[test]
    fn merge_nodes_rewires_ways() {
        let mut b = B::new();
        let (a, c, d, e) = (b.point(0.0, 0.0), b.point(0.0, 0.001), b.point(0.0, 0.0011), b.point(0.0, 0.002));
        let w1 = b.way(&[a, c], &[]);
        let w2 = b.way(&[d, e], &[]);
        let mut ds = b.done();
        let out = Merge.run(&mut ds, &[n(d), n(c)], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        assert!(!ds.is_live(n(d)));
        assert_eq!(ds.way(w2).nodes, vec![c, e]);
        assert_eq!(ds.way(w1).nodes, vec![a, c]);
        let mut pw = ds.parent_ways(c);
        pw.sort();
        assert_eq!(pw, vec![w1, w2]);
    }
    #[test]
    fn unglue_gives_the_second_way_its_own_node() {
        let mut b = B::new();
        let (a, c, d) = (b.point(0.0, 0.0), b.point(0.0, 0.001), b.point(0.001, 0.0));
        let w1 = b.way(&[a, c], &[("highway", "residential")]);
        let w2 = b.way(&[a, d], &[("highway", "service")]);
        let mut ds = b.done();
        let out = Unglue.run(&mut ds, &[n(a)], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        assert_eq!(out.select.unwrap().len(), 2);
        assert_ne!(ds.way(w1).nodes[0], ds.way(w2).nodes[0]);
    }

    #[test]
    fn unglue_frees_a_node_that_is_something_from_all_its_ways() {
        let mut b = B::new();
        let (a, c, d) = (b.point(0.0, 0.0), b.point(0.0, 0.001), b.point(0.0, 0.002));
        let (tagged, member) = (b.node(0.0, 0.0005, &[("lwn_name", "X")]), b.point(0.0, 0.0015));
        let w1 = b.way(&[a, tagged, c, member, d], &[("highway", "footway")]);
        let end = b.point(0.001, 0.0);
        let w2 = b.way(&[tagged, end], &[("highway", "service")]);
        let rel = b.rel(&[(n(member), "")], &[("type", "network")]);
        let mut ds = b.done();
        assert!(Unglue.check(&ds, &[n(c)]).is_err(), "a plain node of one way would be left an empty point");
        let at = ds.coord(tagged);
        let out = Unglue.run(&mut ds, &[n(tagged), n(member)], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        assert_eq!(out.select, Some(vec![n(tagged), n(member)]), "only the freed nodes, to drag them away");
        assert!(ds.is_standalone(tagged) && ds.parent_ways(member).is_empty());
        assert_eq!(ds.tag(n(tagged), "lwn_name"), Some("X"));
        assert_eq!(ds.relations_of(n(member)), [rel]);
        let (one, two) = (ds.way(w1).nodes.clone(), ds.way(w2).nodes.clone());
        assert_eq!((one.len(), one[0], one[2], one[4]), (5, a, c, d));
        assert!(ds.coord(one[1]) == at && ds.coord(two[0]) == at, "no way changes shape");
        assert_ne!(one[1], two[0], "the ways are apart too");
    }

    #[test]
    fn unglue_leaves_only_the_ways_selected_with_the_node() {
        let build = || {
            let mut b = B::new();
            let hub = b.node(0.0, 0.0, &[("highway", "crossing")]);
            let ends = [b.point(0.0, 0.001), b.point(0.001, 0.0), b.point(0.0, -0.001)];
            let ws = ends.map(|end| b.way(&[hub, end], &[("highway", "service")]));
            (b.done(), hub, ws)
        };
        let (mut ds, hub, ws) = build();
        let out = Unglue.run(&mut ds, &[n(hub), w(ws[0])], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        assert_eq!(ds.parent_ways(hub), ws[1..]);
        assert_eq!(out.select, Some(vec![n(ds.way(ws[0]).nodes[0])]), "the new node, to drag the way away");

        let (mut ds, hub, ws) = build();
        let out = Unglue.run(&mut ds, &[w(ws[2]), n(hub), w(ws[0])], &Value::Null).unwrap();
        ds.apply_all(out.command.edits);
        assert_eq!(ds.parent_ways(hub), [ws[1]]);
        assert_ne!(ds.way(ws[0]).nodes[0], ds.way(ws[2]).nodes[0]);

        let far = ds.way(ws[1]).nodes[1];
        assert!(Unglue.check(&ds, &[n(far), w(ws[0])]).is_err(), "not a node of that way");
    }

    #[test]
    fn unglue_several_nodes_of_the_same_closed_ways() {
        let mut b = B::new();
        let p: Vec<NodeIdx> = [(0.0, 0.0), (0.001, 0.0), (0.001, -0.001), (0.0, -0.001), (0.001, 0.001), (0.0, 0.001)].iter().map(|&(y, x)| b.point(y, x)).collect();
        let w1 = b.way(&[p[0], p[1], p[2], p[3], p[0]], &[("building", "yes")]);
        let w2 = b.way(&[p[0], p[1], p[4], p[5], p[0]], &[("building", "yes")]);
        let mut ds = b.done();
        let out = Unglue.run(&mut ds, &[n(p[0]), n(p[1])], &Value::Null).unwrap();
        assert!(Unglue.check(&ds, &[n(p[0]), n(p[2])]).is_err(), "one of them can't be disconnected");
        assert!(Unglue.check(&ds, &[n(p[0]), n(p[2]), w(w1)]).is_err());
        assert!(Unglue.check(&ds, &[n(p[0]), n(p[1]), w(w1)]).is_ok());
        assert!(Unglue.check(&ds, &[w(w1)]).is_err(), "no node");
        let undo = ds.apply_all(out.command.edits);
        assert!(ds.way(w2).is_closed());
        assert!(ds.way(w2).nodes.iter().all(|x| !ds.way(w1).nodes.contains(x)));
        assert_eq!(ds.way(w1).nodes, [p[0], p[1], p[2], p[3], p[0]], "a plain node stays in one way");
        ds.apply_all(undo);
        assert_eq!(ds.way(w2).nodes, [p[0], p[1], p[4], p[5], p[0]]);
    }
}
