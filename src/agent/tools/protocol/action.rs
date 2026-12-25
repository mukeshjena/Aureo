//! The things a model can ask for.

use super::ask::Question;

/// One thing the model asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    List {
        path: String,
    },
    /// A file, or lines `from` to `to` of it (1-based, inclusive).
    Read {
        path: String,
        from: Option<usize>,
        to: Option<usize>,
    },
    /// Files whose name or path matches a pattern with `*`.
    Find {
        pattern: String,
    },
    Move {
        path: String,
        to: String,
    },
    /// Lines that contain one of the words between `|`, below `path` when given.
    Search {
        query: String,
        path: String,
        /// Lines shown before and after each match.
        around: usize,
    },
    Mkdir {
        path: String,
    },
    Write {
        path: String,
        content: String,
    },
    Append {
        path: String,
        content: String,
    },
    Edit {
        path: String,
        hunks: Vec<(String, String)>,
    },
    Delete {
        path: String,
    },
    /// A command line for the project folder.
    Run {
        command: String,
        /// Leave it running, for servers and the like.
        background: bool,
        /// What it does, in a few words for the person.
        about: String,
    },
    /// Looks something up on the web, or reads one page when it is an address.
    Web {
        query: String,
    },
    /// Pictures of a page, a document or a picture: a file of the folder, or an address.
    Look {
        target: String,
        /// Which pages of a document.
        pages: String,
    },
    /// Hands a part of the work to a helper with a fresh memory.
    Agent {
        kind: String,
        about: String,
        task: String,
    },
    /// Calls a tool of a connected MCP server.
    Mcp {
        server: String,
        tool: String,
        args: String,
    },
    /// A look at a command that runs in the background.
    Job {
        name: String,
        /// Waits for its end, at most this many seconds.
        wait: Option<u64>,
        stop: bool,
    },
    /// A question the person answers.
    Ask(Question),
}

impl Action {
    /// Short stable name.
    pub fn op(&self) -> &'static str {
        match self {
            Self::List { .. } => "list",
            Self::Read { .. } => "read",
            Self::Search { .. } => "search",
            Self::Find { .. } => "find",
            Self::Move { .. } => "move",
            Self::Mkdir { .. } => "mkdir",
            Self::Write { .. } => "write",
            Self::Append { .. } => "append",
            Self::Edit { .. } => "edit",
            Self::Delete { .. } => "delete",
            Self::Run { .. } => "run",
            Self::Web { .. } => "web",
            Self::Look { .. } => "look",
            Self::Agent { .. } => "agent",
            Self::Mcp { .. } => "mcp",
            Self::Job { .. } => "job",
            Self::Ask(_) => "ask",
        }
    }

    /// Path or query the action is about.
    pub fn target(&self) -> &str {
        match self {
            Self::Search { query, .. } | Self::Web { query } => query,
            Self::Find { pattern } => pattern,
            Self::Look { target, .. } => target,
            Self::Run { command, .. } => command,
            Self::Agent { about, .. } => about,
            Self::Mcp { tool, .. } => tool,
            Self::Job { name, .. } => name,
            Self::Ask(q) => &q.question,
            Self::List { path }
            | Self::Read { path, .. }
            | Self::Move { path, .. }
            | Self::Mkdir { path }
            | Self::Write { path, .. }
            | Self::Append { path, .. }
            | Self::Edit { path, .. }
            | Self::Delete { path } => path,
        }
    }

    /// What it is for, when the model said so.
    pub fn about(&self) -> &str {
        match self {
            Self::Run { about, .. } | Self::Agent { about, .. } => about,
            _ => "",
        }
    }

    /// True when the folder changes, which needs approval in Ask mode.
    pub fn changes_files(&self) -> bool {
        !matches!(
            self,
            Self::List { .. }
                | Self::Read { .. }
                | Self::Search { .. }
                | Self::Find { .. }
                | Self::Run { .. }
                | Self::Web { .. }
                | Self::Look { .. }
                | Self::Agent { .. }
                | Self::Mcp { .. }
                | Self::Job { .. }
                | Self::Ask(_)
        )
    }

    /// True when it does something the person may want to refuse.
    pub fn needs_a_yes(&self) -> bool {
        self.changes_files() || matches!(self, Self::Run { .. } | Self::Mcp { .. })
    }
}
