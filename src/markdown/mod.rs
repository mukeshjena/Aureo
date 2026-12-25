//! Markdown to native Dioxus elements. Never raw HTML.

pub mod aloud;
pub mod code_block;
mod gist;
pub mod highlight;
pub mod parser;
pub mod render;
pub mod rich;

pub use gist::gist;
pub use render::Markdown;
