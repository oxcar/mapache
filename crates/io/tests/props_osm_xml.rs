use mapache_core::testkit::props::{config, osm_data};
use mapache_core::{flags, DataSet, Prim};
use mapache_io::osm_xml::{read, write};
use proptest::prelude::*;

fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_ascii_control() || matches!(c, '\t' | '\n' | '\r' | '\u{7f}')).collect()
}

fn as_written(ds: &DataSet) -> Vec<String> {
    let prims = ds.node_indices().map(Prim::Node).chain(ds.way_indices().map(Prim::Way)).chain(ds.relation_indices().map(Prim::Relation));
    let mut out: Vec<(Prim, String)> = Vec::new();
    for p in prims {
        let m = ds.meta(p);
        if m.is_incomplete() || (m.is_new() && m.is_deleted()) {
            continue;
        }
        let mut tags: Vec<(String, String)> = ds.tag_pairs(p).map(|(k, v)| (clean(k), clean(v))).collect();
        tags.sort();
        let what = match p {
            Prim::Node(n) => format!("at {:?}", ds.node(n).coord),
            Prim::Way(w) => format!("nodes {:?}", ds.way(w).nodes.iter().map(|&n| ds.node(n).meta.id).collect::<Vec<_>>()),
            Prim::Relation(r) => format!(
                "members {:?}",
                ds.relation(r).members.iter().map(|m| (ds.osm_id(m.prim), clean(ds.str(m.role)))).collect::<Vec<_>>()
            ),
        };
        let line = format!(
            "{} ts {} v {} cs {} user {:?} uid {:?} flags {} tags {:?} {what}",
            ds.osm_id(p),
            m.timestamp,
            m.version,
            m.changeset,
            clean(ds.str(m.user)),
            ds.uid(m.user),
            m.flags & (flags::MODIFIED | flags::DELETED),
            tags
        );
        out.push((p, line));
    }
    let mut lines: Vec<String> = out.into_iter().map(|(_, l)| l).collect();
    lines.sort();
    lines.push(format!("bounds {:?} server {:?} upload_never {}", ds.bounds, ds.server, ds.upload_never));
    lines
}

fn save(ds: &DataSet) -> String {
    let mut out = Vec::new();
    write(ds, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn any_data_saved_reads_back_the_same(data in osm_data()) {
        let ds = data.build();
        let first = save(&ds);
        let back = read(first.as_bytes()).map_err(|e| TestCaseError::fail(format!("{e}\n{first}")))?.0;
        prop_assert_eq!(as_written(&back), as_written(&ds), "{}", first);
        let second = save(&back);
        prop_assert_eq!(second, first);
    }
}
