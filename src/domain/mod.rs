//! Pure domain types: no I/O, no UI.

pub mod chat;
pub mod message;
pub mod profile;

pub use chat::Chat;
pub use message::{Message, MessageKind};
pub use profile::Profile;
