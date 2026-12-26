//! Navigation with a real history stack, so Back returns to the previous screen.

use dioxus::prelude::*;

use crate::services::provider_groups::GroupKey;

/// Page shown in the main area.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Chat,
    Settings,
    Profile,
    Providers,
    AddProvider,
    ProviderModels,
    Behaviour,
    Instructions,
    Memory,
    Usage,
    Appearance,
    DataControls,
    About,
    Search,
    Archived,
    More,
    Code,
    /// Every coding project with its sessions.
    Projects,
    /// Changes, commits and branches of the projects.
    Source,
    Terminal,
    /// Languages and tools for the terminal.
    Market,
    /// Tools from other programs (MCP).
    Connections,
    /// Doing things in other apps of the phone.
    Pilot,
    /// Requests Pilot runs by itself.
    Routines,
    /// Quiz questions that are due again.
    Review,
    /// What the app may use on this phone.
    Permissions,
    /// The services web searches are asked at.
    WebSearch,
}

/// Popup on screen.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Sheet {
    /// Options for the open chat.
    ChatMenu,
    /// Per-chat instructions editor.
    Instructions(String),
    Attach,
    /// Requests kept for using again.
    Prompts,
    /// Actions for one message.
    Message(String),
    /// The folder a chat lies in.
    Folder(String),
    /// One reply beside others of the same question, by its id.
    Compare(String),
    /// Actions for one chat in the sidebar.
    Chat(String),
    /// The web pages behind a reply, as (title, address).
    Sources(Vec<(String, String)>),
    /// Full-screen voice conversation.
    Voice,
    /// Conversations of a coding project.
    CodeTalks,
    /// Model of a coding project.
    CodeModel,
    /// Context window, preview and history of a coding project.
    CodeOptions,
    /// How full the model's memory is, in a coding project.
    CodeContext,
    /// Commands the agent left running in the background.
    CodeJobs,
    /// The same for a chat.
    ChatContext,
    /// Going back to, or on from, one message of a coding project.
    CodePoint(i64),
    /// A name for a new project.
    NewProject,
    /// What can be done with one project of the list.
    Project(String),
    /// Whether to take a project off the list.
    DropProject(String),
    /// What can be done with a file or folder of the open project.
    File(String, bool),
    /// What can be done with the repository in a folder, beginning with one group of it.
    Repo(String, &'static str),
    /// Screens the preview can be tried on.
    Screens,
    /// What can be done with the previewed page.
    PageMenu,
    /// Refreshing the models of all providers.
    Models,
    /// What the buttons over the models of one provider do.
    ModelButtons,
    /// The accounts and the log of the source control page.
    Source,
    /// Name and options of a terminal session.
    Shell(u64),
    /// How Pilot behaves.
    Pilot,
    /// The key of a search service, by the name it is stored under.
    SearchKey(String),
    /// A search service of the person's own; no name is a new one.
    SearchOwn(String),
}

/// What lies over the whole conversation of a coding project.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Cover {
    /// One file, to read or change.
    File(String),
    /// What was changed by a request, and with `true` by everything after it.
    Review(i64, bool),
}

/// What the next message asks the app to do besides answering.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tool {
    #[default]
    None,
    Search,
    /// Makes a new picture.
    Draw,
}

/// Current page plus the pages beneath it.
#[derive(Clone, Copy, PartialEq)]
pub struct Nav {
    current: Signal<Page>,
    stack: Signal<Vec<Page>>,
    /// A popover is open; Back closes it first.
    pub popover: Signal<bool>,
    /// Open popup; Back closes it first.
    pub sheet: Signal<Option<Sheet>>,
    /// Provider whose models page is open.
    pub provider: Signal<Option<GroupKey>>,
    /// Tool picked for the next message.
    pub tool: Signal<Tool>,
    /// Photos waiting to be sent, as `data:` addresses.
    pub photos: Signal<Vec<String>>,
    /// Number of the newest thing another app gave, see `drafts::bring`.
    pub brought: Signal<u32>,
    /// The message box on the screen, see `drafts::place`.
    pub place: Signal<String>,
    /// The next or open chat is temporary.
    pub temporary: Signal<bool>,
    /// Coding project that is open.
    pub project: Signal<Option<String>>,
    /// Page of that project whose preview is open; Back closes it before leaving the project.
    pub preview: Signal<Option<String>>,
    /// Terminal session that is shown.
    pub terminal: Signal<Option<u64>>,
    /// Words are being looked for in the open conversation.
    pub finding: Signal<bool>,
    /// A file or a review over the conversation of the project.
    pub cover: Signal<Option<Cover>>,
    /// The file on it has changes that are not saved, so closing asks first.
    pub unsaved: Signal<bool>,
    /// Raised when Back was pressed while something was not saved.
    pub ask_close: Signal<u32>,
    /// Raised when something about a coding project was changed.
    pub version: Signal<u32>,
    /// A request on its way to become a routine.
    pub routine: Signal<Option<String>>,
}

