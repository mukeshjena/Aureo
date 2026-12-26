//! Session state: navigation history and the local profile, shared through context.

pub mod drafts;
pub mod errand;
pub mod nav;
pub mod outside;
pub mod profile;
pub mod taps;
pub mod target;

pub use nav::{Cover, Nav, Page, Sheet, Tool};
pub use profile::{Profile, ProfileStore, KEY_NAME};
pub use target::Target;
