use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::po::{self, Entry};
use super::{templates_of, Language, Template};

#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    Lost(Vec<String>),
    Unknown(Vec<String>),
    Forms,
}

fn placeholders(s: &str) -> BTreeSet<&str> {
    s.split('{').skip(1).filter_map(|p| p.split_once('}').map(|(n, _)| n)).filter(|n| !n.is_empty()).collect()
}

pub fn problem(e: &Entry, strs: &[String]) -> Option<Problem> {
    if strs.iter().all(|s| s.trim().is_empty()) {
        return None;
    }
    let mut known = placeholders(&e.id);
    known.extend(e.plural.as_deref().map(placeholders).unwrap_or_default());
    let mut need = known.clone();
    if e.plural.is_some() {
        need.remove("n");
    }
    let written = || strs.iter().filter(|s| !s.trim().is_empty()).map(|s| placeholders(s));
    let names = |set: BTreeSet<&str>| set.into_iter().map(str::to_string).collect::<Vec<_>>();
    let lost: BTreeSet<&str> = written().flat_map(|has| need.iter().copied().filter(|n| !has.contains(n)).collect::<Vec<_>>()).collect();
    if !lost.is_empty() {
        return Some(Problem::Lost(names(lost)));
    }
    let unknown: BTreeSet<&str> = written().flatten().filter(|n| !known.contains(n)).collect();
    if !unknown.is_empty() {
        return Some(Problem::Unknown(names(unknown)));
    }
    strs.iter().any(|s| s.trim().is_empty()).then_some(Problem::Forms)
}

pub(super) fn ended_as(id: &str, s: &str) -> String {
    let start = &id[..id.len() - id.trim_start().len()];
    let end = &id[id.trim_end().len()..];
    let s = s.trim();
    if s.is_empty() || !id.trim_end().ends_with('…') {
        return format!("{start}{s}{end}");
    }
    let bare = s.trim_end_matches(['.', '。']).trim_end();
    let more = if bare.ends_with('…') { "" } else { "…" };
    format!("{start}{bare}{more}{end}")
}

#[derive(Default)]
struct Own {
    code: String,
    file: Option<PathBuf>,
    texts: BTreeMap<String, Entry>,
    used: HashMap<String, &'static [String]>,
    templates: Arc<Vec<Template>>,
}

impl Own {
    fn use_text(&mut self, key: &str) {
        let ready = self.texts.get(key).filter(|e| ready(e, &e.strs));
        let strs: Option<Vec<String>> = ready.map(|e| e.strs.iter().map(|s| ended_as(&e.id, s)).collect());
        match strs {
            Some(s) if self.used.get(key).is_some_and(|u| **u == *s) => return,
            Some(s) => drop(self.used.insert(key.to_string(), Box::leak(s.into_boxed_slice()))),
            None => {
                if self.used.remove(key).is_none() {
                    return;
                }
            }
        }
        if key.contains('{') {
            self.templates = Arc::new(templates_of(self.used.keys().filter_map(|k| self.texts.get(k)).map(|e| (e.key(), e.plural.clone()))));
        }
    }
}

#[cfg(not(test))]
mod store {
    use super::Own;
    use std::sync::{LazyLock, PoisonError, RwLock};

    static OWN: LazyLock<RwLock<Own>> = LazyLock::new(Default::default);

