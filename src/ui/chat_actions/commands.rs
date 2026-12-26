//! Commands in a chat: the model asks for one, it runs, and the result goes back to the model.

use std::path::PathBuf;

use super::loose;
use super::turn::Turn;
use crate::agent::context::prompt;
use crate::agent::engine::allowed;
use crate::agent::protocol::{self, files_of, shell_line, Action};
use crate::agent::run::Decision;
use crate::agent::shell;
use crate::config::code_strings as text;
use crate::made;
use crate::online::ran::{self, Ran};
use crate::state::Ctx;
use crate::storage::repos::{code, settings};
use crate::terminal::{machine, setup};
use crate::ui::code::projects::create::{workspace, workspace_dir};

/// Setting: whether chats may run commands.
pub const KEY_COMMANDS: &str = "chat.commands";
/// Most commands one reply can run, one after the other.
pub const ROUNDS: usize = 80;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Leave {
    Off,
    /// The usual way: what changes something waits for a yes, looking does not.
    Ask,
    Free,
}

impl Leave {
    pub fn of(ctx: &Ctx) -> Self {
        let kept = settings::get(&ctx.db, &ctx.owner_id, KEY_COMMANDS);
        match kept.ok().flatten().as_deref() {
            Some("off") => Self::Off,
            Some("free") => Self::Free,
            _ => Self::Ask,
        }
    }

    /// Whether a command has to wait for a yes. `known`: the person allowed exactly this one for
    /// good. What installs something is no exception.
    pub fn asks(self, line: &str, root: &str, known: bool) -> bool {
        let free = match self {
            Self::Off => false,
            Self::Ask => allowed::only_looks(line) && !allowed::grave(line, root),
            Self::Free => !allowed::grave(line, root),
        };
        !free && !known
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Ask => "ask",
            Self::Free => "free",
        }
    }
}

/// A command the person is asked about, and one that is running.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Going {
    pub about: String,
    pub line: String,
    /// The newest of what it prints.
    pub out: String,
    pub project: String,
    /// It waits for a yes.
    pub asks: bool,
}

/// What a chat is told about the terminal; nothing when it has none.
pub fn told(ctx: &Ctx) -> Option<String> {
    let leave = Leave::of(ctx);
    if leave == Leave::Off || !shell::possible() {
        return None;
    }
    let dir = workspace_dir(ctx);
    let how = prompt::chat_commands(leave == Leave::Free, &dir.to_string_lossy());
    Some(how + &crate::made::template::told(ctx))
}

/// What a reply asks the app to do before it goes on.
#[derive(Clone, PartialEq, Debug)]
pub enum Order {
    /// A command: what for, the line, and whether it goes on by itself.
    Run(String, String, bool),
    /// A web search, or the address of a page.
    Look(String),
    /// Pictures of a page, a document or a picture, and which pages of it.
    See(String, String),
}

/// The words of a reply, and what it asks for among the things it may use.
pub fn wanted(reply: &str, commands: bool, web: bool) -> (String, Vec<Order>) {
    let found = protocol::parse(reply).actions.into_iter();
    let all: Vec<_> = found
        .filter_map(|a| match a {
            Action::Run {
                command,
                background,
                about,
            } if commands => Some(Order::Run(about, command, background)),
            Action::Web { query } if web => Some(Order::Look(query)),
            Action::Look { target, pages } if commands => Some(Order::See(target, pages)),
            step if commands => loose::as_command(step),
            _ => None,
        })
        .collect();
    let words = if all.is_empty() {
        reply.trim().to_string()
    } else {
        ran::before_tag(reply).to_string()
    };
    (words, all)
}

/// The files with a card in the folder now; a large folder must not hold up the screen.
async fn seen(folder: Option<&PathBuf>) -> made::Seen {
    let Some(dir) = folder.cloned() else {
        return made::Seen::new();
    };
    let look = tokio::task::spawn_blocking(move || made::look(&dir));
    look.await.unwrap_or_default()
}

/// What a command installs, for the question about it; nothing for other commands.
pub fn installs(line: &str) -> Option<String> {
    const HEADS: [&str; 10] = [
        "aureo add ",
        "apt-get install ",
        "apt install ",
        "pip install ",
        "pip3 install ",
        "npm install ",
        "npm i ",
        "pnpm add ",
        "cargo install ",
        "winget install ",
    ];
    let mut names: Vec<&str> = Vec::new();
    for part in line.split(['\n', ';', '&', '|']) {
        let Some(rest) = HEADS.iter().find_map(|h| Some(part.split_once(h)?.1)) else {
            continue;
        };
        names.extend(rest.split_whitespace().filter(|w| !w.starts_with('-')));
    }
    names.dedup();
    (!names.is_empty()).then(|| names.join(", "))
}

