//! Everything about the model: what it reads, what it writes and how it is reached.

pub mod feed;
pub mod prompt;
mod real;
pub mod screen;

use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::Notify;

pub use real::Real;

/// Pressing Stop, seen by the run and by a model request in flight.
#[derive(Default)]
pub struct Stop {
    stopped: AtomicBool,
    notify: Notify,
}

impl Stop {
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.notify.notify_one();
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    /// Resolves once stopped. Only one waiter at a time.
    pub async fn wait(&self) {
        if !self.is_stopped() {
            self.notify.notified().await;
        }
    }
}

/// One turn's question to the model.
#[derive(Debug, Clone)]
pub struct Request {
    pub system: String,
    pub user: String,
}

/// What is heard from a model before its reply is complete.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    /// The whole reply so far.
    Text(String),
    /// Nothing comes, and why.
    Waiting(&'static str),
}

/// A model that answers, as text arrives.
pub trait Model: Send + Sync {
    /// Which model is picked, to remember what it cannot do.
    fn name(&self) -> String;

    /// Blocks until the reply is complete.
    fn reply(
        &self,
        request: &Request,
        stop: &Stop,
        on_news: &mut dyn FnMut(News),
    ) -> Result<String, String>;
}
