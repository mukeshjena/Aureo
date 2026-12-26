//! Writing one routine: its name, what to do, and when it runs by itself.

use dioxus::prelude::*;

use crate::config::{care_strings as care, pilot_strings as text};
use crate::pilot;
use crate::state::{now_secs, Ctx};
use crate::storage::repos::routines::{self as store, Routine};
use crate::ui::components::forms::dropdown::{Choice, Dropdown};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::Popup;

/// What the form holds. No id while it is new.
#[derive(Clone, PartialEq)]
pub struct Draft {
    id: Option<String>,
    created_at: i64,
    name: String,
    request: String,
    time: String,
    days: u8,
    on: bool,
    cue: String,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            id: None,
            created_at: 0,
            name: String::new(),
            request: String::new(),
            time: String::new(),
            days: store::EVERY_DAY,
            on: true,
            cue: String::new(),
        }
    }
}

impl Draft {
    pub fn of(request: String) -> Self {
        Self {
            request,
            ..Self::default()
        }
    }

    /// One of the ideas shown while there is none.
    pub fn idea((name, time, request): (&str, &str, &str)) -> Self {
        Self {
            name: name.into(),
            time: time.into(),
            request: request.into(),
            ..Self::default()
        }
    }

    pub fn from(r: &Routine) -> Self {
        Self {
            id: Some(r.id.clone()),
            created_at: r.created_at,
            name: r.name.clone(),
            request: r.request.clone(),
            time: r.at.map(store::clock).unwrap_or_default(),
            days: r.days,
            on: r.on,
            cue: r.cue.clone(),
        }
    }

    /// The routine to store; `None` while something is missing.
    fn routine(&self, now: i64) -> Option<Routine> {
        let (name, request) = (self.name.trim(), self.request.trim());
        let at = store::minutes(&self.time);
        if name.is_empty() || request.is_empty() || (at.is_some() && self.days == 0) {
            return None;
        }
        // A new time is a wish to have it run again.
        Some(Routine {
            id: self
                .id
                .clone()
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            name: name.to_string(),
            request: request.to_string(),
            at,
            days: self.days,
            on: self.on,
            cue: self.cue.clone(),
            created_at: if self.id.is_some() {
                self.created_at
            } else {
                now
            },
        })
    }
}

/// The names of the cues that need to know where the phone is.
const HERE: [(&str, &str); 4] = [
    ("place+:", care::CUE_ARRIVE),
    ("place-:", care::CUE_LEAVE),
    ("wifi+:", care::CUE_WIFI),
    ("wifi-:", care::CUE_WIFI_GONE),
];

/// What a cue is called, for lists.
pub fn cue_name(cue: &str) -> String {
    let named = |p: &str, label: &str| {
        let rest = cue.strip_prefix(p)?;
        Some(match p.starts_with("wifi") {
            true => format!("{label}: {rest}"),
            false => label.to_string(),
        })
    };
    HERE.iter()
        .find_map(|(p, label)| named(p, label))
        .unwrap_or_else(|| {
            match cue {
                "charging" => care::CUE_CHARGING,
                "unplugged" => care::CUE_UNPLUGGED,
                "battery" => care::CUE_BATTERY,
                "headphones" => care::CUE_HEADPHONES,
                _ => care::CUE_TIME,
            }
            .to_string()
        })
}

fn kind_of(d: &Draft) -> &str {
    match d.cue.is_empty() {
        true => "time",
        false => &d.cue,
    }
}

fn kinds(d: &Draft) -> Vec<Choice> {
    let one = |id: &str, name: String| (id.to_string(), name, String::new());
    let mut all = vec![one("time", care::CUE_TIME.into())];
    all.extend(store::CUES.iter().map(|c| one(c, cue_name(c))));
    // The chosen place or network stays in the list, next to choosing the one here.
    if d.cue.contains(':') {
        all.push(one(&d.cue, cue_name(&d.cue)));
    }
    let here = HERE.iter().map(|(p, label)| {
        (
            p.to_string(),
            format!("{label} ({})", care::HERE),
            String::new(),
        )
    });
    all.extend(here);
    all
}

