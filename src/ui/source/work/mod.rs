//! A repository as the screens see it, and everything they can ask of it.

pub mod back;
mod carry;
pub mod words;

use std::path::PathBuf;

use dioxus::prelude::*;

use crate::agent::workspace::Workspace;
use crate::git::hub::{lab, pulls::Pull};
use crate::git::read::{Mark, Status};
use crate::git::{strings as text, Repo};
use crate::state::session::{Nav, Page};
use crate::state::Ctx;
use crate::terminal::{machine, RUNTIME};
use crate::ui::components::icon::{Glyph, Icon};
pub use back::{use_shared_sign_in, BACK, SIGNED};
use carry::{carry_out, Done, Job};
pub use carry::{stays, Help, Order, Then};

/// How often is looked whether somebody else changed something.
const CHECKED: std::time::Duration = std::time::Duration::from_secs(2);

/// The repository in a folder.
#[derive(Clone, Copy, PartialEq)]
pub struct Git {
    pub repo: Signal<Option<Repo>>,
    pub status: Signal<Option<Status>>,
    pub remote: Signal<Option<String>>,
    /// The first look is over.
    pub looked: Signal<bool>,
    pub why: Signal<Option<String>>,
    /// What helps with it.
    pub help: Signal<Option<Help>>,
    pub busy: Signal<bool>,
    /// The person asked for the newest state and it is not there yet.
    pub looking: Signal<bool>,
    /// Raised whenever lists have to be read again.
    pub turn: Signal<u32>,
    /// Raised when the server may have something new.
    pub far: Signal<u32>,
    /// The message of the commit just made.
    pub sent: Signal<Option<String>>,
    /// The pull request just made, and the branch it is for.
    pub pull: Signal<Option<(String, Pull)>>,
    pub order: Callback<Order>,
}

/// Sets only what is different, so that a page that looks again by itself stays still.
fn put<T: PartialEq + 'static>(mut to: Signal<T>, now: T) {
    if *to.peek() != now {
        to.set(now);
    }
}

fn raise(mut n: Signal<u32>) {
    n += 1;
}

type Seen = Option<(Repo, Status, Option<String>)>;

async fn read(dir: PathBuf) -> Result<Seen, String> {
    let Some(r) = Repo::open(&dir).await? else {
        return Ok(None);
    };
    let (s, u) = tokio::join!(r.status(), r.remote());
    Ok(Some((r, s?, u)))
}

/// The folder of a project, unless it was opened through the phone's folder picker.
pub fn folder_of(root: &str) -> Option<PathBuf> {
    match Workspace::open(root) {
        Workspace::Dir(dir) => Some(dir),
        Workspace::Tree { .. } => None,
    }
}

