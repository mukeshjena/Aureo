//! A question the model puts to the person: the `<aureo:ask>` block, read the same way in
//! coding and in chat.

use std::borrow::Cow;

use serde_json::Value;

use super::body::attr;
use crate::agent::dialect;

/// Most options that are offered.
const MOST: usize = 5;
const OPEN: &str = "<aureo:";

/// One answer on offer.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub title: String,
    /// Why one would pick it; may be empty.
    pub hint: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub question: String,
    /// Several options can be picked.
    pub multi: bool,
    /// Empty for an open question.
    pub options: Vec<Choice>,
}

impl Question {
    /// The question with its options as a list.
    pub fn as_text(&self) -> String {
        let mut out = self.question.clone();
        for c in &self.options {
            out.push_str(&format!("\n- {}", c.title));
            if !c.hint.is_empty() {
                out.push_str(&format!(": {}", c.hint));
            }
        }
        out
    }
}

/// A part of a text with questions in it.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Words(String),
    Ask(Question),
}

/// The names models give the tool that asks.
pub fn is_ask(name: &str) -> bool {
    let name = name.trim_start_matches("aureo:").replace('_', "");
    ["ask", "askuser", "askuserquestion", "askfollowupquestion"]
        .iter()
        .any(|n| name.eq_ignore_ascii_case(n))
}

/// Where the opening tag ends: the first `>` outside its quoted values.
pub fn tag_end(after: &str) -> Option<usize> {
    let (mut quote, mut last) = (None, ' ');
    for (i, c) in after.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '>' => return Some(i),
            None if last == '=' && (c == '"' || c == '\'') => quote = Some(c),
            None => {}
        }
        last = c;
    }
    None
}

fn clean(text: &str) -> String {
    text.replace("**", "").trim().to_string()
}

fn choice(line: &str) -> Choice {
    let line = clean(line);
    let (title, hint) = line.split_once(": ").unwrap_or((&line, ""));
    Choice {
        title: title.trim().trim_end_matches(':').to_string(),
        hint: hint.trim().to_string(),
    }
}

/// The words of an option line, without its bullet or number.
pub fn listed(line: &str) -> Option<&str> {
    let line = line.trim();
    let number = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let rest = ["- ", "* ", "\u{2022} "]
        .iter()
        .find_map(|b| line.strip_prefix(b))
        .or_else(|| {
            (number.len() < line.len())
                .then(|| number.strip_prefix(". ").or(number.strip_prefix(") ")))
                .flatten()
        })?;
    let rest = rest.trim_start();
    let boxed = rest.strip_prefix("[ ] ").or(rest.strip_prefix("[x] "));
    Some(boxed.unwrap_or(rest))
}

fn yes(value: &str) -> bool {
    ["yes", "true", "1", "multi", "multiple"]
        .iter()
        .any(|w| value.trim().eq_ignore_ascii_case(w))
}

fn field<'a>(v: &'a Value, names: &[&str]) -> Option<&'a Value> {
    names.iter().find_map(|n| v.get(n))
}

fn words(v: &Value, names: &[&str]) -> String {
    let found = field(v, names).and_then(Value::as_str);
    clean(found.unwrap_or_default())
}

/// Options given as a JSON list of words or of objects.
fn json_options(list: &[Value]) -> Vec<Choice> {
    list.iter()
        .map(|o| match o.as_str() {
            Some(s) => choice(s),
            None => Choice {
                title: words(o, &["label", "title", "value", "text", "name"]),
                hint: words(o, &["description", "hint", "explanation"]),
            },
        })
        .filter(|c| !c.title.is_empty())
        .collect()
}

const QUESTION: [&str; 4] = ["question", "prompt", "text", "message"];
const OPTIONS: [&str; 5] = ["options", "choices", "follow_up", "followup", "suggestions"];
const MULTI: [&str; 4] = ["multi", "multiple", "multiSelect", "allow_multiple"];

