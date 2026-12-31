use std::collections::HashMap;

use eframe::egui;

use crate::i18n::own::{self, Problem};
use crate::i18n::{self, po::Entry, shown, tr, trf, Search};
use crate::theme::space;

#[derive(Clone, Copy, PartialEq, Default)]
enum Which {
    #[default]
    Untranslated,
    Yours,
    All,
}

const PAGE: usize = 50;
const SAVE_AFTER: f64 = 2.0;
const STILL_LISTED: f64 = 15.0;
const BLINK: f64 = 0.5;

const FITS_IN_AN_ISSUE: usize = 60_000;

struct Sending {
    parcel: own::Parcel,
    name: &'static str,
    code: &'static str,
    done: Option<Sent>,
}

enum Sent {
    Copied,
    Saved { opened: bool },
    Failed(String),
}

struct Seen {
    since: f64,
    gone: Option<f64>,
    at: usize,
}

pub struct TranslateWindow {
    pub open: bool,
    code: String,
    texts: Vec<Entry>,
    which: Which,
    search: String,
    on_screen: bool,
    finder: shown::Finder,
    seen: HashMap<usize, Seen>,
    screen: Option<Vec<usize>>,
    writing: bool,
    searching: bool,
    listed: Option<Vec<usize>>,
    shown: usize,
    done: usize,
    unsaved: Option<f64>,
    unread: Option<String>,
    not_saved: Option<String>,
    sending: Option<Sending>,
}

pub enum Out {
    Language(&'static str),
    Written,
}

impl Default for TranslateWindow {
    fn default() -> Self {
        TranslateWindow {
            open: false,
            code: String::new(),
            texts: Vec::new(),
            which: Which::default(),
            search: String::new(),
            on_screen: true,
            finder: Default::default(),
            seen: HashMap::new(),
            screen: None,
            writing: false,
            searching: false,
            listed: None,
            shown: 0,
            done: 0,
            unsaved: None,
            unread: None,
            not_saved: None,
            sending: None,
        }
    }
}

impl TranslateWindow {
    pub fn language_set(&mut self, folder: Option<&std::path::Path>) {
        self.save();
        self.unread = own::load(folder).err();
        if let Some(e) = &self.unread {
            eprintln!("translations: {e}");
        }
        (self.code, self.texts, self.listed) = Default::default();
        (self.finder, self.seen, self.screen) = Default::default();
    }

    pub fn show(&mut self, search: Option<String>) {
        self.open = true;
        if let Some(q) = search {
            (self.search, self.on_screen, self.listed) = (q, false, None);
        }
    }

    pub fn save(&mut self) -> bool {
        if self.unsaved.take().is_none() {
            return false;
        }
        self.not_saved = if own::has_file() { own::save().err() } else { Some(tr("There is no config folder").to_string()) };
        true
    }

    fn read(&mut self) {
        let code = i18n::current();
        if self.code != code {
            self.code = code.to_string();
            self.texts = i18n::source(code).into_iter().filter(|e| !e.id.is_empty()).collect();
            self.texts.sort_by_key(|e| e.id.trim().chars().count());
            self.finder = Default::default();
            for (i, e) in self.texts.iter().enumerate() {
                for form in std::iter::once(&e.id).chain(&e.plural).chain(&e.strs).chain(&own::typed(&e.key()).unwrap_or_default()) {
                    self.finder.add(i, form);
                }
            }
            self.listed = None;
        }
    }

    fn look(&mut self, ctx: &egui::Context) {
        let window = egui::LayerId::new(egui::Order::Middle, window_id());
        let Some(drawn) = shown::read(ctx, window) else {
            ctx.request_repaint();
            return;
        };
        let now = ctx.input(|i| i.time);
        let mut places: HashMap<usize, usize> = HashMap::new();
        for g in &drawn {
            for &i in self.finder.find(&g.job.text) {
                let next = places.len();
                places.entry(i).or_insert(next);
            }
        }
        for (i, s) in &mut self.seen {
            if !places.contains_key(i) {
                s.gone.get_or_insert(now);
            }
        }
        self.seen.retain(|_, s| s.gone.is_none_or(|at| now - at < STILL_LISTED));
        for (i, at) in places {
            let s = self.seen.entry(i).or_insert(Seen { since: now, gone: None, at });
            if s.gone.take().is_some_and(|gone| now - gone > BLINK) {
                s.since = now;
            }
            s.at = at;
        }
        let here = ctx.pointer_latest_pos().is_some_and(|p| ctx.layer_id_at(p) == Some(window));
        if self.screen.is_some() && (here || self.writing) {
            return;
        }
        let mut screen: Vec<usize> = self.seen.keys().copied().collect();
        screen.sort_by(|a, b| {
            let (a, b) = (&self.seen[a], &self.seen[b]);
            b.since.total_cmp(&a.since).then(a.at.cmp(&b.at))
        });
        if self.screen.as_ref() != Some(&screen) {
            self.screen = Some(screen);
            if self.on_screen {
                self.listed = None;
            }
        }
    }

