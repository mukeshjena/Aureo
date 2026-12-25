//! The screen a page is tried on: its size, which way it is held, and how large it is drawn.

use dioxus::prelude::*;

use crate::config::code_strings as text;
use crate::state::session::Nav;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::SheetFrame;

/// Name, picture, width and height. The first is the room there is; a height of nought fills it.
pub const SCREENS: [(&str, Glyph, u32, u32); 9] = [
    (text::SIZE_FIT, Glyph::Fit, 0, 0),
    ("iPhone SE", Glyph::Phone, 375, 667),
    ("iPhone 16", Glyph::Phone, 393, 852),
    ("Galaxy S25", Glyph::Phone, 360, 780),
    ("Pixel 9", Glyph::Phone, 412, 923),
    ("iPad mini", Glyph::Tablet, 744, 1133),
    ("iPad Air", Glyph::Tablet, 820, 1180),
    (text::SIZE_LAPTOP, Glyph::Desktop, 1280, 0),
    (text::SIZE_DESKTOP, Glyph::Desktop, 1920, 0),
];
/// How large it is drawn, in percent; nought fits it to the room.
const ZOOMS: [u32; 6] = [0, 50, 75, 100, 125, 150];

#[derive(Clone, Copy, PartialEq)]
pub struct Screen {
    pub size: Signal<usize>,
    pub turned: Signal<bool>,
    pub zoom: Signal<u32>,
    /// Bars are hidden and the page has the whole screen.
    pub full: Signal<bool>,
}

pub fn use_screen() -> Screen {
    Screen {
        size: use_signal(|| 0),
        turned: use_signal(|| false),
        zoom: use_signal(|| 0),
        full: use_signal(|| false),
    }
}

/// Class and style of the stage a page stands on.
fn stage(size: usize, turned: bool, zoom: u32) -> (&'static str, String) {
    let (_, _, w, h) = SCREENS[size.min(SCREENS.len() - 1)];
    let z = f64::from(zoom) / 100.0;
    if w == 0 {
        return match zoom {
            0 => ("preview-stage", String::new()),
            _ => ("preview-stage zoomed", format!("--z: {z}")),
        };
    }
    let (w, h) = if turned && h > 0 { (h, w) } else { (w, h) };
    let tall = if h == 0 { 100_000 } else { h };
    let edge = if h == 0 { 0 } else { 14 };
    let mut style = format!("--w: {w}px; --tall: {tall}px; --edge: {edge}px");
    if zoom > 0 {
        style.push_str(&format!("; --z: {z}"));
        return ("preview-stage framed scaled", style);
    }
    ("preview-stage framed", style)
}

impl Screen {
    pub fn stage(self) -> (&'static str, String) {
        stage((self.size)(), (self.turned)(), (self.zoom)())
    }

    pub fn glyph(self) -> Glyph {
        SCREENS[(self.size)()].1
    }
}

/// The list of screens, with turning and zoom.
#[component]
pub fn ScreenPopup(page: Nav, screen: Screen) -> Element {
    let (mut size, mut turned, mut zoom) = (screen.size, screen.turned, screen.zoom);
    let can_turn = SCREENS[size()].3 > 0;
    rsx! {
        SheetFrame { page, title: text::SCREEN_SIZE.to_string(),
            div { class: "screen-more",
                button { class: if turned() { "outline on" } else { "outline" }, disabled: !can_turn, "aria-label": text::TURN, "aria-pressed": "{turned()}", onclick: move |_| turned.toggle(), Icon { glyph: Glyph::Turn } }
                div { class: "zooms", role: "radiogroup", "aria-label": text::ZOOM,
                    for z in ZOOMS {
                        button { key: "{z}", class: if zoom() == z { "on" } else { "" }, role: "radio", "aria-checked": "{zoom() == z}", onclick: move |_| zoom.set(z), if z == 0 { "{text::ZOOM_AUTO}" } else { "{z}%" } }
                    }
                }
            }
            div { class: "drop-list", role: "radiogroup", "aria-label": text::SCREEN_SIZE,
                for (i, (name, glyph, w, h)) in SCREENS.into_iter().enumerate() {
                    button { key: "{name}", class: if size() == i { "drop-row on" } else { "drop-row" }, role: "radio", "aria-checked": "{size() == i}", onclick: move |_| size.set(i),
                        span { class: "screen-row", Icon { glyph } "{name}" }
                        if w > 0 { small { class: "muted", if h > 0 { "{w} \u{d7} {h}" } else { "{w}" } } }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{stage, SCREENS};

    #[test]
    fn a_screen_is_turned_and_drawn_at_its_size() {
        assert_eq!(stage(0, true, 0), ("preview-stage", String::new()));
        assert_eq!(stage(0, false, 50).0, "preview-stage zoomed");
        let (class, style) = stage(1, true, 0);
        assert_eq!(class, "preview-stage framed");
        assert!(style.starts_with("--w: 667px; --tall: 375px"), "{style}");
        let last = SCREENS.len() - 1;
        assert!(stage(last, true, 0).1.starts_with("--w: 1920px"));
        assert!(stage(last + 9, false, 75).1.ends_with("--z: 0.75"));
    }
}