/// The question in a JSON object.
fn from_object(v: &Value) -> Question {
    let multi = field(v, &MULTI)
        .is_some_and(|m| m.as_bool().unwrap_or_else(|| m.as_str().is_some_and(yes)));
    let options = match field(v, &OPTIONS) {
        Some(Value::Array(list)) => json_options(list),
        Some(Value::String(text)) => options_of(text).1,
        _ => Vec::new(),
    };
    Question {
        question: words(v, &QUESTION),
        multi,
        options,
    }
}

/// The lines of a block as the words before the options, and the options.
fn options_of(body: &str) -> (String, Vec<Choice>) {
    if let Ok(Value::Array(list)) = serde_json::from_str::<Value>(body.trim()) {
        return (String::new(), json_options(&list));
    }
    let (mut said, mut options) = (Vec::new(), Vec::<Choice>::new());
    for line in body.lines().filter(|l| !l.trim_start().starts_with("```")) {
        match (listed(line), options.last_mut()) {
            (Some(words), _) => options.push(choice(words)),
            // A line set in below an option goes on with its explanation.
            (None, Some(last)) if line.starts_with([' ', '\t']) => {
                last.hint = format!("{} {}", last.hint, clean(line)).trim().to_string();
            }
            (None, None) if !line.trim().is_empty() => said.push(clean(line)),
            _ => {}
        }
    }
    (said.join(" "), options)
}

/// The question in a block, from its opening tag and what stands between the tags.
pub fn read(tag: &str, inner: &str) -> Option<Question> {
    let mut q = match serde_json::from_str::<Value>(inner.trim()) {
        Ok(v) if v.is_object() => from_object(&v),
        _ => {
            let (question, options) = options_of(inner);
            Question {
                question,
                multi: false,
                options,
            }
        }
    };
    if let Some(named) = attr(tag, "question").map(|n| clean(&n)) {
        if !named.is_empty() {
            q.question = named;
        }
    }
    q.multi |= MULTI.iter().any(|m| attr(tag, m).is_some_and(|v| yes(&v)));
    q.options.truncate(MOST);
    (!q.question.is_empty()).then_some(q)
}

/// A call in another tool format, written as blocks of the app's own.
pub fn native_tags(values: &[(String, String)], finished: bool) -> String {
    let object = values.iter().map(|(k, v)| {
        let parsed = serde_json::from_str::<Value>(v).ok();
        let parsed = parsed.filter(|p| p.is_array() || p.is_boolean());
        (
            k.clone(),
            parsed.unwrap_or_else(|| Value::String(v.clone())),
        )
    });
    let object = Value::Object(object.collect());
    let all = match object.get("questions") {
        Some(Value::Array(list)) => list.iter().map(from_object).collect(),
        _ => vec![from_object(&object)],
    };
    let mut out = String::new();
    for q in all.iter().filter(|q| !q.question.is_empty()) {
        let quote = if q.question.contains('"') { '\'' } else { '"' };
        let mut question = q.question.replace('\n', " ");
        if quote == '\'' {
            question = question.replace('\'', "\u{2019}");
        }
        let multi = if q.multi { "yes" } else { "no" };
        out.push_str(&format!(
            "<aureo:ask question={quote}{question}{quote} multi=\"{multi}\">\n"
        ));
        for c in &q.options {
            // A colon in the title would be read as the start of the explanation.
            out.push_str(&format!("- {}", c.title.replace(": ", " - ")));
            if !c.hint.is_empty() {
                out.push_str(&format!(": {}", c.hint.replace('\n', " ")));
            }
            out.push('\n');
        }
        if finished {
            out.push_str("</aureo:ask>\n");
        }
    }
    out
}

/// The next block that begins a line and is not inside fenced code.
fn next_block(text: &str) -> Option<(usize, &str)> {
    let (mut at, mut fenced) = (0, false);
    for line in text.split_inclusive('\n') {
        let start = line.trim_start();
        if start.starts_with("```") {
            fenced = !fenced;
        } else if let Some(after) = start.strip_prefix(OPEN).filter(|_| !fenced) {
            let name: String = after
                .chars()
                .take_while(|c| c.is_ascii_alphabetic() || *c == '_')
                .collect();
            if is_ask(&name) {
                let pos = at + line.len() - start.len();
                let name = &text[pos + OPEN.len()..pos + OPEN.len() + name.len()];
                return Some((pos, name));
            }
        }
        at += line.len();
    }
    None
}