    fn list(&mut self) {
        if self.listed.is_some() {
            return;
        }
        let q = Search::new(&self.search);
        let asked = |e: &Entry| match self.which {
            Which::Untranslated => !is_done(e),
            Which::Yours => own::typed(&e.key()).is_some(),
            Which::All => true,
        };
        let found = |e: &Entry| q.is_empty() || q.finds(&e.id) || e.plural.as_deref().is_some_and(|p| q.finds(p)) || written(e).iter().any(|s| q.finds(s));
        let fits = |i: &usize| asked(&self.texts[*i]) && found(&self.texts[*i]);
        self.listed = Some(if self.on_screen { self.screen.iter().flatten().copied().filter(fits).collect() } else { (0..self.texts.len()).filter(fits).collect() });
        self.shown = PAGE;
        self.count();
    }

    fn count(&mut self) {
        self.done = self.texts.iter().filter(|e| is_done(e)).count();
    }

    pub fn ui(&mut self, ctx: &egui::Context) -> Option<Out> {
        if !self.open {
            return None;
        }
        let mut out = None;
        let mut open = true;
        crate::theme::window(ctx, "languages", tr("Translate Mapache"), window_id()).open(&mut open).collapsible(false).default_size([crate::ui::width::MODAL_MD, 560.0]).min_width(crate::ui::width::MODAL_SM).show(ctx, |ui| {
            if let Some(code) = self.language(ui) {
                out = Some(Out::Language(code));
            }
            if i18n::current() == "en" {
                ui.add_space(space::M);
                crate::ui::empty_state(ui, tr("Choose the language to translate into. Mapache is shown in it, with your texts as you write them."));
                return;
            }
            self.problems(ui);
            self.choose(ui);
            self.list();
            ui.add_space(space::S);
            ui.separator();
            self.texts(ui);
            self.foot(ui);
        });
        self.open = open;
        if let Some(s) = &mut self.sending
            && s.ui(ctx)
        {
            self.sending = None;
        }
        let now = ctx.input(|i| i.time);
        let left = !ctx.egui_wants_keyboard_input();
        match self.unsaved {
            Some(at) if left || !open || now - at >= SAVE_AFTER => {
                self.save();
                out = out.or(Some(Out::Written));
            }
            Some(at) => ctx.request_repaint_after(std::time::Duration::from_secs_f64((SAVE_AFTER - (now - at)).max(0.0))),
            None => {}
        }
        out
    }

    fn language(&mut self, ui: &mut egui::Ui) -> Option<&'static str> {
        let current = i18n::current();
        let options: Vec<(&'static str, &str)> = i18n::languages().iter().filter(|l| l.code != "en").map(|l| (l.code.as_str(), l.name.as_str())).collect();
        let mut picked = None;
        if current != "en" {
            self.read();
            self.look(ui.ctx());
            self.list();
        }
        ui.horizontal(|ui| {
            ui.label(crate::ui::field_label(tr("Translate into")));
            picked = crate::ui::segmented_pick(ui, current, &options);
            if current != "en" {
                let percent = self.done * 100 / self.texts.len().max(1);
                ui.label(crate::theme::hint(trf("{done} of {total} texts · {percent} %", &[("done", &self.done), ("total", &self.texts.len()), ("percent", &percent)])));
                crate::theme::info(ui, tr("Your texts are kept on this computer, with Mapache's settings, and an update leaves them as they are. The names of presets and their fields aren't here: they come from the iD editor's translations."));
            }
        });
        picked
    }

