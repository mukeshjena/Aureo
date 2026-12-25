//! Addresses written in pages, and what they point to.

use base64::prelude::{Engine, BASE64_STANDARD};

use super::workspace::Workspace;

/// A path written in a file of folder `dir`, as a path from the project root. `None` for web
/// addresses, anchors, data and anything outside the project.
pub fn resolve(dir: &str, link: &str) -> Option<String> {
    let link = link.trim().split(['?', '#']).next().unwrap_or_default();
    let scheme = link.split('/').next().is_some_and(|s| s.contains(':'));
    if link.is_empty() || link.starts_with("//") || scheme {
        return None;
    }
    let mut parts: Vec<&str> = if link.starts_with('/') {
        Vec::new()
    } else {
        dir.split('/').filter(|p| !p.is_empty()).collect()
    };
    for part in link.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// Folder of a path, empty at the top.
pub fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

/// Media type of a picture, font or sound by its name.
pub fn mime(path: &str) -> Option<&'static str> {
    let ext = path.rsplit_once('.')?.1.to_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        _ => return None,
    })
}

/// The bytes as an address a page can use.
pub fn data_url(mime: &str, body: &[u8]) -> String {
    format!("data:{mime};base64,{}", BASE64_STANDARD.encode(body))
}

/// Value of an attribute and where it stands in the tag, quotes left out.
pub fn attr(tag: &str, name: &str) -> Option<(usize, usize)> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(name) {
        let start = from + at;
        from = start + name.len();
        let before = lower[..start].chars().next_back();
        let rest = tag[from..].trim_start();
        if !before.is_some_and(char::is_whitespace) || !rest.starts_with('=') {
            continue;
        }
        let value = rest[1..].trim_start();
        let begin = tag.len() - value.len();
        return Some(match value.chars().next() {
            Some(q @ ('"' | '\'')) => (begin + 1, begin + 1 + value[1..].find(q)?),
            _ => {
                let end = value
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .unwrap_or(value.len());
                (begin, begin + end)
            }
        });
    }
    None
}

/// End of the tag that `text` starts with, skipping `>` inside quotes.
pub fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (None, '>') => return Some(i + 1),
            (None, '"' | '\'') if text[..i].contains('=') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            _ => {}
        }
    }
    // An unmatched quote: fall back to the first closing bracket.
    text.find('>').map(|i| i + 1)
}

/// Local styles, scripts, pictures and pages that `path` links to but the project lacks.
pub fn missing(ws: &Workspace, path: &str) -> Vec<String> {
    let Ok(html) = ws.read(path) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    let mut rest = html.as_str();
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        let Some(end) = tag_end(rest) else { break };
        let (tag, after) = rest.split_at(end);
        rest = after;
        let lower = tag.to_ascii_lowercase();
        let name = if lower.starts_with("<script") || lower.starts_with("<img") {
            "src"
        } else if lower.starts_with("<link") || lower.starts_with("<a ") {
            "href"
        } else {
            continue;
        };
        if lower.starts_with("<script") {
            // What follows is code, which may hold markup of its own.
            let close = rest.to_ascii_lowercase().find("</script");
            rest = &rest[close.unwrap_or(rest.len())..];
        }
        let link = attr(tag, name).map(|(a, b)| &tag[a..b]);
        let Some(file) = link.and_then(|l| resolve(dir_of(path), l)) else {
            continue;
        };
        let known = file.is_empty() || file.contains(['{', '$']) || !file.contains('.');
        if !known && !ws.has_file(&file) && !out.contains(&file) {
            out.push(file);
        }
    }
    out
}

/// A `srcset` with its links exchanged by `place`; those it knows nothing for stay.
pub fn srcset(list: &str, mut place: impl FnMut(&str) -> Option<String>) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut rest = list.trim_start_matches([' ', '\n', '\r', '\t', ',']);
    while !rest.is_empty() {
        // A link ends at a space, so commas inside it belong to it; one at its end does not.
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let link = rest[..end].trim_end_matches(',');
        let alone = link.len() < end;
        rest = &rest[end..];
        let size = match alone {
            true => "",
            false => {
                let stop = rest.find(',').unwrap_or(rest.len());
                let size = rest[..stop].trim();
                rest = &rest[stop..];
                size
            }
        };
        let link = place(link).unwrap_or_else(|| link.to_string());
        out.push(format!("{link} {size}").trim_end().to_string());
        rest = rest.trim_start_matches([' ', '\n', '\r', '\t', ',']);
    }
    out.join(", ")
}

