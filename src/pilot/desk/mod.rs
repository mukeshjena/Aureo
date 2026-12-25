//! What the app itself does for Pilot while the phone's screen stays as it is: searching the
//! web, and work in projects with the same agent as the Code page. A trait, so tests need
//! neither the network nor a model.

mod real;

use crate::agent::run;
use crate::online::web::Look;
use crate::storage::repos::code::Place;

pub use real::Office;

#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
}

/// How a piece of work came to its end.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum How {
    #[default]
    Done,
    Stopped,
    /// Too many steps for one request.
    Paused,
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ending {
    pub how: How,
    /// The agent's closing words.
    pub said: String,
    /// The file it made for the person, when there is one.
    pub made: Option<String>,
}

pub trait Desk: Send + Sync {
    /// Searches the web, or reads one page when `what` is an address. Blocks.
    fn find(&self, what: &str) -> Look;

    fn projects(&self) -> Vec<Project>;

    /// Makes a new project with a folder of its own.
    fn new_project(&self, name: &str) -> Result<Project, String>;

    /// The project for files that belong to no project.
    fn shelf(&self) -> Result<Project, String>;

    /// A new conversation in a project.
    fn fresh(&self, project: &str) -> Result<Place, String>;

    /// Gives the agent something to do. It works in the background, with its own approvals.
    fn send(&self, at: &Place, words: &str);

    fn state(&self, at: &Place) -> Option<run::Live>;

    fn ending(&self, at: &Place) -> Ending;

    fn decide(&self, at: &Place, decision: run::Decision);

    /// Answers the agent's open question `number`.
    fn reply(&self, at: &Place, number: u64, words: &str);

    fn stop(&self, at: &Place);

    /// Opens a file the work made; `false` when there is no app for it.
    fn show(&self, at: &Place, file: &str) -> bool;

    /// Makes a chat that begins with this question; returns its id.
    fn chat(&self, question: &str) -> Result<String, String>;
}
