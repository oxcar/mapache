use mapache_core::testkit::props::{config, osm_data, walk_history};
use mapache_core::{Command, DataSet, Prim};
use mapache_tools::{builtin, check_params, ParamKind, Tool};
use proptest::prelude::*;
use serde_json::{json, Map, Value};

#[derive(Clone, Debug)]
struct Use {
    tool: usize,
    shape: Shape,
    picks: Vec<usize>,
    knobs: Vec<f64>,
}

#[derive(Clone, Copy, Debug)]
enum Shape {
    Way,
    TwoWays,
    Points,
    WayAndSegment,
    Relation,
    Anything,
}

fn uses() -> impl Strategy<Value = Vec<Use>> {
    use Shape::*;
    let shape = prop::sample::select(&[Way, TwoWays, Points, WayAndSegment, Relation, Anything][..]);
    let one = (0usize..1000, shape, prop::collection::vec(0usize..1000, 1..5), prop::collection::vec(0.0f64..=1.0, 4))
        .prop_map(|(tool, shape, picks, knobs)| Use { tool, shape, picks, knobs });
    prop::collection::vec(one, 1..6)
}

fn select(ds: &DataSet, u: &Use) -> Vec<Prim> {
    let shown = |keep: fn(&Prim) -> bool| -> Vec<Prim> { ds.prims().filter(|&p| ds.is_live(p)).filter(keep).collect() };
    let (ways, nodes) = (shown(|p| matches!(p, Prim::Way(_))), shown(|p| matches!(p, Prim::Node(_))));
    let take = |from: &[Prim], k: usize| -> Vec<Prim> { if from.is_empty() { Vec::new() } else { u.picks.iter().take(k).map(|&i| from[i % from.len()]).collect() } };
    let mut sel = match u.shape {
        Shape::Way => take(&ways, 1),
        Shape::TwoWays => take(&ways, 2),
        Shape::Points => take(&nodes, u.picks.len()),
        Shape::WayAndSegment => {
            let mut sel = take(&ways, 1);
            if let Some(w) = sel.first().and_then(|p| p.way()) {
                let ns = &ds.way(w).nodes;
                if ns.len() >= 2 {
                    let i = u.picks[0] % (ns.len() - 1);
                    sel.extend([Prim::Node(ns[i]), Prim::Node(ns[i + 1])]);
                }
            }
            sel
        }
        Shape::Relation => take(&shown(|p| matches!(p, Prim::Relation(_))), 1),
        Shape::Anything => take(&shown(|_| true), u.picks.len()),
    };
    sel.dedup();
    sel
}

fn params(tool: &dyn Tool, ds: &DataSet, sel: &[Prim], knobs: &[f64]) -> Value {
    let info = tool.info();
    let k = |i: usize| knobs[i % knobs.len()];
    let mut out = Map::new();
    for (i, p) in info.params.iter().enumerate() {
        let v = match p.kind {
            ParamKind::Number { min, max, .. } => json!(min + k(i) * (max - min)),
            ParamKind::Count { min, max, step } if k(i) >= 0.2 => {
                let steps = (max - min) / step;
                json!(min + step * ((k(i) * steps as f64).round() as u32).min(steps))
            }
            ParamKind::Count { .. } => Value::Null,
            ParamKind::Bool { .. } => json!(k(i) < 0.5),
            ParamKind::Text { default } => json!(default),
            ParamKind::Choice { options, .. } => json!(options[((k(i) * options.len() as f64) as usize).min(options.len() - 1)].0),
        };
        out.insert(p.name.to_string(), v);
    }
    match info.id {
        "aim_direction" => {
            if let Some(n) = sel.iter().find_map(|p| p.node()) {
                let at = ds.coord(n);
                out.insert("at".into(), json!([at.lat() + (k(0) - 0.5) / 100.0, at.lon() + (k(1) - 0.5) / 100.0]));
            }
            let keys = mapache_core::facing::KEYS;
            out.insert("key".into(), json!(keys[((k(2) * keys.len() as f64) as usize).min(keys.len() - 1)]));
            out.insert("shift".into(), json!(k(3) < 0.5));
        }
        "sort_members" if k(0) < 0.5 => {
            out.insert("from".into(), json!((k(1) * 5.0) as u64));
        }
        _ => {}
    }
    Value::Object(out)
}

type Make = Box<dyn FnOnce(&mut DataSet) -> Option<Command>>;

proptest! {
    #![proptest_config(config())]

    #[test]
    fn tools_undone_and_redone_give_each_state_back(data in osm_data(), uses in uses(), stops in prop::collection::vec(any::<usize>(), 0..6)) {
        let mut ds = data.build();
        let makes = uses.into_iter().map(|u| {
            Box::new(move |ds: &mut DataSet| {
                let tools = builtin();
                let tool = &tools[u.tool % tools.len()];
                let sel = select(ds, &u);
                if sel.is_empty() {
                    return None;
                }
                let params = params(tool.as_ref(), ds, &sel, &u.knobs);
                check_params(&tool.info(), &params).expect("parameters in range");
                tool.run(ds, &sel, &params).ok().map(|out| out.command)
            }) as Make
        });
        walk_history(&mut ds, makes, &stops)?;
    }
}