/// `text` without the first letters of a block that is still arriving on its last line.
fn without_beginning(text: &str) -> &str {
    let line = text.rfind('\n').map_or(0, |n| n + 1);
    let last = text[line..].trim_start();
    let unnamed = !last.is_empty() && "<aureo:ask".starts_with(last);
    if unnamed || (last.starts_with(OPEN) && !last.contains('>')) {
        &text[..line]
    } else {
        text
    }
}

/// A reply in its words and questions. While it still arrives (`finished` is false) nothing
/// of an unfinished block shows.
pub fn parts(text: &str, finished: bool) -> Vec<Part> {
    let text: Cow<'_, str> = dialect::native(text);
    let mut out = Vec::new();
    let add = |words: &str, out: &mut Vec<Part>| {
        if !words.trim().is_empty() {
            out.push(Part::Words(words.trim_matches('\n').to_string()));
        }
    };
    let mut rest: &str = &text;
    while let Some((pos, name)) = next_block(rest) {
        add(&rest[..pos], &mut out);
        let after = &rest[pos + OPEN.len()..];
        let Some(close) = tag_end(after) else {
            rest = "";
            break;
        };
        let (tag, body) = (&after[..close], &after[close + 1..]);
        let end = format!("</aureo:{name}>");
        let found = body.find(&end);
        let inner = match found {
            _ if tag.ends_with('/') => "",
            Some(f) => &body[..f],
            None if finished => body,
            None => {
                rest = "";
                break;
            }
        };
        out.extend(read(tag, inner).map(Part::Ask));
        rest = match found {
            _ if tag.ends_with('/') => body,
            Some(f) => &body[f + end.len()..],
            None => "",
        };
    }
    add(
        if finished {
            rest
        } else {
            without_beginning(rest)
        },
        &mut out,
    );
    out
}

/// True when there may be a question in the text.
fn may_ask(text: &str) -> bool {
    text.contains(OPEN) || dialect::may_hold(text)
}

/// The words of a text without its questions, and the questions.
pub fn split(text: &str, finished: bool) -> (String, Vec<Question>) {
    if finished && !may_ask(text) {
        return (text.to_string(), Vec::new());
    }
    let (mut words, mut asked) = (Vec::new(), Vec::new());
    for part in parts(text, finished) {
        match part {
            Part::Words(w) => words.push(w),
            Part::Ask(q) => asked.push(q),
        }
    }
    (words.join("\n\n"), asked)
}

/// The text as plain words, each question with its options as a list. For reading aloud,
/// copying, sharing and export.
pub fn plain(text: &str) -> String {
    if !may_ask(text) {
        return text.to_string();
    }
    let parts = parts(text, true).into_iter().map(|p| match p {
        Part::Words(w) => w,
        Part::Ask(q) => q.as_text(),
    });
    parts.collect::<Vec<_>>().join("\n\n")
}

