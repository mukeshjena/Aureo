//! The coding agent: a model that works on the files of one granted folder.
//!
//! Models ask for work with text tags, so any chat model can drive it.

pub mod context;
pub mod engine;
pub mod eye;
pub mod files;
pub mod jobs;
pub mod kit;
pub mod run;
pub mod tools;

pub use files::{pages, preview, replace, undo, workspace};
pub use tools::{dialect, edit, protocol, shell, web};
