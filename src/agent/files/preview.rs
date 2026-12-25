//! Turns a page of the project into one self-contained document that runs in a sandboxed
//! frame: styles, scripts, modules and pictures are placed inside it, and a small script
//! stands in for what a sandbox takes away (storage, links, reading data files).

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use super::links::{attr, data_url, dir_of, head_start, mime, resolve, spoken_of, srcset, tag_end};
use super::workspace::Workspace;

const SHIM: &str = include_str!("../../../assets/preview.js");
/// Runs scripts that wait for the page, in a page saved as one file.
const LATE: &str = "<script>document.addEventListener('DOMContentLoaded',function(){document.querySelectorAll('script[data-aureo-defer]').forEach(function(s){var n=document.createElement('script');n.textContent=s.textContent;s.replaceWith(n)})},true)</script>";
/// Most bytes of pictures placed in one page.
const PICTURES: usize = 20 * 1024 * 1024;
/// Most bytes of data files a page can `fetch`.
const DATA: usize = 600 * 1024;

struct Builder<'a> {
    ws: &'a Workspace,
    room: usize,
    /// Links to pictures that are there but found no room.
    left: Vec<String>,
    /// Module path to its rewritten source.
    modules: BTreeMap<String, String>,
}

impl Builder<'_> {
    fn picture(&mut self, dir: &str, link: &str) -> Option<String> {
        let path = resolve(dir, link)?;
        let kind = mime(&path)?;
        let body = self.ws.read_bytes(&path).ok()?;
        match self.room.checked_sub(body.len()) {
            Some(room) => self.room = room,
            None => {
                self.left.push(link.to_string());
                return None;
            }
        }
        Some(data_url(kind, &body))
    }

    /// CSS with its local pictures, fonts and imports placed inside.
    fn css(&mut self, dir: &str, css: &str, depth: u8) -> String {
        let mut out = String::with_capacity(css.len());
        let mut rest = css;
        while let Some(at) = rest
            .find("url(")
            .into_iter()
            .chain(rest.find("@import"))
            .min()
        {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            if rest.starts_with("@import") {
                let end = rest.find(';').map_or(rest.len(), |e| e + 1);
                let link = rest[7..end]
                    .trim()
                    .trim_start_matches("url(")
                    .trim_start_matches(['"', '\''])
                    .split(['"', '\'', ')', ';'])
                    .next()
                    .unwrap_or_default();
                let body = resolve(dir, link)
                    .filter(|_| depth < 4)
                    .and_then(|p| Some((self.ws.read(&p).ok()?, p)));
                match body {
                    Some((text, path)) => {
                        out.push_str(&self.css(dir_of(&path), &text, depth + 1));
                    }
                    None => out.push_str(&rest[..end]),
                }
                rest = &rest[end..];
                continue;
            }
            let Some(end) = rest.find(')') else { break };
            let link = rest[4..end].trim().trim_matches(['"', '\'']);
            match self.picture(dir, link) {
                Some(url) => out.push_str(&format!("url({url})")),
                None => out.push_str(&rest[..=end]),
            }
            rest = &rest[end + 1..];
        }
        out.push_str(rest);
        out
    }

    /// Module source whose local imports use names the import map knows.
    fn module(&mut self, dir: &str, js: &str) -> String {
        let mut out = String::with_capacity(js.len());
        let mut rest = js;
        while let Some(at) = rest.find(['"', '\'']) {
            let quote = &rest[at..=at];
            let head = &rest[..at];
            let lead = head.trim_end().trim_end_matches('(').trim_end();
            let importing = lead.ends_with("from") || lead.ends_with("import");
            let Some(len) = rest[at + 1..].find(quote) else {
                break;
            };
            let link = &rest[at + 1..at + 1 + len];
            out.push_str(head);
            let local = importing && (link.starts_with('.') || link.starts_with('/'));
            let found = local.then(|| resolve(dir, link)).flatten().and_then(|p| {
                [p.clone(), format!("{p}.js"), format!("{p}/index.js")]
                    .into_iter()
                    .find(|p| self.modules.contains_key(p) || self.ws.has_file(p))
            });
            match found {
                Some(path) => {
                    self.add_module(&path);
                    out.push_str(&format!("{quote}aureo/{path}{quote}"));
                }
                None => out.push_str(&rest[at..at + 2 + len]),
            }
            rest = &rest[at + 2 + len..];
        }
        out.push_str(rest);
        out
    }

    fn add_module(&mut self, path: &str) {
        if self.modules.contains_key(path) {
            return;
        }
        // Present before its own imports are read, so modules may import each other.
        self.modules.insert(path.to_string(), String::new());
        let source = self.ws.read(path).unwrap_or_default();
        let source = self.module(dir_of(path), &source);
        self.modules.insert(path.to_string(), source);
    }

    /// One opening tag with its local files placed inside; `None` leaves it alone. The flag
    /// says the tag's own closing tag goes too.
    fn tag(&mut self, dir: &str, tag: &str) -> Option<(String, bool)> {
        let name: String = tag[1..]
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase();
        let value = |n: &str| attr(tag, n).map(|(a, b)| &tag[a..b]);
        match name.as_str() {
            "link" => {
                let rel = value("rel").unwrap_or_default().to_lowercase();
                if !rel.contains("stylesheet") {
                    return None;
                }
                let path = resolve(dir, value("href")?)?;
                let css = self.ws.read(&path).ok()?;
                let css = self.css(dir_of(&path), &css, 0);
                let media = value("media")
                    .map(|m| format!(" media=\"{m}\""))
                    .unwrap_or_default();
                Some((
                    format!("<style{media}>\n{}\n</style>", inside(&css, "style")),
                    false,
                ))
            }
            "script" => {
                let path = resolve(dir, value("src")?)?;
                let js = self.ws.read(&path).ok()?;
                if value("type").is_some_and(|t| t.eq_ignore_ascii_case("module")) {
                    self.add_module(&path);
                    return Some((
                        format!("<script type=\"module\">import \"aureo/{path}\";</script>"),
                        true,
                    ));
                }
                // An inline script cannot be deferred, so it waits for the page itself.
                let waits = attr(tag, "defer").is_some()
                    || tag.to_ascii_lowercase().contains(" defer")
                    || tag.to_ascii_lowercase().contains(" async");
                let kind = if waits {
                    " data-aureo-defer type=\"text/plain\""
                } else {
                    ""
                };
                Some((
                    format!("<script{kind}>\n{}\n</script>", inside(&js, "script")),
                    true,
                ))
            }
            "img" | "source" | "video" | "audio" | "image" | "input" => {
                let mut out = tag.to_string();
                for n in ["src", "poster", "href"] {
                    if let Some((a, b)) = attr(&out, n) {
                        if let Some(url) = self.picture(dir, &out[a..b]) {
                            out.replace_range(a..b, &url);
                        }
                    }
                }
                if let Some((a, b)) = attr(&out, "srcset") {
                    let all = srcset(&out[a..b], |link| self.picture(dir, link));
                    out.replace_range(a..b, &all);
                }
                (out != tag).then_some((out, false))
            }
            _ => None,
        }
    }
}

