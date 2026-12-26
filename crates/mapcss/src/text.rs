#[derive(Default)]
struct Lex {
    quote: Option<u8>,
    bracket: bool,
    regex: bool,
    last: u8,
}

impl Lex {
    fn step(&mut self, b: &[u8], i: usize) -> (usize, bool) {
        let c = b[i];
        if self.quote.is_some() || self.regex {
            if c == b'\\' {
                return (2, false);
            }
            if self.quote == Some(c) {
                self.quote = None;
            } else if self.regex && self.quote.is_none() && c == b'/' {
                self.regex = false;
            }
            return (1, false);
        }
        let plain = match c {
            b'\\' => return (2, false),
            b'"' | b'\'' => {
                self.quote = Some(c);
                false
            }
            b'[' if !self.bracket => {
                self.bracket = true;
                false
            }
            b']' if self.bracket => {
                self.bracket = false;
                false
            }
            b'/' if self.bracket && matches!(self.last, b'[' | b'!' | b'~') => {
                self.regex = true;
                false
            }
            _ => !self.bracket,
        };
        if !c.is_ascii_whitespace() {
            self.last = c;
        }
        (1, plain)
    }
}

pub fn strip_comments(src: &str) -> String {
    let b = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let (mut i, mut start) = (0, 0);
    let mut lex = Lex::default();
    while i < b.len() {
        let free = lex.quote.is_none() && !lex.bracket && !lex.regex;
        if free && b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
            out.push_str(&src[start..i]);
            let end = src[i + 2..].find("*/").map_or(b.len(), |e| i + 2 + e + 2);
            out.extend(src[i..end].chars().filter(|&c| c == '\n'));
            i = end;
            start = i;
            continue;
        }
        if free && b[i] == b'/' && b.get(i + 1) == Some(&b'/') && (i == 0 || b[i - 1] != b':') {
            out.push_str(&src[start..i]);
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            start = i;
            continue;
        }
        i += lex.step(b, i).0;
    }
    out.push_str(&src[start.min(src.len())..]);
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub selectors: String,
    pub body: String,
    pub line: usize,
}

pub fn blocks(src: &str) -> Vec<Block> {
    let b = src.as_bytes();
    let mut out = Vec::new();
    let mut lex = Lex::default();
    let (mut i, mut line, mut sel_start, mut sel_line) = (0, 1, 0, 1);
    let own_line = |head: &str, from: usize| from + head[..head.len() - head.trim_start().len()].matches('\n').count();
    while i < b.len() {
        let c = b[i];
        let (took, plain) = lex.step(b, i);
        for &x in &b[i..(i + took).min(b.len())] {
            if x == b'\n' {
                line += 1;
            }
        }
        if plain && c == b';' && src[sel_start..i].trim_start().starts_with('@') {
            let head = &src[sel_start..i];
            out.push(Block { selectors: head.trim().to_string(), body: String::new(), line: own_line(head, sel_line) });
            sel_start = i + 1;
            sel_line = line;
        } else if plain && c == b'{' {
            let body_start = i + 1;
            let (mut depth, mut j) = (1, body_start);
            let mut inner = Lex::default();
            while j < b.len() {
                if b[j] == b'\n' {
                    line += 1;
                }
                let hidden = inner.quote.is_some() || inner.regex;
                let took = inner.step(b, j).0;
                if !hidden && took == 1 {
                    match b[j] {
                        b'{' => depth += 1,
                        b'}' => depth -= 1,
                        _ => {}
                    }
                }
                j += took;
                if depth == 0 {
                    break;
                }
            }
            let body_end = if depth == 0 { j - 1 } else { b.len() };
            let head = &src[sel_start..i];
            out.push(Block { selectors: head.trim().to_string(), body: src[body_start..body_end].to_string(), line: own_line(head, sel_line) });
            i = j;
            sel_start = i.min(b.len());
            sel_line = line;
            lex = Lex::default();
            continue;
        }
        i += took;
    }
    out
}

