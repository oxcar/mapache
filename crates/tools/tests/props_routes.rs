use mapache_core::continuity::{continuity, route_span, Span};
use mapache_core::testkit::props::{config, osm_data, route};
use mapache_core::{DataSet, Edit, Member, Prim, RelIdx, Tags};
use mapache_tools::{SortMembers, Tool};
use proptest::prelude::*;
use serde_json::Value;

fn set_members(ds: &mut DataSet, rel: RelIdx, members: Vec<Member>) {
    ds.apply_all(vec![Edit::Members { rel, members }]);
}

fn sort(ds: &mut DataSet, rel: RelIdx) -> Result<bool, TestCaseError> {
    match SortMembers.run(ds, &[Prim::Relation(rel)], &Value::Null) {
        Ok(out) => {
            ds.apply_all(out.command.edits);
            Ok(true)
        }
        Err(e) if e.contains("already in order") => Ok(false),
        Err(e) => Err(TestCaseError::fail(format!("Sort members refused: {e}"))),
    }
}

fn bag(members: &[Member]) -> Vec<(Prim, mapache_core::Sym)> {
    let mut v: Vec<_> = members.iter().map(|m| (m.prim, m.role)).collect();
    v.sort_unstable();
    v
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn ways_in_order_make_a_span_without_breaks(data in route()) {
        let mut r = data.build();
        let members = r.ds.relation(r.rel).members.clone();
        let links = continuity(&r.ds, &members);
        prop_assert!(links.iter().all(|l| !l.broken()), "{links:?}");
        let span = route_span(&r.ds, r.rel).expect("a route all downloaded");
        prop_assert_eq!((span.breaks, span.closes), (0, r.closed));
        if r.ways.len() >= 2 {
            prop_assert_eq!((span.start, span.end), (r.start, r.end));
            let backwards: Vec<Member> = members.iter().rev().copied().collect();
            set_members(&mut r.ds, r.rel, backwards);
            let back = route_span(&r.ds, r.rel).expect("a route all downloaded");
            prop_assert_eq!(back, Span { start: r.end, end: r.start, breaks: 0, closes: r.closed });
        }
    }

    #[test]
    fn shuffled_ways_sorted_make_a_span_without_breaks(data in route()) {
        let mut r = data.build();
        let members = r.ds.relation(r.rel).members.clone();
        let shuffled: Vec<Member> = data.shuffled.iter().map(|&i| members[i]).collect();
        set_members(&mut r.ds, r.rel, shuffled);
        sort(&mut r.ds, r.rel)?;
        let span = route_span(&r.ds, r.rel).expect("a route all downloaded");
        prop_assert_eq!((span.breaks, span.closes), (0, r.closed), "{:?}", r.ds.relation(r.rel).members);
        if !r.closed && r.ways.len() >= 2 {
            let ends = [span.start, span.end];
            prop_assert!(ends == [r.start, r.end] || ends == [r.end, r.start], "{ends:?}");
        }
        prop_assert!(!sort(&mut r.ds, r.rel)?, "sorted again, it changed");
    }

    #[test]
    fn sorting_what_is_sorted_changes_nothing(data in osm_data(), route in any::<bool>()) {
        let mut ds = data.build();
        let rels: Vec<RelIdx> = ds.relation_indices().filter(|&r| ds.is_live(Prim::Relation(r)) && ds.relation(r).members.len() >= 2).collect();
        for rel in rels {
            if route {
                let tags: Tags = ds.make_tags([("type", "route"), ("route", "hiking")]);
                ds.apply_all(vec![Edit::Tags { prim: Prim::Relation(rel), tags }]);
            }
            let before = bag(&ds.relation(rel).members);
            sort(&mut ds, rel)?;
            prop_assert_eq!(bag(&ds.relation(rel).members), before, "sorting only reorders");
            let sorted = ds.relation(rel).members.clone();
            prop_assert!(!sort(&mut ds, rel)?, "sorted again, it changed: {:?} to {:?}", sorted, ds.relation(rel).members);
        }
    }
}
