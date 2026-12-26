//! The person's own files, which chats look things up in.

use dioxus::prelude::*;

use crate::config::{care_strings as text, strings};
use crate::made::template;
use crate::state::{now_secs, Ctx};
use crate::storage::repos::library;
use crate::ui::chat::composer::Picked;
use crate::ui::components::file_icon::FileIcon;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::inline_confirm::InlineConfirm;

/// "12,400 letters" says little; pages do.
fn length(letters: i64) -> String {
    match letters / 1_800 {
        0 => text::SHORT_FILE.to_string(),
        1 => format!("1 {}", text::PAGE),
        n => format!("{n} {}", text::PAGES),
    }
}

#[component]
pub fn OwnFiles(ctx: Ctx) -> Element {
    let mut version = use_signal(|| 0u32);
    let mut reading = use_signal(|| 0usize);
    // What is picked next is a template and not a file to look things up in.
    let mut pattern = use_signal(|| false);
    let _ = version();
    let c_add = ctx.clone();
    use_future(move || {
        let ctx = c_add.clone();
        async move {
            let mut ev = document::eval(
                "window.aureoFiles = l => dioxus.send(l); await new Promise(() => {});",
            );
            while let Ok(list) = ev.recv::<Vec<Picked>>().await {
                let as_template = *pattern.peek();
                for one in list {
                    if as_template {
                        match one.path().map(|p| template::add(&ctx, &one.name, &p)) {
                            Some(Ok(())) => version += 1,
                            Some(Err(why)) => crate::ui::toast(&why),
                            None => crate::ui::toast(text::NO_TEMPLATE),
                        }
                        continue;
                    }
                    reading += 1;
                    let got = one.read().await;
                    reading -= 1;
                    let kept = match got {
                        // A scan has no words that could be looked up.
                        Ok(read) if !read.pictures.is_empty() || read.words.trim().is_empty() => {
                            Err(text::ONLY_PICTURES.to_string())
                        }
                        Ok(read) => {
                            library::add(&ctx.db, &ctx.owner_id, &one.name, &read.words, now_secs())
                                .map_err(|e| e.to_string())
                        }
                        Err(why) => Err(why),
                    };
                    match kept {
                        Ok(()) => version += 1,
                        Err(why) => crate::ui::toast(&format!("{}: {why}", one.name)),
                    }
                }
            }
        }
    });
    let own = template::list(&ctx);
    let all = library::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    rsx! {
        div { class: "section-title", "{text::OWN_FILES}" }
        p { class: "muted pad-in", "{text::OWN_FILES_HINT}" }
        if !all.is_empty() {
            div { class: "card-list mem-list",
                for f in all {
                    {
                        let (ctx, id) = (ctx.clone(), f.id.clone());
                        rsx! {
                            div { key: "{f.id}", class: "mem-row",
                                FileIcon { name: f.name.clone() }
                                div { class: "mem-fact", span { "{f.name}" } small { class: "muted", "{length(f.letters)}" } }
                                InlineConfirm { label: strings::DELETE_PROFILE.to_string(), on_confirm: move |()| { let _ = library::remove(&ctx.db, &ctx.owner_id, &id); version += 1; } }
                            }
                        }
                    }
                }
            }
        }
        button { class: "outline mem-clear", disabled: reading() > 0, onclick: move |_| { pattern.set(false); crate::platform::pick_file(); }, Icon { glyph: Glyph::Plus }
            if reading() > 0 { "{text::READING}" } else { "{text::ADD_FILES}" } }
        div { class: "section-title", "{text::TEMPLATES}" }
        p { class: "muted pad-in", "{text::TEMPLATES_HINT}" }
        if !own.is_empty() {
            div { class: "card-list mem-list",
                for name in own {
                    {
                        let (ctx, gone) = (ctx.clone(), name.clone());
                        rsx! {
                            div { key: "{name}", class: "mem-row",
                                FileIcon { name: name.clone() }
                                div { class: "mem-fact", span { "{name}" } }
                                InlineConfirm { label: strings::DELETE_PROFILE.to_string(), on_confirm: move |()| { template::remove(&ctx, &gone); version += 1; } }
                            }
                        }
                    }
                }
            }
        }
        button { class: "outline mem-clear", onclick: move |_| { pattern.set(true); crate::platform::pick_file(); }, Icon { glyph: Glyph::Plus } "{text::ADD_TEMPLATE}" }
    }
}
