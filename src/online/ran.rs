//! Commands a chat ran, and the files it made. They are kept inside the reply that asked for them, so a chat reads
//! the same after a restart and the model sees what came of them.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use super::web::Look;
use crate::agent::protocol::ends_sentence;
use crate::agent::tools::dialect;
use crate::domain::{Message, MessageKind};
use crate::learn::Fence;
use crate::made;

const OPEN: &str = "\u{27e6}run\u{27e7}";
const CLOSE: &str = "\u{27e6}/run\u{27e7}";
const LOOK_OPEN: &str = "\u{27e6}look\u{27e7}";
const LOOK_CLOSE: &str = "\u{27e6}/look\u{27e7}";
/// How a model writes a command, and other ways models know.
const TAGS: [&str; 3] = ["<aureo:", "<tool_call", "<function="];
const RUN: &str = "<aureo:run";
/// Most bytes of output that are kept, and shown to the model.
const KEPT: usize = 24_000;

/// One command with its end.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ran {
    /// What it was for, in plain words.
    pub about: String,
    pub line: String,
    pub ok: bool,
    /// How it ended.
    pub head: String,
    /// What it printed, by its newest part.
    pub out: String,
    /// Files with a card that it made or changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub made: Vec<String>,
}

/// A reply in the order it came.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Words(String),
    Ran(Ran),
    Looked(Look),
    /// Files handed over at the end, by their paths in the chat's folder.
    Made(Vec<String>),
}

/// The newest part of an output, from the start of a line.
pub fn newest(out: &str) -> String {
    let out = out.trim_end();
    if out.len() <= KEPT {
        return out.to_string();
    }
    let from = (out.len() - KEPT..out.len()).find(|i| out.is_char_boundary(*i));
    let part = &out[from.unwrap_or(0)..];
    part.split_once('\n').map_or(part, |(_, r)| r).to_string()
}

fn stored(what: &impl Serialize, open: &str, close: &str) -> String {
    let json = serde_json::to_string(what).unwrap_or_default();
    // Output that holds these marks must not end the block.
    let json = json
        .replace('\u{27e6}', "\\u27e6")
        .replace('\u{27e7}', "\\u27e7");
    format!("\n{open}{json}{close}\n")
}

/// The command as it is stored in the reply.
pub fn block(ran: &Ran) -> String {
    stored(ran, OPEN, CLOSE)
}

/// The search as it is stored in the reply.
pub fn look_block(look: &Look) -> String {
    stored(look, LOOK_OPEN, LOOK_CLOSE)
}

pub fn pieces(text: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let words = |w: &str, out: &mut Vec<Piece>| {
        if !w.trim().is_empty() {
            out.push(Piece::Words(w.trim().to_string()));
        }
    };
    let mut rest = text;
    let marks = [
        (OPEN, CLOSE),
        (LOOK_OPEN, LOOK_CLOSE),
        (made::OPEN, made::CLOSE),
    ];
    let first = |rest: &str| {
        marks
            .into_iter()
            .filter_map(|(open, close)| Some((rest.find(open)?, open, close)))
            .min_by_key(|(at, ..)| *at)
    };
    while let Some((at, open, close)) = first(rest) {
        let Some(end) = rest[at..].find(close) else {
            break;
        };
        words(&rest[..at], &mut out);
        let json = &rest[at + open.len()..at + end];
        let piece = match open {
            OPEN => serde_json::from_str(json).map(Piece::Ran),
            LOOK_OPEN => serde_json::from_str(json).map(Piece::Looked),
            _ => serde_json::from_str(json).map(Piece::Made),
        };
        out.extend(piece);
        rest = &rest[at + end + close.len()..];
    }
    words(rest, &mut out);
    out
}

pub fn has(text: &str) -> bool {
    text.contains(OPEN) || text.contains(LOOK_OPEN) || text.contains(made::OPEN)
}

/// Whether the newest thing in a reply is a step, with no words after it yet.
pub fn ends_with_step(text: &str) -> bool {
    let text = text.trim_end();
    text.ends_with(CLOSE) || text.ends_with(LOOK_CLOSE)
}

/// Bytes of a remark at most, and of an end that can stand for the whole answer at least.
const REMARK: usize = 420;
const WHOLE: usize = 240;

