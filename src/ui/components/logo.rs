//! The app's logo, and the signs of its parts.

use dioxus::prelude::*;

const ICON: Asset = asset!("/assets/img/icon.png");
const CHAT_ICON: Asset = asset!("/assets/img/chat-icon.png");
const CHAT_ICON_MOVE: Asset = asset!("/assets/img/moves/chat-icon.anim");
const CHAT_LOOP: Asset = asset!("/assets/img/moves/chat-loop.anim");
const CHAT_DRAW: Asset = asset!("/assets/img/moves/chat-draw.anim");
const CHAT_MARK: Asset = asset!("/assets/img/chat-mark.png");
const CODE_ICON: Asset = asset!("/assets/img/code-icon.png");
const CODE_ICON_MOVE: Asset = asset!("/assets/img/moves/code-icon.anim");
const CODE_LOOP: Asset = asset!("/assets/img/moves/code-loop.anim");
const CODE_DRAW: Asset = asset!("/assets/img/moves/code-draw.anim");
const CODE_MARK: Asset = asset!("/assets/img/code-mark.png");
const PILOT_MARK: Asset = asset!("/assets/img/pilot-mark.png");
const PILOT_LOOP: Asset = asset!("/assets/img/moves/pilot-loop.anim");
const PILOT_DRAW: Asset = asset!("/assets/img/moves/pilot-draw.anim");
const PILOT_TAB: Asset = asset!("/assets/img/moves/pilot-tab.anim");
const PILOT_WAVE: Asset = asset!("/assets/img/moves/pilot-wave.anim");
const SOURCE_ICON: Asset = asset!("/assets/img/source-icon.png");
const SOURCE_MARK: Asset = asset!("/assets/img/source-mark.png");
const TERMINAL_ICON: Asset = asset!("/assets/img/terminal-icon.png");
const TERMINAL_MARK: Asset = asset!("/assets/img/terminal-mark.png");
const MORE_MARK: Asset = asset!("/assets/img/more-mark.png");

/// The parts of the app with a sign of their own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area {
    Chat,
    Code,
    Pilot,
    Source,
    Terminal,
    More,
}

/// The sign of an area in its colours, without the tile. Its size comes from CSS.
#[component]
pub fn Sign(area: Area, #[props(default)] class: String) -> Element {
    let src = match area {
        Area::Chat => CHAT_MARK,
        Area::Code => CODE_MARK,
        Area::Pilot => PILOT_MARK,
        Area::Source => SOURCE_MARK,
        Area::Terminal => TERMINAL_MARK,
        Area::More => MORE_MARK,
    };
    rsx! { img { class: "sign {class}", src, alt: "", draggable: "false" } }
}

/// How a sign moves. The pictures are made by `scripts/make_moves.py`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    /// It is drawn once and stays.
    Draw,
    /// It is wiped away and drawn again, while something is at work.
    Loop,
    /// The petals of Pilot ripple, while it listens or speaks.
    Wave,
}

/// A picture that moves, or `still` for somebody who asked their phone for less motion.
#[component]
fn Moving(src: Asset, still: Asset, class: String) -> Element {
    rsx! {
        picture { class: "moving",
            source { "media": "(prefers-reduced-motion: reduce)", "srcset": "{still}" }
            img { class, src, alt: "", draggable: "false" }
        }
    }
}

/// The sign of Chat, Code or Pilot as it moves; the other areas have a still one.
/// `large` is for the button of Pilot.
#[component]
pub fn MovingSign(
    area: Area,
    how: Move,
    #[props(default)] large: bool,
    #[props(default)] class: String,
) -> Element {
    let (src, still) = match (area, how) {
        (Area::Chat, Move::Draw) => (CHAT_DRAW, CHAT_MARK),
        (Area::Chat, _) => (CHAT_LOOP, CHAT_MARK),
        (Area::Code, Move::Draw) => (CODE_DRAW, CODE_MARK),
        (Area::Code, _) => (CODE_LOOP, CODE_MARK),
        (Area::Pilot, Move::Draw) if large => (PILOT_DRAW, PILOT_MARK),
        (Area::Pilot, Move::Draw) => (PILOT_TAB, PILOT_MARK),
        (Area::Pilot, Move::Loop) => (PILOT_LOOP, PILOT_MARK),
        (Area::Pilot, Move::Wave) => (PILOT_WAVE, PILOT_MARK),
        _ => return rsx! { Sign { area, class } },
    };
    rsx! { Moving { src, still, class: "sign move {class}" } }
}

/// The whole icon of Chat, for a new one.
#[component]
pub fn ChatIcon() -> Element {
    rsx! { Moving { src: CHAT_ICON_MOVE, still: CHAT_ICON, class: "area-icon" } }
}

/// The whole icon of Code, for its opening pages.
#[component]
pub fn CodeIcon() -> Element {
    rsx! { Moving { src: CODE_ICON_MOVE, still: CODE_ICON, class: "area-icon" } }
}

/// The whole icon of Source Control, for when there is no project.
#[component]
pub fn SourceIcon() -> Element {
    rsx! { img { class: "area-icon", src: SOURCE_ICON, alt: "", draggable: "false" } }
}

/// The whole icon of the terminal, for the page that sets it up.
#[component]
pub fn TerminalIcon() -> Element {
    rsx! { img { class: "area-icon", src: TERMINAL_ICON, alt: "", draggable: "false" } }
}

/// The icon as it is on the home screen. Its size comes from CSS.
#[component]
pub fn Logo(#[props(default)] class: String) -> Element {
    rsx! { img { class: "app-icon {class}", src: ICON, alt: "Aureo", draggable: "false" } }
}

/// The sign beside what the model does: that of the area which gives its `Area` as context,
/// else that of Chat. It moves while the work is `live`.
#[component]
pub fn Mark(live: bool) -> Element {
    let area = try_use_context::<Area>().unwrap_or(Area::Chat);
    rsx! {
        if live {
            MovingSign { area, how: Move::Loop, class: "think-mark" }
        } else {
            Sign { area, class: "think-mark" }
        }
    }
}
