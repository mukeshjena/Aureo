//! Draws a board of suggestions out of its blocks.

use dioxus::prelude::*;

use crate::config::pilot_strings as text;
use crate::pilot::ideas::{Board, Idea, Kind, Shape, Size};
use crate::ui::components::icon::{Glyph, Icon};

fn glyph(idea: &Idea) -> Glyph {
    match idea.icon.as_str() {
        "search" => Glyph::Search,
        "globe" => Glyph::Globe,
        "bulb" => Glyph::Bulb,
        "chart" => Glyph::Usage,
        "sun" => Glyph::Sun,
        "moon" => Glyph::Moon,
        "music" => Glyph::Waveform,
        "map" => Glyph::Map,
        "clock" => Glyph::Clock,
        "bell" => Glyph::Bell,
        "camera" => Glyph::Camera,
        "play" => Glyph::Play,
        "phone" => Glyph::Phone,
        "bolt" => Glyph::Bolt,
        "chat" => Glyph::Chats,
        "code" => Glyph::Code,
        "app" => Glyph::Apps,
        "picture" => Glyph::Picture,
        "file" => Glyph::File,
        "folder" => Glyph::Folder,
        "list" => Glyph::Tasks,
        "speaker" => Glyph::Speaker,
        "star" => Glyph::Sparkle,
        "download" => Glyph::Download,
        _ => match idea.kind {
            Kind::Ask => Glyph::Search,
            Kind::Make => Glyph::Sparkle,
            Kind::Phone => Glyph::Phone,
        },
    }
}

fn class(shape: Shape) -> &'static str {
    match shape {
        Shape::Hero => "pb-block pb-hero",
        Shape::Duo => "pb-block pb-duo",
        Shape::Mosaic => "pb-block pb-mosaic",
        Shape::Bento => "pb-block pb-bento",
        Shape::Grid => "pb-block pb-grid",
        Shape::Rail => "pb-block pb-rail",
        Shape::List => "pb-block pb-list",
        Shape::Chips => "pb-block pb-chips",
    }
}

#[component]
pub fn Shown(board: Board, on_pick: EventHandler<String>) -> Element {
    let mut from = 0;
    // Where each block begins, so the cards come in one after the other.
    let blocks: Vec<_> = board
        .blocks
        .iter()
        .cloned()
        .map(|b| {
            let at = from;
            from += b.ideas.len();
            (at, b)
        })
        .collect();
    rsx! {
        div { class: "pb-board", style: "--a:{board.hues.0};--b:{board.hues.1}",
            div { class: "pb-head",
                h2 { "{board.title}" }
                if !board.line.is_empty() { p { "{board.line}" } }
            }
            for (at, block) in blocks {
                section { key: "{at}", class: class(block.shape),
                    if !block.title.is_empty() { h3 { "{block.title}" } }
                    div { class: "pb-cards",
                        for (i, idea) in block.ideas.into_iter().enumerate() {
                            One { key: "{idea.text}", idea, at: at + i, on_pick }
                        }
                    }
                }
            }
            button { class: "link-btn pb-more", onclick: move |_| on_pick.call(text::WHAT_CAN.to_string()), "{text::WHAT_CAN}" }
        }
    }
}

/// One suggestion. A tap asks it.
#[component]
fn One(idea: Idea, at: usize, on_pick: EventHandler<String>) -> Element {
    let words = idea.text.clone();
    let of = glyph(&idea);
    let class = match idea.size {
        Size::Small if at % 4 == 3 => "pb-idea is-fill",
        Size::Small => "pb-idea",
        Size::Wide if at % 2 == 0 => "pb-idea is-wide is-fill",
        Size::Wide => "pb-idea is-wide",
        Size::Tall => "pb-idea is-tall is-fill",
        Size::TallRight => "pb-idea is-tall is-right is-fill",
    };
    rsx! {
        button { class, style: "--at:{at}", onclick: move |_| on_pick.call(words.clone()),
            span { class: "pb-ghost", "aria-hidden": "true", Icon { glyph: of } }
            span { class: "pb-icon", Icon { glyph: of } }
            span { class: "pb-text", "{idea.text}" }
            span { class: "pb-go", "aria-hidden": "true", Icon { glyph: Glyph::ArrowRight } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pilot::ideas::{ICONS, SHAPES};

    #[test]
    fn every_shape_and_icon_is_there() {
        let looks: std::collections::HashSet<_> = SHAPES.iter().map(|s| class(s.0)).collect();
        assert_eq!(looks.len(), SHAPES.len());
        for (_, word, ..) in SHAPES {
            assert!(looks.contains(format!("pb-block pb-{word}").as_str()));
        }
        let named = |icon: &str, kind| {
            glyph(&Idea {
                kind,
                icon: icon.into(),
                text: String::new(),
                size: Size::Small,
            })
        };
        for icon in ICONS {
            assert!(named(icon, Kind::Ask) == named(icon, Kind::Phone), "{icon}");
        }
        assert!(named("odd", Kind::Ask) != named("odd", Kind::Phone));
    }
}
