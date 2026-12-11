use std::collections::BTreeSet;

use mapache_core::testkit::props::config;
use mapache_core::testkit::Builder;
use mapache_core::{Prim, WayIdx};
use mapache_validator::{validate, Scope};
use proptest::prelude::*;

const KEYS: &[&str] = &["access", "vehicle", "motor_vehicle", "psv", "bus", "foot", "bicycle", "horse"];
const VALUES: &[&str] = &["no", "yes", "private", "dismount", "designated", "destination"];
const ROUTES: &[&str] = &["hiking", "foot", "running", "bicycle", "mtb", "horse", "bus", "trolleybus", "share_taxi", "road"];

fn hierarchy(route: &str) -> &'static [&'static str] {
    match route {
        "hiking" | "foot" | "running" => &["access", "foot"],
        "bicycle" | "mtb" => &["access", "vehicle", "bicycle"],
        "horse" => &["access", "horse"],
        "bus" | "trolleybus" | "share_taxi" => &["access", "vehicle", "motor_vehicle", "psv", "bus"],
        _ => &[],
    }
}

fn access_tags() -> impl Strategy<Value = Vec<(String, String)>> {
    let said = (prop::option::weighted(0.9, prop::sample::select(VALUES)), prop::bool::weighted(0.15));
    prop::collection::btree_map(prop::sample::select(KEYS), said, 0..7).prop_map(|m| {
        let mut tags = Vec::new();
        for (k, (v, cond)) in m {
            if let Some(v) = v {
                tags.push((k.to_string(), v.to_string()));
            }
            if cond || v.is_none() {
                tags.push((format!("{k}:conditional"), "no @ (Nov-Apr)".to_string()));
            }
        }
        tags
    })
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn routes_along_ways_closed_to_them_as_the_wiki_reads_access(
        ways in prop::collection::vec(access_tags(), 1..5),
        routes in prop::collection::vec((prop::sample::select(ROUTES), prop::collection::vec((0usize..10, prop::bool::weighted(0.2)), 1..6)), 1..3),
    ) {
        let mut b = Builder::new();
        let ws: Vec<WayIdx> = ways
            .iter()
            .enumerate()
            .map(|(i, tags)| {
                let (x, y) = (b.point(0.0, i as f64 * 0.001), b.point(0.0, i as f64 * 0.001 + 0.0005));
                let tags: Vec<(&str, &str)> = tags.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
                b.way(&[x, y], &tags)
            })
            .collect();
        let mut expected = BTreeSet::new();
        for (route, members) in &routes {
            let ms: Vec<(Prim, &str)> = members.iter().map(|&(i, stop)| (Prim::Way(ws[i % ws.len()]), if stop { "platform" } else { "" })).collect();
            let r = Prim::Relation(b.rel(&ms, &[("type", "route"), ("route", route)]));
            for &(w, role) in &ms {
                if role == "platform" {
                    continue;
                }
                let tags = &ways[ws.iter().position(|&x| Prim::Way(x) == w).unwrap()];
                let has = |k: &str| tags.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str());
                let keys = hierarchy(route);
                let Some(at) = keys.iter().rposition(|k| has(k).is_some()) else { continue };
                let conditional = keys[at..].iter().any(|k| has(&format!("{k}:conditional")).is_some());
                if has(keys[at]) == Some("no") && !conditional {
                    expected.insert((w, r, keys[at].to_string()));
                }
            }
        }
        let ds = b.done();
        let found: BTreeSet<(Prim, Prim, String)> = validate(&ds, Scope::All)
            .into_iter()
            .filter(|i| i.code == "route_access_no")
            .map(|i| (i.prims[0], i.prims[1], i.key.unwrap_or_default()))
            .collect();
        prop_assert_eq!(found, expected);
    }
}
