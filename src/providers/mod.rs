//! Provider adapters, error classification and shared stream types.

pub mod adapters;
pub mod client;
pub mod effort;
pub mod errors;
pub mod models;
pub mod probe;
pub mod thoughts;

/// A provider-neutral event decoded from a response stream.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    /// Answer text.
    Text(String),
    /// Reasoning text, shown in the Thinking section and never replayed.
    Reasoning(String),
    /// Token usage as reported by the provider.
    Usage { input: u32, output: u32 },
    /// Tokens of the request the service still knew, which cost a fraction.
    Cached(u32),
    /// The model finished; carries the finish reason.
    Finish(String),
}

/// Takes out signs without a width that some services put behind every `<`. They cannot be seen,
/// but no tag and no HTML file works with them.
#[derive(Debug, Default)]
pub struct Cleaner {
    /// The text so far ends in `<` or `</`.
    begins: bool,
}

impl Cleaner {
    /// The next piece of a text, cleaned.
    pub fn clean(&mut self, piece: &str) -> String {
        let mut out = String::with_capacity(piece.len());
        for c in piece.chars() {
            let hidden = matches!(c, '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}');
            if self.begins && hidden {
                continue;
            }
            self.begins = c == '<' || (self.begins && c == '/');
            out.push(c);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::Cleaner;

    #[test]
    fn only_signs_that_break_a_tag_go() {
        let mut c = Cleaner::default();
        let pieces = [
            "I look. <",
            "\u{200b}aureo:run>ls<\u{200b}/",
            "\u{200b}aureo:run> ",
        ];
        let all: String = pieces.iter().map(|p| c.clean(p)).collect();
        assert_eq!(all, "I look. <aureo:run>ls</aureo:run> ");
        // Elsewhere they have a meaning, as in joined emoji.
        let kept = "a\u{200b}b \u{1f468}\u{200d}\u{1f4bb}";
        assert_eq!(c.clean(kept), kept);
    }
}
