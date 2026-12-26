//! Carrying out what was asked of a repository. It runs apart from the screen: leaving the page
//! between a commit and its push must not lose the push.

use std::path::PathBuf;

use crate::git::hub::{self, actions, lab, pulls, who};
use crate::git::read::{Change, Status};
use crate::git::{strings as text, Repo};
use crate::state::session::drafts;
use crate::state::Ctx;

/// What follows a commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Stay,
    Push,
    Sync,
}

/// Something to do with the repository.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    /// Read everything again, by itself.
    Look,
    /// The person wants to see the newest state, the server's too.
    Refresh,
    Start,
    Commit {
        files: Vec<Change>,
        message: String,
        amend: bool,
        then: Then,
    },
    Uncommit,
    Revert(String),
    Discard(Change),
    DiscardAll,
    Stash(String),
    /// "pop", "apply" or "drop", and which one.
    StashDo(&'static str, usize),
    Tag(String),
    DropTag(String),
    PushTags,
    Switch(String, bool),
    Branch(String),
    RenameBranch(String),
    Drop(String),
    Merge(String),
    StopMerge,
    Fetch,
    Pull,
    PullRebase,
    Push,
    PushOver,
    Sync,
    Address(String),
    DropRemote,
    Publish(String, bool),
    /// The same without an account; the name in the profile is the author.
    Alone(Box<Order>),
    /// A build of the Android app on GitHub.
    Cloud,
    /// A pull request with its title and words.
    Request(pulls::Aim, String, String),
}

/// What helps after something went wrong.
#[derive(Debug, Clone, PartialEq)]
pub enum Help {
    /// Signing in; then this goes on.
    SignIn(Order),
    /// Bringing in what the server has, then pushing.
    Behind,
}

/// Everything needed for the work.
pub struct Job {
    pub ctx: Ctx,
    pub dir: PathBuf,
    pub repo: Option<Repo>,
    pub status: Status,
    pub remote: Option<String>,
    /// Where the unsent message is kept.
    pub draft: String,
}

/// How it ended.
#[derive(Default)]
pub struct Done {
    /// What to tell the person.
    pub said: String,
    pub wrong: Option<(String, Option<Help>)>,
    /// The message that is in a commit now.
    pub committed: Option<String>,
    /// The pull request that was made.
    pub pull: Option<pulls::Pull>,
}

/// What follows from an error, and the words for it.
fn help_for(why: String, order: &Order, hub: bool, signed: bool) -> (String, Option<Help>) {
    let again = || Some(Help::SignIn(order.clone()));
    match why.as_str() {
        text::SIGN_IN_FIRST | text::BAD_TOKEN => (why, again()),
        text::NEEDS_ACCOUNT if hub && !signed => (text::SIGN_IN_FIRST.into(), again()),
        text::NEEDS_ACCOUNT if hub => (why, again()),
        text::PULL_FIRST if *order != Order::PushTags => (why, Some(Help::Behind)),
        _ => (why, None),
    }
}

/// Whether git writes a commit for it, and so needs an author. `Some(true)` when it always does.
fn writes(order: &Order) -> Option<bool> {
    match order {
        Order::Commit { .. } | Order::Revert(_) | Order::Stash(_) => Some(true),
        Order::Merge(_) | Order::Pull | Order::PullRebase | Order::Sync => Some(false),
        _ => None,
    }
}

/// Whether it stays on this device and only lacks the name of its author.
pub fn stays(order: &Order) -> bool {
    match order {
        Order::Commit { then, .. } => *then == Then::Stay,
        o => writes(o) == Some(true),
    }
}

/// Whether the server would only refuse it without a sign-in. A computer may have its own ways
/// in, and an address with a key needs none.
fn locked(order: &Order, remote: Option<&str>, signed: bool, phone: bool) -> bool {
    if signed {
        return false;
    }
    let https = remote.is_some_and(|r| r.starts_with("https://") && hub::hub_repo(r).is_some());
    match order {
        Order::Publish(..) | Order::Request(..) | Order::Cloud => true,
        Order::Push | Order::PushOver | Order::PushTags | Order::Sync => phone && https,
        _ => false,
    }
}

