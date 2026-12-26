//! The side panel of a project: its name, where it is, and the way to everything around it.

use dioxus::prelude::*;

use crate::agent::engine::after::steps;
use crate::agent::run;
use crate::config::{
    care_strings as care, code_strings as text, strings, terminal_strings, work_strings as words,
};
use crate::memory;
use crate::state::session::{Page, Sheet};
use crate::state::Ctx;
use crate::storage::repos::{code, settings};
use crate::ui::chat_panels::model_panel::EffortPicker;
use crate::ui::code::compose::Command;
use crate::ui::code::desk::{auto_preview, model_label, models, Desk, KEY_AUTO_PREVIEW};
use crate::ui::code::projects::create::place;
use crate::ui::components::forms::toggle::Toggle;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::SideFrame;

/// Picture, name, a quieter word beside it, and what it does.
type Choice = (Glyph, &'static str, String, Command);

#[component]
pub fn OptionsSheet(
    ctx: Ctx,
    desk: Desk,
    id: String,
    on_command: EventHandler<Command>,
) -> Element {
    let _ = (desk.version)();
    let mut page = desk.page;
    let first = code::get(&ctx.db, &ctx.owner_id, &id);
    let mut name = use_signal(|| first.as_ref().map(|p| p.name.clone()).unwrap_or_default());
    let Some(project) = first else {
        return rsx! {};
    };
    let (_, active) = models(&ctx, &project);
    let busy = run::is_working(&desk.place());
    let model = active.as_ref().map(model_label).unwrap_or_default();
    let thinker = active;
    let on = auto_preview(&ctx);
    let (c_name, c_auto) = (ctx.clone(), ctx.clone());
    let renamed = name().trim() != project.name && !name().trim().is_empty();
    let sheet = Command::Sheet;
    let groups: [(&str, Vec<Choice>); 3] = [
        (
            words::GROUP_PROJECT,
            vec![
                (
                    Glyph::Folder,
                    words::EXPLORER,
                    String::new(),
                    Command::Files,
                ),
                (
                    Glyph::Branch,
                    crate::git::strings::SOURCE_CONTROL,
                    String::new(),
                    Command::Source,
                ),
                (
                    Glyph::Terminal,
                    terminal_strings::TERMINAL,
                    String::new(),
                    Command::Terminal,
                ),
                (Glyph::Play, text::PREVIEW, String::new(), Command::Preview),
            ],
        ),
        (
            words::GROUP_TALK,
            vec![
                (Glyph::Compose, text::NEW_TALK, String::new(), Command::New),
                (
                    Glyph::Chats,
                    text::TALKS,
                    String::new(),
                    sheet(Sheet::CodeTalks),
                ),
                (
                    Glyph::RotateLeft,
                    words::UNDO_LAST,
                    String::new(),
                    Command::Undo,
                ),
            ],
        ),
        (
            words::GROUP_MODEL,
            vec![
                (Glyph::Models, text::MODEL, model, sheet(Sheet::CodeModel)),
                (
                    Glyph::Usage,
                    words::CONTEXT,
                    String::new(),
                    sheet(Sheet::CodeContext),
                ),
                (
                    Glyph::Collapse,
                    words::CONDENSE_NOW,
                    String::new(),
                    Command::Compact,
                ),
            ],
        ),
    ];
    rsx! {
        SideFrame { page, title: project.name.clone(),
            div { class: "rename-row",
                input { "aria-label": text::PROJECT_NAME, value: "{name}", maxlength: "60", oninput: move |e| name.set(e.value()) }
                if renamed {
                    button { class: "solid", onclick: move |_| {
                        if let Some(mut p) = code::get(&c_name.db, &c_name.owner_id, &id) {
                            p.name = name.peek().trim().to_string();
                            let _ = code::update(&c_name.db, &c_name.owner_id, &p);
                            desk.changed();
                        }
                    }, "{strings::SAVE}" }
                }
            }
            p { class: "muted where", "{place(&project.root)}" }
            for (title, rows) in groups {
                div { key: "{title}", class: "side-block",
                    div { class: "sheet-title", "{title}" }
                    for (glyph, label, aside, command) in rows {
                        button { key: "{label}", class: "sheet-row", disabled: busy && matches!(command, Command::New | Command::Undo | Command::Compact),
                            onclick: move |_| { page.sheet.set(None); on_command.call(command.clone()); },
                            Icon { glyph } span { class: "grow", "{label}" } if !aside.is_empty() { small { class: "muted", "{aside}" } } }
                    }
                }
            }
            if let Some(profile) = thinker {
                div { class: "side-block", EffortPicker { ctx: ctx.clone(), profile, version: desk.version } }
            }
            ProjectMemory { ctx: ctx.clone(), id: project.id.clone() }
            OwnSteps { ctx: ctx.clone(), id: project.id.clone() }
            div { class: "side-block",
                div { class: "sheet-title", "{words::GROUP_MORE}" }
                button { class: "sheet-row", onclick: move |_| { page.sheet.set(None); page.set(Page::Market); }, Icon { glyph: Glyph::Apps } span { "{terminal_strings::MARKET}" } }
                button { class: "sheet-row", onclick: move |_| { page.sheet.set(None); page.set(Page::Connections); }, Icon { glyph: Glyph::Bolt } span { "{text::CONNECTIONS}" } }
                Toggle { label: text::AUTO_PREVIEW.to_string(), hint: text::AUTO_PREVIEW_HINT.to_string(), value: on, on_change: move |v: bool| {
                    let _ = settings::set_bool(&c_auto.db, &c_auto.owner_id, KEY_AUTO_PREVIEW, v);
                    desk.changed();
                } }
            }
        }
    }
}

/// Commands that run by themselves after changes and before the end.
#[component]
fn OwnSteps(ctx: Ctx, id: String) -> Element {
    let mut own = use_signal(|| steps::of(&ctx, &id));
    let mut kept = use_signal(|| own.peek().clone());
    let now = own.read().clone();
    rsx! {
        div { class: "side-block form own-steps",
            div { class: "sheet-title", "{care::STEPS}" }
            p { class: "muted", "{care::STEPS_HINT}" }
            input { "aria-label": care::STEP_AFTER, placeholder: care::STEP_AFTER, value: "{now.after}", maxlength: "400", autocapitalize: "none", spellcheck: "false", oninput: move |e| own.write().after = e.value() }
            input { "aria-label": care::STEP_END, placeholder: care::STEP_END, value: "{now.end}", maxlength: "400", autocapitalize: "none", spellcheck: "false", oninput: move |e| own.write().end = e.value() }
            if now != kept() {
                button { class: "solid", onclick: move |_| { let s = own.peek().clone(); steps::keep(&ctx, &id, &s); kept.set(s); }, "{strings::SAVE}" }
            }
        }
    }
}

/// What Swift remembers about this project.
#[component]
fn ProjectMemory(ctx: Ctx, id: String) -> Element {
    let mut own = use_signal(|| memory::project(&ctx, &id));
    let mut kept = use_signal(|| own.peek().clone());
    rsx! {
        div { class: "side-block form own-steps",
            div { class: "sheet-title", "{care::PROJECT_MEMORY}" }
            textarea { rows: "4", "aria-label": care::PROJECT_MEMORY, placeholder: care::PROJECT_MEMORY_HINT, value: "{own}", maxlength: "4000", oninput: move |e| own.set(e.value()) }
            if *own.read() != kept() {
                button { class: "solid", onclick: move |_| { let t = own.peek().clone(); memory::set_project(&ctx, &id, &t); kept.set(t); }, "{strings::SAVE}" }
            }
        }
    }
}