impl Nav {
    /// Creates the state inside a component.
    pub fn new() -> Self {
        Self {
            current: Signal::new(Page::Chat),
            stack: Signal::new(Vec::new()),
            popover: Signal::new(false),
            sheet: Signal::new(None),
            provider: Signal::new(None),
            tool: Signal::new(Tool::None),
            photos: Signal::new(Vec::new()),
            brought: Signal::new(0),
            place: Signal::new(String::new()),
            temporary: Signal::new(false),
            project: Signal::new(None),
            preview: Signal::new(None),
            terminal: Signal::new(None),
            finding: Signal::new(false),
            cover: Signal::new(None),
            unsaved: Signal::new(false),
            ask_close: Signal::new(0),
            version: Signal::new(0),
            routine: Signal::new(None),
        }
    }

    /// Page on screen.
    pub fn get(&self) -> Page {
        (self.current)()
    }

    /// Opens a page on top of the current one. Going to the chat clears the history.
    pub fn set(&mut self, page: Page) {
        let now = self.get();
        if page == now {
            return;
        }
        if page == Page::Chat {
            self.stack.set(Vec::new());
        } else {
            self.stack.write().push(now);
        }
        self.finding.set(false);
        self.current.set(page);
    }

    /// Puts something over the conversation. A file with changes that are not saved asks first.
    pub fn lay_over(&mut self, cover: Cover) {
        if *self.unsaved.peek() && self.cover.peek().as_ref() != Some(&cover) {
            self.ask_close += 1;
        } else {
            self.cover.set(Some(cover));
        }
    }

    /// Closes what lies on top of the page; `false` when nothing does.
    pub fn close_top(&mut self) -> bool {
        if self.sheet.peek().is_some() {
            self.sheet.set(None);
        } else if *self.popover.peek() {
            self.popover.set(false);
        } else if *self.finding.peek() {
            self.finding.set(false);
        } else if self.cover.peek().is_some() {
            if *self.unsaved.peek() {
                self.ask_close += 1;
            } else {
                self.cover.set(None);
            }
        } else if self.preview.peek().is_some() {
            self.preview.set(None);
        } else {
            return false;
        }
        true
    }

    /// Closes the open project and shows the projects: the page with all of them when it was
    /// opened there, else where coding starts.
    pub fn leave_project(&mut self) {
        self.project.set(None);
        let from_all = self.stack.peek().last() == Some(&Page::Projects);
        if self.get() == Page::Code && from_all {
            self.stack.write().pop();
            self.current.set(Page::Projects);
        } else {
            self.set(Page::Code);
        }
    }

    /// Makes room for something asked from outside. `false` when a file with changes that are not
    /// saved is open: leaving would lose them, so that asks first.
    pub fn clear(&mut self) -> bool {
        let free = !*self.unsaved.peek();
        self.sheet.set(None);
        self.popover.set(false);
        self.finding.set(false);
        if free {
            while self.close_top() {}
        } else {
            self.ask_close += 1;
        }
        free
    }

    /// Returns to the previous page, or the chat when there is none.
    pub fn back(&mut self) {
        if self.close_top() {
            return;
        }
        if self.get() == Page::Code && self.project.peek().is_some() {
            self.leave_project();
            return;
        }
        let prev = self.stack.write().pop().unwrap_or(Page::Chat);
        self.current.set(prev);
    }
}

impl Default for Nav {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_is_left_to_where_it_was_opened() {
        let dom = VirtualDom::new(|| rsx! {});
        dom.in_scope(ScopeId::ROOT, || {
            let mut nav = Nav::new();
            nav.set(Page::Code);
            nav.project.set(Some("a".into()));
            nav.back();
            assert_eq!((nav.get(), nav.project.cloned()), (Page::Code, None));
            nav.set(Page::Projects);
            nav.project.set(Some("b".into()));
            nav.set(Page::Code);
            nav.back();
            assert_eq!((nav.get(), nav.project.cloned()), (Page::Projects, None));
            nav.back();
            assert_eq!(nav.get(), Page::Code);
            nav.back();
            assert_eq!(nav.get(), Page::Chat);
        });
    }
}