    fn problems(&self, ui: &mut egui::Ui) {
        if let Some(e) = &self.unread {
            ui.add_space(space::S);
            crate::ui::notice_raw(ui, crate::ui::Status::Error, &trf("Your translations couldn't be read, so none can be written until that file is mended or moved: {e}", &[("e", e)]));
        }
        if let Some(e) = &self.not_saved {
            ui.add_space(space::S);
            crate::ui::notice_raw(ui, crate::ui::Status::Error, &trf("Your translations couldn't be saved: {e}", &[("e", e)]));
        }
    }

    fn choose(&mut self, ui: &mut egui::Ui) {
        ui.add_space(space::M);
        ui.horizontal(|ui| {
            let mut changed = crate::ui::segmented(ui, &mut self.which, &[(Which::Untranslated, tr("Untranslated")), (Which::Yours, tr("Yours")), (Which::All, tr("All texts"))]);
            let search = crate::ui::search_field(ui, &mut self.search, tr("Search in English or translated"), f32::INFINITY);
            changed |= search.changed();
            self.searching = search.has_focus();
            if changed {
                self.listed = None;
            }
        });
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            if ui.checkbox(&mut self.on_screen, tr("Only what is on screen, or was just before")).changed() {
                self.listed = None;
            }
            let mut about = tr("Open a menu, a panel or a window, or point at a button for its tip, and come back here: its texts are listed first. The list stays as it is while the pointer is over this window.").to_string();
            if cfg!(target_os = "macos") {
                about = format!("{about} {}", tr("The menu bar at the top of the screen isn't read: search for its texts in the whole list."));
            }
            crate::theme::info(ui, about);
        });
    }

    fn foot(&mut self, ui: &mut egui::Ui) {
        let n = own::count();
        if n == 0 {
            return;
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(crate::theme::hint(i18n::trn("{n} text written by you", "{n} texts written by you", n)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::ui::primary_button(ui, crate::icons::with("send", tr("Send…"))).on_hover_text(tr("Send your translations, so that everyone has them")).clicked() {
                    let name = i18n::languages().iter().find(|l| l.code == i18n::current()).map_or("", |l| l.name.as_str());
                    self.sending = Some(Sending { parcel: own::parcel(&self.texts), name, code: i18n::current(), done: None });
                }
            });
        });
    }

    fn texts(&mut self, ui: &mut egui::Ui) {
        let listed = self.listed.take().unwrap_or_default();
        if listed.is_empty() && self.on_screen {
            if self.screen.is_some() {
                ui.add_space(space::M);
                let why = if !self.search.trim().is_empty() {
                    tr("No text on screen has that")
                } else if self.which == Which::Untranslated {
                    tr("Every text on screen is translated")
                } else {
                    tr("There are none on screen")
                };
                crate::ui::empty_state(ui, why);
                if ui.button(tr("Look in all of Mapache")).clicked() {
                    self.on_screen = false;
                    return;
                }
            }
        } else if listed.is_empty() {
            ui.add_space(space::M);
            let why = match self.which {
                _ if !self.search.trim().is_empty() => tr("No text has that"),
                Which::Yours => tr("You haven't written any yet"),
                _ => tr("Every text is translated"),
            };
            crate::ui::empty_state(ui, why);
        }
        let foot = if own::count() > 0 { crate::ui::ROW + 3.0 * ui.spacing().item_spacing.y + space::M } else { 0.0 };
        let height = (ui.available_height() - foot).max(crate::ui::ROW);
        let (mut edited, mut more) = (Vec::new(), false);
        let mut fields = Vec::new();
        self.writing = false;
        crate::ui::Scroll::vertical().auto_shrink([false, false]).max_height(height).id_salt((&self.search, self.which as u8, self.on_screen)).show(ui, |ui| {
            ui.add_enabled_ui(self.unread.is_none(), |ui| {
                for &i in listed.iter().take(self.shown) {
                    let done = text(ui, &self.texts[i]);
                    self.writing |= done.fields.iter().any(|f| f.has_focus());
                    fields.extend(done.fields);
                    if done.changed {
                        edited.push(i);
                    }
                    ui.add_space(space::S);
                }
            });
            if self.writing || self.searching {
                tab(ui, &fields);
            }
            let left = listed.len().saturating_sub(self.shown);
            if left > 0 {
                more = crate::ui::wide_button(ui, true, i18n::trn("Show {n} more", "Show {n} more", left.min(PAGE))).clicked();
            }
        });
        if more {
            self.shown += PAGE;
        }
        if !edited.is_empty() {
            for i in edited {
                for form in own::typed(&self.texts[i].key()).unwrap_or_default() {
                    self.finder.add(i, &form);
                }
            }
            self.unsaved = Some(ui.input(|i| i.time));
            self.count();
        }
        self.listed = Some(listed);
    }
}

