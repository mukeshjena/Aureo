//! What is said about work in the background: its questions, and how it ended.

use super::{strings as said, Tongue};
use crate::agent::protocol::ask::Question;
use crate::agent::run::Approval;
use crate::pilot::desk::How;

/// Characters of a command or a closing sentence that are read out.
const READ_OUT: usize = 160;

/// One line, up to a whole word.
pub fn short(words: &str) -> String {
    let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= READ_OUT {
        return line;
    }
    let cut: String = line.chars().take(READ_OUT).collect();
    // Up to a whole word.
    let end = cut.rfind(' ').unwrap_or(cut.len());
    format!("{}…", &cut[..end])
}

fn named(words: &str, name: &str, what: &str) -> String {
    words.replace("{name}", name).replace("{what}", what)
}

/// Asks whether one change or command is allowed.
pub fn leave(a: &Approval, name: &str, tongue: Tongue) -> String {
    let words = match a.op {
        "run" => said::MAY_RUN,
        "delete" => said::MAY_DELETE,
        "mcp" => said::MAY_USE,
        _ => said::MAY_CHANGE,
    };
    named(tongue.pick(words), name, &short(&a.path))
}

/// Passes on a question of the work.
pub fn asked(q: &Question, name: &str, tongue: Tongue) -> String {
    named(tongue.pick(said::ASKS), name, &q.question)
}

/// How it ended.
pub fn closing(how: How) -> [&'static str; 3] {
    match how {
        How::Done => said::IS_READY,
        How::Stopped => said::ENDED,
        How::Paused => said::PAUSED,
        How::Failed => said::TROUBLE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_command_is_cut_at_a_word() {
        let a = Approval {
            op: "run",
            path: "npm install ".repeat(40),
            added: 0,
            removed: 0,
            preview: String::new(),
        };
        let q = leave(&a, "Shop", Tongue::English);
        assert!(q.contains("npm install npm") && q.contains("…. Allow it?"));
        assert!(q.len() < 260);
    }
}