    pub fn read<R>(f: impl FnOnce(&Own) -> R) -> R {
        f(&OWN.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn write<R>(f: impl FnOnce(&mut Own) -> R) -> R {
        f(&mut OWN.write().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(test)]
mod store {
    use super::Own;
    use std::cell::RefCell;

    thread_local!(static OWN: RefCell<Own> = RefCell::default());

    pub fn read<R>(f: impl FnOnce(&Own) -> R) -> R {
        OWN.with(|o| f(&o.borrow()))
    }

    pub fn write<R>(f: impl FnOnce(&mut Own) -> R) -> R {
        OWN.with(|o| f(&mut o.borrow_mut()))
    }
}

pub(super) fn get(l: &Language, key: &str) -> Option<&'static [String]> {
    store::read(|o| if o.code == l.code { o.used.get(key).copied() } else { None })
}

pub(super) fn templates(l: &Language) -> Arc<Vec<Template>> {
    store::read(|o| if o.code == l.code { o.templates.clone() } else { Default::default() })
}

pub fn folder() -> Option<PathBuf> {
    mapache_io::config_dir().map(|d| d.join("translations"))
}

pub fn load(folder: Option<&Path>) -> Result<(), String> {
    let l = super::lang();
    let mut own = Own { code: l.code.clone(), ..Default::default() };
    let file = folder.filter(|_| l.code != "en").map(|d| d.join(format!("{}.po", l.code)));
    let read = match &file {
        Some(f) => match std::fs::read_to_string(f) {
            Ok(src) => po::parse(&src).map_err(|e| format!("{}: {e}", f.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(format!("{}: {e}", f.display())),
        },
        None => Ok(Vec::new()),
    };
    let result = read.map(|entries| {
        own.file = file;
        for e in entries.into_iter().filter(|e| !e.id.is_empty()) {
            let key = e.key();
            let same = l.msgs.get(&key).is_some_and(|built| e.strs.iter().map(|s| ended_as(&e.id, s)).eq(built.iter().cloned()));
            if !same {
                own.texts.insert(key.clone(), e);
                own.use_text(&key);
            }
        }
    });
    store::write(|o| *o = own);
    result
}

pub fn typed(key: &str) -> Option<Vec<String>> {
    store::read(|o| o.texts.get(key).map(|e| e.strs.clone()))
}

pub fn ready(e: &Entry, strs: &[String]) -> bool {
    strs.iter().any(|s| !s.trim().is_empty()) && problem(e, strs).is_none()
}

pub fn count() -> usize {
    store::read(|o| o.texts.len())
}

pub fn set(e: &Entry, strs: Vec<String>) {
    let key = e.key();
    let none = strs.iter().all(|s| s.trim().is_empty());
    let same = e.translated() && strs == e.strs;
    store::write(|o| {
        if none || same {
            o.texts.remove(&key);
        } else {
            o.texts.insert(key.clone(), Entry { strs, fuzzy: false, comments: Vec::new(), ..e.clone() });
        }
        o.use_text(&key);
    });
}

pub struct Parcel {
    pub po: String,
    pub count: usize,
    pub unfinished: usize,
}

pub fn parcel(texts: &[Entry]) -> Parcel {
    store::read(|o| {
        let theirs: Vec<Entry> = texts.iter().filter_map(|e| o.texts.get(&e.key())).cloned().collect();
        let mut out = vec![header(&o.code)];
        for mut e in theirs.iter().filter(|e| ready(e, &e.strs)).cloned() {
            e.strs = e.strs.iter().map(|s| ended_as(&e.id, s)).collect();
            (e.notes, e.refs) = Default::default();
            out.push(e);
        }
        Parcel { po: po::write(&out), count: out.len() - 1, unfinished: theirs.len() + 1 - out.len() }
    })
}

pub fn has_file() -> bool {
    store::read(|o| o.file.is_some())
}

pub fn save() -> Result<(), String> {
    let (file, entries) = store::read(|o| (o.file.clone(), std::iter::once(header(&o.code)).chain(o.texts.values().cloned()).collect::<Vec<_>>()));
    let Some(file) = file else { return Err("no file".to_string()) };
    if entries.len() == 1 {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", file.display())),
            _ => Ok(()),
        };
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    mapache_io::atomic::write(&file, mapache_io::atomic::Keep::Durable, |w| std::io::Write::write_all(w, po::write(&entries).as_bytes()).map_err(|e| e.to_string()))
}

fn header(code: &str) -> Entry {
    let built = super::source(code);
    let plural = po::header(&built, "Plural-Forms").unwrap_or("nplurals=2; plural=(n != 1);");
    let text = format!("Project-Id-Version: Mapache\nLanguage: {code}\nMIME-Version: 1.0\nContent-Type: text/plain; charset=UTF-8\nContent-Transfer-Encoding: 8bit\nPlural-Forms: {plural}\n");
    Entry { strs: vec![text], ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{set as use_language, tr, tr_msg, trf, trn, BLANK};

    fn entry(code: &str, id: &str) -> Entry {
        crate::i18n::source(code).into_iter().find(|e| e.id == id).unwrap_or_else(|| panic!("no {id:?}"))
    }

    fn strs(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn used_at_once_and_only_in_its_language() {
        use_language(BLANK);
        load(None).unwrap();
        assert_eq!(tr("Layers"), "Layers");
        set(&entry(BLANK, "Layers"), strs(&["Livelli"]));
        assert_eq!(tr("Layers"), "Livelli");
        use_language("es");
        assert_eq!(tr("Layers"), "Capas");
        use_language(BLANK);
        set(&entry(BLANK, "Layers"), strs(&[" "]));
        assert_eq!((tr("Layers"), count()), ("Layers", 0), "taken out");
    }

    #[test]
    fn over_the_built_in_one_and_back() {
        use_language("es");
        load(None).unwrap();
        let e = entry("es", "Layers");
        set(&e, strs(&["Estratos"]));
        assert_eq!(tr("Layers"), "Estratos");
        set(&e, e.strs.clone());
        assert_eq!((tr("Layers"), count()), ("Capas", 0), "the same as the built-in isn't theirs");
    }

    #[test]
    fn counts_and_messages_made_elsewhere() {
        use_language(BLANK);
        load(None).unwrap();
        let e = entry(BLANK, "{n} node");
        assert_eq!(e.strs.len(), 3);
        set(&e, strs(&["{n} точка", "{n} точки", ""]));
        assert_eq!(trn("{n} node", "{n} nodes", 2), "2 nodes", "not until every form is written");
        set(&e, strs(&["{n} точка", "{n} точки", "{n} точек"]));
        assert_eq!([1, 2, 5].map(|n| trn("{n} node", "{n} nodes", n)), ["1 точка", "2 точки", "5 точек"]);
        assert_eq!(tr_msg("5 nodes"), "5 точек", "the English plural of a module's message");
        use_language("es");
        load(None).unwrap();
        assert_eq!(tr_msg("Join 3 crossings"), "Unir 3 cruces");
        let e = crate::i18n::source("es").into_iter().find(|e| e.translated() && fits(&e.id, "Join 3 crossings")).unwrap();
        let mine: Vec<String> = e.strs.iter().map(|s| s.replace("Unir", "Juntar")).collect();
        set(&e, mine);
        assert_eq!(tr_msg("Join 3 crossings"), "Juntar 3 cruces");
    }

    fn fits(id: &str, s: &str) -> bool {
        id.contains('{') && id.chars().any(char::is_alphabetic) && super::super::fit(&super::super::split(id), s).is_some()
    }

    #[test]
    fn what_is_wrong_with_one() {
        let one = Entry { id: "Lane {n} of {road}".into(), ..Default::default() };
        let p = |s: &str| problem(&one, &strs(&[s]));
        assert_eq!(p("Carril {n} de {road}"), None);
        assert_eq!(p(""), None, "nothing written: the English shows");
        assert_eq!(p("Carril de {road}"), Some(Problem::Lost(vec!["n".into()])));
        assert_eq!(p("Carril {n} de {calle}"), Some(Problem::Lost(vec!["road".into()])));
        assert_eq!(p("Carril {n} de {road} {x}"), Some(Problem::Unknown(vec!["x".into()])));
        let many = Entry { id: "{n} way of {road}".into(), plural: Some("{n} ways of {road}".into()), ..Default::default() };
        let p = |s: &[&str]| problem(&many, &strs(s));
        assert_eq!(p(&["una vía de {road}", "{n} vías de {road}"]), None, "one may be said in words");
        assert_eq!(p(&["{n} vía de {road}", ""]), Some(Problem::Forms));
        assert_eq!(p(&["{n} vía", ""]), Some(Problem::Lost(vec!["road".into()])), "what is written, first");
    }

    #[test]
    fn a_wrong_one_is_kept_but_not_used() {
        use_language("es");
        load(None).unwrap();
        let e = entry("es", " · from {file}");
        set(&e, strs(&["desde el archivo"]));
        assert_eq!(trf(" · from {file}", &[("file", &"a.osm")]), e.strs[0].replace("{file}", "a.osm"));
        assert_eq!(typed(&e.key()), Some(strs(&["desde el archivo"])));
        set(&e, strs(&["· desde {file}"]));
        assert_eq!(trf(" · from {file}", &[("file", &"a.osm")]), " · desde a.osm");
    }

    #[test]
    fn the_end_of_the_english_is_kept() {
        for (id, typed, want) in [
            ("Save As…", "Guardar como", "Guardar como…"),
            ("Save As…", "Guardar como...", "Guardar como…"),
            ("Save As…", "Guardar como.", "Guardar como…"),
            ("Save As…", "Guardar como ...", "Guardar como…"),
            ("Save As…", "Guardar como… ", "Guardar como…"),
            ("Save As…", "Enregistrer sous …", "Enregistrer sous …"),
            ("Save As…", "另存为……", "另存为……"),
            ("Save As…", "另存为。", "另存为…"),
            ("Save As…", " ", ""),
            ("Save", "Guardar...", "Guardar..."),
            ("It is saved.", "Se guarda", "Se guarda"),
            (" · from {file}", "· desde {file}", " · desde {file}"),
        ] {
            assert_eq!(ended_as(id, typed), want, "{id:?} → {typed:?}");
        }
        use_language(BLANK);
        load(None).unwrap();
        let e = entry(BLANK, "Save As…");
        set(&e, strs(&["Сохранить как"]));
        assert_eq!((tr("Save As…"), typed(&e.key())), ("Сохранить как…", Some(strs(&["Сохранить как"]))));
        let sent = po::parse(&parcel(&crate::i18n::source(BLANK)).po).unwrap();
        assert_eq!(sent[1].strs, ["Сохранить как…"]);
    }

    #[test]
    fn what_is_sent() {
        use_language(BLANK);
        load(None).unwrap();
        set(&entry(BLANK, "Layers"), strs(&["Слои"]));
        set(&entry(BLANK, " · from {file}"), strs(&["· из {file}"]));
        set(&entry(BLANK, "{n} node"), strs(&["{n} точка", "", ""]));
        set(&Entry { id: "Gone in an update".into(), strs: strs(&[""]), ..Default::default() }, strs(&["Нет"]));
        let texts = crate::i18n::source(BLANK);
        let p = parcel(&texts);
        assert_eq!((p.count, p.unfinished), (2, 1));
        let sent = po::parse(&p.po).unwrap();
        assert_eq!(po::header(&sent, "Language"), Some(BLANK));
        assert_eq!(sent[1..].iter().map(|e| (e.id.as_str(), e.strs[0].as_str())).collect::<Vec<_>>(), [(" · from {file}", " · из {file}"), ("Layers", "Слои")]);
        assert!(!p.po.contains("#:"), "{}", p.po);
    }

    #[test]
    fn kept_in_a_file_of_their_own() {
        let dir = std::env::temp_dir().join(format!("mapache-own-translations-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        use_language(BLANK);
        load(Some(&dir)).unwrap();
        save().unwrap();
        assert!(!dir.exists(), "nothing written, no file");
        set(&entry(BLANK, "Layers"), strs(&["Слои"]));
        set(&entry(BLANK, "{n} node"), strs(&["{n} точка", "", ""]));
        save().unwrap();
        let file = dir.join(format!("{BLANK}.po"));
        let src = std::fs::read_to_string(&file).unwrap();
        assert!(po::header(&po::parse(&src).unwrap(), "Plural-Forms").is_some_and(|p| p.starts_with("nplurals=3")), "{src}");

        load(None).unwrap();
        assert_eq!(tr("Layers"), "Layers");
        load(Some(&dir)).unwrap();
        assert_eq!((tr("Layers"), count()), ("Слои", 2), "the one half written too");
        assert_eq!(typed("{n} node"), Some(strs(&["{n} точка", "", ""])));

        use_language("es");
        std::fs::write(dir.join("es.po"), "msgid \"Layers\"\nmsgstr \"Capas\"\n\nmsgid \"Log\"\nmsgstr \"Diario\"\n").unwrap();
        load(Some(&dir)).unwrap();
        assert_eq!((count(), tr("Log")), (1, "Diario"));

        std::fs::write(dir.join("es.po"), "not a translation").unwrap();
        assert!(load(Some(&dir)).is_err());
        set(&entry("es", "Layers"), strs(&["Estratos"]));
        assert!(save().is_err());
        assert_eq!(std::fs::read_to_string(dir.join("es.po")).unwrap(), "not a translation");

        use_language(BLANK);
        load(Some(&dir)).unwrap();
        for id in ["Layers", "{n} node"] {
            let e = entry(BLANK, id);
            let none = vec![String::new(); e.strs.len()];
            set(&e, none);
        }
        save().unwrap();
        assert!(!file.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
