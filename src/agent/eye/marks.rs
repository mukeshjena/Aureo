//! Pictures in a conversation. The history holds only their names; the pictures themselves are
//! put in when a request is sent, and only the newest ones.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::domain::Message;
use crate::online::content::picture_block;

const OPEN: &str = "\u{27e6}eye\u{27e7}";
const CLOSE: &str = "\u{27e6}/eye\u{27e7}";
/// Pictures sent with one request at most, and the part of a window one may take, in tokens.
const MOST: usize = 16;
const ROOM: u32 = 9_000;
const LEFT_OUT: &str = "(older pictures left out; look again when you need them)";
/// Kept as long as somebody may go on with the work.
const KEPT: Duration = Duration::from_secs(7 * 86_400);

fn place(data: &Path) -> PathBuf {
    data.join("eye")
}

/// Keeps the pictures and gives the text that stands for them.
pub fn keep(data: &Path, pictures: &[String]) -> String {
    let dir = place(data);
    let _ = std::fs::create_dir_all(&dir);
    for old in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let age = old.metadata().and_then(|m| m.modified()).ok();
        if age.and_then(|t| t.elapsed().ok()).is_some_and(|a| a > KEPT) {
            let _ = std::fs::remove_file(old.path());
        }
    }
    let names: Vec<String> = pictures
        .iter()
        .filter_map(|p| {
            let name = uuid::Uuid::new_v4().to_string();
            std::fs::write(dir.join(&name), p).ok().map(|()| name)
        })
        .collect();
    if names.is_empty() {
        return String::new();
    }
    format!("\n{OPEN}{}{CLOSE}", names.join(","))
}

/// The text without the marks.
pub fn without(text: &str) -> String {
    put(text, &mut |_| String::new())
}

/// The marks alone.
pub fn only(text: &str) -> String {
    let mut out = String::new();
    put(text, &mut |names| {
        out.insert_str(0, &format!("\n{OPEN}{names}{CLOSE}"));
        String::new()
    });
    out
}

/// Replaces every mark by what `with` makes of its names, the last mark first.
fn put(text: &str, with: &mut dyn FnMut(&str) -> String) -> String {
    let Some(at) = text.rfind(OPEN) else {
        return text.to_string();
    };
    let after = &text[at + OPEN.len()..];
    let Some((names, rest)) = after.split_once(CLOSE) else {
        return text.to_string();
    };
    let here = with(names);
    let (before, rest) = (text[..at].to_string(), rest.to_string());
    format!("{}{here}{rest}", put(&before, with))
}

/// Puts the pictures into the messages that name them, as many as fit a window.
pub fn show(path: &mut [Message], data: &Path, window: u32) {
    let dir = place(data);
    let mut left = usize::try_from(window / ROOM)
        .unwrap_or(MOST)
        .clamp(1, MOST);
    for m in path.iter_mut().rev().filter(|m| m.content.contains(OPEN)) {
        m.content = put(&m.content, &mut |names| {
            let names: Vec<&str> = names.split(',').collect();
            if left == 0 {
                return LEFT_OUT.to_string();
            }
            let safe = |n: &&&str| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
            let some = names.iter().filter(safe).take(left);
            let shown: Vec<String> = some
                .filter_map(|n| std::fs::read_to_string(dir.join(n)).ok())
                .filter(|p| p.starts_with("data:image/"))
                .map(|p| picture_block(&p))
                .collect();
            left -= shown.len().min(left);
            shown.concat()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::context::message;
    use crate::domain::MessageKind;
    use crate::online::content::split_pictures;

    #[test]
    fn the_newest_pictures_go_along() {
        let dir = std::env::temp_dir().join(format!("aureo-eye-{}", uuid::Uuid::new_v4()));
        let of = |n: usize| {
            let all: Vec<String> = (0..n)
                .map(|i| format!("data:image/png;base64,{i}"))
                .collect();
            keep(&dir, &all)
        };
        let mut path = vec![
            message(MessageKind::User, format!("first{} end", of(5))),
            message(MessageKind::User, format!("second{}", of(6))),
            message(MessageKind::User, format!("third{}{}", of(4), of(3))),
        ];
        assert_eq!(without(&path[0].content), "first\n end");
        assert_eq!(only(&path[2].content), path[2].content[5..]);
        show(&mut path, &dir, 14 * ROOM);
        let counts: Vec<usize> = path
            .iter()
            .map(|m| split_pictures(&m.content).1.len())
            .collect();
        assert_eq!(counts, [1, 6, 7]);
        assert!(!path.iter().any(|m| m.content.contains(OPEN)));
        std::fs::remove_dir_all(dir).ok();
    }
}
