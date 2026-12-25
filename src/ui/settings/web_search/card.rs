//! One service that is in use: how it is doing, and what can be done with it.

use std::time::Instant;

use dioxus::prelude::*;

use super::{about, strings as text};
use crate::online::tools::Hit;
use crate::online::web::engine::keys::{end_of, Door, Service, FREE};
use crate::online::web::engine::plan::{self, Setup};
use crate::online::web::engine::{state_of, test, State};
use crate::state::session::{Nav, Sheet};
use crate::state::Ctx;
use crate::ui::components::icon::{Glyph, Icon};

/// A wait in words, by its largest part.
fn wait(seconds: u64) -> String {
    match seconds {
        s if s < 90 => format!("{s} s"),
        s if s < 90 * 60 => format!("{} min", s.div_ceil(60)),
        s => format!("{} h", s.div_ceil(3600)),
    }
}

/// How a service is doing, and the class that gives it its colour.
fn standing(doors: &[Door], on: bool) -> (String, &'static str) {
    match state_of(doors) {
        None => (text::NO_KEY.into(), "off"),
        Some(_) if !on => (text::OFF.into(), "off"),
        Some(State::Ready) => (text::READY.into(), "good"),
        Some(State::Resting(s)) => (format!("{} {}", text::RESTS, wait(s)), "rests"),
        Some(State::WrongKey) => (text::WRONG.into(), "wrong"),
    }
}

/// The end of the key it is asked with, or how many there are.
fn keys_of(doors: &[Door]) -> Option<String> {
    let keys: Vec<&str> = doors.iter().map(|d| d.key.as_str()).collect();
    match keys.as_slice() {
        [] | [""] => None,
        [one] => Some(format!("{} {}", text::KEY, end_of(one))),
        all if all.iter().any(|k| k.is_empty()) => None,
        all => Some(format!("{} {}", all.len(), text::KEYS)),
    }
}

/// What a test found, in one line.
pub fn found(hits: &[Hit], seconds: f32) -> String {
    let many = if hits.len() == 1 {
        text::RESULT
    } else {
        text::RESULTS
    };
    format!(
        "{} {} {many} {} {seconds:.1} s.",
        text::WORKS,
        hits.len(),
        text::IN
    )
}

/// A button that asks once more before it takes something away.
#[component]
pub fn Drop(name: String, on_yes: EventHandler<()>) -> Element {
    let mut asked = use_signal(|| false);
    let says = if asked() {
        text::REMOVE_SURE
    } else {
        text::REMOVE
    };
    rsx! {
        button { class: if asked() { "finder-btn bad" } else { "finder-btn" }, "aria-label": "{says} {name}", onblur: move |_| asked.set(false),
            onclick: move |_| if asked() { asked.set(false); on_yes.call(()); } else { asked.set(true) }, "{says}" }
    }
}

/// How a test went.
#[component]
pub fn Told(end: Option<Result<String, String>>) -> Element {
    rsx! {
        div { role: "status",
            match end {
                Some(Ok(t)) => rsx! { p { class: "finder-told good", "{t}" } },
                Some(Err(t)) => rsx! { p { class: "finder-told bad", "{t}" } },
                None => rsx! {},
            }
        }
    }
}