/// Text that cannot close the element it is placed in.
fn inside(text: &str, element: &str) -> String {
    text.replace(&format!("</{element}"), &format!("<\\/{element}"))
}

/// A value as a script literal that cannot close its own tag.
fn literal(v: &Value) -> String {
    v.to_string().replace('<', "\\u003c")
}

/// Pictures that scripts name, as far as there is room for them.
fn named_pictures(b: &mut Builder<'_>, html: &str) -> Value {
    let mut out = Map::new();
    let all = b.ws.files(400).unwrap_or_default();
    let codes: Vec<&str> = std::iter::once(html)
        .chain(b.modules.values().map(String::as_str))
        .collect();
    let used = spoken_of(all.into_iter().map(|(p, _)| p), &codes);
    for path in used {
        if let Some(url) = b.picture("", &path) {
            out.insert(path, Value::String(url));
        }
    }
    Value::Object(out)
}

fn shim(files: &Value, pics: &Value, store: &str, page: &str) -> String {
    let store: Value = serde_json::from_str(store).unwrap_or_else(|_| json!({}));
    format!(
        "<script>window.__aureo={};{SHIM}</script>",
        literal(&json!({"files": files, "pics": pics, "store": store, "page": page}))
    )
}

/// A built page that takes itself to be on a light or a dark screen from its first moment.
pub fn in_light(html: &str, dark: Option<bool>) -> String {
    match dark {
        Some(dark) => html.replacen(
            "window.__aureo={",
            &format!("window.__aureo={{\"dark\":{dark},"),
            1,
        ),
        None => html.to_string(),
    }
}

