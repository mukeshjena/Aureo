//! The text protocol between the model and the app: `<aureo:…>` tags in the reply.

mod action;
mod arriving;
pub mod ask;
mod body;
mod job;
mod place;

use super::dialect;
pub use super::plan::{reminder, settle, steps, Step, StepState};
pub use action::Action;
use arriving::broken_off;
pub use arriving::{arriving, writing};
pub use body::attr as attribute;
pub use body::commands as shell_line;
pub use body::heredoc::{begins as writes_file, split as files_of, Written};
use body::{attr, commands, file_body, hunks};
pub use place::{announces, ends_sentence, lean};
use place::{close, next_tag};

use crate::learn::{next, Fence};

/// Everything found in one reply.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parsed {
    /// The reply without the tags.
    pub prose: String,
    pub actions: Vec<Action>,
    /// A write or append the reply was cut off inside; holds the whole lines that arrived.
    pub cut: Option<Action>,
    /// The newest plan in the reply; empty when it has none.
    pub plan: Vec<Step>,
    /// Messages the person may want to send next.
    pub next: Vec<String>,
    /// Finished files it hands to the person.
    pub files: Vec<String>,
    /// Tags that could not be understood, to tell the model.
    pub errors: Vec<String>,
}

impl Parsed {
    /// True when the reply says nothing and asks for nothing.
    pub fn is_blank(&self) -> bool {
        self.prose.is_empty()
            && self.actions.is_empty()
            && self.cut.is_none()
            && self.plan.is_empty()
            && self.files.is_empty()
            && self.errors.is_empty()
    }
}

const OPEN: &str = "<aureo:";
const BLOCK: [&str; 3] = ["write", "append", "edit"];
const TOLD: [&str; 3] = ["run", "agent", "mcp"];

fn run_of(tag: &str, command: String) -> Action {
    Action::Run {
        command,
        background: in_background(tag),
        about: attr(tag, "about").unwrap_or_default().trim().to_string(),
    }
}

/// A call of a tool of an MCP server; its values are JSON between the tags.
fn mcp_of(tag: &str, inner: &str) -> Result<Action, String> {
    let need = |name: &str| attr(tag, name).ok_or(format!("<aureo:mcp> needs a {name} attribute"));
    let (server, tool) = (need("server")?, need("tool")?);
    let args = match inner
        .trim()
        .trim_matches('`')
        .trim_start_matches("json")
        .trim()
    {
        "" => "{}".to_string(),
        text => text.to_string(),
    };
    if !serde_json::from_str::<serde_json::Value>(&args).is_ok_and(|v| v.is_object()) {
        return Err(format!("the values for {tool} are not a JSON object"));
    }
    Ok(Action::Mcp { server, tool, args })
}

/// A block that is neither a file nor a plan: commands, work for a helper, a call of a tool.
fn told(name: &str, tag: &str, inner: &str) -> Result<Action, String> {
    match name {
        "run" => match commands(inner, !cfg!(windows)) {
            c if c.trim().is_empty() => Err("<aureo:run> has no command".into()),
            c => Ok(run_of(tag, c)),
        },
        "mcp" => mcp_of(tag, inner),
        _ if inner.trim().is_empty() => Err("<aureo:agent> has no task".into()),
        _ => Ok(Action::Agent {
            kind: attr(tag, "type").unwrap_or_default(),
            about: attr(tag, "about").unwrap_or_else(|| "Helper".into()),
            task: inner.trim().to_string(),
        }),
    }
}

fn in_background(tag: &str) -> bool {
    job::says_yes(tag, &["background", "run_in_background"])
}