impl Sending {
    fn fits(&self) -> bool {
        self.parcel.po.chars().count() <= FITS_IN_AN_ISSUE
    }

    fn ui(&mut self, ctx: &egui::Context) -> bool {
        let mut over = false;
        let m = crate::ui::modal(ctx, "send_translations", |ui| {
            ui.set_width(crate::ui::width::MODAL_SM);
            crate::ui::dialog_title(ui, "send", tr("Send your translations"));
            if self.parcel.count > 0 {
                ui.label(i18n::trnf("{n} text in {language}, for Mapache to have in its next versions.", "{n} texts in {language}, for Mapache to have in its next versions.", self.parcel.count, &[("language", &self.name)]));
            } else {
                ui.label(tr("None can be sent yet"));
            }
            if self.parcel.unfinished > 0 {
                ui.label(crate::theme::hint(i18n::trn("{n} isn't finished or has something wrong, so it stays here", "{n} aren't finished or have something wrong, so they stay here", self.parcel.unfinished)));
            }
            if self.parcel.count > 0 {
                ui.add_space(space::M);
                ui.label(if self.fits() {
                    tr("They are copied and a page of GitHub opens in your browser. Paste them there and send it. You need a GitHub account, and what you send is public.")
                } else {
                    tr("They are too many to paste, so they are saved in a file and a page of GitHub opens in your browser. Drag the file into it and send it. You need a GitHub account, and what you send is public.")
                });
            }
            match &self.done {
                Some(Sent::Failed(e)) => {
                    ui.add_space(space::M);
                    crate::ui::notice_raw(ui, crate::ui::Status::Error, &trf("The file couldn't be saved: {e}", &[("e", e)]));
                }
                Some(done) => {
                    ui.add_space(space::M);
                    let said = match done {
                        Sent::Copied => tr("Copied. Paste them in the page that has opened. Yours stay in use here until an update brings them."),
                        Sent::Saved { opened: true } => tr("Saved. Drag the file into the page that has opened. Yours stay in use here until an update brings them."),
                        _ => tr("Saved"),
                    };
                    crate::ui::notice_raw(ui, crate::ui::Status::Good, said);
                }
                None => {}
            }
            let some = self.parcel.count > 0;
            let leave = if self.done.is_some() { tr("Close") } else { tr("Cancel") };
            over = crate::ui::dialog_buttons(
                ui,
                |ui| ui.button(leave).clicked(),
                |ui| {
                    if self.fits() {
                        if crate::ui::primary_button_if(ui, some, tr("Copy and open GitHub")).clicked() {
                            ui.ctx().copy_text(fenced(&self.parcel.po));
                            ui.ctx().open_url(egui::OpenUrl::new_tab(self.issue()));
                            self.done = Some(Sent::Copied);
                        }
                        if ui.add_enabled(some, egui::Button::new(tr("Save as a file…"))).clicked() {
                            self.save(false);
                        }
                    } else if crate::ui::primary_button_if(ui, some, tr("Save and open GitHub")).clicked() && self.save(true) {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(self.issue()));
                    }
                },
            );
        });
        over || m.should_close()
    }

    fn save(&mut self, opens: bool) -> bool {
        let Some(path) = crate::file_dialog::FileDialog::new().set_file_name(format!("mapache-{}.po.txt", self.code)).save_file() else { return false };
        self.done = Some(match std::fs::write(&path, &self.parcel.po) {
            Ok(()) => Sent::Saved { opened: opens },
            Err(e) => Sent::Failed(format!("{}: {e}", path.display())),
        });
        matches!(self.done, Some(Sent::Saved { .. }))
    }

    fn issue(&self) -> String {
        let Sending { parcel, name, code, .. } = self;
        let body = if self.fits() { "Translations written in Mapache. Paste them below this line (they are copied):\n\n" } else { "Translations written in Mapache. Drag the file you have just saved below this line:\n\n" };
        format!("{NEW_ISSUE_URL}?title={}&body={}", mapache_io::url::encode(&format!("Translation into {name} ({code}), texts: {}", parcel.count)), mapache_io::url::encode(body))
    }
}

