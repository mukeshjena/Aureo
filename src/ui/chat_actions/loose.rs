//! Replies that would end with nothing to read: steps a chat does in another way than coding, and
//! steps it does not have at all.

use std::borrow::Cow;

use super::commands::Order;
use crate::agent::dialect::stray;
use crate::agent::files::workspace::Workspace;
use crate::agent::protocol::{self, Action, Written};
use crate::domain::{Message, MessageKind};
use crate::made;
use crate::online::ran;
use crate::providers::client::ClientError;
use crate::state::stream::{Failure, Outcome, Route};
use crate::state::Ctx;
use crate::ui::pages::chat_support::{new_message, store_notices};

/// Times a model is told that its last message led to nothing.
pub const TRIES: usize = 3;
/// Ends a file inside a command.
const END: &str = "AUREO_END";

/// A word for the shell, whatever is in it.
fn word(s: &str) -> String {
    let safe = |c: char| c.is_alphanumeric() || "._-/".contains(c);
    if !s.is_empty() && !s.starts_with('-') && s.chars().all(safe) {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn file(path: &str, content: &str, way: &str) -> Order {
    let folder = path.rsplit_once('/').map(|(dir, _)| dir);
    let make = folder
        .filter(|d| !d.is_empty())
        .map_or(String::new(), |d| format!("mkdir -p {} && ", word(d)));
    let line = format!(
        "{make}cat {way} {} <<'{END}'\n{}\n{END}",
        word(path),
        content.trim_end_matches('\n')
    );
    let name = path.rsplit('/').next().unwrap_or(path);
    Order::Run(format!("Write {name}"), line, false)
}

/// A step from coding as the command that does the same.
pub fn as_command(step: Action) -> Option<Order> {
    let run = |about: &str, line: String| Some(Order::Run(about.to_string(), line, false));
    match step {
        Action::Write { path, content } => Some(file(&path, &content, ">")),
        Action::Append { path, content } => Some(file(&path, &content, ">>")),
        Action::Read { path, from, to } => match (from, to) {
            (None, None) => run("Read a file", format!("cat {}", word(&path))),
            (from, to) => {
                let to = to.map_or("$".to_string(), |t| t.to_string());
                let lines = format!("{},{to}p", from.unwrap_or(1));
                run("Read a file", format!("sed -n '{lines}' {}", word(&path)))
            }
        },
        Action::List { path } => {
            let at = if path.is_empty() { "." } else { path.as_str() };
            run("Look at the folder", format!("ls -la {}", word(at)))
        }
        Action::Mkdir { path } => run("Make a folder", format!("mkdir -p {}", word(&path))),
        _ => None,
    }
}

/// Saves the files a command begins with.
pub fn save(root: &str, found: &Written) -> Result<(), String> {
    let ws = Workspace::open(root);
    for dir in &found.dirs {
        ws.mkdir(dir)?;
    }
    for f in &found.files {
        let mut body = match f.append && ws.has_file(&f.path) {
            true => ws.read(&f.path)?,
            false => String::new(),
        };
        body.push_str(&f.content);
        ws.write(&f.path, &body)?;
    }
    Ok(())
}

/// Takes calls of tools that do not exist out of a reply that says something besides.
pub fn tidy(reply: &mut String) {
    let clean = match stray::without(reply) {
        Cow::Owned(rest) if !rest.trim().is_empty() => rest,
        _ => return,
    };
    *reply = clean;
}

/// Whether nothing would be left to read of a reply that asks for no step the chat has.
pub fn is_blank(reply: &str) -> bool {
    let found = protocol::parse(reply);
    let asks = found.actions.iter().any(|a| matches!(a, Action::Ask(_)));
    !asks && found.files.is_empty() && ran::before_tag(&stray::without(reply)).trim().is_empty()
}

/// Whether a reply without such a step cannot be its end: it is blank, waits for a step that
/// will never come, or only says what it is going to do although there are `tools` for it.
/// `fresh` when it is work of which nothing is done yet.
pub fn is_lost(reply: &str, tools: bool, fresh: bool) -> bool {
    let found = protocol::parse(reply);
    let waits = found.actions.iter().any(|a| !matches!(a, Action::Ask(_)));
    let says = tools && found.next.is_empty() && protocol::announces(&found.prose, fresh);
    says || waits || found.cut.is_some() || is_blank(reply)
}

/// The reply, and what the model is told about it.
pub fn again(chat: &str, reply: &str, terminal: bool, web: bool) -> [Message; 2] {
    let has = match (terminal, web) {
        (true, true) => {
            "Only <aureo:run>, <aureo:look> and <aureo:web> work in this chat, one at the end of a message."
        }
        (true, false) => "Only <aureo:run> and <aureo:look> work in this chat, one at the end of a message.",
        (false, true) => "Only <aureo:web> works in this chat, one at the end of a message.",
        (false, false) => "This chat has no tools.",
    };
    let next = match terminal {
        true => "Do that step with a command, or give the person the answer now in plain words.",
        false => "Give the person the answer now in plain words.",
    };
    let told =
        format!("Your last message led to nothing, and the person did not see it. {has} {next}");
    let new = |kind, words| new_message(chat, None, kind, words);
    [
        new(MessageKind::Assistant, reply.to_string()),
        new(MessageKind::User, told),
    ]
}

/// A reply that did things and then ended with nothing to read.
pub fn no_end(out: Outcome, before: &str) -> Failure {
    let mut partial = out.result;
    partial.text = before.to_string();
    Failure {
        error: ClientError::Empty,
        profile: Some(out.profile),
        partial,
        switches: Vec::new(),
        exhausted: out.exhausted,
    }
}

/// Notes the models that were switched on the way, and lets the one that answered go first for the
/// rest of this reply. Returns what the next message follows.
pub fn moved(
    ctx: &Ctx,
    chat: &str,
    parent: Option<String>,
    out: &mut Outcome,
    routes: &mut [Route],
    path: &mut Vec<Message>,
) -> Option<String> {
    let switches = std::mem::take(&mut out.switches);
    if let Some(at) = routes.iter().position(|r| r.profile.id == out.profile.id) {
        routes[..=at].rotate_right(1);
    }
    store_notices(ctx, chat, parent, &switches, path)
}

/// The end of a reply with the files it made as cards. `before` holds the commands it ran.
pub fn handed_over(ctx: &Ctx, end: &str, before: &str) -> String {
    let (words, named) = made::take(end);
    let files = made::chat_root(ctx)
        .map(|root| made::choose(&root, &named, &ran::made_in(before)))
        .unwrap_or_default();
    words + &made::block(&files)
}

#[cfg(test)]
mod tests {
    use super::super::commands::wanted;
    use super::*;
    use crate::agent::protocol::files_of;

    #[test]
    fn a_file_step_becomes_a_command_that_saves_the_same() {
        let reply =
            "Now the file.\n<aureo:write path=\"out/my list.py\">\nprint('hi $x')\n</aureo:write>";
        let (words, all) = wanted(reply, true, true);
        assert_eq!(words, "Now the file.");
        let [Order::Run(about, line, false)] = &all[..] else {
            panic!("{all:?}");
        };
        assert_eq!(about, "Write my list.py");
        let found = files_of(line);
        assert_eq!(found.dirs, ["out"]);
        assert_eq!(found.files[0].path, "out/my list.py");
        assert_eq!(found.files[0].content, "print('hi $x')\n");
        assert_eq!(found.rest, "");
        assert!(wanted(reply, false, true).1.is_empty());
    }

    #[test]
    fn odd_names_are_one_word() {
        assert_eq!(word("a/b-1.txt"), "a/b-1.txt");
        assert_eq!(word("it's; rm x"), "'it'\\''s; rm x'");
        assert_eq!(word("-rf"), "'-rf'");
    }

    #[test]
    fn a_reply_with_nothing_to_read_is_not_an_end() {
        let edit =
            "<aureo:edit path=\"a.py\">\n<<<<<<< SEARCH\na\n=======\nb\n>>>>>>> REPLACE\n</aureo:edit>";
        assert!(is_lost(edit, true, false) && is_blank(edit));
        let said = format!("I change it.\n{edit}");
        assert!(is_lost(&said, true, false) && !is_blank(&said));
        for end in ["Done, the file is ready.", "Use `ls`.\n```sh\nls\n```"] {
            assert!(!is_lost(end, true, false), "{end}");
        }
        let says = "Sure.\nFirst, let me look at the tools.";
        assert!(is_lost(says, true, false) && !is_lost(says, false, false));
    }

    #[test]
    fn files_are_saved_where_they_belong() {
        let root = std::env::temp_dir().join(format!("aureo-loose-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("folder");
        let at = root.to_string_lossy().to_string();
        for (words, way) in [("one", ">"), ("two", ">>")] {
            let Order::Run(_, line, _) = file("a/b.txt", words, way) else {
                panic!("a command");
            };
            save(&at, &files_of(&line)).expect("saved");
        }
        let all = std::fs::read_to_string(root.join("a/b.txt"));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(all.expect("file"), "one\ntwo\n");
    }
}
