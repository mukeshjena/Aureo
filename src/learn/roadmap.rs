//! One phase of a learning roadmap: the `<aureo:roadmap>` block. It is written line by line, so
//! small models get it right and it can be shown while it arrives.

mod lines;
#[cfg(test)]
mod tests;

use super::{attr, Fence};
use crate::agent::protocol::ask::listed;
use lines::{
    because, heading, option, other_phases, over_quiz, phase_name, phases_in, phases_line,
    question, told_answer, topic_title,
};

/// Most phases that are shown.
const MOST: usize = 12;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Topic {
    pub title: String,
    /// Theory and exercises as Markdown.
    pub body: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Quiz {
    /// Markdown, as code may belong to the question.
    pub question: String,
    pub options: Vec<String>,
    /// The options that are right, usually one.
    pub right: Vec<usize>,
    pub why: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Roadmap {
    pub title: String,
    /// Which phase this is, from 1.
    pub phase: usize,
    pub name: String,
    /// The names of all phases.
    pub phases: Vec<String>,
    pub intro: String,
    pub topics: Vec<Topic>,
    pub quiz: Vec<Quiz>,
    /// Nothing more will come.
    pub whole: bool,
}

/// The names models give the block.
pub fn is_name(name: &str) -> bool {
    matches!(
        name.replace(['_', '-'], "").as_str(),
        "roadmap" | "course" | "studyplan" | "learningpath" | "curriculum"
    )
}

/// Whether the line opens such a block.
pub fn opens(line: &str) -> bool {
    let name = line.strip_prefix(super::OPEN).unwrap_or_default();
    let end = name.find(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '-'));
    is_name(&name[..end.unwrap_or(name.len())].to_lowercase())
}

/// Whether a reply holds a roadmap.
pub fn within(reply: &str) -> bool {
    reply.lines().any(|l| opens(l.trim_start()))
}

/// Letters and digits alone, to tell whether two names are the same.
pub fn plain_name(name: &str) -> String {
    let kept = name.chars().filter(|c| c.is_alphanumeric());
    kept.flat_map(char::to_lowercase).collect()
}

impl Roadmap {
    /// Whether both are phases of one course.
    pub fn same_course(&self, other: &Self) -> bool {
        plain_name(&self.title) == plain_name(&other.title)
            || (self.phases.len() > 1 && self.phases == other.phases)
    }

    /// The name of phase `n`, from 1; empty when it is not known.
    pub fn phase_name(&self, n: usize) -> &str {
        let at = n.checked_sub(1).and_then(|i| self.phases.get(i));
        at.map_or("", String::as_str)
    }

    /// The number of the phase after this one.
    pub fn next_phase(&self) -> Option<usize> {
        (self.phase < self.phases.len()).then_some(self.phase + 1)
    }
}

/// What the lines belong to.
#[derive(Clone, Copy, PartialEq)]
enum At {
    Intro,
    /// The list of phases.
    Phases,
    Topic,
    Question,
    Why,
}

impl Quiz {
    /// Marks the option that "Answer: ..." names.
    fn settle(&mut self, answer: &str) {
        let same = plain_name(answer);
        let named = self.options.iter().position(|o| plain_name(o) == same);
        let letter = || {
            let mut c = answer.chars();
            let first = c.next().filter(char::is_ascii_alphabetic)?;
            let alone = c.next().is_none_or(|n| !n.is_alphanumeric());
            alone.then(|| (first.to_ascii_lowercase() as usize) - ('a' as usize))
        };
        if let Some(at) = named.or_else(letter).filter(|i| *i < self.options.len()) {
            self.right = vec![at];
        }
    }

    fn fits(&self) -> bool {
        self.options.len() > 1 && !self.right.is_empty()
    }

    /// The question as text, for when it cannot be asked.
    fn as_text(&self) -> String {
        let options = self.options.iter().map(|o| format!("\n- {o}"));
        let mut out = format!("{}{}", self.question, options.collect::<String>());
        if !self.why.is_empty() {
            out.push_str(&format!("\n\n{}", self.why));
        }
        out
    }
}

fn push(text: &mut String, line: &str) {
    text.push_str(line);
    text.push('\n');
}

/// What has been read so far.
struct Reader {
    road: Roadmap,
    at: At,
    /// Level of the headings that begin a topic, once the first was seen.
    level: Option<usize>,
}

impl Reader {
    /// Adds a line to whatever is being written.
    fn go_on(&mut self, line: &str) {
        let r = &mut self.road;
        match (self.at, r.topics.last_mut(), r.quiz.last_mut()) {
            (At::Topic, Some(t), _) => push(&mut t.body, line),
            (At::Question, _, Some(q)) if q.options.is_empty() => push(&mut q.question, line),
            (At::Question | At::Why, _, Some(q)) => {
                self.at = At::Why;
                push(&mut q.why, line);
            }
            _ => push(&mut r.intro, line),
        }
    }

    fn topic(&mut self, level: usize, title: &str) {
        if self.road.topics.is_empty() {
            self.level = Some(level);
        }
        self.at = At::Topic;
        self.road.topics.push(Topic {
            title: topic_title(title),
            body: String::new(),
        });
    }

    /// The only heading so far names the phase, and the topics stand one level below it.
    fn only_named(&self) -> bool {
        let [t] = self.road.topics.as_slice() else {
            return false;
        };
        let title = plain_name(&t.title);
        let known = [&self.road.name, &self.road.title].map(|n| plain_name(n));
        t.body.trim().is_empty() && (title.starts_with("phase") || known.contains(&title))
    }

    fn question(&mut self, words: String) {
        // A heading right above the questions belongs to them.
        if let Some(t) = self.road.topics.last_mut().filter(|_| self.at == At::Topic) {
            let body = t.body.trim_end();
            let last = body.rfind('\n').map_or(0, |n| n + 1);
            if heading(body[last..].trim()).is_some() {
                t.body.truncate(last);
            }
            if t.body.trim().is_empty() {
                self.road.topics.pop();
            }
        }
        self.at = At::Question;
        let question = format!("{words}\n");
        self.road.quiz.push(Quiz {
            question,
            ..Quiz::default()
        });
    }

    /// Reads one line outside of code. `cut` marks a line that is still arriving.
    fn line(&mut self, line: &str, cut: bool) {
        let t = line.trim();
        let marks = t.chars().all(|c| "#?!-*+[]xX`~|<>/ ".contains(c));
        // Of a line that has only begun it cannot be told yet what it will be.
        if (cut && (marks || t.starts_with("</"))) || t.starts_with("</aureo:") {
            return;
        }
        if let Some((level, title)) = heading(t) {
            if self.road.topics.is_empty() && phases_line(t).is_some() {
                self.at = At::Phases;
                return;
            }
            if self.at == At::Topic && self.level.is_some_and(|l| level > l) {
                if !self.only_named() {
                    return self.go_on(line);
                }
                self.road.topics.clear();
            }
            return self.topic(level, &title);
        }
        if let Some(words) = question(t) {
            return self.question(words);
        }
        match self.at {
            // It may turn out to be the list of phases.
            At::Intro | At::Phases if cut => {}
            At::Intro | At::Phases if phases_line(t).is_some() => {
                self.at = At::Phases;
                self.road.phases = phases_in(phases_line(t).unwrap_or_default());
            }
            At::Intro if self.road.phases.is_empty() && other_phases(t).is_some() => {
                self.road.phases = phases_in(other_phases(t).unwrap_or_default());
            }
            At::Phases => match listed(t) {
                Some(name) => self.road.phases.push(phase_name(name)),
                None if t.is_empty() => {}
                None => {
                    self.at = At::Intro;
                    self.go_on(line);
                }
            },
            At::Question | At::Why => self.answer(line, t),
            _ => self.go_on(line),
        }
    }

    /// A line below a question.
    fn answer(&mut self, line: &str, t: &str) {
        let Some(q) = self.road.quiz.last_mut() else {
            return;
        };
        let begun = !q.options.is_empty();
        if let Some(answer) = told_answer(t).filter(|_| begun) {
            q.settle(&answer);
        } else if let Some(why) = because(t).filter(|_| begun) {
            self.at = At::Why;
            push(&mut q.why, &why);
        } else if let Some((words, right)) = option(line).filter(|_| self.at == At::Question) {
            if right {
                q.right.push(q.options.len());
            }
            q.options.push(words);
        } else if !(t.is_empty() && self.at == At::Question) {
            self.go_on(line);
        }
    }

    /// Topics written as a list instead of under headings.
    fn read_list(&mut self) {
        let list: Vec<Topic> = self
            .road
            .intro
            .lines()
            .filter_map(listed)
            .map(|l| l.replace("**", ""))
            .map(|l| {
                let (title, body) = l.split_once(": ").unwrap_or((&l, ""));
                Topic {
                    title: title.trim().to_string(),
                    body: body.trim().to_string(),
                }
            })
            .collect();
        if list.len() > 1 {
            let said = self.road.intro.lines().filter(|l| listed(l).is_none());
            self.road.intro = said.collect::<Vec<_>>().join("\n");
            self.road.topics = list;
        }
    }

    fn end(mut self) -> Roadmap {
        let whole = self.road.whole;
        if whole && self.road.topics.is_empty() {
            self.read_list();
        }
        let r = &mut self.road;
        // A question nobody can answer stays readable below the topics.
        let last = r.quiz.len().saturating_sub(1);
        let (mut asked, mut odd) = (Vec::new(), Vec::new());
        for (i, mut q) in std::mem::take(&mut r.quiz).into_iter().enumerate() {
            q.question = q.question.trim().to_string();
            q.why = q.why.trim().trim_end_matches("---").trim().to_string();
            if q.fits() || (!whole && i == last) {
                asked.push(q);
            } else {
                odd.push(q.as_text());
            }
        }
        r.quiz = asked;
        let nothing = |t: &Topic| t.body.trim().is_empty() && over_quiz(&t.title);
        if r.topics.last().is_some_and(nothing) {
            r.topics.pop();
        }
        let below = match r.topics.last_mut() {
            Some(t) => &mut t.body,
            None => &mut r.intro,
        };
        for text in odd {
            below.push_str(&format!("\n\n{text}"));
        }
        for text in r
            .topics
            .iter_mut()
            .map(|t| &mut t.body)
            .chain([&mut r.intro])
        {
            *text = text
                .trim_matches('\n')
                .trim_end()
                .trim_end_matches("\n---")
                .trim_end()
                .into();
        }
        r.phases.truncate(MOST);
        if r.phase == 0 {
            let named = r
                .phases
                .iter()
                .position(|p| plain_name(p) == plain_name(&r.name));
            r.phase = named.unwrap_or(0) + 1;
        }
        r.phase = r.phase.min(MOST);
        while r.phases.len() < r.phase {
            r.phases.push(String::new());
        }
        let known = &mut r.phases[r.phase - 1];
        if known.is_empty() {
            known.clone_from(&r.name);
        } else if r.name.is_empty() {
            r.name.clone_from(known);
        }
        if r.title.is_empty() {
            r.title.clone_from(&r.name);
        }
        self.road
    }
}

/// The phase in a block, from the values of its opening tag and what stands between the tags.
/// `whole` is false while the block still arrives.
pub fn read(head: &str, inner: &str, whole: bool) -> Roadmap {
    let value = |name: &str| attr(head, name).unwrap_or_default();
    let digits = |text: &str| -> usize {
        let from = text.trim_start_matches(|c: char| !c.is_ascii_digit());
        let len = from.chars().take_while(char::is_ascii_digit).count();
        from[..len].parse().unwrap_or(0)
    };
    let list = value("phases");
    let mut reader = Reader {
        road: Roadmap {
            title: value("title").replace("**", ""),
            phase: digits(&value("phase")),
            name: phase_name(&value("name")),
            phases: match list.parse::<usize>() {
                // Only how many there are.
                Ok(n) => vec![String::new(); n.min(MOST)],
                Err(_) => phases_in(&list),
            },
            whole,
            ..Roadmap::default()
        },
        at: At::Intro,
        level: None,
    };
    let mut fence = Fence::default();
    for line in inner.split_inclusive('\n') {
        let cut = !whole && !line.ends_with('\n');
        let line = line.trim_end_matches(['\n', '\r']);
        // The first marks of a fence, or its last ones, are on their way.
        let marks = !line.trim().is_empty() && line.trim().chars().all(|c| c == '`');
        if cut && marks {
            break;
        }
        if fence.holds(line) {
            reader.go_on(line);
        } else {
            reader.line(line, cut);
        }
    }
    reader.end()
}