/// The page as one file that runs anywhere, without the script that stands in for a sandbox.
pub fn whole(ws: &Workspace, path: &str) -> Result<String, String> {
    let html = build(ws, path, "{}")?;
    let Some(at) = html.find("<script>window.__aureo={") else {
        return Ok(html);
    };
    let end = html[at..]
        .find("</script>")
        .map_or(at, |e| at + e + "</script>".len());
    let late = if html.contains("data-aureo-defer") {
        LATE
    } else {
        ""
    };
    Ok(format!("{}{late}{}", &html[..at], &html[end..]))
}

/// A single document, such as a page written in a chat, made ready to run.
pub fn single(html: &str, store: &str) -> String {
    let mut out = html.to_string();
    out.insert_str(head_start(&out), &shim(&json!({}), &json!({}), store, ""));
    out
}

/// The page at `path`, ready to run. `store` is what its storage held before, as JSON.
pub fn build(ws: &Workspace, path: &str, store: &str) -> Result<String, String> {
    let source = ws.read(path)?;
    if path.to_lowercase().ends_with(".svg") {
        let body = format!("<!doctype html><body style=\"margin:0;min-height:100vh;display:grid;place-items:center\">{source}</body>");
        return Ok(single(&body, store));
    }
    let dir = dir_of(path);
    let mut b = Builder {
        ws,
        room: PICTURES,
        left: Vec::new(),
        modules: BTreeMap::new(),
    };
    let mut html = String::with_capacity(source.len());
    let mut imports: Map<String, Value> = Map::new();
    let mut rest = source.as_str();
    while let Some(at) = rest.find('<') {
        html.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with("<!--") {
            let end = rest.find("-->").map_or(rest.len(), |e| e + 3);
            html.push_str(&rest[..end]);
            rest = &rest[end..];
            continue;
        }
        let Some(end) = tag_end(rest) else { break };
        let tag = &rest[..end];
        rest = &rest[end..];
        let lower = tag.to_ascii_lowercase();
        if let Some((new, closes)) = b.tag(dir, tag) {
            html.push_str(&new);
            if closes {
                if let Some(e) = rest.to_ascii_lowercase().find("</script>") {
                    rest = &rest[e + "</script>".len()..];
                }
            }
            continue;
        }
        let holds = ["script", "style"].into_iter().find(|n| {
            lower
                .strip_prefix('<')
                .and_then(|t| t.strip_prefix(n))
                .is_some_and(|t| !t.starts_with(|c: char| c.is_ascii_alphanumeric()))
        });
        let Some(holds) = holds else {
            html.push_str(tag);
            continue;
        };
        // The text of a script or style is not markup.
        let close = format!("</{holds}");
        let stop = rest.to_ascii_lowercase().find(&close).unwrap_or(rest.len());
        let body = &rest[..stop];
        rest = &rest[stop..];
        let kind = attr(tag, "type").map(|(x, y)| tag[x..y].to_lowercase());
        if holds == "style" {
            html.push_str(tag);
            html.push_str(&b.css(dir, body, 0));
        } else if kind.as_deref() == Some("importmap") {
            // Browsers read one import map, so the page's own is joined with ours.
            if let Ok(Value::Object(m)) = serde_json::from_str::<Value>(body) {
                if let Some(Value::Object(i)) = m.get("imports") {
                    imports.extend(i.clone());
                }
            }
            rest = rest.split_once('>').map_or("", |(_, r)| r);
        } else if kind.as_deref() == Some("module") {
            html.push_str(tag);
            html.push_str(&b.module(dir, body));
        } else {
            html.push_str(tag);
            html.push_str(body);
        }
    }
    html.push_str(rest);

    for (path, code) in &b.modules {
        let url = data_url("text/javascript", code.as_bytes());
        imports.insert(format!("aureo/{path}"), Value::String(url));
    }
    let reads = |t: &str| t.contains("fetch(") || t.contains("XMLHttpRequest");
    let files = if reads(&html) || b.modules.values().any(|m| reads(m)) {
        data_files(ws)
    } else {
        json!({})
    };
    let pics = named_pictures(&mut b, &html);
    let mut top = shim(&files, &pics, store, path);
    if !b.left.is_empty() {
        let left = literal(&json!(b.left));
        top.push_str(&format!("<script>window.__aureo.left={left}</script>"));
    }
    if !imports.is_empty() {
        let map = literal(&json!({"imports": imports}));
        top.push_str(&format!("<script type=\"importmap\">{map}</script>"));
    }
    html.insert_str(head_start(&html), &top);
    Ok(html)
}

