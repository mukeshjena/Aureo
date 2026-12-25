//! A second tap on Send lands on the Stop button that took its place; it is not meant.

use std::time::{Duration, Instant};

use dioxus::prelude::*;

/// Taps this soon after sending belong to the sending.
const SAME_TAP: Duration = Duration::from_millis(700);

/// When the last message was sent from a message box.
#[derive(Clone, Copy, PartialEq)]
pub struct Sent(Signal<Option<Instant>>);

impl Sent {
    /// Creates the state inside a component.
    pub fn new() -> Self {
        Self(Signal::new(None))
    }

    pub fn now(mut self) {
        self.0.set(Some(Instant::now()));
    }

    /// True while a tap on Stop would be the rest of a double tap on Send.
    pub fn just_now(&self) -> bool {
        self.0.peek().is_some_and(|t| t.elapsed() < SAME_TAP)
    }
}

impl Default for Sent {
    fn default() -> Self {
        Self::new()
    }
}