/// The steps of a reply before its `end`, with talk about flaws and repairs cut to remarks, so
/// that the answer is said once. A short end leaves the last longer text; `None`: still at work.
pub fn quiet(before: &str, end: Option<&str>) -> String {
    let mut all = pieces(before);
    let mut keep = end.is_some_and(|e| without(e).trim().len() < WHOLE);
    for piece in all.iter_mut().rev() {
        let Piece::Words(words) = piece else { continue };
        if is_aside(words) || std::mem::take(&mut keep) {
            continue;
        }
        let first = words.split("\n\n").find(|p| is_aside(p)).unwrap_or("");
        *words = first.to_string();
    }
    let told = all.iter().map(|p| match p {
        Piece::Words(w) => format!("{w}\n\n"),
        Piece::Ran(r) => block(r),
        Piece::Looked(l) => look_block(l),
        Piece::Made(_) => String::new(),
    });
    told.collect()
}

/// Words between two steps that only say what comes next, unlike a part of the answer that was
/// written before a later step.
pub fn is_aside(words: &str) -> bool {
    let block = |l: &str| ["```", "#", "|", "$$"].iter().any(|m| l.starts_with(m));
    words.len() <= REMARK && !words.lines().any(|l| block(l.trim_start()))
}

/// The answer of a reply: what follows its last step and what was said at length before, or all
/// of it when there is neither.
pub fn answer(text: &str) -> Cow<'_, str> {
    let ends = [CLOSE, LOOK_CLOSE].map(|c| text.rfind(c).map_or(0, |at| at + c.len()));
    let (before, rest) = text.split_at(ends[0].max(ends[1]));
    let mut long: Vec<String> = pieces(before)
        .into_iter()
        .filter_map(|p| match p {
            Piece::Words(w) if !is_aside(&w) => Some(w),
            _ => None,
        })
        .collect();
    if long.is_empty() && without(rest).trim().is_empty() {
        return text.into();
    }
    if long.is_empty() {
        return rest.into();
    }
    long.push(rest.trim_start().to_string());
    long.join("\n\n").trim_end().to_string().into()
}

/// What the searches of a reply found, as (title, address), in the order of their numbers.
pub fn sources(text: &str) -> Vec<(String, String)> {
    if !text.contains(LOOK_OPEN) {
        return Vec::new();
    }
    let looks = pieces(text).into_iter().filter_map(|p| match p {
        Piece::Looked(l) => Some(l.hits),
        _ => None,
    });
    looks.flatten().map(|(t, u, _)| (t, u)).collect()
}

/// The files the commands of a reply made, the newest state of each.
pub fn made_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for piece in pieces(text) {
        let Piece::Ran(ran) = piece else { continue };
        for file in ran.made {
            if !out.contains(&file) {
                out.push(file);
            }
        }
    }
    out
}

/// The words alone, for copying, titles and reading aloud.
pub fn without(text: &str) -> String {
    if !has(text) {
        return text.to_string();
    }
    let words = pieces(text).into_iter().filter_map(|p| match p {
        Piece::Words(w) => Some(w),
        _ => None,
    });
    words.collect::<Vec<_>>().join("\n\n")
}

/// Words up to a command that is being written, which is not for reading. Code that shows such
/// a tag is, and so is a roadmap.
pub fn before_tag(words: &str) -> &str {
    let (mut at, mut fence) = (0, Fence::default());
    for line in words.split_inclusive('\n') {
        let begin = line.trim_start();
        let begun = dialect::begins(begin) || TAGS.iter().any(|t| begin.starts_with(t));
        let tag = !fence.holds(line) && begun;
        if tag && !crate::learn::roadmap::opens(begin) {
            return without_echo(words[..at].trim_end(), begin);
        }
        // Work may also follow a sentence on its line.
        let more = line.find(TAGS[0]).filter(|_| !tag && !fence.open());
        if let Some(pos) = more.filter(|p| ends_sentence(&line[..*p], &words[at + p..])) {
            return without_echo(words[..at + pos].trim_end(), &words[at + pos..]);
        }
        at += line.len();
    }
    words.trim_end()
}

/// Words without a shell block at their end that only shows the command that follows.
fn without_echo<'a>(words: &'a str, tag: &str) -> &'a str {
    let block = words
        .strip_suffix("```")
        .filter(|_| tag.starts_with(RUN))
        .and_then(|body| Some((body, body.rfind("```")?)));
    match block {
        Some((body, at)) if at == 0 || body[..at].ends_with('\n') => {
            let kind = body[at + 3..].lines().next().unwrap_or_default().trim();
            if ["bash", "sh", "shell", "console", "zsh", "cmd"].contains(&kind) {
                body[..at].trim_end()
            } else {
                words
            }
        }
        _ => words,
    }
}

