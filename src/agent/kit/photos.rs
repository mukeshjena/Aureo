//! Real photos for a page, by what their file names say.

use futures_util::future::join_all;

use crate::agent::workspace::Workspace;
use crate::online::photos::{self, Photo};

/// Photos looked for after one round.
const MOST: usize = 14;

/// What a file name says: `photos/warm-sourdough-loaf-2.jpg` is a warm sourdough loaf.
fn words(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.rsplit_once('.').map_or(name, |(n, _)| n);
    let words = name.split(['-', '_', ' ']);
    let telling = |w: &&str| w.len() > 1 && !w.bytes().all(|b| b.is_ascii_digit());
    let found: Vec<&str> = words.filter(telling).take(6).collect();
    found.join(" ")
}

/// A name that says the photo stands upright.
fn wide(path: &str) -> bool {
    !["portrait", "tall", "person", "chef", "founder", "team"]
        .iter()
        .any(|w| path.contains(w))
}

/// Looks for the pictures that are missing and saves them. Says for the model what each shows.
/// `drawn` tells that the page shows a drawing where a photo is missing.
pub async fn fetch(ws: &Workspace, missing: &[String], drawn: bool) -> super::Supplied {
    let mut out = super::Supplied::default();
    if missing.is_empty() {
        return out;
    }
    let rest = match drawn {
        true => "The kit shows a drawing in their place, which looks fine: leave the tags as they are.",
        false => "A page never shows a broken picture: rebuild each of these places so that it looks \
complete without a photo (a drawing in SVG or CSS made for this subject, large type, real data), and \
take the tags out.",
    };
    if !photos::ready() {
        out.told = format!(
            "No photo service is set up, so {} photos were not looked for. {rest} Mention at the end that \
a free Pexels key in Settings, Web search brings real photos.",
            missing.len()
        );
        return out;
    }
    let asked = missing.iter().take(MOST);
    let found = join_all(
        asked.map(|path| async move { (path, photos::find(&words(path), wide(path)).await) }),
    )
    .await;
    let mut lines = Vec::new();
    let mut gone = Vec::new();
    for (path, photo) in found {
        let saved = photo.and_then(|p: Photo| ws.write_bytes(path, &p.bytes).map(|()| p));
        match saved {
            Ok(p) => {
                lines.push(format!("{path}: {} (by {}, {})", p.about, p.by, p.from));
                out.files.push(path.clone());
            }
            Err(_) => gone.push(path.as_str()),
        }
    }
    if !lines.is_empty() {
        out.told = format!(
            "The app found these photos. Make the alt text fit what they show:\n{}",
            lines.join("\n")
        );
    }
    if !gone.is_empty() {
        out.told = format!("{}\nNot found: {}. {rest}", out.told, gone.join(", "));
    }
    out.told = out.told.trim().to_string();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_say_what_to_look_for() {
        assert_eq!(
            words("shop/photos/warm-sourdough_loaf-2.jpg"),
            "warm sourdough loaf"
        );
        assert!(wide("photos/oven.jpg") && !wide("photos/chef-portrait.jpg"));
    }
}
