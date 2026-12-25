//! Pilot: say what the phone should do and watch it happen.

mod answer;
mod ideas;
mod options;
mod saved;
mod talk;
mod tasks;
mod work;

use std::time::Duration;

use dioxus::prelude::*;

use crate::config::{pilot_strings as text, strings};
use crate::failover::crew;
use crate::pilot::{self, Access, Live};
use crate::state::session::{Nav, Page, Sheet};
use crate::state::Ctx;
use crate::storage::repos::profiles;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::{Area, MovingSign};
use crate::ui::layout::shell::PhoneView;
use crate::ui::layout::tabs::Tabs;
use ideas::Ideas;
use options::OptionsPanel;
use saved::Earlier;
pub use saved::RoutinesPage;
use talk::Talk;
use tasks::Tasks;
use work::{orb_class, orb_move, state_label, AskCard};

/// How often the page reads the state of the work.
const POLL: Duration = Duration::from_millis(150);
/// Looks at the permissions once in this many polls; they change outside the app.
const ACCESS_EVERY: u32 = 8;

/// Brings the end of the conversation into view, unless it is further away than `most`: then
/// someone reads what was said before.
fn follow(most: u32) {
    document::eval(&format!(
        "requestAnimationFrame(()=>{{\
         const end=document.querySelector('.pilot-end'),page=end?.closest('.page');if(!page)return;\
         const gap=end.getBoundingClientRect().bottom-page.getBoundingClientRect().bottom+28;\
         if(gap>0&&gap<{most})page.scrollBy({{top:gap,behavior:'smooth'}})}})"
    ));
}

