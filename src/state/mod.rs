//! Application state shared with the UI.

pub mod app_state;
mod attempt;
pub mod chat_ops;
pub mod routes;
#[cfg(debug_assertions)]
pub mod seed;
pub mod session;
pub mod stream;

pub use app_state::{now_secs, Ctx};
pub use chat_ops::{branch, compact, prompt, versions};
