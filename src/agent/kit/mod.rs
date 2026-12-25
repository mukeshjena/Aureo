//! The design kit: styles, icons and small parts of a page the app supplies itself. A page only
//! has to name `kit.css` and `kit.js`; the app writes them beside it, in the look the page asks
//! for. So a page looks finished with any model, and none of it is written by one.

mod find;
mod look;
mod photos;

use std::collections::BTreeSet;

use crate::agent::files::links::dir_of;
use crate::agent::workspace::Workspace;

pub use look::{icons, looks};
pub use photos::fetch;

/// Files of one round that are looked through.
const LOOKED: usize = 60;

/// What was put into the folder.
#[derive(Debug, Default, PartialEq)]
pub struct Supplied {
    pub files: Vec<String>,
    /// For the model.
    pub told: String,
}

/// The look a page asks for: its own, or the one of a page in the same folder or above it.
fn wanted(ws: &Workspace, from: &[(String, String)], css: &str) -> &'static str {
    let near = |path: &str| {
        let (a, b) = (dir_of(path), dir_of(css));
        a == b || b.starts_with(&format!("{a}/")) || a.starts_with(&format!("{b}/")) || a.is_empty()
    };
    let named = from.iter().filter(|(p, _)| near(p));
    let named = named.filter_map(|(_, text)| look::named(text)).next();
    named
        .or_else(|| {
            let mut dir = dir_of(css);
            loop {
                let page = match dir {
                    "" => "index.html".to_string(),
                    d => format!("{d}/index.html"),
                };
                let found = ws.read(&page).ok().and_then(|t| look::named(&t));
                if found.is_some() || dir.is_empty() {
                    return found;
                }
                dir = dir_of(dir);
            }
        })
        .unwrap_or(look::USUAL)
}

/// What the files that were just written need from the kit: path and content of each part that
/// is missing, or that the app wrote for another look or as an older version.
pub fn needed(ws: &Workspace, changed: &[String]) -> Vec<(String, String)> {
    let texts: Vec<(String, String)> = changed
        .iter()
        .filter(|p| find::holds_links(p))
        .take(LOOKED)
        .filter_map(|p| Some((p.clone(), ws.read(p).ok()?)))
        .collect();
    let mut parts = BTreeSet::new();
    for (path, text) in &texts {
        parts.extend(find::parts(ws, path, text));
    }
    let mut out = Vec::new();
    for path in parts {
        let there = ws.read(&path).ok();
        if path.ends_with(".js") {
            let new = look::script();
            if there.is_none_or(|t| look::is_script(&t) && t.trim() != new.trim()) {
                out.push((path, new));
            }
            continue;
        }
        let look = wanted(ws, &texts, &path);
        // One the person or the model changed is theirs.
        let new = look::css(look);
        if there.is_none_or(|t| look::made_as(&t).is_some() && t.trim() != new.trim()) {
            out.push((path, new));
        }
    }
    out
}

/// Pictures the files name that are not there: where each belongs.
pub fn pictures(ws: &Workspace, changed: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for path in changed.iter().filter(|p| find::holds_links(p)).take(LOOKED) {
        let Ok(text) = ws.read(path) else { continue };
        for p in find::photos(ws, path, &text) {
            if !ws.has_file(&p) && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// Whether the page shows a drawing of the kit where this photo is missing, so nothing is broken.
pub fn draws(ws: &Workspace, page: &str, link: &str) -> bool {
    link.contains("photos/")
        && ws
            .read(page)
            .is_ok_and(|t| look::named(&t).is_some() || t.contains("kit.js"))
}

/// Words about the parts that were written.
pub fn told(parts: &[(String, String)]) -> String {
    let list: Vec<String> = parts
        .iter()
        .map(|(p, text)| match look::made_as(text) {
            Some(look) => format!("{p} (look {look})"),
            None => p.clone(),
        })
        .collect();
    format!(
        "The app added the design kit: {}. Do not write or read these files.",
        list.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(files: &[(&str, &str)]) -> (std::path::PathBuf, Workspace) {
        let dir = std::env::temp_dir().join(format!("aureo-kit-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let ws = Workspace::open(&dir.to_string_lossy());
        for (p, t) in files {
            ws.write(p, t).expect("write");
        }
        (dir, ws)
    }

    fn all(files: &[(&str, &str)]) -> Vec<String> {
        files.iter().map(|(p, _)| p.to_string()).collect()
    }

    #[test]
    fn a_page_gets_the_parts_it_names() {
        let files = [
            ("shop/index.html", "<html data-look=\"pop\"><link rel=stylesheet href=\"css/kit.css\"><script src='kit.js'></script>"),
            ("shop/about.html", "<link href=css/kit.css>"),
        ];
        let (dir, ws) = folder(&files);
        let parts = needed(&ws, &all(&files));
        let paths: Vec<&str> = parts.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(paths, ["shop/css/kit.css", "shop/kit.js"]);
        assert_eq!(look::made_as(&parts[0].1), Some("pop"));
        for (p, t) in &parts {
            ws.write(p, t).expect("write");
        }
        assert!(needed(&ws, &all(&files)).is_empty());
        // Another look replaces the file, unless someone changed it.
        ws.write(
            "shop/index.html",
            "<html data-look=noir><link href=css/kit.css>",
        )
        .expect("write");
        assert_eq!(look::made_as(&needed(&ws, &all(&files))[0].1), Some("noir"));
        ws.write("shop/css/kit.css", &format!("{}\n.mine{{}}", parts[0].1))
            .expect("write");
        assert!(needed(&ws, &all(&files)).is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn missing_pictures_are_named_once_and_where_the_page_looks() {
        let files = [
            ("index.html", "<img src=\"photos/warm-loaf.jpg\"><img src=photos/warm-loaf.jpg><img src=\"https://x.y/photos/a.jpg\">"),
            ("js/data.js", "const list=[{img:'photos/bun.jpg'},{img:`photos/${id}.jpg`}]"),
            ("css/site.css", ".a{background:url(../photos/oven-fire.jpg)}"),
        ];
        let (dir, ws) = folder(&files);
        let found = pictures(&ws, &all(&files));
        assert_eq!(
            found,
            [
                "photos/warm-loaf.jpg",
                "photos/bun.jpg",
                "photos/oven-fire.jpg"
            ]
        );
        assert!(!draws(&ws, "index.html", "photos/bun.jpg"));
        ws.write("kit.html", "<html data-look=noir>").unwrap();
        assert!(draws(&ws, "kit.html", "photos/bun.jpg"));
        assert!(!draws(&ws, "kit.html", "logo.png"));
        std::fs::remove_dir_all(dir).ok();
    }
}