#[component]
pub fn PilotPage(ctx: Ctx, mut view: Signal<PhoneView>, page: Nav) -> Element {
    let mut nav = page;
    let mut live = use_signal(Live::default);
    let mut access = use_signal(pilot::access);
    let mut typed = use_signal(String::new);
    // Raised when a task ended, so the list below is read again.
    let mut ended = use_signal(|| 0u32);
    use_hook(|| pilot::page(true));
    use_drop(|| pilot::page(false));
    use_future(move || async move {
        let mut round = 0u32;
        loop {
            let now = pilot::snapshot();
            if *live.peek() != now {
                let over = live.peek().running && !now.running;
                live.set(now);
                if over {
                    ended += 1;
                }
            }
            round = round.wrapping_add(1);
            if round.is_multiple_of(ACCESS_EVERY) {
                let now = pilot::access();
                if *access.peek() != now {
                    access.set(now);
                }
            }
            tokio::time::sleep(POLL).await;
        }
    });
    let now = live();
    // Read again when another model takes over or is picked, not with every word that arrives.
    let settled = (crew::changes(), (page.sheet)() == Some(Sheet::Pilot));
    let c_model = ctx.clone();
    let model = use_memo(use_reactive!(|settled| {
        let _ = settled;
        let all = profiles::list(&c_model.db, &c_model.owner_id).unwrap_or_default();
        let id = pilot::in_use(&c_model);
        let one = all.iter().find(|p| Some(&p.id) == id.as_ref());
        one.map(|p| p.called().to_string()).unwrap_or_default()
    }));
    let can: Option<Access> = access();
    let here = can.is_some();
    let ready = can.as_ref().is_some_and(|a| a.service);
    let send = {
        let ctx = ctx.clone();
        use_callback(move |words: String| {
            let words = words.trim().to_string();
            if words.is_empty() {
                return;
            }
            typed.set(String::new());
            // The keyboard would cover what happens next.
            document::eval("document.activeElement?.blur()");
            pilot::ask(&ctx, &words);
        })
    };
    let quiet = now.lines.is_empty() && now.rounds.is_empty();
    // New words come into view, as in a chat; what grows below them only when they are.
    let said = (now.rounds.len(), now.lines.len());
    use_effect(use_reactive!(|said| {
        let _ = said;
        follow(u32::MAX);
    }));
    let more = (
        now.steps.len(),
        now.queue.len(),
        now.question.is_some(),
        now.written.len(),
    );
    use_effect(use_reactive!(|more| {
        let _ = more;
        follow(260);
    }));
    let hears = can.as_ref().is_some_and(|a| a.mic);
    // A tap on the orb ends what is going on, listening too.
    let busy = now.running || now.state == pilot::State::Listening;
    let filled = !typed.read().trim().is_empty();
    rsx! {
        main { class: "main pilot",
            header { class: "header more-head",
                button { class: "icon menu-btn", "aria-label": strings::MENU, onclick: move |_| view.set(PhoneView::List), Icon { glyph: Glyph::Menu } }
                button { class: "title pilot-title", title: "{model}", "aria-label": "{text::PILOT}, {text::MODEL}: {model}", onclick: move |_| nav.sheet.set(Some(Sheet::Pilot)),
                    "{text::PILOT}" if !model.is_empty() { small { "{model}" } }
                }
                div { class: "spacer" }
                button { class: "icon", "aria-label": text::ROUTINES, title: text::ROUTINES, onclick: move |_| nav.set(Page::Routines), Icon { glyph: Glyph::Clock } }
                button { class: "icon", "aria-label": text::OPTIONS, onclick: move |_| nav.sheet.set(Some(Sheet::Pilot)), Icon { glyph: Glyph::DotsUp } }
            }
            // Pulled down it brings other ideas, as long as they are what the page shows.
            div { class: "page", "data-pull": if quiet && here { "" }, div { class: "column",
                if can.is_none() {
                    div { class: "code-hello",
                        span { class: "mark-tile", Icon { glyph: Glyph::Hand } }
                        h2 { "{text::PHONE_ONLY}" }
                        p { class: "muted", "{text::PHONE_ONLY_HINT}" }
                    }
                } else {
                    div { class: if quiet { "pilot-stage" } else { "pilot-stage talking" },
                        button { class: orb_class(now.state), "aria-label": if busy { text::STOP } else { text::TALK },
                            onclick: move |_| {
                                if busy { pilot::stop() }
                                else if hears { pilot::listen() }
                                // Android asks for it here and now.
                                else { pilot::grant("mic") }
                            },
                            MovingSign { area: Area::Pilot, how: orb_move(now.state), large: true }
                        }
                        div { class: "pilot-state", role: "status",
                            "{state_label(now.state)}"
                            if now.ears && now.state != pilot::State::Listening { span { class: "pilot-ears", title: text::LISTENING, "aria-label": text::LISTENING, Icon { glyph: Glyph::Mic } } }
                        }
                        if quiet && !now.heard.is_empty() { p { class: "pilot-heard", "{now.heard}" } }
                        if !quiet && !now.running {
                            button { class: "link-btn", onclick: move |_| pilot::forget_talk(), "{text::NEW_TALK}" }
                        }
                    }
                }
                if here && !ready {
                    div { class: "pilot-blocked center",
                        p { "{text::NEEDS_SCREEN}" }
                        button { class: "primary", onclick: move |_| nav.set(Page::Permissions), Icon { glyph: Glyph::Shield } "{text::TO_PERMISSIONS}" }
                    }
                }
                if !quiet { Talk { live: now.clone(), on_again: move |words: String| send.call(words) } }
                if let Some(q) = now.question.clone() { AskCard { key: "{q.text}", question: q } }
                if !quiet { div { class: "pilot-end" } }
                Tasks { works: now.works.clone() }
                if quiet && here {
                    Ideas { ctx: ctx.clone(), on_pick: move |words: String| send.call(words) }
                }
                if here { Earlier { ctx: ctx.clone(), news: ended(), before: (!quiet).then_some(now.began), on_again: move |words: String| send.call(words), on_keep: move |words: String| { nav.routine.set(Some(words)); nav.set(Page::Routines); } } }
            } }
            if here {
                div { class: "pilot-bar",
                    input { "aria-label": text::TYPE_IT, placeholder: if now.running { text::ADD_TO_IT } else { text::TYPE_IT }, value: "{typed}", enterkeyhint: "send",
                        oninput: move |e| typed.set(e.value()),
                        onkeydown: move |e| if e.key() == Key::Enter && !e.is_composing() { let words = typed.peek().clone(); send.call(words); } }
                    if hears && !filled && !now.ears {
                        button { class: "round-btn quiet", "aria-label": text::SPEAK_NOW, title: text::SPEAK_NOW, onclick: move |_| pilot::listen(), Icon { glyph: Glyph::Mic } }
                    }
                    if now.running && !filled {
                        button { class: "round-btn stop", "aria-label": text::STOP, onclick: move |_| pilot::stop(), Icon { glyph: Glyph::Stop } }
                    } else {
                        button { class: "round-btn send", "aria-label": strings::SEND_LABEL, disabled: !filled, onclick: move |_| { let words = typed.peek().clone(); send.call(words); }, Icon { glyph: Glyph::Send } }
                    }
                }
            }
            Tabs { page }
            if (page.sheet)() == Some(Sheet::Pilot) { OptionsPanel { ctx: ctx.clone(), page, access: can } }
        }
    }
}
