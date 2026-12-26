//! The GitHub account, publishing a project, and the address of its server.

use dioxus::prelude::*;

use crate::git::hub::account::{self, token};
use crate::git::read::{full_address, repo_name, Status};
use crate::git::{hub, hub::lab, hub::who, strings as text};
use crate::state::Ctx;
use crate::ui::components::forms::toggle::Toggle;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::source::work::{Git, Order, SIGNED};

use super::enter::Enter;
use crate::ui::components::forms::secret::SecretField;

/// The account behind the saved sign-in, or the way to one. `turn` is raised on changes.
#[component]
pub fn Account(ctx: Ctx, turn: Signal<u32>) -> Element {
    let c_who = ctx.clone();
    let who = use_resource(move || {
        let _ = (turn(), SIGNED());
        let ctx = c_who.clone();
        async move {
            let key = account::current(&ctx).await;
            if key.is_empty() {
                return None;
            }
            Some(match hub::me(&key).await {
                Ok(me) => {
                    who::remember(&ctx, &key, &me);
                    Ok(me.login)
                }
                // Without a connection the name from last time is as good.
                Err(e) if e != text::BAD_TOKEN => who::known(&ctx, &key).map(|m| m.login).ok_or(e),
                Err(e) => Err(e),
            })
        }
    });
    let has = {
        // The computer's own sign-in is known only after the look above.
        let _ = (SIGNED(), who.read());
        !token(&ctx).is_empty()
    };
    // One that is no longer accepted can be replaced right here.
    let refused = matches!(who.read().as_ref(), Some(Some(Err(e))) if e == text::BAD_TOKEN);
    let c_out = ctx.clone();
    rsx! {
        if has {
            div { class: "git-account",
                span { class: "tile", Icon { glyph: Glyph::User } }
                span { class: "git-text",
                    match who.read().as_ref() {
                        Some(Some(Ok(name))) => rsx! { small { class: "muted", "{text::CONNECTED_AS}" } strong { "{name}" } },
                        Some(Some(Err(e))) => rsx! { strong { "{text::HUB}" } small { class: "muted", "{e}" } },
                        _ => rsx! { strong { "{text::HUB}" } small { class: "muted", "{text::WORKING}" } },
                    }
                }
                button { class: "outline", onclick: move |_| { account::sign_out(&c_out); turn += 1; }, "{text::DISCONNECT}" }
            }
        }
        if !has || refused {
            Enter { ctx, turn }
        }
    }
}

/// The token for GitLab.
#[component]
pub fn Lab(ctx: Ctx, turn: Signal<u32>) -> Element {
    let mut typed = use_signal(String::new);
    let _ = turn();
    let has = !lab::token(&ctx).is_empty();
    let c_out = ctx.clone();
    rsx! {
        if has {
            div { class: "git-account",
                span { class: "tile", Icon { glyph: Glyph::User } }
                span { class: "git-text", small { class: "muted", "{text::CONNECTED}" } strong { "GitLab" } }
                button { class: "outline", onclick: move |_| { lab::keep(&c_out, ""); turn += 1; }, "{text::DISCONNECT}" }
            }
        } else {
            p { class: "muted git-pad", "{text::LAB_HINT}" }
            div { class: "rename-row",
                SecretField { label: text::LAB_TOKEN, value: typed }
                button { class: "solid", disabled: !typed.read().trim().starts_with(lab::PREFIX), onclick: move |_| {
                    if !lab::keep(&ctx, &typed.peek()) { crate::ui::toast(text::FAILED); }
                    typed.set(String::new());
                    turn += 1;
                    *SIGNED.write() += 1;
                }, "{text::CONNECT}" }
            }
            button { class: "link-btn", onclick: move |_| crate::ui::open_outside("https://gitlab.com/-/user_settings/personal_access_tokens"), "{text::LAB_LINK}" }
        }
    }
}

#[component]
pub fn Server(ctx: Ctx, git: Git, status: Status, name: String) -> Element {
    let turn = use_signal(|| 0u32);
    let mut title = use_signal(|| hub::hub_name(&name));
    let mut private = use_signal(|| true);
    let mut url = use_signal(|| (git.remote)().unwrap_or_default());
    let _ = (turn(), SIGNED());
    let signed = !token(&ctx).is_empty();
    let remote = (git.remote)();
    let busy = (git.busy)();
    let same = remote.as_deref() == Some(url.read().trim());
    rsx! {
        if remote.as_deref().and_then(lab::repo).is_some() { Lab { ctx, turn } } else { Account { ctx, turn } }
        if remote.is_none() && signed {
            div { class: "sheet-title", "{text::PUBLISH}" }
            p { class: "muted git-pad", "{text::PUBLISH_HINT}" }
            input { "aria-label": text::REPO_NAME, value: "{title}", autocapitalize: "none", spellcheck: "false", oninput: move |e| title.set(e.value()) }
            Toggle { label: text::PRIVATE.to_string(), hint: text::PRIVATE_HINT.to_string(), value: private(), on_change: move |v| private.set(v) }
            button { class: "primary", disabled: busy || status.fresh || hub::hub_name(&title.read()).is_empty(), onclick: move |_| git.order.call(Order::Publish(hub::hub_name(&title.peek()), private())), "{text::PUBLISH}" }
            if status.fresh { p { class: "muted git-pad", "{text::NO_COMMITS}" } }
        }
        div { class: "sheet-title", if let Some(u) = &remote { "{repo_name(u)}" } else { "{text::OR_ADDRESS}" } }
        div { class: "rename-row",
            input { r#type: "url", "aria-label": text::ADDRESS, placeholder: text::ADDRESS, value: "{url}", autocapitalize: "none", spellcheck: "false", oninput: move |e| url.set(e.value()) }
            button { class: "solid", disabled: busy || same || url.read().trim().is_empty(), onclick: move |_| git.order.call(Order::Address(full_address(&url.peek()))), "{text::SAVE}" }
        }
    }
}