/// The pictures among `all` that the code names, by their name alone, for scripts often put the
/// folder before it. Of the same name in several folders only those whose folder is named too.
pub fn spoken_of(all: impl Iterator<Item = String>, codes: &[&str]) -> Vec<String> {
    let said = |t: String| codes.iter().any(|c| c.contains(&t));
    let name = |p: &str| p.rsplit('/').next().unwrap_or(p).to_string();
    let mut used: Vec<String> = all
        .filter(|p| mime(p).is_some_and(|m| m.starts_with("image/")))
        .filter(|p| {
            let name = name(p);
            let bare = name.rsplit_once('.').map_or(name.as_str(), |(n, _)| n);
            said(name.clone()) || said(format!("{bare}'")) || said(format!("{bare}\""))
        })
        .collect();
    let placed = |p: &str| {
        let dir = dir_of(p).rsplit('/').next().unwrap_or_default();
        !dir.is_empty() && said(format!("{dir}/"))
    };
    let sure: Vec<String> = used.iter().filter(|p| placed(p)).map(|p| name(p)).collect();
    used.retain(|p| placed(p) || !sure.contains(&name(p)));
    used
}

/// Index just after the first `<head>`, or wherever scripts may first stand.
pub fn head_start(html: &str) -> usize {
    let lower = html.to_ascii_lowercase();
    for open in ["<head", "<html", "<!doctype"] {
        if let Some(at) = lower.find(open) {
            if let Some(end) = lower[at..].find('>') {
                return at + end + 1;
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_resolve_inside_the_project_only() {
        assert_eq!(
            resolve("web/js", "../css/a.css?v=1").as_deref(),
            Some("web/css/a.css")
        );
        assert_eq!(resolve("web", "/logo.png").as_deref(), Some("logo.png"));
        for outside in [
            "https://x.y/a.js",
            "//cdn/a.js",
            "#top",
            "data:x",
            "mailto:a@b",
            "../../x",
        ] {
            assert_eq!(resolve("web", outside), None, "{outside}");
        }
    }

    #[test]
    fn missing_files_are_named_once() {
        let dir = std::env::temp_dir().join(format!("aureo-ln-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let ws = Workspace::open(&dir.to_string_lossy());
        for (p, t) in [
            (
                "index.html",
                "<link rel=stylesheet href=s.css><link href='https://f.x/a.css'><script src=a.js></script>\
<script>x='<img src=\"no.png\">'</script><img src=\"p.png\"><img src=p.png><a href=\"#x\">x</a><a href='about.html'>y</a>",
            ),
            ("s.css", ""),
        ] {
            ws.write(p, t).expect("write");
        }
        assert_eq!(missing(&ws, "index.html"), ["a.js", "p.png", "about.html"]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn every_size_of_a_picture_is_exchanged() {
        let place = |l: &str| l.starts_with('a').then(|| format!("data:x;base64,{l}"));
        let of = |l: &str| super::srcset(l, place);
        assert_eq!(of("a.jpg"), "data:x;base64,a.jpg");
        assert_eq!(
            of("a.jpg 1x,\n  b.jpg 2x"),
            "data:x;base64,a.jpg 1x, b.jpg 2x"
        );
        assert_eq!(
            of("a.jpg, ab.jpg 640w"),
            "data:x;base64,a.jpg, data:x;base64,ab.jpg 640w"
        );
        assert_eq!(of(" "), "");
    }

    #[test]
    fn a_picture_kept_twice_is_taken_once() {
        let all = [
            "original/a.jpg",
            "assets/a.jpg",
            "assets/b.jpg",
            "old/c.png",
        ];
        let find = |code: &str| spoken_of(all.iter().map(|p| p.to_string()), &[code]);
        assert_eq!(find("'assets/' + 'a.jpg'"), ["assets/a.jpg"]);
        assert_eq!(find("show('c')"), ["old/c.png"]);
        assert_eq!(find("img('a.jpg')").len(), 2);
    }
}
