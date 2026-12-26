//! What GitHub has for a repository: the builds and what they made, the issues and the pull
//! requests, each with the way to have it done by the coding agent.

use std::path::PathBuf;

use dioxus::prelude::*;

use super::work::{folder_of, Git, Order, SIGNED};
use crate::agent::run;
use crate::git::hub::account::current;
use crate::git::hub::actions::{self, Made, Run, State};
use crate::git::hub::desk::{self, Item};
use crate::git::hub::hub_repo;
use crate::git::read::Status;
use crate::git::strings as text;
use crate::markdown::Markdown;
use crate::state::session::{Nav, Page};
use crate::state::Ctx;
use crate::ui::code::session::entry::DiffView;
use crate::ui::components::feedback::skeleton::Skeleton;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::Popup;

/// How often runs that are going on are looked at again.
const AGAIN: std::time::Duration = std::time::Duration::from_secs(12);

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Builds,
    Issues,
    Pulls,
}

/// Whose repository on GitHub this is about, and the project the agent works in.
#[derive(Clone, PartialEq)]
struct Whose {
    repo: String,
    project: Option<String>,
}

/// Gives the coding agent a request and opens its conversation.
fn hand_over(ctx: &Ctx, mut page: Nav, project: &str, words: &str) {
    run::send(ctx, project, words);
    page.sheet.set(None);
    page.project.set(Some(project.to_string()));
    page.set(Page::Code);
    crate::ui::toast(text::GIVEN_TO_SWIFT);
}

#[component]
pub fn OnHub(
    ctx: Ctx,
    git: Git,
    status: Status,
    page: Nav,
    project: Option<String>,
    root: String,
) -> Element {
    let mut open = use_signal(|| false);
    let mut tab = use_signal(|| Tab::Builds);
    let Some(repo) = (git.remote)().as_deref().and_then(hub_repo) else {
        return rsx! {};
    };
    let whose = Whose { repo, project };
    let tabs = [
        (Tab::Builds, text::ACTIONS),
        (Tab::Issues, text::ISSUES),
        (Tab::Pulls, text::PULLS),
    ];
    rsx! {
        button { class: "repo-on", onclick: move |_| open.set(true),
            Icon { glyph: Glyph::Bolt } strong { "{text::ON_HUB}" } small { "{text::ACTIONS}, {text::ISSUES}, {text::PULLS}" } Icon { glyph: Glyph::Chevron } }
        if open() {
            Popup { title: text::ON_HUB.to_string(), wide: true, on_close: move |()| open.set(false),
                div { class: "folder-chips", role: "tablist",
                    for (t, label) in tabs { button { key: "{label}", class: "chip", role: "tab", "aria-selected": tab() == t, onclick: move |_| tab.set(t), "{label}" } }
                }
                div { class: "hub-list",
                    match tab() {
                        Tab::Builds => rsx! { Builds { ctx, git, status, page, whose, root } },
                        Tab::Issues => rsx! { Items { ctx, page, whose, pulls: false } },
                        Tab::Pulls => rsx! { Items { ctx, page, whose, pulls: true } },
                    }
                }
            }
        }
    }
}

