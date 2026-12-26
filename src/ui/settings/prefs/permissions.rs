//! What the app may use on this phone: what is allowed, and the way to allow it or take it back.

use std::time::Duration;

use dioxus::prelude::*;

use crate::config::{care_strings as care, pilot_strings as text};
use crate::pilot::{self, Access};
use crate::state::session::Nav;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::page_header::PageHeader;

/// How often the page looks again; the answers change in Android's settings.
const LOOK: Duration = Duration::from_millis(900);
/// From this Android version on, apps from outside a store need one more switch.
const RESTRICTED_FROM: i32 = 33;

/// Icon, name, what for, whether it is there, and its name for the phone.
type Row = (Glyph, &'static str, &'static str, bool, &'static str);

/// The rows under their headings.
fn groups(a: &Access) -> [(&'static str, Vec<Row>); 2] {
    let pilot = vec![
        (
            Glyph::Hand,
            text::NEED_SERVICE,
            if a.auto {
                text::NEED_SERVICE_AUTO
            } else {
                text::NEED_SERVICE_WHY
            },
            a.service,
            "service",
        ),
        (
            Glyph::User,
            text::NEED_CONTACTS,
            text::NEED_CONTACTS_WHY,
            a.contacts,
            "contacts",
        ),
        (
            Glyph::Call,
            text::NEED_PHONE,
            text::NEED_PHONE_WHY,
            a.phone,
            "phone",
        ),
        (
            Glyph::Gear,
            text::NEED_WRITE,
            text::NEED_WRITE_WHY,
            a.write,
            "write",
        ),
        (
            Glyph::Moon,
            text::NEED_DND,
            text::NEED_DND_WHY,
            a.dnd,
            "dnd",
        ),
        (
            Glyph::Bell,
            care::INBOX_ACCESS,
            care::INBOX_WHY,
            a.inbox,
            "inbox",
        ),
        (
            Glyph::Map,
            care::PLACE_ACCESS,
            care::PLACE_WHY,
            a.place,
            "place",
        ),
    ];
    let app = vec![
        (Glyph::Mic, text::NEED_MIC, text::NEED_MIC_WHY, a.mic, "mic"),
        (
            Glyph::Bell,
            text::NEED_NOTIFY,
            text::NEED_NOTIFY_WHY,
            a.notify,
            "notify",
        ),
        (
            Glyph::Folder,
            text::NEED_FILES,
            text::NEED_FILES_WHY,
            a.files,
            "files",
        ),
        (
            Glyph::Clock,
            text::NEED_BATTERY,
            text::NEED_BATTERY_WHY,
            a.battery,
            "battery",
        ),
    ];
    [(text::PILOT, pilot), (text::WHOLE_APP, app)]
}

/// How many are allowed, of how many.
fn tally(a: &Access) -> (usize, usize) {
    let all: Vec<Row> = groups(a).into_iter().flat_map(|g| g.1).collect();
    (all.iter().filter(|r| r.3).count(), all.len())
}

/// Where to look in Android's settings to take `what` back.
fn way_back(what: &str) -> &'static str {
    match what {
        "mic" | "contacts" | "phone" | "place" => text::BACK_RUNTIME,
        "service" => text::BACK_SERVICE,
        "battery" => text::BACK_BATTERY,
        _ => text::BACK_SWITCH,
    }
}

#[component]
pub fn PermissionsPage(page: Nav) -> Element {
    let mut page = page;
    let mut access = use_signal(pilot::access);
    // The switch was opened once, but it is still off: probably greyed out by Android.
    let mut tried = use_signal(|| false);
    use_future(move || async move {
        loop {
            tokio::time::sleep(LOOK).await;
            let now = pilot::access();
            if *access.peek() != now {
                access.set(now);
            }
        }
    });
    let now = access();
    rsx! {
        main { class: "main",
            PageHeader { title: text::PERMISSIONS.to_string(), on_back: move |()| page.back() }
            div { class: "page", div { class: "column",
                if let Some(a) = now {
                    {
                        let (on, all) = tally(&a);
                        rsx! { p { class: "muted perm-lead", role: "status", "{on} {text::OF} {all} {text::ALLOWED_COUNT}" } }
                    }
                    for (title, rows) in groups(&a) {
                        div { key: "{title}", class: "section-title", "{title}" }
                        div { class: "card-list",
                            for (glyph, name, why, on, what) in rows {
                                div { key: "{what}", class: "pilot-need",
                                    Icon { glyph }
                                    span { class: "grow", strong { "{name}" } small { class: "muted", "{why}" } }
                                    if on {
                                        button { class: "perm-on", "aria-label": "{text::TAKE_BACK} {name}", onclick: move |_| {
                                            // There is nothing to switch in Android's settings then.
                                            if what == "service" && a.auto { crate::ui::toast(text::AUTO_TOLD); return; }
                                            crate::ui::toast(way_back(what));
                                            pilot::revoke(what);
                                        }, Icon { glyph: Glyph::Check } "{text::ALLOWED}" Icon { glyph: Glyph::Chevron } }
                                    } else {
                                        button { class: "solid", "aria-label": "{text::ALLOW} {name}", onclick: move |_| {
                                            if what == "service" { tried.set(true); }
                                            pilot::grant(what);
                                        }, "{text::ALLOW}" }
                                    }
                                }
                            }
                        }
                        if title == text::PILOT && !a.auto {
                            p { class: "muted small perm-note", "{text::SERVICE_PAYS}" }
                            pre { class: "small perm-note perm-command", "{text::SERVICE_COMMAND}" }
                        }
                        if title == text::PILOT && !a.service {
                            p { class: "muted small perm-note", "{text::SERVICE_STEPS}" }
                            if tried() && a.sdk >= RESTRICTED_FROM {
                                div { class: "pilot-blocked",
                                    p { "{text::BLOCKED}" }
                                    button { class: "outline", onclick: move |_| pilot::grant("restricted"), Icon { glyph: Glyph::Shield } "{text::OPEN_INFO}" }
                                }
                            }
                        }
                    }
                    p { class: "muted small perm-note", "{text::PERMISSIONS_HINT}" }
                    button { class: "outline wide", onclick: move |_| pilot::grant("info"), Icon { glyph: Glyph::Gear } "{text::ALL_IN_ANDROID}" }
                } else {
                    p { class: "muted", "{text::PERMISSIONS_PHONE}" }
                }
            } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_allowed_is_counted() {
        let a = Access {
            mic: true,
            files: true,
            ..Access::default()
        };
        assert_eq!(tally(&a), (2, 11));
        let names: Vec<&str> = groups(&a)
            .iter()
            .flat_map(|g| g.1.iter().map(|r| r.4))
            .collect();
        for n in &names {
            assert!(!way_back(n).is_empty());
            assert_eq!(names.iter().filter(|m| *m == n).count(), 1, "{n}");
        }
    }
}