#[component]
pub fn Card(
    ctx: Ctx,
    page: Nav,
    setup: Setup,
    id: String,
    first: bool,
    last: bool,
    turn: Signal<u32>,
    tick: Signal<u32>,
) -> Element {
    let (mut nav, mut turn) = (page, turn);
    // How a service is doing changes without anything on the page being changed.
    let _ = (turn(), tick());
    let mut told = use_signal(|| None::<Result<String, String>>);
    let mut busy = use_signal(|| false);
    let free = id == FREE;
    let known = Service::named(&id);
    let own = setup.plan.own.iter().find(|o| o.id == id);
    let (name, line) = match (known, own) {
        (Some(s), _) => (s.name().to_string(), about(s).0.to_string()),
        (_, Some(o)) => (o.name.clone(), o.host()),
        _ => (text::FREE_NAME.to_string(), text::FREE_ABOUT.to_string()),
    };
    let on = setup.plan.is_on(&id);
    let doors = setup.doors_of(&id);
    let missing = doors.is_empty();
    let (says, class) = standing(&doors, on);
    let key = keys_of(&doors);
    let sheet = match known {
        Some(_) => Sheet::SearchKey(id.clone()),
        None => Sheet::SearchOwn(id.clone()),
    };
    let edit = if known.is_some() {
        text::CHANGE
    } else {
        text::EDIT
    };
    let (c_on, i_on) = (ctx.clone(), id.clone());
    let (c_up, i_up) = (ctx.clone(), id.clone());
    let (c_down, i_down) = (ctx.clone(), id.clone());
    let (c_gone, i_gone) = (ctx, id);
    let keep = |done: bool| {
        if !done {
            crate::ui::toast(text::NOT_KEPT);
        }
    };
    let try_it = move |_| {
        let doors = doors.clone();
        busy.set(true);
        told.set(None);
        spawn(async move {
            let since = Instant::now();
            let end = test(&doors, text::PROBE).await;
            told.set(Some(end.map(|hits| {
                let line = found(&hits, since.elapsed().as_secs_f32());
                hits.first()
                    .map_or(line.clone(), |h| format!("{line} {} {}", text::FIRST, h.0))
            })));
            busy.set(false);
            turn += 1;
        });
    };
    rsx! {
        li { class: if on { "finder" } else { "finder off" }, "aria-label": "{name}",
            div { class: "finder-head",
                strong { "{name}" }
                if free { span { class: "finder-always", "{text::ALWAYS}" } } else {
                    if !(first && last) {
                        button { class: "icon", "aria-label": "{text::UP}: {name}", title: text::UP, disabled: first, onclick: move |_| { keep(plan::shift(&c_up, &i_up, true)); turn += 1; }, Icon { glyph: Glyph::ArrowUp } }
                        button { class: "icon", "aria-label": "{text::DOWN}: {name}", title: text::DOWN, disabled: last, onclick: move |_| { keep(plan::shift(&c_down, &i_down, false)); turn += 1; }, Icon { glyph: Glyph::ArrowDown } }
                    }
                    button { class: "finder-switch", role: "switch", "aria-checked": "{on}", "aria-label": "{text::USE} {name}", onclick: move |_| { keep(plan::switch(&c_on, &i_on, !on)); turn += 1; },
                        span { class: if on { "switch on" } else { "switch" }, i {} } }
                }
            }
            p { class: "finder-about", "{line}" }
            p { class: "finder-state {class}", i {} span { "{says}" if let Some(key) = key { em { " \u{b7} {key}" } } } }
            div { class: "finder-acts",
                if !free {
                    button { class: "finder-btn", "aria-label": "{edit}: {name}", onclick: move |_| nav.sheet.set(Some(sheet.clone())), "{edit}" }
                    Drop { name: name.clone(), on_yes: move |()| {
                        keep(match known { Some(s) => plan::set_key(&c_gone, s, "", false), None => plan::drop_own(&c_gone, &i_gone) });
                        turn += 1;
                    } }
                }
                button { class: "finder-btn", "aria-label": "{text::TEST}: {name}", disabled: busy() || missing, onclick: try_it, if busy() { i { class: "finder-spin" } "{text::TESTING}" } else { "{text::TEST}" } }
            }
            Told { end: told() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_and_keys_are_told_in_words() {
        let door = |key: &str| Door::new(Service::Tavily, key);
        let one = [door("tvly-card-test-1")];
        assert_eq!(standing(&one, true), (text::READY.to_string(), "good"));
        assert_eq!(standing(&one, false).0, text::OFF);
        assert_eq!(standing(&[], true).0, text::NO_KEY);
        assert_eq!(keys_of(&one).as_deref(), Some("key \u{2026}st-1"));
        let two = [door("tvly-card-test-1"), door("tvly-card-test-2")];
        assert_eq!(keys_of(&two).as_deref(), Some("2 keys"));
        assert_eq!(keys_of(&[door(""), door("")]), None);
        assert_eq!(
            (wait(30).as_str(), wait(6 * 3600).as_str()),
            ("30 s", "6 h")
        );
    }
}