#[component]
fn Builds(ctx: Ctx, git: Git, status: Status, page: Nav, whose: Whose, root: String) -> Element {
    let mut turn = use_signal(|| 0u32);
    let (c_list, repo) = (ctx.clone(), whose.repo.clone());
    let list = use_resource(move || {
        let _ = (turn(), (git.far)(), SIGNED());
        let (ctx, repo) = (c_list.clone(), repo.clone());
        async move {
            let key = current(&ctx).await;
            match key.is_empty() {
                true => Err(text::SIGN_IN_FIRST.to_string()),
                false => actions::runs(&key, &repo).await,
            }
        }
    });
    use_future(move || async move {
        loop {
            tokio::time::sleep(AGAIN).await;
            let going =
                matches!(&*list.peek(), Some(Ok(l)) if l.iter().any(|r| r.state == State::Going));
            if going {
                turn += 1;
            }
        }
    });
    let can = folder_of(&root).and_then(|d| actions::kit(&d)).is_some();
    let now = list.read().clone();
    rsx! {
        if can {
            div { class: "hub-build",
                button { class: "solid", disabled: (git.busy)() || status.detached || status.fresh, onclick: move |_| git.order.call(Order::Cloud), Icon { glyph: Glyph::Cloud } "{text::BUILD_APK}" }
                small { class: "muted", "{text::BUILD_HINT}" }
            }
            if let Some(e) = (git.why)() { div { class: "error", role: "alert", span { "{e}" } } }
        }
        match now {
            None => rsx! { Skeleton { rows: 5 } },
            Some(Err(e)) => rsx! { p { class: "muted center", "{e}" } },
            Some(Ok(l)) if l.is_empty() => rsx! { p { class: "muted center", "{text::ACTIONS_NONE}" } },
            Some(Ok(l)) => rsx! { for r in l { OneRun { key: "{r.id}", ctx: ctx.clone(), page, whose: whose.clone(), r, on_change: move |()| turn += 1 } } },
        }
    }
}

#[component]
fn OneRun(ctx: Ctx, page: Nav, whose: Whose, r: Run, on_change: EventHandler<()>) -> Element {
    let mut busy = use_signal(|| false);
    let (class, glyph) = match r.state {
        State::Going => ("hub-mark going", Glyph::Rotate),
        State::Good => ("hub-mark good", Glyph::Check),
        State::Bad => ("hub-mark bad", Glyph::Close),
        State::Quiet => ("hub-mark", Glyph::Stop),
    };
    let (id, url, name) = (
        r.id,
        r.url.clone(),
        format!("{}: {} ({url})", r.name, r.title, url = r.url),
    );
    let (c_fix, c_again, c_get) = (ctx.clone(), ctx.clone(), ctx);
    let (w_fix, w_again, w_get) = (whose.clone(), whose.repo.clone(), whose.repo.clone());
    rsx! {
        article { class: "hub-row",
            button { class: "hub-main", onclick: move |_| crate::ui::open_outside(&url),
                span { class, Icon { glyph } }
                span { class: "grow", strong { "{r.title}" } small { class: "muted", "{r.name} \u{b7} {r.branch}" } } }
            if r.state == State::Bad {
                div { class: "hub-acts",
                    if let Some(project) = w_fix.project.clone() {
                        button { class: "solid", disabled: busy(), onclick: move |_| {
                            let (ctx, repo, project, name) = (c_fix.clone(), w_fix.repo.clone(), project.clone(), name.clone());
                            busy.set(true);
                            spawn(async move {
                                let key = current(&ctx).await;
                                match actions::why(&key, &repo, id).await {
                                    Ok(why) => hand_over(&ctx, page, &project, &format!("{} {name}\n\n```text\n{why}\n```", text::DO_FIX)),
                                    Err(e) => crate::ui::toast(&e),
                                }
                                busy.set(false);
                            });
                        }, "{text::FIX_RUN}" }
                    }
                    button { class: "outline", disabled: busy(), onclick: move |_| {
                        let (ctx, repo) = (c_again.clone(), w_again.clone());
                        busy.set(true);
                        spawn(async move {
                            let key = current(&ctx).await;
                            match actions::again(&key, &repo, id).await {
                                Ok(()) => { crate::ui::toast(text::RUNS_AGAIN); on_change.call(()); }
                                Err(e) => crate::ui::toast(&e),
                            }
                            busy.set(false);
                        });
                    }, "{text::RUN_AGAIN}" }
                }
            }
            if r.state == State::Good {
                div { class: "hub-acts",
                    button { class: "outline", disabled: busy(), onclick: move |_| {
                        let (ctx, repo) = (c_get.clone(), w_get.clone());
                        busy.set(true);
                        spawn(async move {
                            let end = get(&ctx, &repo, id).await;
                            if let Err(e) = end { crate::ui::toast(&e); }
                            busy.set(false);
                        });
                    }, Icon { glyph: Glyph::Download } if busy() { "{text::GETTING}" } else { "{text::GET_FILES}" } }
                }
            }
        }
    }
}

