//! The helpers a model can hand work to: three that are always there, and those a project
//! describes in its own files.

use crate::agent::workspace::Workspace;

/// Folders in which a project describes helpers, one Markdown file each.
const FOLDERS: [&str; 2] = [".aureo/agents", ".claude/agents"];
/// Most characters taken from such a file, and most helpers listed.
const KEPT: usize = 6000;
const LISTED: usize = 12;

#[derive(Debug, Clone, PartialEq)]
pub struct Helper {
    pub name: String,
    /// When to use it.
    pub about: String,
    /// What it is told.
    pub told: String,
    /// It only looks.
    pub reads_only: bool,
}

fn own() -> [Helper; 3] {
    let make = |name: &str, about: &str, told: &str, reads_only| Helper {
        name: name.into(),
        about: about.into(),
        told: told.into(),
        reads_only,
    };
    [
        make(
            "explore",
            "finds where and how something is done; only reads",
            "You explore the project to answer one question. Search first, read only the parts that \
matter, and follow the trail. Do not change anything. Answer with the facts found, each with its file \
and line numbers, and say plainly what you did not find.",
            true,
        ),
        make(
            "review",
            "looks over changes or files for real bugs; only reads",
            "You review code. Look for real bugs, unhandled cases and security problems, and check each \
suspicion in the code before you report it. Do not change anything. Answer with a short list, the most \
serious first, each with file, line, what goes wrong and how to fix it.",
            true,
        ),
        make(
            "general",
            "does a separate piece of work from start to end",
            "You carry out one piece of work completely, at the quality of an excellent engineer and \
designer, and check that it works: run it, and look at what can be seen with <aureo:look>. Answer with what you \
did, the files you changed and anything the others must know.",
            false,
        ),
    ]
}

/// One helper file: `name`, `description` and `tools` between `---` lines, then its instructions.
fn parse(file: &str, text: &str) -> Option<Helper> {
    let text = text.replace("\r\n", "\n");
    let (head, told) = match text
        .strip_prefix("---\n")
        .and_then(|t| t.split_once("\n---"))
    {
        Some((head, rest)) => (head.to_string(), rest.trim()),
        None => (String::new(), text.trim()),
    };
    let value = |key: &str| {
        let line = head
            .lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?;
        Some(line.trim().trim_matches(['"', '\'']).to_string()).filter(|v| !v.is_empty())
    };
    if told.is_empty() {
        return None;
    }
    let tools = value("tools").map(|t| t.to_lowercase());
    let changing = ["write", "edit", "bash", "run", "*"];
    Some(Helper {
        name: value("name").unwrap_or_else(|| file.trim_end_matches(".md").to_string()),
        about: value("description")
            .unwrap_or_else(|| "a helper of this project".into())
            .chars()
            .take(240)
            .collect(),
        told: told.chars().take(KEPT).collect(),
        reads_only: tools.is_some_and(|t| !changing.iter().any(|c| t.contains(c))),
    })
}

/// A command a person can type after `/`.
#[derive(Debug, Clone, PartialEq)]
pub struct Order {
    pub name: String,
    pub about: String,
    /// The request it stands for; `$ARGUMENTS` is what was typed after the name.
    pub words: String,
}

/// Commands the project describes in its own files, then one for each helper.
pub fn orders(ws: &Workspace) -> Vec<Order> {
    let mut list: Vec<Order> = Vec::new();
    for folder in [".aureo/commands", ".claude/commands"] {
        for e in ws.list(folder).unwrap_or_default() {
            if e.dir || !e.name.ends_with(".md") || list.len() >= LISTED {
                continue;
            }
            let text = ws.read(&format!("{folder}/{}", e.name)).unwrap_or_default();
            let Some(h) = parse(&e.name, &text) else {
                continue;
            };
            let name = e.name.trim_end_matches(".md").to_lowercase();
            if list.iter().all(|x| x.name != name) {
                list.push(Order {
                    name,
                    about: h.about,
                    words: h.told,
                });
            }
        }
    }
    for h in all(ws) {
        if list.iter().all(|x| x.name != h.name) {
            list.push(Order {
                words: format!("Give this to the {} helper: $ARGUMENTS", h.name),
                name: h.name,
                about: format!("Helper that {}", h.about),
            });
        }
    }
    list
}

/// The request behind `/name and more`, when one of `list` is meant.
pub fn written_out(list: &[Order], typed: &str) -> Option<String> {
    let typed = typed.trim().strip_prefix('/')?;
    let (name, rest) = typed.split_once(char::is_whitespace).unwrap_or((typed, ""));
    let o = list.iter().find(|o| o.name.eq_ignore_ascii_case(name))?;
    Some(if o.words.contains("$ARGUMENTS") {
        o.words.replace("$ARGUMENTS", rest.trim())
    } else {
        format!("{}\n\n{}", o.words, rest.trim()).trim().to_string()
    })
}

/// Every helper that can be asked. One of the project replaces one of the same name.
pub fn all(ws: &Workspace) -> Vec<Helper> {
    let mut list: Vec<Helper> = Vec::new();
    for folder in FOLDERS {
        for e in ws.list(folder).unwrap_or_default() {
            if e.dir || !e.name.ends_with(".md") || list.len() >= LISTED {
                continue;
            }
            let text = ws.read(&format!("{folder}/{}", e.name)).unwrap_or_default();
            if let Some(h) = parse(&e.name, &text) {
                if list.iter().all(|x| x.name != h.name) {
                    list.push(h);
                }
            }
        }
    }
    for h in own() {
        if list.iter().all(|x| x.name != h.name) {
            list.push(h);
        }
    }
    list
}

/// The helper called `kind`; without a name, or with an unknown one, the one for any work.
pub fn pick(ws: &Workspace, kind: &str) -> Helper {
    let kind = kind.trim().to_lowercase();
    let list = all(ws);
    let named = list.iter().find(|h| h.name.to_lowercase() == kind);
    let any = list.iter().find(|h| h.name == "general");
    named.or(any).cloned().unwrap_or_else(|| {
        let [_, _, general] = own();
        general
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_can_bring_its_own_helpers() {
        let h = parse(
            "x.md",
            "---\nname: tester\ndescription: \"runs tests\"\ntools: Read, Grep\n---\n\nTest it.\n",
        );
        let h = h.expect("helper");
        assert_eq!(
            (h.name.as_str(), h.about.as_str(), h.told.as_str()),
            ("tester", "runs tests", "Test it.")
        );
        assert!(h.reads_only);
        assert_eq!(parse("plain.md", "Do it.").expect("plain").name, "plain");
        assert!(parse("e.md", "---\nname: e\n---\n").is_none());
        let none = Workspace::Dir(std::env::temp_dir().join("aureo-no-such-folder"));
        assert_eq!(all(&none).len(), 3);
        assert_eq!(pick(&none, "Explore").name, "explore");
        assert_eq!(pick(&none, "whatever").name, "general");
    }

    #[test]
    fn typed_commands_become_requests() {
        let o = |name: &str, words: &str| Order {
            name: name.into(),
            about: String::new(),
            words: words.into(),
        };
        let list = [o("fix", "Fix issue $ARGUMENTS now."), o("tidy", "Tidy up.")];
        assert_eq!(
            written_out(&list, "/fix 12 ").as_deref(),
            Some("Fix issue 12 now.")
        );
        assert_eq!(
            written_out(&list, "/Tidy src").as_deref(),
            Some("Tidy up.\n\nsrc")
        );
        assert_eq!(written_out(&list, "/other"), None);
        assert_eq!(written_out(&list, "fix 12"), None);
    }
}