pub fn split_at(s: &str, sep: u8) -> Vec<&str> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let (mut start, mut depth, mut i) = (0, 0i32, 0);
    let mut lex = Lex::default();
    while i < b.len() {
        let (took, plain) = lex.step(b, i);
        if plain {
            match b[i] {
                b'(' => depth += 1,
                b')' => depth -= 1,
                c if c == sep && depth == 0 => {
                    out.push(s[start..i].trim());
                    start = i + 1;
                }
                _ => {}
            }
        }
        i += took;
    }
    out.push(s[start.min(s.len())..].trim());
    out
}

pub fn split_selectors(s: &str) -> Vec<&str> {
    let mut out = split_at(s, b',');
    out.retain(|x| !x.is_empty());
    out
}

pub fn declarations(body: &str) -> Vec<(String, String)> {
    split_at(body, b';')
        .into_iter()
        .filter(|d| !d.is_empty())
        .map(|d| match d.split_once(':') {
            Some((k, v)) => (k.trim().to_string(), v.trim().to_string()),
            None => (d.to_string(), String::new()),
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Purpose {
    pub draws: bool,
    pub checks: bool,
}

pub fn purpose(src: &str) -> Purpose {
    const DRAWN: [&str; 5] = ["color", "width", "opacity", "dashes", "text"];
    const DRAWN_PARTS: [&str; 9] = ["fill-", "casing-", "left-casing-", "right-casing-", "symbol-", "icon-", "text-", "dashes-", "repeat-image"];
    let mut out = Purpose::default();
    for b in blocks(&strip_comments(src.trim_start_matches('\u{feff}'))) {
        let word = b.selectors.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
        if matches!(word, "meta" | "canvas" | "setting" | "settings") {
            continue;
        }
        for (name, _) in declarations(&b.body) {
            out.checks |= name.starts_with("throw");
            out.draws |= DRAWN.contains(&name.as_str()) || DRAWN_PARTS.iter().any(|p| name.starts_with(p));
        }
    }
    out
}

pub fn images_named(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, value) in blocks(&strip_comments(src)).iter().flat_map(|b| declarations(&b.body)) {
        let words = value.split(['"', '\'']).enumerate().flat_map(|(i, part)| if i % 2 == 1 { vec![part] } else { part.split(|c: char| c.is_whitespace() || "(),".contains(c)).collect() });
        for w in words {
            let is_image = w.rsplit_once('.').is_some_and(|(_, x)| ["png", "jpg", "svg"].iter().any(|e| x.eq_ignore_ascii_case(e)));
            if is_image && !out.iter().any(|o| o == w) {
                out.push(w.to_string());
            }
        }
    }
    out
}

pub fn unquote(s: &str) -> String {
    let s = s.trim();
    let quoted = s.len() >= 2 && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')));
    if !quoted {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut chars = s[1..s.len() - 1].chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(n) = chars.next() {
                out.push(n);
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_is_told_from_validator_rules() {
        let of = |s: &str| {
            let p = purpose(s);
            (p.draws, p.checks)
        };
        assert_eq!(of("meta { title: \"x\"; } way[highway] { color: red; }"), (true, false));
        assert_eq!(of("node[amenity=bench] { icon-image: \"b.svg\"; }"), (true, false));
        assert_eq!(of("way[highway][!name] { throwWarning: \"no name\"; fixAdd: \"name=x\"; }"), (false, true));
        assert_eq!(of("way { width: 2; } way[x] { throwError: \"x\"; }"), (true, true));
        assert_eq!(of("canvas { fill-color: #000; } /* way { width: 2; } */ way { set .a; }"), (false, false));
    }

    #[test]
    fn the_images_a_style_names() {
        let src = "node { icon-image: \"icons/my bench.svg\"; } way { repeat-image: a.PNG; fill-image: 'icons/b.jpg'; } area { icon-image: eval(cond(tag(x), \"c.png\", \"a.PNG\")); text: name; }";
        assert_eq!(images_named(src), ["icons/my bench.svg", "a.PNG", "icons/b.jpg", "c.png"]);
    }

    #[test]
    fn comments_go_strings_stay() {
        let src = "/* a\nb */ way[name=\"/* not */\"] { text: 'x // y'; } // end\nnode[url=~/^https?:\\/\\//] {}";
        let out = strip_comments(src);
        assert_eq!(out.matches('\n').count(), 2, "lines kept");
        assert!(out.contains("\"/* not */\"") && out.contains("'x // y'") && !out.contains("end"));
        assert!(out.contains("=~/^https?:\\/\\//]"), "{out}");
        assert!(strip_comments("way[opening_hours=24/7] /* c */ {}").contains("24/7] "));
    }

    #[test]
    fn blocks_with_their_lines() {
        let src = "@import \"x.mapcss\";\n\nway[a=\"}\"] {\n  color: red;\n}\n@supports (x) {\n  node { a: b; }\n}\nnode[k=~/{/] { b: c; }";
        let bs = blocks(src);
        assert_eq!(bs.iter().map(|b| (b.selectors.as_str(), b.line)).collect::<Vec<_>>(), [("@import \"x.mapcss\"", 1), ("way[a=\"}\"]", 3), ("@supports (x)", 6), ("node[k=~/{/]", 9)]);
        assert_eq!(bs[1].body.trim(), "color: red;");
        assert!(bs[2].body.contains("node { a: b; }"), "a nested block stays in its body");
    }

    #[test]
    fn a_block_never_closed_runs_to_the_end() {
        assert_eq!(blocks("way { width: 2")[0].body, " width: 2");
        assert_eq!(blocks("{\u{10a3f}")[0].body, "\u{10a3f}");
        assert_eq!(blocks("way {}")[0].body, "");
    }

    #[test]
    fn split_where_plain() {
        assert_eq!(split_at(r#" "a, b", tr("{0}", "x"), [k=","], /a,b/ , "#, b','), [r#""a, b""#, r#"tr("{0}", "x")"#, r#"[k=","]"#, "/a", "b/", ""]);
    }

    #[test]
    fn lists_declarations_and_quotes() {
        assert_eq!(split_selectors("way[name=\"a,b\"], node , area[x]"), ["way[name=\"a,b\"]", "node", "area[x]"]);
        let d = declarations("text: eval(concat(tag(\"a\"), \";\")); throwWarning: tr('a;b'); set .x; ;");
        assert_eq!(d, [("text".into(), "eval(concat(tag(\"a\"), \";\"))".into()), ("throwWarning".into(), "tr('a;b')".into()), ("set .x".into(), String::new())]);
        assert_eq!(unquote(" \"a\\\"b\\\\c\" "), "a\"b\\c");
        assert_eq!(unquote("'it\\'s'"), "it's");
        assert_eq!(unquote("plain "), "plain");
    }
}

#[cfg(test)]
mod props {
    use super::*;
    use mapache_core::testkit::props::{config, text};
    use proptest::prelude::*;

    const PIECES: &[&str] = &[
        "way[highway]", "node", "::casing", "{", "}", ";", ":", ",", " ", "\n", "/*", "*/", "//", "\"", "'", "\\", "\"a;b}\"",
        "'{'", "width", "color", "#fff", "eval(", ")", "@supports", "@media", "(", "set .x", "url(\"x.svg\")", "é",
    ];

    proptest! {
        #![proptest_config(config())]

        #[test]
        fn any_style_text_reads_without_panicking(s in text(PIECES, 32)) {
            for b in blocks(&strip_comments(&s)) {
                let _ = declarations(&b.body);
                let _ = split_selectors(&b.selectors);
            }
            let _ = split_at(&s, b';');
            let _ = unquote(&s);
        }
    }
}