/// What the command that is being written is for; empty until that is known.
pub fn on_its_way(words: &str) -> Option<String> {
    let begun = before_tag(words).len();
    let tag = words[begun..].rfind(RUN).map(|p| &words[begun + p..])?;
    let about = tag.split_once("about=\"").map(|(_, rest)| rest);
    let about = about.and_then(|rest| Some(rest.split_once('"')?.0));
    Some(about.unwrap_or_default().to_string())
}

/// Stands for a look at a page or a file where a command has its line.
pub const EYE: &str = "aureo look ";

/// The command as the model wrote it.
fn asked(ran: &Ran) -> String {
    if let Some(target) = ran.line.strip_prefix(EYE) {
        let target = target.replace('"', "'");
        return format!("<aureo:look path=\"{target}\"/>");
    }
    let about = ran.about.replace('"', "'");
    format!("<aureo:run about=\"{about}\">\n{}\n</aureo:run>", ran.line)
}

fn came(ran: &Ran) -> String {
    let out = match ran.out.trim() {
        "" => "(no output)",
        out => out,
    };
    if ran.line.starts_with(EYE) {
        return out.to_string();
    }
    let news = made::news(&ran.made);
    format!("Result of the command: {}\n{out}\n{news}", ran.head)
        .trim_end()
        .to_string()
}