impl Turn {
    /// Runs one command once the person agrees, or agreed to the same one before.
    pub async fn command(
        &self,
        ctx: &Ctx,
        (about, line, background): (String, String, bool),
    ) -> Ran {
        let mut ran = Ran {
            about,
            line,
            ..Ran::default()
        };
        let place = workspace(ctx).and_then(|id| {
            let p = code::get(&ctx.db, &ctx.owner_id, &id);
            p.map(|p| (id, p.root))
                .ok_or_else(|| text::FOLDER_FAILED.to_string())
        });
        let (project, root) = match place {
            Ok(place) => place,
            Err(why) => {
                ran.head = why;
                return ran;
            }
        };
        let going = |out: String, asks: bool| Going {
            about: ran.about.clone(),
            line: ran.line.clone(),
            out,
            project: project.clone(),
            asks,
        };
        // The app saves the files a command begins with itself; the shell gets what is left.
        let found = files_of(&ran.line);
        let (line, judged) = match found.files.is_empty() {
            true => (ran.line.clone(), ran.line.clone()),
            false => (
                shell_line(&found.rest, !cfg!(windows)),
                allowed::judged(&found),
            ),
        };
        if found.files.is_empty() && allowed::only_opens(&ran.line) {
            (ran.ok, ran.head) = (true, allowed::NO_NEED.to_string());
            return ran;
        }
        if let Some(why) = allowed::instead(&judged, &root) {
            ran.head = why;
            return ran;
        }
        let known = allowed::has(ctx, &self.chat_id, &ran.line);
        if Leave::of(ctx).asks(&judged, &root, known) {
            let said = self
                .runs
                .ask(&self.chat_id, going(String::new(), true))
                .await;
            match said {
                Decision::Allow => {}
                Decision::AllowAll => allowed::add(ctx, &self.chat_id, &ran.line),
                Decision::Reject => {
                    ran.head = text::RUN_REFUSED.to_string();
                    return ran;
                }
            }
        }
        let show = |out: String| {
            self.runs
                .update(&self.chat_id, |r| r.going = Some(going(out, false)))
        };
        show(String::new());
        if !line.is_empty() && !shell::ready() {
            if let Err(why) = setup::wait(&show).await {
                self.runs.update(&self.chat_id, |r| r.going = None);
                ran.head = why;
                return ran;
            }
            show(String::new());
        }
        let folder = made::folder(&root);
        let before = seen(folder.as_ref()).await;
        let temp = machine::temp();
        let before_temp = seen(temp.as_ref()).await;
        if let Err(why) = loose::save(&root, &found) {
            self.runs.update(&self.chat_id, |r| r.going = None);
            ran.head = why;
            return ran;
        }
        if line.is_empty() {
            self.runs.update(&self.chat_id, |r| r.going = None);
            ran.ok = true;
            ran.head = "exit code 0".to_string();
            ran.made = made::fresh(&before, &seen(folder.as_ref()).await);
            return ran;
        }
        let order = shell::Order {
            dir: std::path::Path::new(&root),
            line: &line,
            project: &project,
            background,
            job: None,
            patience: shell::LIMIT,
        };
        // Stop ends the command from outside.
        let done = shell::run(order, show, std::future::pending()).await;
        self.runs.update(&self.chat_id, |r| r.going = None);
        ran.ok = done.code == Some(0) || done.left.is_some();
        ran.head = match (done.left, done.why, done.code) {
            (Some(Some(url)), ..) => format!("{} {url}", text::GOES_ON_AT),
            (Some(None), ..) => text::STILL_RUNNING.to_string(),
            (_, Some(why), _) => why,
            (_, _, Some(code)) => format!("exit code {code}"),
            _ => "it ended without an exit code".to_string(),
        };
        ran.out = ran::newest(&done.output);
        ran.made = made::fresh(&before, &seen(folder.as_ref()).await);
        if let (Some(temp), Some(to), false) = (
            temp,
            folder.clone(),
            ran.made.iter().any(|f| made::wanted(f)),
        ) {
            let bring = move || made::rescue(&temp, &before_temp, &to);
            let brought = tokio::task::spawn_blocking(bring).await;
            let brought = brought.unwrap_or_default();
            if !brought.is_empty() {
                let names = brought.join(", ");
                ran.out.push_str(&format!(
                    "\n{names} was made outside of the current folder, so the app copied it there."
                ));
                ran.made.extend(brought);
            }
        }
        ran.out.push_str(&made::formulas(folder, &ran.made).await);
        ran
    }
}

#[cfg(test)]
mod tests {
    use super::{installs, wanted, Leave, Order};

    #[test]
    fn only_who_wants_to_be_asked_is_asked() {
        for line in [
            "aureo add pdf",
            "apt-get install -y pandoc",
            "pip install python-pptx",
        ] {
            assert!(Leave::Ask.asks(line, "/p", false), "{line}");
            assert!(!Leave::Ask.asks(line, "/p", true), "{line}");
            assert!(!Leave::Free.asks(line, "/p", false), "{line}");
        }
    }

    #[test]
    fn the_question_names_what_is_installed() {
        let of = |l: &str| installs(l);
        assert_eq!(of("aureo add pdf office").as_deref(), Some("pdf, office"));
        assert_eq!(
            of("apt-get update && apt-get install -y pandoc").as_deref(),
            Some("pandoc")
        );
        assert!(of("ls -la").is_none() && of("npm install").is_none());
    }

    #[test]
    fn a_reply_is_split_into_words_and_commands() {
        let (words, all) = wanted(
            "I look.\n<aureo:run about=\"List\">\nls -la\n</aureo:run>\nIt shows",
            true,
            true,
        );
        assert_eq!(words, "I look.");
        assert_eq!(all, [Order::Run("List".into(), "ls -la".into(), false)]);
        assert_eq!(wanted("Just words. ", true, true).0, "Just words.");
        let web = "<aureo:web query=\"tides today\"/>";
        assert_eq!(
            wanted(web, false, true).1,
            [Order::Look("tides today".into())]
        );
        assert!(wanted(web, true, false).1.is_empty());
    }
}