/// Takes a choice; for "here" the phone is asked where it is.
fn pick(draft: Signal<Option<Draft>>, kind: String) {
    let put = move |mut draft: Signal<Option<Draft>>, cue: String| {
        if let Some(d) = draft.write().as_mut() {
            d.cue = cue;
            d.on = true;
        }
    };
    if !kind.ends_with(':') {
        return put(draft, if kind == "time" { String::new() } else { kind });
    }
    if pilot::access().is_some_and(|a| !a.place) {
        crate::ui::toast(care::PLACE_FIRST);
        pilot::grant("place");
        return;
    }
    crate::ui::toast(care::LOOKING_HERE);
    spawn(async move {
        let found = tokio::task::spawn_blocking(pilot::here).await;
        let found = found.unwrap_or_else(|e| Err(e.to_string()));
        let cue = match (found, kind.starts_with("wifi")) {
            (
                Ok(pilot::Here {
                    wifi: Some(name), ..
                }),
                true,
            ) => Some(format!("{kind}{name}")),
            (
                Ok(pilot::Here {
                    at: Some((lat, lng)),
                    ..
                }),
                false,
            ) => Some(format!("{kind}{lat:.5},{lng:.5}")),
            _ => None,
        };
        match cue {
            Some(cue) => put(draft, cue),
            None => crate::ui::toast(care::NOT_HERE),
        }
    });
}

/// The popup that writes one. It stands beside the page, not in it: the page scrolls and
/// would cut it off.
#[component]
pub fn RoutineForm(
    ctx: Ctx,
    mut draft: Signal<Option<Draft>>,
    on_saved: EventHandler<()>,
    on_delete: EventHandler<String>,
) -> Element {
    let Some(d) = draft() else {
        return rsx! {};
    };
    let save = move |_| {
        let Some(routine) = draft.peek().as_ref().and_then(|d| d.routine(now_secs())) else {
            return;
        };
        if routine.alone() {
            crate::platform::ask_notify_permission();
        }
        match store::save(&ctx.db, &ctx.owner_id, &routine) {
            Ok(()) => {
                draft.set(None);
                on_saved.call(());
                pilot::schedule(&ctx);
            }
            Err(_) => crate::ui::toast(text::NOT_SAVED),
        }
    };
    let timed = d.cue.is_empty() && store::minutes(&d.time).is_some();
    rsx! {
        Popup { title: if d.id.is_some() { text::EDIT_ROUTINE } else { text::NEW_ROUTINE }, form: true, on_close: move |()| draft.set(None),
            div { class: "pilot-form",
                input { class: "field", "aria-label": text::ROUTINE_NAME, placeholder: text::ROUTINE_NAME, value: "{d.name}", maxlength: "60",
                    oninput: move |e| { if let Some(d) = draft.write().as_mut() { d.name = e.value(); } } }
                textarea { class: "field", "aria-label": text::ROUTINE_WHAT, placeholder: text::ROUTINE_WHAT, value: "{d.request}", rows: "3",
                    oninput: move |e| { if let Some(d) = draft.write().as_mut() { d.request = e.value(); } } }
                div { class: "pick-line",
                    span { "{care::STARTS}" }
                    Dropdown { label: care::STARTS, value: kind_of(&d).to_string(), choices: kinds(&d), on_pick: move |k: String| pick(draft, k) }
                }
                if !d.cue.is_empty() { p { class: "muted pilot-hint", "{care::CUE_NOTE}" } }
                if d.cue.is_empty() { label { span { "{text::ROUTINE_TIME}" }
                    input { class: "field", r#type: "time", value: "{d.time}", oninput: move |e| { if let Some(d) = draft.write().as_mut() { d.time = e.value(); d.on = true; } } }
                } }
                if timed {
                    div { class: "pilot-days", role: "group", "aria-label": text::ROUTINE_DAYS,
                        for (i, day) in text::DAYS.iter().enumerate() {
                            {
                                let bit = 1u8 << i;
                                let first = &day[..1];
                                rsx! {
                                    button { key: "{day}", class: if d.days & bit == 0 { "day" } else { "day on" }, "aria-label": "{day}", "aria-pressed": "{d.days & bit != 0}",
                                        onclick: move |_| { if let Some(d) = draft.write().as_mut() { d.days ^= bit; } }, "{first}" }
                                }
                            }
                        }
                    }
                }
                button { class: "primary", disabled: d.routine(0).is_none(), onclick: save, "{text::SAVE}" }
                if let Some(id) = d.id.clone() {
                    button { class: "outline", onclick: move |_| { draft.set(None); on_delete.call(id.clone()); }, Icon { glyph: Glyph::Trash } "{text::DELETE}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_routine_needs_a_name_a_request_and_a_day() {
        let mut d = Draft::of("  play music ".into());
        assert!(d.routine(5).is_none());
        d.name = " Evening ".into();
        d.time = "21:30".into();
        let r = d.routine(5).expect("routine");
        assert_eq!(
            (r.name.as_str(), r.request.as_str(), r.at, r.created_at),
            ("Evening", "play music", Some(1290), 5)
        );
        assert_eq!((r.days, r.on), (store::EVERY_DAY, true));
        let again = Draft::from(&r).routine(9).expect("same");
        assert_eq!(again, r);
        d.days = 0;
        assert!(d.routine(5).is_none());
        // Without a time the days do not matter.
        d.time = String::new();
        assert!(d.routine(5).is_some());
    }
}