const NEW_ISSUE_URL: &str = "https://github.com/oxcar/mapache/issues/new";

fn fenced(po: &str) -> String {
    format!("````po\n{}\n````\n", po.trim_end())
}

fn window_id() -> egui::Id {
    egui::Id::unique("translate_window")
}

struct Done {
    changed: bool,
    fields: Vec<egui::Response>,
}

fn tab(ui: &egui::Ui, fields: &[egui::Response]) {
    let pressed = |m| ui.input_mut(|i| i.consume_key(m, egui::Key::Tab));
    let back = pressed(egui::Modifiers::SHIFT);
    if !back && !pressed(egui::Modifiers::NONE) {
        return;
    }
    let to = match fields.iter().position(|f| f.has_focus()) {
        Some(i) if back => i.checked_sub(1),
        Some(i) => Some(i + 1),
        None => (!back).then_some(0),
    };
    if let Some(f) = to.and_then(|i| fields.get(i)) {
        f.request_focus();
        f.scroll_to_me(None);
    }
}

fn is_done(e: &Entry) -> bool {
    e.translated() || own::typed(&e.key()).is_some_and(|s| own::ready(e, &s))
}

fn written(e: &Entry) -> Vec<String> {
    own::typed(&e.key()).unwrap_or_else(|| e.strs.clone())
}

fn english(e: &Entry, plural: &i18n::po::Plural, forms: usize) -> Vec<String> {
    let form = |i| match &e.plural {
        Some(p) if forms == 1 || i != plural.index(1) => p,
        _ => &e.id,
    };
    (0..forms).map(|i| form(i).clone()).collect()
}

fn text(ui: &mut egui::Ui, e: &Entry) -> Done {
    let key = e.key();
    let mine = own::typed(&key);
    let mut strs = written(e);
    let (mut changed, mut back, mut start) = (false, false, false);
    let mut fields: Vec<egui::Response> = Vec::new();
    ui.push_id(&key, |ui| {
        crate::ui::block(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    let none = strs.iter().all(|s| s.trim().is_empty());
                    let b = crate::ui::row_icon_if(ui, none, "arrow-down-to-line").on_hover_text(tr("Start from the English text"));
                    start = b.on_disabled_hover_text(tr("There is a translation already. Clear it to start from the English text")).clicked();
                    let both = || e.plural.iter().fold(e.id.clone(), |all, p| all + "\n" + p);
                    crate::ui::copy_button(ui, ui.scope_id().with("copy"), tr("Copy the English text"), both, crate::ui::row_icon);
                    if mine.is_some() {
                        let tip = if e.translated() { tr("Back to the text Mapache has") } else { tr("Take out your text") };
                        back = crate::ui::row_icon(ui, "undo-2").on_hover_text(tip).clicked();
                    }
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.add(egui::Label::new(&e.id).wrap());
                        if let Some(p) = &e.plural {
                            ui.add(egui::Label::new(p).wrap());
                        }
                    });
                });
            });
            for note in e.ctxt.iter().chain(&e.notes) {
                ui.label(crate::theme::hint(note));
            }
            if e.id.contains(i18n::KEY_SYMBOLS) {
                ui.label(crate::theme::hint(tr("Keep the symbols of keys: on Windows and Linux they are shown as Ctrl, Alt and Shift")));
            }
            if start {
                strs = english(e, i18n::plural(), strs.len());
                changed = true;
            }
            let many = strs.len() > 1;
            for (i, s) in strs.iter_mut().enumerate() {
                ui.add_space(space::XS);
                if many {
                    ui.label(crate::ui::field_label(trf("For {numbers}", &[("numbers", &examples(i18n::plural(), i))])));
                }
                let id = ui.make_persistent_id(i);
                let mut field = crate::ui::TextEdit::multiline(s).id(id).desired_rows(1).desired_width(f32::INFINITY);
                if !e.id.contains('\n') {
                    field = field.return_key(None);
                }
                let r = ui.add(field);
                changed |= r.changed();
                fields.push(r);
            }
            if start && let Some(f) = fields.first() {
                f.request_focus();
            }
            let why = own::problem(e, &strs).and_then(|p| match p {
                Problem::Lost(names) => Some(trf("Write {names} as it is in English: Mapache puts a value there", &[("names", &braced(&names))])),
                Problem::Unknown(names) => Some(trf("{names} isn't in the English text", &[("names", &braced(&names))])),
                Problem::Forms => (!fields.iter().any(|f| f.has_focus())).then(|| tr("It isn't used until every form is written").to_string()),
            });
            if let Some(why) = why {
                ui.add_space(space::XS);
                crate::ui::notice_small(ui, crate::ui::Status::Warning, &why);
            }
        });
    });
    if back {
        own::set(e, vec![String::new(); e.strs.len()]);
    } else if changed {
        own::set(e, strs);
    }
    Done { changed: back || changed, fields }
}

