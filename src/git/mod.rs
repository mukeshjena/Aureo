//! Git and GitHub from inside the app: reading a repository, working on it, and the account.

pub mod hub;
pub mod more;
pub mod read;
mod run;
pub mod strings;
pub mod work;

pub use run::{clone, printed, there, Repo};
