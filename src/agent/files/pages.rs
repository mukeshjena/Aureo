//! Which page of a project belongs to a change.

use super::workspace::Workspace;

/// Files looked through for a page.
const LOOKED: usize = 400;

/// Files that can be shown as a page.
pub fn previewable(path: &str) -> bool {
    let p = path.to_lowercase();
    [".html", ".htm", ".svg"].iter().any(|e| p.ends_with(e))
}

/// Files that a page is made of.
fn part_of_a_page(path: &str) -> bool {
    let p = path.to_lowercase();
    previewable(path) || [".css", ".js", ".mjs"].iter().any(|e| p.ends_with(e))
}

/// Whether `page` needs one of `changed`, by itself or through the styles and scripts it
/// loads. A script that only runs on its own is no reason to show a page.
fn uses(ws: &Workspace, page: &str, changed: &[String]) -> bool {
    let named = |text: &str, path: &str| {
        let name = path.rsplit('/').next().unwrap_or(path);
        let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
        text.contains(name)
            || ["'", "\""]
                .iter()
                .any(|q| text.contains(&format!("/{stem}{q}")))
    };
    let mut parts: Vec<String> = ws
        .files(LOOKED)
        .unwrap_or_default()
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    parts.retain(|p| part_of_a_page(p) && !previewable(p));
    let mut open = vec![page.to_string()];
    while let Some(file) = open.pop() {
        let Ok(text) = ws.read(&file) else { continue };
        let (loaded, rest) = parts.into_iter().partition(|p| named(&text, p));
        parts = rest;
        let loaded: Vec<String> = loaded;
        if loaded.iter().any(|p| changed.contains(p)) {
            return true;
        }
        open.extend(loaded);
    }
    false
}

/// The page worth showing after `changed` files changed; `before` is the page shown last.
pub fn page_for(ws: &Workspace, changed: &[String], before: Option<&str>) -> Option<String> {
    if !changed.iter().any(|p| part_of_a_page(p)) {
        return None;
    }
    let is_index = |p: &&String| p.to_lowercase().ends_with("index.html");
    let pages: Vec<&String> = changed.iter().filter(|p| previewable(p)).collect();
    pages
        .iter()
        .copied()
        .find(is_index)
        .or(pages.iter().copied().find(|p| !p.ends_with(".svg")))
        .cloned()
        .or_else(|| {
            let page = before.map(str::to_string).or_else(|| start_page(ws))?;
            uses(ws, &page, changed).then_some(page)
        })
        .or_else(|| pages.first().map(|p| (*p).clone()))
        .filter(|p| ws.has_file(p))
}

/// The project's main page.
pub fn start_page(ws: &Workspace) -> Option<String> {
    if ws.has_file("index.html") {
        return Some("index.html".into());
    }
    let files = ws.files(LOOKED).unwrap_or_default();
    let mut pages: Vec<String> = files
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| previewable(p) && !p.ends_with(".svg"))
        .collect();
    pages.sort_by_key(|p| {
        (
            !p.ends_with("index.html"),
            p.matches('/').count(),
            p.clone(),
        )
    });
    pages.into_iter().next()
}

/// The pages to try after `changed` files changed, at most `most`: the changed ones, or the
/// main page when only its styles or scripts changed.
pub fn to_try(ws: &Workspace, changed: &[String], most: usize) -> Vec<String> {
    let mut pages: Vec<String> = changed
        .iter()
        .filter(|p| previewable(p) && !p.to_lowercase().ends_with(".svg") && ws.has_file(p))
        .cloned()
        .collect();
    pages.sort_by_key(|p| (!p.ends_with("index.html"), p.clone()));
    pages.truncate(most);
    if pages.is_empty() {
        pages.extend(page_for(ws, changed, None).filter(|p| !p.to_lowercase().ends_with(".svg")));
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_that_belongs_to_a_change_is_found() {
        let dir = std::env::temp_dir().join(format!("aureo-pages-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let ws = Workspace::open(&dir.to_string_lossy());
        for (f, text) in [
            ("web/index.html", "<link href=../s.css><script src=app.js>"),
            ("about.html", "<link href=s.css>"),
            ("s.css", "x"),
            ("main.py", "x"),
            ("i.svg", "x"),
            ("web/app.js", "import { a } from './part'"),
            ("web/part.js", "x"),
            ("tool.js", "x"),
        ] {
            ws.write(f, text).expect("write");
        }
        let list = |l: &[&str]| -> Vec<String> { l.iter().map(|s| (*s).to_string()).collect() };
        let of = |l: &[&str], before| page_for(&ws, &list(l), before);
        assert_eq!(of(&["main.py"], None), None);
        assert_eq!(
            of(&["about.html", "web/index.html"], None).as_deref(),
            Some("web/index.html")
        );
        assert_eq!(
            of(&["about.html"], Some("web/index.html")).as_deref(),
            Some("about.html")
        );
        assert_eq!(
            of(&["s.css"], Some("about.html")).as_deref(),
            Some("about.html")
        );
        assert_eq!(of(&["s.css"], None).as_deref(), Some("web/index.html"));
        assert_eq!(of(&["gone.html"], None), None);
        // Scripts of a page count, also those its scripts load; others do not.
        assert_eq!(
            of(&["web/part.js"], None).as_deref(),
            Some("web/index.html")
        );
        assert_eq!(of(&["tool.js"], None), None);
        assert_eq!(of(&["tool.js"], Some("about.html")), None);
        let tried = |l: &[&str]| to_try(&ws, &list(l), 3);
        assert_eq!(
            tried(&["about.html", "web/index.html", "gone.html"]),
            ["web/index.html", "about.html"]
        );
        assert_eq!(tried(&["s.css"]), ["web/index.html"]);
        assert!(tried(&["main.py"]).is_empty() && tried(&["i.svg"]).len() < 2);
        std::fs::remove_dir_all(dir).ok();
    }
}
