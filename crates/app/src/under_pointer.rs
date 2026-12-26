use eframe::egui::{self, Pos2};
use mapache_core::{DataSet, Prim};
use mapache_editor::{ActionCall, Editor};
use mapache_presets::geometry_of;
use serde_json::json;

use crate::i18n::{tr, trf};
use crate::radial::Shown;
use crate::theme;

const ROWS: usize = 10;
const WIDTH: f32 = 320.0;
const SAME_PLACE: f32 = 7.0;

#[derive(Default)]
pub struct UnderPointer {
    open: Option<List>,
    pub hover: Vec<Prim>,
}

struct List {
    layer: u64,
    at: Pos2,
    prims: Vec<Prim>,
    now: usize,
    shown: Option<Shown>,
}

fn step(prims: &[Prim], selection: &[Prim], forward: bool) -> usize {
    let n = prims.len();
    let now = match selection {
        [p] => prims.iter().position(|x| x == p),
        _ => None,
    };
    match (now, forward) {
        (Some(i), true) => (i + 1) % n,
        (Some(i), false) => (i + n - 1) % n,
        (None, true) => 0,
        (None, false) => n - 1,
    }
}

fn choose(ds: &DataSet, selection: &[Prim], from: Option<Prim>, to: Prim) -> ActionCall {
    match from {
        Some(p) if p != to && selection == [p] => ActionCall::new("selection.toggle", json!({ "ids": ds.id_strings([p, to]) })),
        _ => ActionCall::new("selection.set", json!({ "ids": ds.id_strings([to]) })),
    }
}

fn describe(editor: &Editor, ds: &DataSet, p: Prim) -> String {
    let kind = crate::props::kind_of(editor, ds, p).unwrap_or_else(|| trf("Untyped ({geometry})", &[("geometry", &tr(geometry_of(ds, p).label()))]));
    let called = ds.title(p).map(|t| format!(" · {t}")).unwrap_or_default();
    format!("{}  {kind}{called}", crate::icons::icon(crate::icons::prim(ds, p)))
}

impl UnderPointer {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn close(&mut self) -> bool {
        self.hover.clear();
        self.open.take().is_some()
    }

    fn same_place(&self, layer: u64, at: Option<Pos2>) -> bool {
        self.open.as_ref().is_some_and(|l| l.layer == layer && at.is_none_or(|p| p.distance(l.at) <= SAME_PLACE))
    }

    pub fn next(&mut self, layer: &mapache_editor::Layer, at: Option<Pos2>, forward: bool, find: impl FnOnce(Pos2) -> Vec<Prim>) -> Option<ActionCall> {
        let (ds, selection) = (&layer.ds, layer.selection());
        if self.same_place(layer.uid, at)
            && let Some(l) = &mut self.open
        {
            let from = l.prims[l.now];
            l.now = step(&l.prims, selection, forward);
            l.shown = None;
            return Some(choose(ds, selection, Some(from), l.prims[l.now]));
        }
        self.close();
        let at = at?;
        let prims = find(at);
        if prims.is_empty() {
            return None;
        }
        let now = step(&prims, selection, forward);
        let call = (selection != [prims[now]]).then(|| choose(ds, selection, None, prims[now]));
        if prims.len() > 1 {
            self.open = Some(List { layer: layer.uid, at, prims, now, shown: None });
        }
        call
    }

