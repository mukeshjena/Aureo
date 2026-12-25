//! Global custom instructions.

use dioxus::prelude::*;

use crate::config::strings;
use crate::state::prompt::KEY_GLOBAL_INSTRUCTIONS;
use crate::state::session::Nav;
use crate::state::Ctx;
use crate::storage::repos::settings;
use crate::ui::components::page_header::PageHeader;

/// Instructions editor page.
#[component]
pub fn InstructionsPage(ctx: Ctx, mut page: Nav) -> Element {
    let mut text = use_signal({
        let ctx = ctx.clone();
        move || ctx.global_instructions()
    });
    let mut saved = use_signal(|| false);
    rsx! {
        main { class: "main",
            PageHeader { title: strings::INSTRUCTIONS.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column",
                p { class: "muted", "{strings::INSTRUCTIONS_HINT}" }
                div { class: "form",
                    textarea { rows: "8", value: "{text}", placeholder: strings::INSTRUCTIONS_EXAMPLE, "aria-label": strings::INSTRUCTIONS,
                        oninput: move |e| { text.set(e.value()); saved.set(false); } }
                    button { class: "primary",
                        onclick: { let ctx = ctx.clone(); move |_| { let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_GLOBAL_INSTRUCTIONS, &text.read()); saved.set(true); } },
                        if saved() { "{strings::SAVED}" } else { "{strings::SAVE}" } }
                }
            } }
        }
    }
}
