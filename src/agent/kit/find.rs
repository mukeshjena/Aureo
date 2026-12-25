//! Finding what the files of a page name: parts of the kit, and photos.

use crate::agent::files::links::{dir_of, resolve};
use crate::agent::workspace::Workspace;

/// Kinds of files that can name others.
const KINDS: [&str; 11] = [
    "html", "htm", "css", "js", "mjs", "ts", "jsx", "tsx", "vue", "svelte", "astro",
];
/// The folder whose missing pictures the app looks for.
const PHOTOS: &str = "photos/";

fn kind(path: &str) -> String {
    path.rsplit_once('.').map_or("", |(_, e)| e).to_lowercase()
}

pub fn holds_links(path: &str) -> bool {
    KINDS.contains(&kind(path).as_str()) && !path.ends_with("kit.css") && !path.ends_with("kit.js")
}

/// Everything in the text that ends in `end` and could be an address.
fn addresses<'a>(text: &'a str, end: &str) -> Vec<&'a str> {
    let part = |c: char| c.is_ascii_alphanumeric() || "/._-~:%@${}".contains(c);
    let mut out = Vec::new();
    for (at, _) in text.match_indices(end) {
        let stop = at + end.len();
        if text[stop..].starts_with(|c: char| c.is_ascii_alphanumeric() || "._-".contains(c)) {
            continue;
        }
        let from = text[..at]
            .char_indices()
            .rev()
            .take_while(|(_, c)| part(*c))
            .last()
            .map_or(at, |(i, _)| i);
        out.push(&text[from..stop]);
    }
    out
}

/// The nearest folder, from the one of `path` upwards, for which `is` holds.
fn above(path: &str, is: impl Fn(&str) -> bool) -> Option<String> {
    let mut dir = dir_of(path);
    loop {
        let begin = match dir {
            "" => String::new(),
            d => format!("{d}/"),
        };
        if is(&begin) {
            return Some(dir.to_string());
        }
        if dir.is_empty() {
            return None;
        }
        dir = dir_of(dir);
    }
}

/// The folder an address in this file starts from. A script's addresses start at its page.
fn base(ws: &Workspace, path: &str, link: &str, imported: bool) -> String {
    let page = above(path, |d| ws.has_file(&format!("{d}index.html")));
    if link.starts_with('/') {
        // Frameworks serve what lies in `public` from the top.
        let project = above(path, |d| ws.has_file(&format!("{d}package.json")));
        if let Some(d) = project {
            return match d.as_str() {
                "" => "public".to_string(),
                d => format!("{d}/public"),
            };
        }
        return page.unwrap_or_default();
    }
    let script = !matches!(kind(path).as_str(), "html" | "htm" | "css");
    match page.filter(|_| script && !imported) {
        Some(d) => d,
        None => dir_of(path).to_string(),
    }
}

fn place(ws: &Workspace, path: &str, link: &str, imported: bool) -> Option<String> {
    if link.contains(['$', '{', '}', '%']) || link.contains("//") {
        return None;
    }
    resolve(
        &base(ws, path, link, imported),
        link.trim_start_matches('/'),
    )
}

/// Where the parts of the kit belong that this file names.
pub fn parts(ws: &Workspace, path: &str, text: &str) -> Vec<String> {
    ["kit.css", "kit.js"]
        .into_iter()
        .flat_map(|name| {
            addresses(text, name)
                .into_iter()
                .filter(move |l| l.rsplit('/').next() == Some(name))
        })
        .filter_map(|l| place(ws, path, l, true))
        .collect()
}

/// Where the photos belong that this file names.
pub fn photos(ws: &Workspace, path: &str, text: &str) -> Vec<String> {
    addresses(text, ".jpg")
        .into_iter()
        .filter(|l| l.contains(PHOTOS))
        .filter_map(|l| place(ws, path, l, false))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_end_where_they_end() {
        let text = "href=\"a/kit.css\" 'kit.css.map' url(../b/kit.css) my-kit.css";
        assert_eq!(
            addresses(text, "kit.css"),
            ["a/kit.css", "../b/kit.css", "my-kit.css"]
        );
    }
}