    pub fn ui(&mut self, ctx: &egui::Context, editor: &Editor, room: egui::Rect, view: Shown) -> Option<ActionCall> {
        self.hover.clear();
        let list = self.open.as_mut()?;
        let layer = editor.layer().filter(|l| l.uid == list.layer && list.prims.iter().all(|&p| l.ds.is_live(p)));
        let Some(layer) = layer else {
            self.close();
            return None;
        };
        let (ds, selection) = (&layer.ds, layer.selection());
        let fresh = list.shown.is_none();
        let shown = list.shown.get_or_insert_with(|| view.clone());
        let mut call = None;
        let mut done = *shown != view;
        let area = egui::Area::new(egui::Id::unique("under_pointer")).fixed_pos(list.at + egui::vec2(18.0, 18.0)).constrain_to(room).order(egui::Order::Foreground).fade_in(false).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(WIDTH);
                ui.spacing_mut().item_spacing.y = 0.0;
                crate::ui::Scroll::vertical().id_salt("under_pointer_rows").max_height(ROWS as f32 * theme::ROW).show(ui, |ui| {
                    for (i, &p) in list.prims.iter().enumerate() {
                        let r = crate::ui::list_row_note(ui, selection.contains(&p), &describe(editor, ds, p), &ds.osm_id(p).to_string(), false);
                        if fresh && i == list.now {
                            r.scroll_to_me(None);
                        }
                        if r.hovered() {
                            self.hover = vec![p];
                        }
                        if r.clicked() {
                            if ui.input(|i| i.modifiers.shift) {
                                call = Some(ActionCall::new("selection.toggle", json!({ "ids": ds.id_strings([p]) })));
                                list.shown = None;
                            } else {
                                call = (selection != [p]).then(|| choose(ds, selection, Some(list.prims[list.now]), p));
                                done = true;
                            }
                        }
                    }
                });
                let key = |id: &str| crate::keymap::display(id).map(|k| crate::icons::shortcut(&k));
                if let (Some(next), Some(back)) = (key("app.next_under_pointer"), key("app.previous_under_pointer")) {
                    ui.add_space(theme::space::XS);
                    ui.label(theme::hint(trf("{next} next, {back} previous", &[("next", &next), ("back", &back)])));
                }
            });
        });
        let pressed = ctx.input(|i| i.pointer.primary_pressed() || i.pointer.secondary_pressed());
        if done || (pressed && !area.response.contains_pointer()) {
            self.close();
        }
        call
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mapache_core::WayIdx;

    fn editor() -> (Editor, [Prim; 3]) {
        let mut b = mapache_core::testkit::Builder::new();
        let (a, c, d) = (b.point(0.0, 0.0), b.point(0.0, 0.001), b.point(0.001, 0.0));
        let ways = [b.way(&[a, c], &[("highway", "tertiary")]), b.way(&[c, a], &[("highway", "tertiary")]), b.way(&[a, d], &[("highway", "service")])];
        let mut ed = Editor::new();
        ed.add_layer(mapache_editor::Layer::new("work", b.done(), None));
        (ed, ways.map(Prim::Way))
    }

    #[test]
    fn goes_round_from_the_one_selected() {
        let p: Vec<Prim> = (0..3).map(|i| Prim::Way(WayIdx(i))).collect();
        assert_eq!((step(&p, &[], true), step(&p, &[], false)), (0, 2));
        assert_eq!((step(&p, &[p[0]], true), step(&p, &[p[2]], true)), (1, 0));
        assert_eq!((step(&p, &[p[0]], false), step(&p, &[p[2]], false)), (2, 1));
        assert_eq!(step(&p, &p, true), 0, "several selected: from the first");
        assert_eq!(step(&p[..1], &p[..1], true), 0);
    }

    #[test]
    fn each_step_selects_the_next_and_the_round_is_one_selection() {
        let (mut ed, [a, b, other]) = editor();
        let mut under = UnderPointer::default();
        let here = Some(Pos2::new(100.0, 100.0));
        let ids = |ed: &Editor, p: Prim| ed.layer().unwrap().ds.id_strings([p]);
        for p in [other, a] {
            let id = ids(&ed, p);
            ed.run(&ActionCall::new("selection.set", json!({ "ids": id }))).unwrap();
        }
        for (at, want) in [(here, b), (None, a), (Some(Pos2::new(103.0, 100.0)), b)] {
            let call = under.next(ed.layer().unwrap(), at, true, |_| vec![a, b]).unwrap();
            ed.run(&call).unwrap();
            assert_eq!(ed.selection(), [want]);
        }
        ed.run(&ActionCall::new("selection.back", serde_json::Value::Null)).unwrap();
        assert_eq!(ed.selection(), [a], "what was selected before going through them");
        let call = under.next(ed.layer().unwrap(), Some(Pos2::new(300.0, 100.0)), true, |_| vec![other]).unwrap();
        ed.run(&call).unwrap();
        assert_eq!(ed.selection(), [other]);
        assert!(!under.close(), "one alone needs no list");
        assert!(under.next(ed.layer().unwrap(), here, true, |_| vec![other]).is_none());
        assert!(under.next(ed.layer().unwrap(), here, true, |_| Vec::new()).is_none());
        assert!(under.next(ed.layer().unwrap(), None, true, |_| vec![a, b]).is_none(), "the pointer off the map");
    }
}