fn simple(name: &str, tag: &str) -> Result<Action, String> {
    let path = attr(tag, "path");
    let need = || {
        path.clone()
            .ok_or_else(|| format!("<aureo:{name}> needs a path attribute"))
    };
    Ok(match name {
        "list" => Action::List {
            path: path.clone().unwrap_or_default(),
        },
        "read" => Action::Read {
            path: need()?,
            from: attr(tag, "from").and_then(|n| n.trim().parse().ok()),
            to: attr(tag, "to").and_then(|n| n.trim().parse().ok()),
        },
        "find" => Action::Find {
            pattern: attr(tag, "pattern").ok_or("<aureo:find> needs a pattern attribute")?,
        },
        "move" => Action::Move {
            path: need()?,
            to: attr(tag, "to").ok_or("<aureo:move> needs a to attribute")?,
        },
        "mkdir" => Action::Mkdir { path: need()? },
        "delete" => Action::Delete { path: need()? },
        "run" => run_of(
            tag,
            attr(tag, "command").ok_or("<aureo:run> needs the command between its tags")?,
        ),
        "search" => Action::Search {
            query: attr(tag, "query").ok_or("<aureo:search> needs a query attribute")?,
            path: path.clone().unwrap_or_default(),
            around: attr(tag, "around")
                .and_then(|n| n.trim().parse().ok())
                .unwrap_or(0),
        },
        "web" => Action::Web {
            query: attr(tag, "url")
                .or_else(|| attr(tag, "query"))
                .ok_or("<aureo:web> needs a query or url attribute")?,
        },
        "look" | "see" | "screenshot" => Action::Look {
            target: attr(tag, "url")
                .or(path)
                .ok_or("<aureo:look> needs a path or url attribute")?,
            pages: attr(tag, "pages").unwrap_or_default(),
        },
        "mcp" => mcp_of(tag, "")?,
        other if job::is_job(other) => job::read(other, tag),
        other => return Err(format!("unknown tool <aureo:{other}>")),
    })
}

/// `text` without the first letters of a tag that is still arriving on its last line.
fn without_open_tag(text: &str) -> &str {
    let line = text.rfind('\n').map_or(0, |n| n + 1);
    let last = text[line..].trim_start();
    let begun = |open: &str| open.starts_with(last);
    if !last.is_empty()
        && (begun(OPEN) || dialect::OPENINGS.into_iter().any(begun) || dialect::may_begin(last))
    {
        &text[..line]
    } else {
        text
    }
}

/// Splits a reply into its prose and its actions.
pub fn parse(reply: &str) -> Parsed {
    let reply = &*dialect::native(reply);
    let mut out = Parsed::default();
    let mut at = 0;
    while let Some(pos) = next_tag(reply, at) {
        out.prose.push_str(&reply[at..pos]);
        let after = &reply[pos + OPEN.len()..];
        let name: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphabetic() || *c == '_')
            .collect();
        if next::is_name(&name.to_lowercase()) {
            // In a code block it is an example, not a suggestion.
            let mut fence = Fence::default();
            for line in out.prose.lines() {
                fence.holds(line);
            }
            let len = if fence.open() {
                out.prose.push_str(OPEN);
                OPEN.len()
            } else {
                next::take(&reply[pos..], &mut out.next)
            };
            at = pos + len;
            continue;
        }
        // A question may well hold a `>`.
        let end = if ask::is_ask(&name) {
            ask::tag_end(after)
        } else {
            close(after)
        };
        let Some(close) = end else {
            // The reply stopped inside the opening tag.
            at = reply.len();
            out.errors.push("the last tag was not finished".into());
            break;
        };
        let tag = &after[..close];
        let body_start = pos + OPEN.len() + close + 1;
        let self_closed = tag.ends_with('/');
        let end_tag = format!("</aureo:{name}>");
        if name == "plan" && !self_closed {
            let rest = &reply[body_start..];
            let found = rest.find(&end_tag);
            out.plan = steps(&rest[..found.unwrap_or(rest.len())]);
            at = found.map_or(reply.len(), |f| body_start + f + end_tag.len());
            continue;
        }
        if name == "file" {
            let rest = &reply[body_start..];
            let found = (!self_closed).then(|| rest.find(&end_tag)).flatten();
            let inner = found.map_or("", |f| &rest[..f]);
            out.files.extend(crate::made::path_of(tag, inner));
            at = found.map_or(body_start, |f| body_start + f + end_tag.len());
            continue;
        }
        if ask::is_ask(&name) {
            let rest = &reply[body_start..];
            let found = (!self_closed).then(|| rest.find(&end_tag)).flatten();
            // Models often leave the last tag out, so what is there is taken as the question.
            let inner = match found {
                _ if self_closed => "",
                Some(f) => &rest[..f],
                None => rest,
            };
            match ask::read(tag, inner) {
                Some(q) => out.actions.push(Action::Ask(q)),
                None => out.errors.push("<aureo:ask> needs a question".into()),
            }
            at = match found {
                _ if self_closed => body_start,
                Some(f) => body_start + f + end_tag.len(),
                None => reply.len(),
            };
            continue;
        }
        if TOLD.contains(&name.as_str()) && !self_closed {
            let rest = &reply[body_start..];
            let found = rest.find(&end_tag);
            at = found.map_or(reply.len(), |f| body_start + f + end_tag.len());
            match found.map(|f| told(&name, tag, &rest[..f])) {
                Some(Ok(a)) => out.actions.push(a),
                Some(Err(e)) => out.errors.push(e),
                None => broken_off(&name, rest, &mut out),
            }
            continue;
        }
        if BLOCK.contains(&name.as_str()) && !self_closed {
            let Some(path) = attr(tag, "path") else {
                out.errors
                    .push(format!("<aureo:{name}> needs a path attribute"));
                at = body_start;
                continue;
            };
            let rest = &reply[body_start..];
            let found = rest.find(&end_tag);
            let raw = &rest[..found.unwrap_or(rest.len())];
            at = found.map_or(reply.len(), |f| body_start + f + end_tag.len());
            if name == "edit" {
                let h = hunks(raw);
                if found.is_none() {
                    out.errors
                        .push(format!("the edit of {path} was cut off; send it again"));
                } else if h.is_empty() {
                    out.errors
                        .push(format!("the edit of {path} has no SEARCH/REPLACE block"));
                } else {
                    out.actions.push(Action::Edit { path, hunks: h });
                }
                continue;
            }
            let mut content = file_body(raw, &path);
            if found.is_none() {
                // Keep only whole lines; the model continues after the last one.
                content = match raw.rfind('\n') {
                    Some(n) => file_body(&raw[..=n], &path),
                    None => String::new(),
                };
            }
            let action = if name == "write" {
                Action::Write { path, content }
            } else {
                Action::Append { path, content }
            };
            if found.is_some() {
                out.actions.push(action);
            } else {
                out.cut = Some(action);
            }
            continue;
        }
        match simple(&name, tag) {
            Ok(a) => out.actions.push(a),
            Err(e) => out.errors.push(e),
        }
        at = body_start;
    }
    out.prose
        .push_str(without_open_tag(&reply[at.min(reply.len())..]));
    if out.next.is_empty() {
        (out.prose, out.next) = next::split(&out.prose, true);
    }
    out.prose = without_ends(&out.prose);
    out
}