/// Small data files by path, for pages that load them.
fn data_files(ws: &Workspace) -> Value {
    let mut out = Map::new();
    let mut room = DATA;
    for (path, size) in ws.files(300).unwrap_or_default() {
        let lower = path.to_lowercase();
        let data = [".json", ".txt", ".csv", ".md", ".html", ".xml", ".svg"];
        if !data.iter().any(|e| lower.ends_with(e)) || size as usize > room {
            continue;
        }
        if let Ok(text) = ws.read(&path) {
            room = room.saturating_sub(text.len());
            out.insert(path, Value::String(text));
        }
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> (std::path::PathBuf, Workspace) {
        let dir = std::env::temp_dir().join(format!("aureo-pv-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let ws = Workspace::open(&dir.to_string_lossy());
        for (p, t) in files {
            ws.write(p, t).expect("write");
        }
        (dir, ws)
    }

    #[test]
    fn a_saved_page_runs_without_the_app_and_a_shown_one_knows_its_light() {
        let html = single("<head></head>dark", "{}");
        assert!(in_light(&html, Some(true)).contains("window.__aureo={\"dark\":true,"));
        assert_eq!(in_light(&html, None), html);
        let (dir, ws) = project(&[
            (
                "a.html",
                "<head><script defer src=\"a.js\"></script></head>hi",
            ),
            ("a.js", "go()"),
        ]);
        let saved = whole(&ws, "a.html").expect("saved");
        assert!(saved.contains("go()") && saved.contains("DOMContentLoaded"));
        assert!(!saved.contains("__aureo"), "{saved}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn styles_scripts_and_pictures_move_inside() {
        let (dir, ws) = project(&[
            (
                "web/index.html",
                "<!DOCTYPE html><html><head><link rel='stylesheet' href='css/s.css'>\
<link rel=icon href=x.ico></head><body><img alt=\"a > b\" src=\"i.svg\">\
<script defer src=a.js></script><script src=\"https://cdn.x/y.js\"></script></body></html>",
            ),
            (
                "web/css/s.css",
                "@import 'base.css'; body{background:url(../i.svg)}",
            ),
            ("web/css/base.css", "p{color:red}"),
            ("web/i.svg", "<svg/>"),
            ("web/a.js", "let s = '</script>';"),
        ]);
        let html = build(&ws, "web/index.html", "{}").expect("build");
        assert!(html.starts_with("<!DOCTYPE html><html><head><script>window.__aureo="));
        assert!(html.contains("p{color:red}") && html.contains("url(data:image/svg+xml;base64,"));
        assert!(html.contains("<img alt=\"a > b\" src=\"data:image/svg+xml"));
        assert!(html.contains("data-aureo-defer") && html.contains("'<\\/script>'"));
        assert!(html.contains("https://cdn.x/y.js"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn modules_go_through_one_import_map() {
        let (dir, ws) = project(&[
            (
                "index.html",
                "<script type=\"importmap\">{\"imports\":{\"three\":\"https://t/x.js\"}}</script>\
<script type=\"module\" src=\"./js/main.js\"></script>\
<script type=\"module\">import {b} from './js/b.js'; b('./keep.js')</script>",
            ),
            (
                "js/main.js",
                "import * as T from 'three';\nimport {b} from \"./b\";",
            ),
            ("js/b.js", "import './main.js'; export const b = 1;"),
        ]);
        let html = build(&ws, "index.html", "{}").expect("build");
        assert_eq!(html.matches("type=\"importmap\"").count(), 1);
        assert!(
            html.contains("\"three\":\"https://t/x.js\"") && html.contains("\"aureo/js/b.js\":")
        );
        assert!(html.contains("import \"aureo/js/main.js\";"));
        assert!(html.contains("from 'aureo/js/b.js'; b('./keep.js')"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn stored_text_cannot_leave_its_literal() {
        let html = single("<p>x</p>", r#"{"a":"</script><script>bad()"}"#);
        assert_eq!(html.matches("</script>").count(), 1);
        assert!(html.ends_with("<p>x</p>"));
    }
}