/// The messages as the model had them: a reply with commands becomes its parts, each followed
/// by what the command printed. `fresh` is for the reply that is being written, which needs all
/// a search found; later a few words of each result are enough.
pub fn spread(path: Vec<Message>, fresh: bool) -> Vec<Message> {
    let mut out: Vec<Message> = Vec::with_capacity(path.len());
    for m in path {
        if m.kind != MessageKind::Assistant || !has(&m.content) {
            // Two messages of the person in a row are one to a model.
            match out.last_mut() {
                Some(l) if l.kind == MessageKind::User && m.kind == l.kind && l.id != m.id => {
                    l.content = format!("{}\n\n{}", l.content, m.content);
                }
                _ => out.push(m),
            }
            continue;
        }
        let part = |kind: MessageKind, content: String| Message {
            kind,
            content,
            ..m.clone()
        };
        let mut said = String::new();
        for p in pieces(&m.content) {
            match p {
                Piece::Words(w) => said = w,
                Piece::Ran(r) => {
                    let text = format!("{said}\n{}", asked(&r));
                    said.clear();
                    out.push(part(MessageKind::Assistant, text.trim().to_string()));
                    out.push(part(MessageKind::User, came(&r)));
                }
                Piece::Looked(l) => {
                    let query = l.query.replace('"', "'");
                    let text = format!("{said}\n<aureo:web query=\"{query}\"/>");
                    said.clear();
                    out.push(part(MessageKind::Assistant, text.trim().to_string()));
                    out.push(part(MessageKind::User, l.told(fresh)));
                }
                Piece::Made(files) => {
                    said = format!("{said}\n{}", made::written(&files));
                }
            }
        }
        if !said.is_empty() {
            out.push(part(MessageKind::Assistant, said.trim().to_string()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ran() -> Ran {
        Ran {
            about: "List".into(),
            line: "ls".into(),
            ok: true,
            head: "exit code 0".into(),
            out: "a \u{27e6}/run\u{27e7} b".into(),
            made: Vec::new(),
        }
    }

    #[test]
    fn talk_about_repairs_is_no_answer() {
        let long = |what: &str| format!("{what} {}", "words about it ".repeat(40));
        let step = block(&ran());
        let before = format!("{}{step}{}{step}", long("First"), long("A flaw"));
        let end = long("The deck is ready.");
        let calm = quiet(&before, Some(&end));
        assert_eq!(calm.matches(OPEN).count(), 2);
        assert!(
            !calm.contains("First") && !calm.contains("A flaw"),
            "{calm}"
        );
        assert_eq!(answer(&format!("{calm}{end}")).trim(), end.trim());
        let short = quiet(&before, Some("Done."));
        assert!(short.contains("A flaw") && !short.contains("First"));
    }

    #[test]
    fn a_reply_keeps_its_commands_in_order() {
        let text = format!("First.{}Then.", block(&ran()));
        let p = pieces(&text);
        assert_eq!(p.len(), 3, "{p:?}");
        assert_eq!(p[1], Piece::Ran(ran()));
        assert_eq!(without(&text), "First.\n\nThen.");
        assert_eq!(without("as is "), "as is ");
    }

    #[test]
    fn the_model_sees_the_command_and_its_result() {
        let m = |id: &str, kind, content: &str| Message {
            id: id.into(),
            chat_id: "c".into(),
            parent_id: None,
            kind,
            content: content.into(),
            reasoning: String::new(),
            profile_id: None,
            tokens_in: None,
            tokens_out: None,
            interrupted: false,
            created_at: 0,
            first_token_ms: None,
            total_ms: None,
            truncated: false,
        };
        let path = vec![
            m("1", MessageKind::User, "go"),
            m(
                "2",
                MessageKind::Assistant,
                &format!("Ok.{}", block(&ran())),
            ),
            m("3", MessageKind::User, "more"),
        ];
        let all = spread(path, false);
        assert_eq!(all.len(), 3);
        assert!(all[1].content.ends_with("ls\n</aureo:run>"));
        assert!(all[2].content.starts_with("Result") && all[2].content.ends_with("more"));
    }

    #[test]
    fn searches_keep_their_place_among_words_and_commands() {
        let look = Look {
            query: "tides".into(),
            from: 0,
            hits: vec![(
                "T".into(),
                "https://a.b".into(),
                "\u{27e6}/look\u{27e7} x".into(),
            )],
            limited: false,
        };
        let text = format!("Hm.{}{}So.", look_block(&look), block(&ran()));
        let p = pieces(&text);
        assert_eq!(p[1], Piece::Looked(look));
        assert!(matches!((&p[2], &p[3]), (Piece::Ran(_), Piece::Words(_))));
        assert_eq!(without(&text), "Hm.\n\nSo.");
        assert_eq!(answer(&text).trim(), "So.");
        let open = text.trim_end_matches("So.");
        assert_eq!((&*answer(open), &*answer("Hi")), (open, "Hi"));
        // An explanation written before a search is no aside.
        let told = "### Queues\nThey hold work.";
        let long = format!("{told}{}And so.", block(&ran()));
        assert_eq!(answer(&long), format!("{told}\n\nAnd so."));
        assert_eq!(
            sources(&text),
            [("T".to_string(), "https://a.b".to_string())]
        );
        assert!(!ends_with_step(&text) && ends_with_step(text.trim_end_matches("So.")));
    }

    #[test]
    fn files_stay_with_the_reply_and_out_of_its_words() {
        let mut made = ran();
        made.made = vec!["cv.html".into(), "cv.pdf".into()];
        let text = format!(
            "First.{}{}Done.{}",
            block(&made),
            block(&made),
            made::block(&["cv.pdf".to_string()])
        );
        assert_eq!(made_in(&text), ["cv.html", "cv.pdf"]);
        let all = pieces(&text);
        assert_eq!(all.last(), Some(&Piece::Made(vec!["cv.pdf".into()])));
        assert_eq!(without(&text), "First.\n\nDone.");
        // A reply can hold nothing but a file.
        let only = made::block(&["cv.pdf".to_string()]);
        assert!(has(&only) && without(&only).is_empty());
        assert!(came(&made).ends_with("New or changed files: cv.html, cv.pdf"));
    }

    #[test]
    fn replies_from_before_files_were_kept_still_read() {
        let old = r#"{"about":"a","line":"ls","ok":true,"head":"h","out":"o"}"#;
        let text = format!("{OPEN}{old}{CLOSE}");
        assert!(matches!(&pieces(&text)[..], [Piece::Ran(r)] if r.made.is_empty()));
    }

    #[test]
    fn a_command_on_its_way_is_not_shown() {
        assert_eq!(before_tag("I look.\n<aureo:run about"), "I look.");
        assert_eq!(before_tag("I look. <aureo:run about"), "I look.");
        assert_eq!(
            before_tag("Write `<aureo:run>` like this"),
            "Write `<aureo:run>` like this"
        );
        let twice = "I look.\n```bash\nls\n```\n<aureo:run about=\"List\">\nls";
        assert_eq!(before_tag(twice), "I look.");
        assert_eq!(on_its_way(twice).as_deref(), Some("List"));
        assert_eq!(on_its_way("I look.\n```bash\nls\n```"), None);
        let other = "Look:\n```rust\nfn a() {}\n```";
        assert_eq!(before_tag(&format!("{other}\n<aureo:run>")), other);
        let code = "Like this:\n```\n<aureo:run>\n```\nand so on";
        assert_eq!(before_tag(code), code);
        let road = "<aureo:roadmap title=\"a\">\n# b\n</aureo:roadmap>";
        assert_eq!(before_tag(&format!("{road}\n<aureo:run>")), road);
        assert_eq!(newest(&"line\n".repeat(4000)).len() % 5, 4);
    }
}