/// Prose without closing tags left over on lines of their own.
fn without_ends(prose: &str) -> String {
    let kept: Vec<&str> = prose
        .lines()
        .filter(|l| !(l.trim().starts_with("</aureo:") && l.trim().ends_with('>')))
        .collect();
    kept.join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggested_messages_are_neither_words_nor_work() {
        let reply = "All done.\n\n<aureo:next>\n- Add tests\n- Publish it\n</aureo:next>";
        let p = parse(reply);
        assert_eq!(p.next, ["Add tests", "Publish it"]);
        assert_eq!(p.prose, "All done.");
        assert!(p.actions.is_empty() && p.errors.is_empty());
        assert!(parse(&reply[11..]).is_blank());
        for cut in 11..reply.len() {
            assert_eq!(parse(&reply[..cut]).prose, "All done.", "{cut}");
        }
        let p = parse("All done.\n\n<next>\n- Add tests\n- Publish it\n</next>");
        assert_eq!((p.prose.as_str(), p.next.len()), ("All done.", 2));
        let shown = parse("Like this:\n```\n<aureo:next>\n- a\n```\nok");
        assert!(shown.next.is_empty() && shown.prose.ends_with("<aureo:next>\n- a\n```\nok"));
    }

    #[test]
    fn reads_writes_and_keeps_prose() {
        let p = parse("I will make it.\n<aureo:write path=\"a/index.html\">\n<h1>Hi</h1>\n</aureo:write>\n<aureo:read path=\"b.js\"/>\nDone.");
        assert_eq!(p.actions.len(), 2);
        assert_eq!(
            p.actions[0],
            Action::Write {
                path: "a/index.html".into(),
                content: "<h1>Hi</h1>\n".into()
            }
        );
        assert!(p.prose.contains("I will make it.") && p.prose.ends_with("Done."));
        assert!(!p.prose.contains("aureo:"));
    }

    #[test]
    fn finished_files_are_handed_over_without_words() {
        let p =
            parse("Here it is.\n<aureo:file path=\"out/cv.pdf\"/>\n<aureo:file>a.png</aureo:file>");
        assert_eq!(p.files, ["out/cv.pdf", "a.png"]);
        assert_eq!(p.prose, "Here it is.");
        assert!(p.actions.is_empty() && p.errors.is_empty());
        assert!(!parse("<aureo:file path=\"cv.pdf\"/>").is_blank());
    }

    #[test]
    fn a_tag_mentioned_in_a_sentence_is_not_run() {
        let p = parse("Use <aureo:delete path=\"x\"/> to delete.");
        assert!(p.actions.is_empty() && p.errors.is_empty());
    }

    #[test]
    fn a_fence_around_file_content_is_removed() {
        let p = parse("<aureo:write path=\"x.py\">\n```python\nprint(1)\n```\n</aureo:write>");
        assert_eq!(p.actions[0].target(), "x.py");
        assert!(matches!(&p.actions[0], Action::Write { content, .. } if content == "print(1)\n"));
    }

    #[test]
    fn a_cut_off_write_keeps_whole_lines() {
        let p = parse("<aureo:write path=\"x.js\">\nconst a = 1;\nconst b");
        assert!(p.actions.is_empty());
        assert!(
            matches!(p.cut, Some(Action::Write { ref content, .. }) if content == "const a = 1;\n")
        );
        assert_eq!(
            writing("<aureo:write path=\"x.js\">\nco"),
            Some(("write", "x.js".into()))
        );
        assert_eq!(writing("<aureo:write path=\"x\">\n</aureo:write>"), None);
    }

    #[test]
    fn plans_moves_and_ranges_are_read() {
        let p = parse(
            "<aureo:plan>\n- [x] look\n- [~] write\n* [ ] check\nnoise\n</aureo:plan>\n\
<aureo:move path='a.txt' to='b/a.txt'/>\n<aureo:read path=\"x\" from=\"5\" to=\"9\"/>\n<aureo:find pattern=\"*.css\"/>",
        );
        let states: Vec<_> = p.plan.iter().map(|s| (s.state, s.text.as_str())).collect();
        assert_eq!(
            states,
            [
                (StepState::Done, "look"),
                (StepState::Now, "write"),
                (StepState::Todo, "check")
            ]
        );
        assert_eq!(p.actions.len(), 3, "{:?}", p.errors);
        assert_eq!(p.actions[0].target(), "a.txt");
        assert_eq!(
            p.actions[1],
            Action::Read {
                path: "x".into(),
                from: Some(5),
                to: Some(9)
            }
        );
        assert!(p.prose.is_empty(), "{}", p.prose);
    }

    #[test]
    fn helpers_tools_and_descriptions_are_read() {
        let p = parse("<aureo:run about=\"Run the tests\">\nnpm test\n</aureo:run>\n<aureo:agent type=\"explore\" about=\"Find it\">\nWhere is x?\n</aureo:agent>\n<aureo:mcp server=\"docs\" tool=\"ask\">\n{\"q\": 1}\n</aureo:mcp>\n<aureo:mcp server=\"docs\" tool=\"ask\">no</aureo:mcp>\n<aureo:web url=\"https://a.b\"/>");
        let said: Vec<_> = p.actions.iter().map(|a| (a.op(), a.target())).collect();
        let want = [
            ("run", "npm test"),
            ("agent", "Find it"),
            ("mcp", "ask"),
            ("web", "https://a.b"),
        ];
        assert_eq!(said, want);
        assert_eq!((p.actions[0].about(), p.errors.len()), ("Run the tests", 1));
    }

    #[test]
    fn questions_are_read_as_actions() {
        let p = parse("I need to know.\n<aureo:ask question=\"a -> b?\">\n- Yes\n- No\n</aureo:ask>\n<aureo:ask question=\"Name?\"/>");
        let asked: Vec<_> = p.actions.iter().map(|a| (a.op(), a.target())).collect();
        assert_eq!(asked, [("ask", "a -> b?"), ("ask", "Name?")]);
        assert!(!p.actions[0].needs_a_yes() && p.prose == "I need to know.");
        assert!(parse("<aureo:ask>\n</aureo:ask>").errors.len() == 1);
    }

    #[test]
    fn needless_closing_tags_never_show() {
        assert!(parse("<tool_call>\n<function=aureo:read path=\"a").is_blank());
        for text in [
            "<aureo:read path=\"a\"/>\n</aureo:read>",
            "<aureo:read path=\"a\">\n</aureo:read>",
            "<aureo:read path=\"a\"></aureo:read>",
        ] {
            let p = parse(text);
            assert_eq!((p.actions.len(), p.prose.as_str()), (1, ""), "{text}");
        }
    }

    #[test]
    fn an_unfinished_plan_never_shows_as_text() {
        let p = parse("Okay.\n<aureo:plan>\n- [ ] one\n- [ ] tw");
        assert_eq!(p.prose, "Okay.");
        assert_eq!(p.plan.len(), 2);
        assert_eq!(parse("Hi\n<aureo:wri").prose, "Hi");
        assert_eq!(parse("Hi\n<au").prose, "Hi");
    }
}
