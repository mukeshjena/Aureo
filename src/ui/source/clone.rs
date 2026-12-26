//! Making a project from a repository on a server.

use std::path::PathBuf;

use dioxus::prelude::*;

use super::{menu::server::Account, section};
use crate::git::hub::account::{current, token};
use crate::git::hub::lab;
use crate::git::{
    self, hub,
    read::{full_address, repo_name},
    strings as text,
};
use crate::state::Ctx;
use crate::terminal::machine;
use crate::ui::components::feedback::skeleton::Skeleton;
use crate::ui::sheets::Popup;

/// Repositories shown at once.
const SHOWN: usize = 30;

/// An address git can copy from. Options and local commands in disguise are refused.
fn good_address(url: &str) -> bool {
    let known = ["https://", "http://", "ssh://", "git://", "git@"];
    known.iter().any(|k| url.starts_with(k)) && !url.contains(char::is_whitespace)
}

/// Asks for a repository and copies it into `parent`; `on_done` gets the new folder.
#[component]
pub fn ClonePopup(
    ctx: Ctx,
    parent: PathBuf,
    on_close: EventHandler<()>,
    on_done: EventHandler<PathBuf>,
) -> Element {
    let mut url = use_signal(String::new);
    let mut news = use_signal(|| None::<String>);
    let mut wrong = use_signal(|| None::<String>);
    let turn = use_signal(|| 0u32);
    let c_list = ctx.clone();
    let mine = use_resource(move || {
        let (_, ctx) = (turn(), c_list.clone());
        async move {
            let key = current(&ctx).await;
            match key.is_empty() {
                true => Ok(Vec::new()),
                false => hub::repos(&key).await,
            }
        }
    });
    let signed = {
        let _ = (turn(), mine.read());
        !token(&ctx).is_empty()
    };
    let c_go = ctx.clone();
    let start = use_callback(move |from: String| {
        let from = full_address(&from);
        if news.peek().is_some() || !good_address(&from) {
            return;
        }
        let whole = repo_name(&from);
        let name = whole
            .rsplit(['/', ':'])
            .next()
            .unwrap_or("project")
            .to_string();
        // A second copy gets its own folder.
        let free = (1..)
            .map(|n| {
                if n == 1 {
                    name.clone()
                } else {
                    format!("{name}-{n}")
                }
            })
            .find(|n| !parent.join(n).exists())
            .unwrap_or_default();
        let parent = parent.clone();
        let key = match lab::repo(&from) {
            Some(_) => lab::token(&c_go),
            None => token(&c_go),
        };
        news.set(Some(String::new()));
        wrong.set(None);
        spawn(async move {
            let (tell, mut told) = tokio::sync::mpsc::unbounded_channel::<String>();
            let work = git::clone(&parent, &from, &free, &key, move |l| {
                let _ = tell.send(l.to_string());
            });
            tokio::pin!(work);
            let end = loop {
                tokio::select! {
                    end = &mut work => break end,
                    Some(line) = told.recv() => news.set(Some(line)),
                }
            };
            news.set(None);
            match end {
                Ok(()) => on_done.call(parent.join(&free)),
                Err(e) => wrong.set(Some(e)),
            }
        });
    });
    let busy = news().is_some();
    let mut has = use_resource(|| async { machine::ready() && git::there().await });
    let missing = has() == Some(false);
    let typed = full_address(&url.read());
    let want = typed.to_lowercase();
    rsx! {
        Popup { title: text::CLONE.to_string(), form: true, on_close: move |()| on_close.call(()),
            div { class: "git",
                if missing { div { class: "git-none", section::AddGit { on_look: move |()| has.restart() } } } else {
                div { class: "rename-row fits",
                    input { r#type: "url", "aria-label": text::CLONE_HINT, placeholder: if signed { text::FIND_REPO } else { text::ADDRESS }, value: "{url}", autocapitalize: "none", spellcheck: "false", disabled: busy,
                        oninput: move |e| url.set(e.value()),
                        onkeydown: move |e| if e.key() == Key::Enter { e.prevent_default(); start.call(url.peek().clone()); } }
                    button { class: "solid", disabled: busy || !good_address(&typed), onclick: move |_| start.call(url.peek().clone()), "{text::CLONE_DO}" }
                }
                if let Some(line) = news() {
                    div { class: "git-progress", role: "status", i { class: "spin" } span { strong { "{text::CLONING}" } small { class: "muted", "{line}" } } }
                }
                if let Some(e) = wrong() { div { class: "error", role: "alert", span { "{e}" } } }
                if signed && !busy {
                    match mine.read().as_ref() {
                        None => rsx! { Skeleton { rows: 4 } },
                        Some(Err(_)) => rsx! {},
                        Some(Ok(all)) => rsx! {
                            div { class: "git-repos",
                                for r in all.iter().filter(|r| good_address(&typed) || r.name.to_lowercase().contains(&want)).take(SHOWN) {
                                    {
                                        let from = r.url.clone();
                                        rsx! {
                                            button { key: "{r.name}", class: "talk-main", onclick: move |_| start.call(from.clone()),
                                                span { "{r.name}" }
                                                small { class: "muted", if r.private { "{text::PRIVATE}" if !r.about.is_empty() { " \u{b7} " } } "{r.about}" }
                                            }
                                        }
                                    }
                                }
                            }
                        },
                    }
                }
                if !busy { Account { ctx, turn } }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{full_address, good_address};

    #[test]
    fn only_real_addresses_are_copied() {
        assert!(
            good_address("https://github.com/a/b.git") && good_address("git@github.com:a/b.git")
        );
        assert_eq!(full_address(" github.com/a/b "), "https://github.com/a/b");
        for bad in ["--upload-pack=x", "ext::sh -c x", "/etc", "https://a b", ""] {
            assert!(!good_address(bad), "{bad}");
        }
    }
}