async fn one(job: &Job, key: &str, order: &Order, done: &mut Done) -> Result<String, String> {
    if *order == Order::Start {
        Repo::init(&job.dir).await?;
        return Ok(String::new());
    }
    let r = job.repo.as_ref().ok_or(text::NO_REPO)?;
    let status = &job.status;
    let say = |words: &str| Ok(words.to_string());
    if let Some(always) = writes(order) {
        // A token of GitLab says nothing to GitHub, so the profile's name is the author there.
        let on_lab = job.remote.as_deref().and_then(lab::repo).is_some();
        let asked = if on_lab { "" } else { key };
        match who::author(&job.ctx, &job.dir, asked).await {
            Ok(false) if on_lab => who::alone(&job.ctx, &job.dir).await?,
            Ok(false) if always => return Err(text::SIGN_IN_FIRST.into()),
            Err(e) if always => return Err(e),
            _ => {}
        }
    }
    let phone = cfg!(target_os = "android");
    if locked(order, job.remote.as_deref(), !key.is_empty(), phone) {
        return Err(text::SIGN_IN_FIRST.into());
    }
    match order {
        Order::Look | Order::Refresh | Order::Start | Order::Alone(_) => say(""),
        Order::Commit {
            files,
            message,
            amend,
            ..
        } => {
            // The agent may have gone on since the files were picked: what nobody has seen
            // stays out, and what is gone is not asked for.
            let now = r.status().await?;
            let seen = |c: &&Change| files.iter().any(|f| f.path == c.path);
            let picked: Vec<Change> = now.files.iter().filter(seen).cloned().collect();
            match amend {
                true => r.amend(&now, &picked, message).await?,
                false if picked.is_empty() && !now.merging => {
                    return Err(text::NEED_CHANGES.into());
                }
                false => r.commit(&now, &picked, message).await?,
            }
            done.committed = Some(message.clone());
            if drafts::get(&job.draft).trim() == message {
                drafts::set(&job.draft, "");
            }
            say(if *amend {
                text::AMENDED
            } else {
                text::COMMITTED
            })
        }
        Order::Uncommit => r.uncommit().await.and_then(|()| say(text::UNCOMMITTED)),
        Order::Revert(hash) => r.revert(hash).await.and_then(|()| say(text::REVERTED)),
        Order::Discard(c) => r.discard(c, status.fresh).await.and_then(|()| say("")),
        Order::DiscardAll => r.discard_all(status.fresh).await.and_then(|()| say("")),
        Order::Stash(words) => r.stash(words).await.and_then(|()| say(text::STASHED)),
        Order::StashDo(what, at) => r.stash_do(what, *at).await.and_then(|()| say("")),
        Order::Tag(name) => r.tag(name).await.and_then(|()| say(text::TAGGED)),
        Order::DropTag(name) => r.drop_tag(name).await.and_then(|()| say("")),
        Order::PushTags => r.push_tags(key).await.and_then(|()| say(text::PUSHED)),
        Order::Switch(name, far) => {
            r.switch(name, *far).await?;
            Ok(format!("{} {name}", text::SWITCHED))
        }
        Order::Branch(name) => {
            r.branch(name).await?;
            Ok(format!("{} {name}", text::SWITCHED))
        }
        Order::RenameBranch(name) => r.rename_branch(name).await.and_then(|()| say("")),
        Order::Drop(name) => r.drop_branch(name).await.and_then(|()| say(text::DELETED)),
        Order::Merge(name) => r.merge(name).await.and_then(|()| say(text::MERGED)),
        Order::StopMerge => r.stop_merge().await.and_then(|()| say(text::MERGE_STOPPED)),
        Order::Fetch => r.fetch(key).await.and_then(|()| say(text::FETCHED)),
        Order::Pull => r.pull(key).await.and_then(|()| say(text::PULLED)),
        Order::PullRebase => r.pull_rebase(key).await.and_then(|()| say(text::PULLED)),
        Order::Push => r.push(key).await.and_then(|()| say(text::PUSHED)),
        Order::PushOver => r.push_over(key).await.and_then(|()| say(text::PUSHED)),
        Order::Sync => r.sync(key).await.and_then(|()| say(text::SYNCED)),
        Order::Address(url) => r.set_remote(url).await.and_then(|()| say("")),
        Order::DropRemote => r.drop_remote().await.and_then(|()| say("")),
        Order::Publish(name, private) => {
            let url = hub::create(key, name, *private).await?;
            r.set_remote(&url).await?;
            r.push(key).await?;
            say(text::PUBLISHED)
        }
        Order::Cloud => {
            let url = job.remote.as_deref().and_then(hub::hub_repo);
            let (repo, branch) = (url.ok_or(text::FAILED)?, &status.branch);
            let kit = actions::kit(&job.dir).ok_or(text::FAILED)?;
            let top = r.top();
            // A project further down in its repository would need a workflow of its own.
            if top.canonicalize().ok() != job.dir.canonicalize().ok() {
                return Err(text::CLOUD_TOP.into());
            }
            let file = top.join(actions::FLOW);
            if file.is_file() {
                if status.ahead > 0 || status.upstream.is_none() {
                    r.push(key).await?;
                }
                actions::build(key, &repo, branch).await?;
                return say(text::BUILD_BEGAN);
            }
            if !who::author(&job.ctx, &job.dir, key).await? {
                return Err(text::SIGN_IN_FIRST.into());
            }
            if let Some(dir) = file.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&file, actions::flow(kit)).map_err(|e| e.to_string())?;
            let now = r.status().await?;
            let own = |c: &&Change| c.path == actions::FLOW;
            let picked: Vec<Change> = now.files.iter().filter(own).cloned().collect();
            r.commit(&now, &picked, text::BUILD_FLOW).await?;
            // Pushing the workflow itself starts the first build.
            r.push(key).await?;
            say(text::BUILD_BEGAN)
        }
        Order::Request(aim, title, words) => {
            if status.ahead > 0 || status.upstream.is_none() {
                r.push(key).await?;
            }
            done.pull = Some(pulls::create(key, aim, title, words).await?);
            say(text::PULL_MADE)
        }
    }
}

