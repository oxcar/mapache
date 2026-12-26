use std::path::{Path, PathBuf};
use std::time::Duration;

use mapache_editor::config::{StyleFile, StyleLayer};
use mapache_mapcss::text::{images_named, purpose};
use mapache_render::mapcss::Style;

use crate::i18n::{tr, trf};

pub const EVERY: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq)]
pub struct Copy {
    pub id: String,
    pub path: PathBuf,
    pub reload: bool,
}

pub struct Copied {
    pub id: String,
    pub reload: bool,
    file: StyleFile,
    title: Result<String, Refused>,
}

#[derive(Debug, PartialEq)]
enum Refused {
    Rules,
    Nothing,
    Unread(String),
}

impl From<String> for Refused {
    fn from(e: String) -> Self {
        Refused::Unread(e)
    }
}

pub fn modified(path: &Path) -> Option<u64> {
    let t = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    Some(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64)
}

impl Copy {
    pub fn new(layers: &[StyleLayer], path: PathBuf) -> Copy {
        let own = layers.iter().find(|l| l.file.as_ref().is_some_and(|f| f.path == path)).map(|l| l.id.clone());
        let id = own.unwrap_or_else(|| {
            let slug = mapache_io::url::file_slug(&path.to_string_lossy(), &[".zip", ".mapcss", ".css"], "style");
            (1..).map(|n| if n == 1 { format!("{slug}.file") } else { format!("{slug}-{n}.file") }).find(|id| layers.iter().all(|l| l.id != *id)).unwrap_or_default()
        });
        Copy { id, path, reload: false }
    }

    pub fn run(self, styles: &Path) -> Copied {
        let at = modified(&self.path).unwrap_or(0);
        let title = mapache_io::styles::install_file(&self.path, &styles.join(&self.id), images_named, |text| {
            let p = purpose(text);
            if !p.draws {
                return Err(if p.checks { Refused::Rules } else { Refused::Nothing });
            }
            Ok(Style::parse(text)?.title)
        });
        let title = title.map(|t| if t == "Untitled style" { self.path.file_stem().unwrap_or_default().to_string_lossy().into_owned() } else { t });
        Copied { id: self.id, reload: self.reload, file: StyleFile { path: self.path, modified: at }, title }
    }
}

pub fn changed(layers: &mut [StyleLayer]) -> Vec<Copy> {
    let mut out = Vec::new();
    for l in layers {
        let Some(f) = &mut l.file else { continue };
        if let Some(at) = modified(&f.path).filter(|at| *at != f.modified) {
            f.modified = at;
            out.push(Copy { id: l.id.clone(), path: f.path.clone(), reload: true });
        }
    }
    out
}

pub fn keep(layers: &mut Vec<StyleLayer>, copied: Copied) -> Result<Option<String>, String> {
    let Copied { id, reload, file, title } = copied;
    let title = title.map_err(|e| match e {
        Refused::Rules => tr("This file has validation rules, not a map style. Add it in Settings → Packs.").to_string(),
        Refused::Nothing => tr("This file has no map style: nothing in it draws.").to_string(),
        Refused::Unread(why) => trf("The style {file} can't be read: {why}", &[("file", &file.path.file_name().unwrap_or_default().to_string_lossy()), ("why", &crate::i18n::tr_msg(&why))]),
    })?;
    match layers.iter_mut().find(|l| l.id == id) {
        Some(l) => {
            l.title.clone_from(&title);
            l.file = Some(file);
            l.enabled |= !reload;
        }
        None if reload => return Ok(None),
        None => layers.push(StyleLayer { id, title: title.clone(), url: String::new(), file: Some(file), enabled: true, options: Default::default() }),
    }
    Ok(Some(title))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mapache-style-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn add(layers: &mut Vec<StyleLayer>, path: &Path, styles: &Path) -> Result<Option<String>, String> {
        let copied = Copy::new(layers, path.to_path_buf()).run(styles);
        keep(layers, copied)
    }

    #[test]
    fn a_file_is_a_layer_of_its_own() {
        let d = folder("own");
        let styles = d.join("styles");
        let (a, b) = (d.join("a/style.mapcss"), d.join("b/style.mapcss"));
        for (p, text) in [(&a, "meta { title: \"Benches\"; } node[amenity=bench] { symbol-size: 9; }"), (&b, "way { width: 3; }")] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let mut layers = Vec::new();
        assert_eq!(add(&mut layers, &a, &styles), Ok(Some("Benches".to_string())));
        assert_eq!(add(&mut layers, &b, &styles), Ok(Some("style".to_string())), "no title: the file's name");
        assert_eq!(layers.len(), 2, "two files of the same name");
        assert!(layers.iter().all(|l| l.enabled && styles.join(&l.id).join("style.mapcss").exists()));
        layers[0].enabled = false;
        layers[0].options.insert("x".into(), true);
        assert!(add(&mut layers, &a, &styles).is_ok());
        assert_eq!((layers.len(), layers[0].enabled, layers[0].options.len()), (2, true, 1));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_layer_follows_its_file() {
        let d = folder("follow");
        let (styles, file) = (d.join("styles"), d.join("mine.mapcss"));
        std::fs::write(&file, "way { width: 3; }").unwrap();
        let mut layers = Vec::new();
        add(&mut layers, &file, &styles).unwrap();
        let drawn = |l: &StyleLayer| std::fs::read_to_string(styles.join(&l.id).join("style.mapcss")).unwrap();
        assert!(changed(&mut layers).is_empty());
        layers[0].enabled = false;
        let save = |text: &str, layers: &mut Vec<StyleLayer>| {
            std::fs::write(&file, text).unwrap();
            layers[0].file.as_mut().unwrap().modified = 1;
            let mut again = changed(layers);
            assert!(changed(layers).is_empty(), "asked for once");
            again.remove(0).run(&styles)
        };
        let copied = save("way { width: 5; }", &mut layers);
        assert!(copied.reload && keep(&mut layers, copied).is_ok_and(|t| t.is_some()));
        assert_eq!((drawn(&layers[0]).as_str(), layers[0].enabled), ("way { width: 5; }", false));
        let copied = save("oops", &mut layers);
        assert!(keep(&mut layers, copied).is_err());
        assert_eq!(drawn(&layers[0]), "way { width: 5; }");
        let copied = save("way { width: 6; }", &mut layers);
        std::fs::remove_file(&file).unwrap();
        assert!(changed(&mut layers).is_empty());
        layers.clear();
        assert_eq!(keep(&mut layers, copied), Ok(None));
        assert!(layers.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_draws_nothing_is_not_a_style() {
        let d = folder("refused");
        let file = d.join("rules.validator.mapcss");
        let refused = |text: &str| {
            std::fs::write(&file, text).unwrap();
            let mut layers = Vec::new();
            let copied = Copy::new(&layers, file.clone()).run(&d.join("styles"));
            let why = copied.title.as_ref().err().map(|e| format!("{e:?}"));
            assert!(keep(&mut layers, copied).is_err() && layers.is_empty());
            why.unwrap()
        };
        assert_eq!(refused("way[highway][!name] { throwWarning: \"no name\"; }"), "Rules");
        assert_eq!(refused("way[highway] { set .road; }"), "Nothing");
        let _ = std::fs::remove_dir_all(&d);
    }
}