/// The message that answers the questions of one reply.
pub fn reply(asked: &[Question], answers: &[String]) -> String {
    match answers {
        [one] => one.clone(),
        _ => asked
            .iter()
            .zip(answers)
            .map(|(q, a)| format!("{} {a}", q.question))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

/// The options of `q` that the message `said` picked.
pub fn picked(q: &Question, said: &str) -> Vec<usize> {
    // Of several questions each has its own line, which begins with it.
    let mine = said
        .lines()
        .find_map(|l| l.strip_prefix(&q.question))
        .unwrap_or(said);
    let all = format!(", {}, ", mine.trim());
    let found = |c: &Choice| {
        if q.multi {
            all.contains(&format!(", {}, ", c.title))
        } else {
            mine.trim() == c.title
        }
    };
    (0..q.options.len())
        .filter(|i| found(&q.options[*i]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: &str = "Before I start:\n<aureo:ask question=\"Which database > file?\" multi=\"no\">\n- **SQLite (Recommended)**: one file, no server\n- Postgres: for many users\n</aureo:ask>";

    fn titles(q: &Question) -> Vec<&str> {
        q.options.iter().map(|c| c.title.as_str()).collect()
    }

    #[test]
    fn a_block_is_read_and_cut_out_of_the_words() {
        let (words, asked) = split(BLOCK, true);
        assert_eq!(words, "Before I start:");
        let q = &asked[0];
        assert_eq!(q.question, "Which database > file?");
        assert!(!q.multi);
        assert_eq!(titles(q), ["SQLite (Recommended)", "Postgres"]);
        assert_eq!(q.options[0].hint, "one file, no server");
        assert_eq!(
            plain(BLOCK),
            "Before I start:\n\nWhich database > file?\n- SQLite (Recommended): one file, no \
server\n- Postgres: for many users"
        );
    }

    #[test]
    fn other_ways_of_writing_it_are_understood() {
        let open = split("<aureo:ask question=\"Name?\"/>\nThanks", true);
        assert_eq!((open.0.as_str(), open.1[0].options.len()), ("Thanks", 0));
        let inside = split(
            "<aureo:ask_user multiple='true'>\nWhich ones?\n1. A\n2) B\n   more\n</aureo:ask_user>",
            true,
        );
        let q = &inside.1[0];
        assert_eq!((q.question.as_str(), q.multi), ("Which ones?", true));
        assert_eq!(
            (titles(q), q.options[1].hint.as_str()),
            (vec!["A", "B"], "more")
        );
        let six = "<aureo:ask question=\"q\">\n- 1\n- 2\n- 3\n- 4\n- 5\n- 6";
        assert_eq!(split(six, true).1[0].options.len(), 5);
        for name in ["ask_user", "AskUserQuestion", "ask_followup_question"] {
            let call = format!(
                "<tool_call>\n{{\"name\": \"{name}\", \"arguments\": {{\"question\": \"Say \\\"hi\\\"?\", \
\"options\": [\"Yes\", {{\"label\": \"No\", \"description\": \"not now\"}}]}}}}\n</tool_call>"
            );
            let q = split(&call, true).1.remove(0);
            assert_eq!(q.question, "Say \"hi\"?", "{name}");
            assert_eq!(
                (titles(&q), q.options[1].hint.as_str()),
                (vec!["Yes", "No"], "not now")
            );
        }
        let many = "<function=AskUserQuestion>\n<parameter=questions>\n[{\"question\": \"One?\", \
\"multiSelect\": true, \"options\": [{\"label\": \"a\"}]}, {\"question\": \"Two?\"}]\n</parameter>\n</function>";
        let asked = split(many, true).1;
        assert_eq!(asked.len(), 2);
        assert!(asked[0].multi && asked[1].question == "Two?");
    }

    #[test]
    fn nothing_of_the_block_shows_while_it_arrives() {
        for cut in 0..=BLOCK.len() {
            let (words, asked) = split(&BLOCK[..cut], false);
            assert!(
                !words.contains('<') && !words.contains("SQLite"),
                "{cut}: {words}"
            );
            assert_eq!(asked.len(), usize::from(cut == BLOCK.len()), "{cut}");
        }
    }

    #[test]
    fn a_block_shown_as_code_stays_as_it_is() {
        let text =
            "Like this:\n```\n<aureo:ask question=\"x\">\n</aureo:ask>\n```\nand `<aureo:ask>`.";
        assert_eq!(split(text, true), (text.to_string(), Vec::new()));
        assert_eq!(plain("a <b> c"), "a <b> c");
    }

    #[test]
    fn the_answer_marks_what_was_picked() {
        let mut q = split(BLOCK, true).1.remove(0);
        assert_eq!(picked(&q, "Postgres"), [1]);
        assert!(picked(&q, "neither").is_empty());
        q.multi = true;
        assert_eq!(picked(&q, "SQLite (Recommended), Postgres"), [0, 1]);
        let other = Question {
            question: "Port?".into(),
            multi: false,
            options: vec![choice("80")],
        };
        let both = [q.clone(), other.clone()];
        let said = reply(&both, &["Postgres".into(), "80".into()]);
        assert_eq!(
            (picked(&q, &said), picked(&other, &said)),
            (vec![1], vec![0])
        );
        assert_eq!(reply(&both[..1], &["x".into()]), "x");
    }
}