/// Does the work, and after a commit what was to follow it.
pub async fn carry_out(job: Job, order: Order) -> Done {
    let mut done = Done::default();
    let order = match order {
        Order::Alone(order) => {
            if let Err(why) = who::alone(&job.ctx, &job.dir).await {
                done.wrong = Some((why, None));
                return done;
            }
            *order
        }
        order => order,
    };
    let key = lab::key_for(&job.ctx, job.remote.as_deref()).await;
    let next = match &order {
        Order::Commit { then, .. } => match then {
            Then::Stay => None,
            Then::Push => Some(Order::Push),
            Then::Sync => Some(Order::Sync),
        },
        _ => None,
    };
    for order in [Some(order), next].into_iter().flatten() {
        match one(&job, &key, &order, &mut done).await {
            Ok(said) => done.said = said,
            Err(why) => {
                if why == text::PULL_FIRST || why == text::GONE {
                    // The page can then show how far apart both sides are.
                    if let Some(r) = &job.repo {
                        let _ = r.fetch(&key).await;
                    }
                }
                let remote = job.remote.as_deref();
                let hub = remote.is_none_or(|r| hub::hub_repo(r).is_some());
                done.wrong = Some(help_for(why, &order, hub, !key.is_empty()));
                break;
            }
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_come_with_help() {
        let push = Order::Push;
        let sign = Some(Help::SignIn(Order::Push));
        let of = |why: &str, hub, signed| help_for(why.to_string(), &push, hub, signed);
        assert_eq!(
            of(text::NEEDS_ACCOUNT, true, false),
            (text::SIGN_IN_FIRST.into(), sign.clone())
        );
        assert_eq!(of(text::BAD_TOKEN, true, true).1, sign);
        // Signing in to GitHub does not open another server.
        assert_eq!(of(text::NEEDS_ACCOUNT, false, true).1, None);
        assert_eq!(of(text::PULL_FIRST, true, true).1, Some(Help::Behind));
        assert_eq!(of(text::CONFLICTS, true, true).1, None);
    }

    #[test]
    fn a_commit_needs_no_sign_in_but_a_push_does() {
        let commit = Order::Commit {
            files: Vec::new(),
            message: "x".into(),
            amend: false,
            then: Then::Push,
        };
        let hub = Some("https://github.com/me/a.git");
        assert!(!locked(&commit, hub, false, true));
        assert!(locked(&Order::Push, hub, false, true));
        assert!(!locked(&Order::Push, hub, true, true));
        assert!(!locked(&Order::Push, hub, false, false));
        assert!(!locked(
            &Order::Push,
            Some("git@github.com:me/a.git"),
            false,
            true
        ));
        assert!(!locked(&Order::Pull, hub, false, true));
        assert!(locked(
            &Order::Publish("a".into(), true),
            None,
            false,
            false
        ));
        assert_eq!((writes(&commit), writes(&Order::Push)), (Some(true), None));
        assert!(!stays(&commit) && !stays(&Order::Pull) && stays(&Order::Stash(String::new())));
    }
}