fn braced(names: &[String]) -> String {
    names.iter().map(|n| format!("{{{n}}}")).collect::<Vec<_>>().join(", ")
}

fn examples(plural: &i18n::po::Plural, form: usize) -> String {
    let mut all = (1..=200).filter(|&n| plural.index(n) == form);
    let some: Vec<String> = all.by_ref().take(3).map(|n| n.to_string()).collect();
    format!("{}{}", some.join(", "), if all.next().is_some() { "…" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Run {
        ctx: egui::Context,
        win: TranslateWindow,
        time: f64,
        behind: &'static [&'static str],
    }

    impl Run {
        fn new(lang: &str, folder: Option<&std::path::Path>) -> Run {
            i18n::set(lang);
            let ctx = egui::Context::default();
            crate::theme::apply(&ctx);
            let mut win = TranslateWindow { open: true, on_screen: false, ..Default::default() };
            win.language_set(folder);
            Run { ctx, win, time: 0.0, behind: &[] }
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> Option<Out> {
            self.time += 0.1;
            let mut events = events;
            let mut tabs: Vec<_> = events.extract_if(.., |e| matches!(e, egui::Event::Key { key: egui::Key::Tab, .. })).collect();
            let input = egui::RawInput { events, time: Some(self.time), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0))), ..Default::default() };
            let mut out = None;
            let behind = self.behind;
            self.ctx
                .run_ui(input, |ui| {
                    ui.input_mut(|i| i.events.append(&mut tabs));
                    for t in behind {
                        ui.label(tr(t));
                    }
                    out = self.win.ui(ui.ctx());
                })
                .textures_delta
                .clear();
            out
        }

        fn tab_from_search(&mut self) {
            let tab = egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
            let window = self.ctx.memory(|m| m.area_rect(window_id())).unwrap();
            for y in 0..30 {
                let pos = egui::pos2(window.right() - 60.0, window.top() + 4.0 * y as f32);
                let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
                self.frame(vec![egui::Event::PointerMoved(pos), button(true)]);
                self.frame(vec![button(false)]);
                if self.win.searching {
                    break;
                }
            }
            assert!(self.win.searching);
            self.frame(vec![tab]);
            self.frame(vec![]);
            assert!(self.win.writing);
        }

        fn listed(&self) -> Vec<&str> {
            self.win.listed.iter().flatten().map(|&i| self.win.texts[i].id.as_str()).collect()
        }
    }

    #[test]
    fn lists_what_is_asked_for() {
        let mut r = Run::new("es", None);
        r.frame(vec![]);
        assert!(r.listed().is_empty(), "Spanish is complete");
        assert_eq!(r.win.done, r.win.texts.len());
        r.win.which = Which::All;
        r.win.search = "capas".into();
        r.win.listed = None;
        r.frame(vec![]);
        assert!(r.listed().contains(&"Layers"), "found by its translation");

        let mut r = Run::new(i18n::BLANK, None);
        r.frame(vec![]);
        assert_eq!((r.listed().len(), r.win.done), (r.win.texts.len(), 0), "not begun");
    }

    #[test]
    fn typed_used_and_saved() {
        let dir = std::env::temp_dir().join(format!("mapache-translate-window-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut r = Run::new(i18n::BLANK, Some(&dir));
        r.win.search = "Third-party licenses".into();
        r.frame(vec![]);
        r.frame(vec![]);
        let n = r.listed().len();
        assert!(n >= 1, "{:?}", r.listed());
        r.tab_from_search();
        let out = r.frame(vec![egui::Event::Text("x".into())]);
        assert_eq!(own::count(), 1, "a field took it");
        assert!(out.is_none() && !dir.exists(), "not while it is written");
        assert_eq!((r.listed().len(), r.win.done), (n, 1), "still there, and counted");
        r.ctx.memory_mut(|m| m.stop_text_input());
        assert!(matches!(r.frame(vec![]), Some(Out::Written)));
        assert!(dir.join(format!("{}.po", i18n::BLANK)).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn started_from_the_english_and_copied() {
        i18n::set(i18n::BLANK);
        own::load(None).unwrap();
        let texts = i18n::source(i18n::BLANK);
        let e = texts.iter().find(|e| e.id == "{n} node").unwrap();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let mut time = 0.0;
        let mut frame = |events: Vec<egui::Event>| {
            time += 0.1;
            let input = egui::RawInput { events, time: Some(time), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))), ..Default::default() };
            let mut focused = false;
            let mut out = ctx.run_ui(input, |ui| focused = text(ui, e).fields[0].has_focus());
            out.textures_delta.clear();
            let copied = out.platform_output.commands.iter().find_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None });
            (focused, copied)
        };
        let mut copied = Vec::new();
        let mut click = |x: f32| {
            let pos = egui::pos2(x, 18.0);
            let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            frame(vec![egui::Event::PointerMoved(pos)]);
            frame(vec![button(true)]);
            copied.extend(frame(vec![button(false)]).1);
            frame(vec![]).0
        };
        let at = (0..60).map(|i| 398.0 - 2.0 * i as f32).find(|&x| click(x) && own::count() == 1).expect("the button starts it, and its field has the keyboard");
        assert_eq!(own::typed(&e.key()).unwrap(), ["{n} node", "{n} nodes", "{n} nodes"]);
        let mine = vec!["{n} точка".to_string(), String::new(), String::new()];
        own::set(e, mine.clone());
        click(at);
        assert_eq!(own::typed(&e.key()), Some(mine));
        for i in 1..20 {
            click(at - 2.0 * i as f32);
        }
        assert_eq!(copied.first().map(String::as_str), Some("{n} node\n{n} nodes"));
    }

    #[test]
    fn the_english_in_each_form() {
        let e = |plural: Option<&str>| Entry::new(None, "{n} way", plural);
        let rule = |r: &str| i18n::po::Plural::parse(r).unwrap();
        let two = rule("nplurals=2; plural=(n != 1);");
        assert_eq!(english(&e(None), &two, 1), ["{n} way"]);
        assert_eq!(english(&e(Some("{n} ways")), &two, 2), ["{n} way", "{n} ways"]);
        assert_eq!(english(&e(Some("{n} ways")), &rule("nplurals=1; plural=0;"), 1), ["{n} ways"], "one form for every number");
    }

    #[test]
    fn tab_goes_from_one_to_the_next() {
        let mut r = Run::new(i18n::BLANK, None);
        r.frame(vec![]);
        r.frame(vec![]);
        r.tab_from_search();
        let tab = |modifiers| egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers };
        let write = |r: &mut Run, modifiers, text: &str| {
            r.frame(vec![tab(modifiers)]);
            r.frame(vec![]);
            r.frame(vec![egui::Event::Text(text.into())]);
        };
        r.frame(vec![egui::Event::Text("a".into())]);
        for t in ["b", "c"] {
            write(&mut r, egui::Modifiers::NONE, t);
        }
        write(&mut r, egui::Modifiers::SHIFT, "d");
        let first: Vec<_> = r.win.listed.iter().flatten().take(3).map(|&i| own::typed(&r.win.texts[i].key()).unwrap().concat()).collect();
        assert_eq!(first, ["a", "bd", "c"]);
    }

    #[test]
    fn lists_what_is_on_screen() {
        let mut r = Run::new(i18n::BLANK, None);
        r.win.on_screen = true;
        r.behind = &["Layers", "Log"];
        for _ in 0..4 {
            r.frame(vec![]);
        }
        assert_eq!(r.listed(), ["Layers", "Log"], "and none of the window's own");
        r.behind = &["Layers", "Log", "Third-party licenses"];
        r.frame(vec![]);
        r.frame(vec![]);
        assert_eq!(r.listed(), ["Third-party licenses", "Layers", "Log"]);
        r.behind = &["Layers"];
        let over = r.ctx.memory(|m| m.area_rect(window_id())).unwrap().center();
        r.frame(vec![egui::Event::PointerMoved(over)]);
        r.frame(vec![]);
        r.time += STILL_LISTED + 1.0;
        r.frame(vec![]);
        r.frame(vec![]);
        assert_eq!(r.listed(), ["Third-party licenses", "Layers", "Log"], "the pointer is over it");
        r.frame(vec![egui::Event::PointerMoved(egui::pos2(1.0, 799.0))]);
        r.frame(vec![]);
        assert_eq!(r.listed(), ["Layers"], "it left long ago");
        r.win.which = Which::All;
        let layers = r.win.texts.iter().position(|e| e.id == "Layers").unwrap();
        own::set(&r.win.texts[layers].clone(), vec!["Livelli".into()]);
        r.win.finder.add(layers, "Livelli");
        r.time += STILL_LISTED + 1.0;
        r.frame(vec![]);
        r.frame(vec![]);
        assert_eq!(r.listed(), ["Layers"]);
    }

    #[test]
    fn sent_through_an_issue() {
        let mut r = Run::new(i18n::BLANK, None);
        r.frame(vec![]);
        assert!(r.win.sending.is_none());
        let layers = r.win.texts.iter().find(|e| e.id == "Layers").unwrap().clone();
        own::set(&layers, vec!["Livelli".into()]);
        let s = Sending { parcel: own::parcel(&r.win.texts), name: "Italiano", code: "it", done: None };
        assert!(s.fits());
        assert_eq!(s.parcel.count, 1);
        let url = s.issue();
        assert!(url.starts_with("https://github.com/oxcar/mapache/issues/new?title=Translation%20into%20Italiano%20%28it%29%2C%20texts%3A%201&body="), "{url}");
        assert!(fenced(&s.parcel.po).ends_with("msgstr \"Livelli\"\n````\n"));
        r.win.sending = Some(s);
        r.frame(vec![]);
        r.frame(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
        assert!(r.win.sending.is_none() && r.win.open, "Escape leaves the dialog, not the window");
    }

    #[test]
    fn too_many_to_paste_go_in_a_file() {
        let r = Run::new("es", None);
        let po = i18n::po::write(&i18n::source("es"));
        let s = Sending { parcel: own::Parcel { po, count: 4000, unfinished: 0 }, name: "Español", code: "es", done: None };
        assert!(!s.fits() && s.issue().contains("Drag") && s.issue().len() < 2000);
        drop(r);
    }

    #[test]
    fn stays_as_high_as_it_is() {
        for (lang, search) in [("es", ""), (i18n::BLANK, "zzzz"), (i18n::BLANK, "")] {
            for (on_screen, written) in [(false, false), (false, true), (true, false), (true, true)] {
                let mut r = Run::new(lang, None);
                (r.win.on_screen, r.win.search) = (on_screen, search.into());
                r.behind = &["Layers", "Log"];
                r.frame(vec![]);
                if written {
                    let layers = r.win.texts.iter().find(|e| e.id == "Layers").unwrap().clone();
                    own::set(&layers, vec!["Prova".into()]);
                }
                let mut heights = Vec::new();
                for _ in 0..12 {
                    r.frame(vec![]);
                    heights.push(r.ctx.memory(|m| m.area_rect(window_id())).unwrap().height());
                }
                assert!(heights[4..].iter().all(|h| (h - heights[4]).abs() < 0.5 && *h < 565.0), "{lang} {search:?}, on screen {on_screen}, written {written}: {heights:?}");
            }
        }
    }

    #[test]
    fn grows_when_a_language_is_picked() {
        let mut r = Run::new("en", None);
        let height = |r: &mut Run| {
            for _ in 0..4 {
                r.frame(vec![]);
            }
            r.ctx.memory(|m| m.area_rect(window_id())).unwrap().height()
        };
        let asked = height(&mut r);
        i18n::set(i18n::BLANK);
        r.win.language_set(None);
        let listing = height(&mut r);
        assert!(asked < 200.0 && listing > 400.0, "{asked} {listing}");
    }

    #[test]
    fn the_numbers_of_each_form() {
        let ru = i18n::languages().iter().find(|l| l.code == "ru").unwrap();
        i18n::set(&ru.code);
        assert_eq!([0, 1, 2].map(|f| examples(i18n::plural(), f)), ["1, 21, 31…", "2, 3, 4…", "5, 6, 7…"]);
        i18n::set("es");
        assert_eq!([0, 1].map(|f| examples(i18n::plural(), f)), ["1", "2, 3, 4…"]);
    }
}