/// Fetches what a run made. An app is opened at once, which asks to install it; anything else
/// goes to the downloads.
async fn get(ctx: &Ctx, repo: &str, id: u64) -> Result<(), String> {
    let key = current(ctx).await;
    let all: Vec<Made> = actions::made(&key, repo, id).await?;
    if all.is_empty() {
        return Err(text::NO_FILES_MADE.into());
    }
    let to: PathBuf = ctx.platform.data_dir().map_err(|e| e.to_string())?;
    let to = to.join("fetched").join(id.to_string());
    let mut files = Vec::new();
    for m in all.iter().take(4) {
        files.extend(actions::fetch(&key, repo, m, &to).await?);
    }
    let work = tokio::task::spawn_blocking(move || {
        const APP: &str = "application/vnd.android.package-archive";
        let app = |f: &PathBuf| f.extension().is_some_and(|e| e == "apk");
        let mut end = Ok(());
        for f in files.iter().take(20) {
            let mime = if app(f) {
                APP
            } else {
                "application/octet-stream"
            };
            end = end.and(crate::platform::keep_file(f, mime));
        }
        if let Some(f) = files.iter().find(|f| app(f)) {
            end = crate::platform::open_file(f, APP);
        }
        let _ = std::fs::remove_dir_all(&to);
        end
    });
    work.await.map_err(|e| e.to_string())??;
    crate::ui::toast(crate::config::strings::SAVED);
    Ok(())
}

#[component]
fn Items(ctx: Ctx, page: Nav, whose: Whose, pulls: bool) -> Element {
    let mut turn = use_signal(|| 0u32);
    let (c_list, repo) = (ctx.clone(), whose.repo.clone());
    let list = use_resource(use_reactive((&pulls,), move |(pulls,)| {
        let _ = (turn(), SIGNED());
        let (ctx, repo) = (c_list.clone(), repo.clone());
        async move {
            let key = current(&ctx).await;
            match (key.is_empty(), pulls) {
                (true, _) => Err(text::SIGN_IN_FIRST.to_string()),
                (_, true) => desk::pulls(&key, &repo).await,
                (_, false) => desk::issues(&key, &repo).await,
            }
        }
    }));
    let none = if pulls {
        text::PULLS_NONE
    } else {
        text::ISSUES_NONE
    };
    let now = list.read().clone();
    rsx! {
        match now {
            None => rsx! { Skeleton { rows: 5 } },
            Some(Err(e)) => rsx! { p { class: "muted center", "{e}" } },
            Some(Ok(l)) if l.is_empty() => rsx! { p { class: "muted center", "{none}" } },
            Some(Ok(l)) => rsx! { for item in l { OneItem { key: "{item.number}", ctx: ctx.clone(), page, whose: whose.clone(), item, on_change: move |()| turn += 1 } } },
        }
    }
}

