//! Signing in to GitHub: in the browser, or with a token.

use dioxus::prelude::*;

use crate::git::hub::browser::{self, Stage};
use crate::git::hub::{self, account, who};
use crate::git::strings as text;
use crate::state::Ctx;
use crate::ui::components::forms::secret::SecretField;
use crate::ui::source::work::{back::settle, SIGNED};

/// No token of GitHub is shorter.
const SHORTEST: usize = 20;

/// The way in, or how far it is.
#[component]
pub fn Enter(ctx: Ctx, turn: Signal<u32>) -> Element {
    let stage = browser::STAGE();
    let mut by_token = use_signal(|| false);
    let wait = |line: &str| {
        rsx! {
            div { class: "git-progress", role: "status",
                i { class: "spin" }
                span { "{line}" }
                button { class: "link-btn quiet", onclick: move |_| browser::stop(), "{text::SIGN_IN_STOP}" }
            }
        }
    };
    match stage {
        Stage::Adding => wait(text::ADDING_GH),
        Stage::Asking => wait(text::ASKING_CODE),
        Stage::Taking => wait(text::TAKING),
        Stage::Code { code, page } => {
            let (c_code, c_page) = (code.clone(), page.clone());
            rsx! {
                div { class: "git-code", role: "status",
                    small { class: "muted", "{text::YOUR_CODE}" }
                    strong { "{code}" }
                    p { class: "muted", "{text::CODE_STEPS}" }
                    button { class: "link-btn", disabled: page.is_empty(), onclick: move |_| show(&c_page, &c_code), "{text::OPEN_HUB}" }
                    button { class: "link-btn quiet", onclick: move |_| browser::stop(), "{text::SIGN_IN_STOP}" }
                }
            }
        }
        Stage::Idle | Stage::Done(_) | Stage::Failed(_) => {
            let c_begin = ctx.clone();
            rsx! {
                div { class: "git-enter",
                    p { class: "muted", "{text::HUB_HINT}" }
                    if let Stage::Failed(e) = stage { div { class: "error", role: "alert", span { "{e}" } } }
                    button { class: "link-btn", onclick: move |_| browser::begin(&c_begin), "{text::SIGN_IN}" }
                    if by_token() {
                        ByToken { ctx, turn }
                    } else {
                        button { class: "link-btn quiet", onclick: move |_| by_token.set(true), "{text::WITH_TOKEN}" }
                    }
                }
            }
        }
    }
}

/// Copies the code and opens the page it belongs to.
fn show(page: &str, code: &str) {
    if cfg!(target_os = "android") {
        crate::platform::open_with_code(page, code, text::PASTE_CODE);
    } else {
        crate::markdown::code_block::copy_to_clipboard(code);
        crate::ui::open_outside(page);
    }
}

/// Follows a sign-in for the whole app, so it goes on whichever page is open.
pub fn use_sign_in() {
    use_future(|| async {
        let mut news = browser::news();
        loop {
            let now = news.borrow_and_update().clone();
            let before = browser::STAGE.peek().clone();
            if now != before {
                match (&now, &before) {
                    // On the phone the sign-in opens it by itself, also behind another app.
                    (Stage::Code { code, page }, _)
                        if !page.is_empty() && !cfg!(target_os = "android") =>
                    {
                        show(page, code);
                    }
                    (Stage::Done(login), _) => {
                        *SIGNED.write() += 1;
                        crate::ui::toast(&format!("{} {login}", text::CONNECTED_AS));
                        #[cfg(feature = "desktop")]
                        dioxus::desktop::window().set_focus();
                    }
                    _ => {}
                }
                *browser::STAGE.write() = now;
            }
            if news.changed().await.is_err() {
                return;
            }
        }
    });
}

#[component]
fn ByToken(ctx: Ctx, turn: Signal<u32>) -> Element {
    let mut typed = use_signal(String::new);
    let mut wrong = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let connect = move |e: FormEvent| {
        e.prevent_default();
        // Enter in the field asks for the same as the button.
        if busy() || typed.peek().trim().len() < SHORTEST {
            return;
        }
        let (ctx, key) = (ctx.clone(), typed.peek().trim().to_string());
        busy.set(true);
        wrong.set(None);
        spawn(async move {
            match hub::me(&key).await {
                Ok(me) => match account::sign_in(&ctx, &key, &me.login) {
                    Ok(()) => {
                        who::remember(&ctx, &key, &me);
                        settle(&ctx);
                        typed.set(String::new());
                        turn += 1;
                        *SIGNED.write() += 1;
                    }
                    Err(e) => wrong.set(Some(e)),
                },
                Err(e) => wrong.set(Some(e)),
            }
            busy.set(false);
        });
    };
    rsx! {
        p { class: "muted", "{text::TOKEN_HINT}" }
        form { class: "rename-row fits", onsubmit: connect,
            SecretField { label: text::TOKEN, value: typed }
            button { class: "solid", r#type: "submit", disabled: busy() || typed.read().trim().len() < SHORTEST, if busy() { "{text::WORKING}" } else { "{text::CONNECT}" } }
        }
        if let Some(e) = wrong() { div { class: "error", role: "alert", span { "{e}" } } }
        button { class: "link-btn", onclick: move |_| crate::ui::open_outside(text::HUB_LINK_URL), "{text::HUB_LINK}" }
    }
}
