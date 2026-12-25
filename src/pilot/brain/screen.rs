//! The screen as the model reads it, and how one screen is compared with the next.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::pilot::gate::{codes, is_vault, names_a_secret};
use crate::pilot::hands::{Item, Screen};

/// With fewer items than this a screen says too little, so a picture is added.
pub const BARE: usize = 3;

/// Screen text on one line, without the marks the app uses for its own notes.
fn flat(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['\u{27e6}', '\u{27e7}'], "")
}

fn line(item: &Item) -> String {
    if item.secret {
        return format!("#{} password field", item.n);
    }
    let mut s = format!("#{} {}", item.n, flat(&item.role));
    let text = flat(&item.text);
    if !text.is_empty() {
        s.push_str(&format!(" \"{text}\""));
    }
    if !item.state.is_empty() {
        s.push_str(&format!(" ({})", flat(&item.state)));
    }
    if item.does.iter().any(|d| d == "scroll") {
        s.push_str(" [scroll]");
    }
    s
}

/// The screen as numbered lines. What a password manager shows stays on the phone.
pub fn render(screen: &Screen) -> String {
    let mut out = format!("App: {} ({})", flat(&screen.app), flat(&screen.package));
    if screen.locked {
        out.push_str(", phone is locked");
    }
    if screen.keyboard {
        out.push_str(", keyboard open");
    }
    if screen.sound {
        out.push_str(", sound is playing");
    }
    if is_vault(screen) {
        out.push_str("\nThis app keeps passwords, so what it shows is hidden.");
        return out;
    }
    if screen.items.is_empty() {
        out.push_str("\nNo items can be read here.");
    }
    for item in &screen.items {
        out.push('\n');
        out.push_str(&line(item));
    }
    out
}

/// The same for two screens that look the same.
pub fn signature(screen: &Screen) -> u64 {
    let mut h = DefaultHasher::new();
    screen.package.hash(&mut h);
    for i in &screen.items {
        (&i.role, &i.text, &i.state).hash(&mut h);
    }
    h.finish()
}

fn alike(a: &Item, b: &Item) -> bool {
    a.role == b.role && a.text == b.text
}

/// Still the same window: the same app and much of what was there.
pub fn same_window(before: &Screen, after: &Screen) -> bool {
    if before.package != after.package {
        return false;
    }
    let kept = before
        .items
        .iter()
        .filter(|a| after.items.iter().any(|b| alike(a, b)))
        .count();
    kept * 5 >= before.items.len() * 2
}

/// The number that `old` has on a newer screen, when it is surely the same thing.
pub fn same_item(old: &Item, now: &Screen) -> Option<u32> {
    let like: Vec<&Item> = now.items.iter().filter(|i| alike(old, i)).collect();
    if let [only] = like[..] {
        // Unnamed things look alike, so their place has to match too.
        if !old.text.is_empty() || only.bounds == old.bounds {
            return Some(only.n);
        }
    }
    like.iter()
        .find(|i| i.bounds == old.bounds)
        .copied()
        // A box holds other words once something was typed into it.
        .or_else(|| {
            now.items
                .iter()
                .find(|i| old.role == "field" && i.role == "field" && i.bounds == old.bounds)
        })
        .map(|i| i.n)
}

/// Codes shown on the screen, so they are never passed on.
pub fn codes_on(screen: &Screen) -> Vec<String> {
    screen
        .items
        .iter()
        .filter(|i| names_a_secret(&i.text) || i.text.to_lowercase().contains("code"))
        .flat_map(|i| codes(&i.text).map(str::to_string))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(n: u32, role: &str, text: &str, top: i32) -> Item {
        Item {
            n,
            role: role.into(),
            text: text.into(),
            bounds: [0, top, 10, top + 5],
            ..Item::default()
        }
    }

    #[test]
    fn items_are_followed_to_a_new_screen() {
        let now = Screen {
            items: vec![
                item(1, "button", "OK", 0),
                item(2, "button", "OK", 50),
                item(3, "field", "typed", 90),
            ],
            ..Screen::default()
        };
        assert_eq!(same_item(&item(9, "button", "OK", 50), &now), Some(2));
        assert_eq!(same_item(&item(9, "button", "OK", 70), &now), None);
        assert_eq!(same_item(&item(9, "field", "hint", 90), &now), Some(3));
        assert_eq!(same_item(&item(9, "button", "Gone", 0), &now), None);
    }

    #[test]
    fn codes_and_secrets_stay_off() {
        let mut secret = item(1, "field", "hunter2", 0);
        secret.secret = true;
        let s = Screen {
            items: vec![secret, item(2, "text", "Your code is 483920", 9)],
            ..Screen::default()
        };
        assert!(!render(&s).contains("hunter2"));
        assert_eq!(codes_on(&s), ["483920"]);
    }
}