#[component]
fn OneItem(ctx: Ctx, page: Nav, whose: Whose, item: Item, on_change: EventHandler<()>) -> Element {
    let mut open = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut sure = use_signal(|| false);
    let mut answer = use_signal(String::new);
    let mut diff = use_signal(|| None::<Vec<(String, String)>>);
    let pull = item.branch.clone();
    let under = match &pull {
        Some((b, draft)) => format!(
            "#{} \u{b7} {} \u{b7} {b}{}",
            item.number,
            item.by,
            if *draft {
                format!(" \u{b7} {}", text::DRAFT)
            } else {
                String::new()
            }
        ),
        None => format!(
            "#{} \u{b7} {} {}",
            item.number,
            item.by,
            item.labels.join(", ")
        ),
    };
    let (number, repo) = (item.number, whose.repo.clone());
    let (c_hand, c_merge, c_say, c_see) = (ctx.clone(), ctx.clone(), ctx.clone(), ctx);
    let (r_hand, r_merge, r_say, r_see) = (repo.clone(), repo.clone(), repo.clone(), repo);
    let (whole, url) = (item.clone(), item.url.clone());
    let is_pull = pull.is_some();
    rsx! {
        article { class: "hub-row",
            button { class: "hub-main", "aria-expanded": "{open()}", onclick: move |_| open.toggle(),
                span { class: "hub-mark", Icon { glyph: if is_pull { Glyph::Fork } else { Glyph::Info } } }
                span { class: "grow", strong { dir: "auto", "{item.title}" } small { class: "muted", "{under}" } } }
            if open() {
                if !item.words.trim().is_empty() { div { class: "hub-words", Markdown { text: item.words.clone() } } }
                if let Some(files) = diff() {
                    for (name, patch) in files { details { key: "{name}", class: "hub-file", summary { "{name}" } DiffView { diff: patch } } }
                }
                div { class: "hub-acts",
                    if let Some(project) = whose.project.clone() {
                        button { class: "solid", disabled: busy(), onclick: move |_| {
                            let (ctx, repo, project, whole) = (c_hand.clone(), r_hand.clone(), project.clone(), whole.clone());
                            busy.set(true);
                            spawn(async move {
                                let key = current(&ctx).await;
                                let words = if is_pull {
                                    desk::files(&key, &repo, number).await.map(|f| desk::review(&whole, &f))
                                } else if whole.comments > 0 {
                                    desk::talk(&key, &repo, number).await.map(|t| desk::task(&whole, &t))
                                } else {
                                    Ok(desk::task(&whole, ""))
                                };
                                match words {
                                    Ok(w) => hand_over(&ctx, page, &project, &w),
                                    Err(e) => crate::ui::toast(&e),
                                }
                                busy.set(false);
                            });
                        }, if is_pull { "{text::READ_BY_SWIFT}" } else { "{text::TO_SWIFT}" } }
                    }
                    if is_pull && diff.read().is_none() {
                        button { class: "outline", disabled: busy(), onclick: move |_| {
                            let (ctx, repo) = (c_see.clone(), r_see.clone());
                            busy.set(true);
                            spawn(async move {
                                let key = current(&ctx).await;
                                match desk::files(&key, &repo, number).await {
                                    Ok(f) => diff.set(Some(f)),
                                    Err(e) => crate::ui::toast(&e),
                                }
                                busy.set(false);
                            });
                        }, "{text::SEE_CHANGES}" }
                    }
                    if matches!(&pull, Some((_, false))) {
                        button { class: if sure() { "danger" } else { "outline" }, disabled: busy(), onclick: move |_| {
                            if !sure() { sure.set(true); return; }
                            let (ctx, repo) = (c_merge.clone(), r_merge.clone());
                            busy.set(true);
                            spawn(async move {
                                let key = current(&ctx).await;
                                match desk::merge(&key, &repo, number).await {
                                    Ok(()) => { crate::ui::toast(text::MERGED_PULL); on_change.call(()); }
                                    Err(e) => crate::ui::toast(&e),
                                }
                                sure.set(false);
                                busy.set(false);
                            });
                        }, if sure() { "{text::MERGE_PULL_SURE}" } else { "{text::MERGE_PULL}" } }
                    }
                    button { class: "outline", onclick: move |_| crate::ui::open_outside(&url), Icon { glyph: Glyph::External } "GitHub" }
                }
                div { class: "rename-row",
                    input { "aria-label": text::ANSWER, placeholder: text::ANSWER, value: "{answer}", oninput: move |e| answer.set(e.value()) }
                    button { class: "solid", disabled: busy() || answer.read().trim().is_empty(), onclick: move |_| {
                        let (ctx, repo, words) = (c_say.clone(), r_say.clone(), answer.peek().trim().to_string());
                        busy.set(true);
                        spawn(async move {
                            let key = current(&ctx).await;
                            match desk::say(&key, &repo, number, &words).await {
                                Ok(()) => { answer.set(String::new()); crate::ui::toast(text::ANSWERED); }
                                Err(e) => crate::ui::toast(&e),
                            }
                            busy.set(false);
                        });
                    }, Icon { glyph: Glyph::Send } }
                }
            }
        }
    }
}
