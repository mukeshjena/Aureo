//! New versions, and what the app noted about its crashes.

use dioxus::prelude::*;

use crate::config::care_strings as text;
use crate::services::news;
use crate::state::Ctx;
use crate::storage::repos::settings;
use crate::ui::components::toggle::Toggle;

const LOG: &str = "crash.log";

/// A line that a newer version is there. Shown on the settings and the about page.
#[component]
pub fn UpdateLine(ctx: Ctx) -> Element {
    let Some(version) = news::known(&ctx) else {
        return rsx! {};
    };
    rsx! {
        button { class: "item data-row link update-line", onclick: move |_| crate::ui::open_outside(news::PAGE),
            span { class: "grow", span { class: "action-text", "Aureo {version} {text::UPDATE_THERE}" } span { class: "muted", "{text::UPDATE_GET}" } }
        }
    }
}

#[component]
pub fn Upkeep(ctx: Ctx) -> Element {
    let mut on = use_signal(|| settings::get_bool(&ctx.db, &ctx.owner_id, news::KEY_ON, true));
    let mut said = use_signal(|| None::<&'static str>);
    let mut turn = use_signal(|| 0u32);
    let file = ctx.platform.data_dir().ok().map(|d| d.join(LOG));
    let mut log = use_signal({
        let file = file.clone();
        move || file.and_then(|f| std::fs::read_to_string(f).ok())
    });
    let crashes = log
        .read()
        .as_deref()
        .map_or(0, |l| l.matches("\n== ").count() + 1);
    let _ = turn();
    rsx! {
        div { class: "card-list",
            UpdateLine { key: "{turn}", ctx: ctx.clone() }
            Toggle { label: text::UPDATES, hint: Some(text::UPDATES_HINT.to_string()), value: on(), on_change: {
                let ctx = ctx.clone();
                move |v: bool| { let _ = settings::set(&ctx.db, &ctx.owner_id, news::KEY_ON, if v { "true" } else { "false" }); on.set(v); }
            } }
            button { class: "item data-row link", onclick: {
                    let ctx = ctx.clone();
                    move |_| {
                        let ctx = ctx.clone();
                        spawn(async move {
                            let found = news::look(&ctx, true).await;
                            said.set(found.is_none().then_some(text::UPDATE_NONE));
                            turn += 1;
                        });
                    }
                },
                span { class: "grow", span { class: "action-text", "{text::UPDATE_LOOK}" } if let Some(s) = said() { span { class: "muted", role: "status", "{s}" } } }
            }
            div { class: "item data-row",
                span { class: "grow", span { "{text::FAULTS}" }
                    span { class: "muted", if crashes == 0 { "{text::FAULTS_NONE}" } else { "{crashes}. {text::FAULTS_HINT}" } } }
                if crashes > 0 {
                    span { class: "confirm",
                        button { onclick: move |_| { if let Some(l) = log.peek().as_deref() { if !crate::platform::share(l) { crate::markdown::code_block::copy_to_clipboard(l); } } }, "{text::FAULTS_SHARE}" }
                        button { onclick: move |_| { if let Some(f) = &file { let _ = std::fs::remove_file(f); } log.set(None); }, "{text::FAULTS_CLEAR}" }
                    }
                }
            }
        }
    }
}
