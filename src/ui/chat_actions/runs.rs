//! Replies in progress, kept above the pages so they go on while another chat or screen is
//! open. Results go to the database; the open chat reads them again when told to.

use std::collections::HashMap;
use std::time::Instant;

use dioxus::core::Task;
use dioxus::prelude::*;
use tokio::sync::oneshot;

use super::commands::Going;
use crate::agent::run::Decision;
use crate::config::code_strings as text;
use crate::online::ran::{self, Ran};
use crate::online::web::Looking;
use crate::state::session::Target;
use crate::state::stream::Partial;
use crate::state::{versions, Ctx};
use crate::ui::chat_panels::metrics_bar::Live;
use crate::ui::pages::chat_support::keep_stopped;

/// One reply as far as it has come.
#[derive(Clone, Default, PartialEq)]
pub struct Reply {
    /// Words so far; `None` until the first one.
    pub partial: Option<Partial>,
    pub live: Option<Live>,
    /// What the app is doing before the model answers.
    pub status: Option<&'static str>,
    /// A command that waits for a yes, or runs now.
    pub going: Option<Going>,
    /// A web search under way.
    pub looking: Option<Looking>,
    /// When it was asked for.
    pub since: Option<Instant>,
}

/// Every reply in progress, by chat.
#[derive(Clone, Copy, PartialEq)]
pub struct Runs {
    replies: Signal<HashMap<String, Reply>>,
    tasks: Signal<HashMap<String, Task>>,
    errors: Signal<HashMap<String, String>>,
    /// The chat whose stored messages changed last, and a counter so repeats are noticed.
    saved: Signal<(String, u32)>,
    /// Who waits for a yes to a command, by chat.
    asks: Signal<HashMap<String, oneshot::Sender<Decision>>>,
}

fn started() -> Reply {
    Reply {
        since: Some(Instant::now()),
        ..Reply::default()
    }
}

impl Runs {
    /// Creates the state inside the component that outlives every page.
    pub fn new() -> Self {
        Self {
            replies: Signal::new(HashMap::new()),
            tasks: Signal::new(HashMap::new()),
            errors: Signal::new(HashMap::new()),
            saved: Signal::new((String::new(), 0)),
            asks: Signal::new(HashMap::new()),
        }
    }

    pub fn reply(&self, chat: &str) -> Option<Reply> {
        self.replies.read().get(chat).cloned()
    }

    pub fn is_running(&self, chat: &str) -> bool {
        self.replies.read().contains_key(chat)
    }

    /// Why the last reply of a chat failed.
    pub fn error(&self, chat: &str) -> Option<String> {
        self.errors.read().get(chat).cloned()
    }

    pub fn set_error(mut self, chat: &str, why: Option<String>) {
        match why {
            Some(w) => {
                self.errors.write().insert(chat.to_string(), w);
            }
            None if self.errors.peek().contains_key(chat) => {
                self.errors.write().remove(chat);
            }
            None => {}
        }
    }

    pub fn saved(&self) -> (String, u32) {
        self.saved.read().clone()
    }

    /// Tells the open chat to read its messages again.
    pub fn mark_saved(mut self, chat: &str) {
        let n = self.saved.peek().1 + 1;
        self.saved.set((chat.to_string(), n));
    }

    pub fn update(mut self, chat: &str, change: impl FnOnce(&mut Reply)) {
        if let Some(r) = self.replies.write().get_mut(chat) {
            change(r);
        }
    }

    /// Starts `work` for a chat unless it already has a reply in progress.
    pub fn begin(mut self, chat: &str, work: impl std::future::Future<Output = ()> + 'static) {
        if self.replies.peek().contains_key(chat) {
            return;
        }
        self.set_error(chat, None);
        self.replies.write().insert(chat.to_string(), started());
        crate::platform::reply_running(
            crate::config::strings::REPLY_RUNNING,
            &Target::Chat(chat.to_string()).to_string(),
        );
        let id = chat.to_string();
        let task = dioxus::core::spawn_forever(async move {
            work.await;
            self.end(&id);
        });
        // A reply that ended at once has already cleaned up.
        if self.replies.peek().contains_key(chat) {
            self.tasks.write().insert(chat.to_string(), task);
        }
    }

    /// Shows a command and waits for the answer.
    pub async fn ask(mut self, chat: &str, going: Going) -> Decision {
        let (tx, rx) = oneshot::channel();
        self.asks.write().insert(chat.to_string(), tx);
        let what = match going.about.is_empty() {
            true => going.line.clone(),
            false => going.about.clone(),
        };
        self.update(chat, |r| r.going = Some(going));
        let go = Target::Chat(chat.to_string()).to_string();
        crate::platform::notify_done(text::NOTIFY_APPROVAL, &what, &go);
        let said = rx.await.unwrap_or(Decision::Reject);
        self.update(chat, |r| r.going = None);
        said
    }

    pub fn answer(mut self, chat: &str, said: Decision) {
        let waiting = self.asks.write().remove(chat);
        if let Some(tx) = waiting {
            let _ = tx.send(said);
        }
    }

    fn end(mut self, chat: &str) {
        self.tasks.write().remove(chat);
        self.asks.write().remove(chat);
        if self.replies.write().remove(chat).is_some() {
            crate::platform::reply_stopped();
        }
    }

    /// Stops a reply and keeps the words that had arrived.
    pub fn stop(mut self, ctx: &Ctx, chat: &str) {
        let task = self.tasks.write().remove(chat);
        if let Some(t) = task {
            t.cancel();
        }
        let going = self.replies.peek().get(chat).and_then(|r| r.going.clone());
        let mut words = self.reply_now(chat);
        if let Some(g) = going {
            if !g.asks {
                crate::agent::jobs::make_room(&g.project, Some(&g.line));
            }
            words
                .get_or_insert_default()
                .text
                .push_str(&ran::block(&Ran {
                    about: g.about,
                    line: g.line,
                    ok: false,
                    head: text::RUN_STOPPED.to_string(),
                    out: g.out,
                    ..Ran::default()
                }));
        }
        if let Some(p) = words {
            let mut path = versions::load(ctx, chat).1;
            keep_stopped(ctx, chat, p.text, p.reasoning, &mut path);
            versions::sync(ctx, chat, &path);
        }
        self.mark_saved(chat);
        self.end(chat);
    }

    /// Stops a reply whose chat is being deleted.
    pub fn discard(mut self, chat: &str) {
        let task = self.tasks.write().remove(chat);
        if let Some(t) = task {
            t.cancel();
        }
        self.end(chat);
        self.set_error(chat, None);
    }

    fn reply_now(&self, chat: &str) -> Option<Partial> {
        self.replies.peek().get(chat)?.partial.clone()
    }
}
