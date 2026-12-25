//! What the message box offers while typing: `/` commands and `@` file names.

use crate::agent::context::helpers::Order;
use crate::config::code_strings as text;
use crate::state::session::Sheet;

/// Something the message box can do besides sending words.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    New,
    Undo,
    Compact,
    Preview,
    Files,
    /// Changes, commits and branches.
    Source,
    /// A shell in the project's folder.
    Terminal,
    /// Ask, Auto and Plan, as (auto, plan).
    Mode(bool, bool),
    Sheet(Sheet),
    /// A ready-made request.
    Say(&'static str),
}

/// Every command with its name and what it does.
pub fn commands() -> Vec<(&'static str, &'static str, Command)> {
    vec![
        ("new", text::CMD_NEW, Command::New),
        ("chats", text::CMD_TALKS, Command::Sheet(Sheet::CodeTalks)),
        ("model", text::CMD_MODEL, Command::Sheet(Sheet::CodeModel)),
        ("files", text::CMD_FILES, Command::Files),
        ("git", text::CMD_GIT, Command::Source),
        ("terminal", text::CMD_TERMINAL, Command::Terminal),
        ("preview", text::CMD_PREVIEW, Command::Preview),
        ("undo", text::CMD_UNDO, Command::Undo),
        ("plan", text::PLAN_HINT, Command::Mode(false, true)),
        ("ask", text::ASK_HINT, Command::Mode(false, false)),
        ("auto", text::AUTO_HINT, Command::Mode(true, false)),
        (
            "review",
            text::CMD_REVIEW,
            Command::Say(text::REVIEW_PROMPT),
        ),
        ("init", text::CMD_INIT, Command::Say(text::INIT_PROMPT)),
        (
            "context",
            text::CMD_CONTEXT,
            Command::Sheet(Sheet::CodeContext),
        ),
        ("compact", text::CMD_COMPACT, Command::Compact),
        (
            "options",
            text::CMD_OPTIONS,
            Command::Sheet(Sheet::CodeOptions),
        ),
    ]
}

/// The command that is written out in full, so sending it runs it.
pub fn typed_out(words: &str) -> Option<Command> {
    let name = words.trim().strip_prefix('/')?.to_lowercase();
    commands()
        .into_iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, _, c)| c)
}

/// What picking a suggestion does.
#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    Do(Command),
    /// The draft becomes this.
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hint {
    pub label: String,
    pub detail: String,
    pub pick: Pick,
}

/// Most suggestions shown at once.
const MOST: usize = 8;

/// The file name being typed after `@`, when the draft ends in one.
pub fn mention(draft: &str) -> Option<&str> {
    let word = draft.rsplit(char::is_whitespace).next()?;
    word.strip_prefix('@')
}

/// Suggestions for what stands in the box.
pub fn hints(draft: &str, files: &[String], own: &[Order]) -> Vec<Hint> {
    if let Some(typed) = draft.strip_prefix('/') {
        if typed.contains(char::is_whitespace) {
            return Vec::new();
        }
        let typed = typed.to_lowercase();
        return commands()
            .into_iter()
            .filter(|(name, _, _)| name.starts_with(&typed))
            .map(|(name, detail, c)| Hint {
                label: format!("/{name}"),
                detail: detail.to_string(),
                pick: Pick::Do(c),
            })
            // The app's own names come first; a project's may add to them, not replace them.
            .chain(
                own.iter()
                    .filter(|o| o.name.starts_with(&typed))
                    .filter(|o| commands().iter().all(|(n, _, _)| *n != o.name))
                    .map(|o| Hint {
                        label: format!("/{}", o.name),
                        detail: o.about.clone(),
                        pick: Pick::Text(format!("/{} ", o.name)),
                    }),
            )
            .collect();
    }
    let Some(typed) = mention(draft) else {
        return Vec::new();
    };
    let want = typed.to_lowercase();
    if files.iter().any(|f| f.eq_ignore_ascii_case(typed)) {
        return Vec::new();
    }
    let head = &draft[..draft.len() - typed.len()];
    let mut found: Vec<&String> = files
        .iter()
        .filter(|f| f.to_lowercase().contains(&want))
        .collect();
    // Names that begin with what was typed come first, then short paths.
    found.sort_by_key(|f| {
        let name = f.rsplit('/').next().unwrap_or(f).to_lowercase();
        (!name.starts_with(&want), f.len())
    });
    found
        .into_iter()
        .take(MOST)
        .map(|f| Hint {
            label: f.rsplit('/').next().unwrap_or(f).to_string(),
            detail: f.clone(),
            pick: Pick::Text(format!("{head}{f} ")),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_and_files_are_suggested_where_they_belong() {
        let files: Vec<String> = ["src/app.js", "app.css", "docs/my app.md"]
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        assert_eq!(hints("/", &files, &[]).len(), commands().len());
        let own = [Order {
            name: "explore".into(),
            about: "x".into(),
            words: "y".into(),
        }];
        assert_eq!(
            hints("/ex", &files, &own)[0].pick,
            Pick::Text("/explore ".into())
        );
        assert_eq!(hints("/pr", &files, &[])[0].label, "/preview");
        assert_eq!(typed_out("/Compact "), Some(Command::Compact));
        assert!(typed_out("/comp").is_none() && typed_out("compact").is_none());
        assert!(hints("/preview now", &files, &[]).is_empty());
        assert!(
            hints("mail me a@b", &files, &[]).is_empty() && hints("hello", &files, &[]).is_empty()
        );
        let found = hints("fix @app", &files, &[]);
        assert_eq!(found[0].detail, "app.css");
        assert_eq!(found[1].pick, Pick::Text("fix @src/app.js ".into()));
        assert!(hints("see @app.css", &files, &[]).is_empty());
    }
}