/// Follows the repository in `root`; it is read again whenever `news` changes, somebody else
/// changes something, or the person comes back to the app.
pub fn use_git(ctx: &Ctx, root: &str, news: ReadSignal<(bool, usize)>) -> Git {
    let repo = use_signal(|| None);
    let status = use_signal(|| None);
    let remote = use_signal(|| None);
    let looked = use_signal(|| false);
    let why = use_signal(|| None);
    let help = use_signal(|| None);
    let busy = use_signal(|| false);
    let looking = use_signal(|| false);
    let turn = use_signal(|| 0u32);
    let far = use_signal(|| 0u32);
    let sent = use_signal(|| None);
    let pull = use_signal(|| None);
    // Which reading began last: an earlier one that ends later knows less.
    let begun = use_signal(|| 0u32);
    // What is wrong was found by looking, so a look that goes well clears it.
    let by_look = use_signal(|| false);
    let look = move |dir: PathBuf| async move {
        let mine = *begun.peek() + 1;
        put(begun, mine);
        let seen = read(dir).await;
        if *begun.peek() != mine {
            return Ok(());
        }
        let end = match seen {
            Ok(Some((r, s, u))) => {
                put(remote, u);
                put(repo, Some(r));
                put(status, Some(s));
                Ok(())
            }
            Ok(None) => {
                put(repo, None);
                put(status, None);
                Ok(())
            }
            Err(e) => Err(e),
        };
        put(looked, true);
        raise(turn);
        end
    };
    let (c_order, dir) = (ctx.clone(), folder_of(root));
    let draft = format!("git:{root}");
    let order = use_callback(move |what: Order| {
        let quiet = matches!(what, Order::Look | Order::Refresh);
        if *busy.peek() && !quiet {
            return;
        }
        let Some(dir) = dir.clone() else {
            put(why, Some(text::NEEDS_FOLDER.into()));
            put(looked, true);
            return;
        };
        if !machine::ready() {
            put(looked, true);
            return;
        }
        let refresh = what == Order::Refresh;
        if refresh {
            put(looking, true);
            put(why, None);
        }
        if !quiet {
            put(busy, true);
        }
        if !quiet || refresh {
            put(help, None);
        }
        let (ctx, draft) = (c_order.clone(), draft.clone());
        spawn(async move {
            if !quiet {
                let now: Status = status.peek().clone().unwrap_or_default();
                let branch = now.branch.clone();
                let job = Job {
                    ctx,
                    dir: dir.clone(),
                    repo: repo.peek().clone(),
                    status: now,
                    remote: remote.peek().clone(),
                    draft,
                };
                let end = RUNTIME.spawn(carry_out(job, what)).await;
                let end = end.unwrap_or_else(|e| Done {
                    wrong: Some((e.to_string(), None)),
                    ..Done::default()
                });
                if let Some(message) = end.committed {
                    put(sent, Some(message));
                }
                if let Some(p) = end.pull {
                    put(pull, Some((branch, p)));
                }
                let (wrong, aid) = end.wrong.unzip();
                if wrong.is_none() && !end.said.is_empty() {
                    crate::ui::toast(&end.said);
                }
                let after = look(dir).await;
                put(by_look, wrong.is_none() && after.is_err());
                put(why, wrong.or(after.err()));
                put(help, aid.flatten());
                raise(far);
                put(busy, false);
                return;
            }
            let end = look(dir.clone()).await;
            if end.is_err() || *by_look.peek() {
                put(by_look, end.is_err());
                put(why, end.err());
            }
            if refresh {
                let from = remote.peek().clone();
                let key = lab::key_for(&ctx, from.as_deref()).await;
                let at = repo.peek().clone();
                let there = remote.peek().is_some() && !key.is_empty();
                if let Some(r) = at.filter(|_| there) {
                    match r.fetch(&key).await {
                        Ok(()) => _ = look(dir).await,
                        Err(e) => crate::ui::toast(&e),
                    }
                }
                raise(far);
                put(looking, false);
            }
        });
    });
    use_effect(move || {
        let _ = news();
        order.call(Order::Look);
    });
    use_effect(move || {
        if BACK() > 0 {
            order.call(Order::Look);
            raise(far);
        }
    });
    let c_settle = ctx.clone();
    use_hook(move || back::settle(&c_settle));
    // The terminal and the agent commit, switch and pull as well.
    let place = folder_of(root);
    use_future(move || {
        let place = place.clone();
        async move {
            let Some(dir) = place else { return };
            let mut seen = back::signs(&dir);
            let mut before = seen;
            loop {
                tokio::time::sleep(CHECKED).await;
                let now = back::signs(&dir);
                if back::due(seen, before, now) && !*busy.peek() {
                    seen = now;
                    order.call(Order::Look);
                }
                before = now;
            }
        }
    });
    Git {
        repo,
        status,
        remote,
        looked,
        why,
        help,
        busy,
        looking,
        turn,
        far,
        sent,
        pull,
        order,
    }
}

/// "3 changes".
fn changed_line(n: usize) -> String {
    match n {
        1 => "1 change".into(),
        n => format!("{n} changes"),
    }
}

/// Branch, changes and distance to the server, under the header of a project.
#[component]
pub fn GitLine(git: Git, page: Nav) -> Element {
    let mut page = page;
    let Some(s) = (git.status)() else {
        return rsx! {};
    };
    let clash = s.files.iter().any(|f| f.mark == Mark::Conflict);
    rsx! {
        button { class: "git-line", title: text::SOURCE_CONTROL, onclick: move |_| page.set(Page::Source),
            Icon { glyph: Glyph::Branch }
            span { class: "git-branch", if s.branch.is_empty() { "{text::NOT_ON_BRANCH}" } else { "{s.branch}" } }
            if !s.files.is_empty() { span { class: if clash { "git-count clash" } else { "git-count" }, "{changed_line(s.files.len())}" } }
            if s.ahead > 0 { span { class: "git-far", "\u{2191}{s.ahead}" } }
            if s.behind > 0 { span { class: "git-far", "\u{2193}{s.behind}" } }
            Icon { glyph: Glyph::Chevron }
        }
    }
}
