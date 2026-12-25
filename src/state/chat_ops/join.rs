//! Joining the parts of a reply that arrived over several requests.

use crate::state::stream::TurnResult;

/// Longest repeated passage looked for where two parts meet, in bytes.
const OVERLAP: usize = 400;
/// Shorter matches are chance, not repetition.
const LEAST: usize = 12;

/// `next` without the words it repeats from the end of `prev`. Models asked to continue often
/// start with the last line again.
pub fn without_repeat<'a>(prev: &str, next: &'a str) -> &'a str {
    let most = OVERLAP.min(prev.len()).min(next.len());
    (LEAST..=most)
        .rev()
        .filter(|n| next.is_char_boundary(*n) && prev.is_char_boundary(prev.len() - n))
        .find(|n| prev.ends_with(&next[..*n]))
        .map_or(next, |n| &next[n..])
}

/// Adds a later part to what had arrived before it.
pub fn append(so_far: &mut TurnResult, part: TurnResult) {
    let more = without_repeat(&so_far.text, &part.text).to_string();
    so_far.text.push_str(&more);
    if !part.reasoning.is_empty() {
        if !so_far.reasoning.is_empty() {
            so_far.reasoning.push_str("\n\n");
        }
        so_far.reasoning.push_str(&part.reasoning);
    }
    so_far.first_token_ms = so_far
        .first_token_ms
        .or(part.first_token_ms.map(|ms| ms + so_far.total_ms));
    so_far.total_ms += part.total_ms;
    so_far.prompt_tokens_est = so_far.prompt_tokens_est.max(part.prompt_tokens_est);
    so_far.usage = match (so_far.usage, part.usage) {
        (Some((a, b)), Some((c, d))) => Some((a + c, b + d)),
        (a, b) => a.or(b),
    };
    so_far.cached += part.cached;
    so_far.finish = part.finish;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_words_at_the_seam_are_dropped() {
        assert_eq!(
            without_repeat("one two three four", "two three four five"),
            " five"
        );
        assert_eq!(without_repeat("ends with a", "a new start"), "a new start");
        assert_eq!(without_repeat("", "x"), "x");
        assert_eq!(
            without_repeat("caf\u{e9} au lait, svp", "\u{e9} au lait, svp!"),
            "!"
        );
    }

    #[test]
    fn parts_add_up() {
        let part = |t: &str, ms| TurnResult {
            text: t.into(),
            total_ms: ms,
            first_token_ms: Some(5),
            usage: Some((10, 3)),
            ..TurnResult::default()
        };
        let mut all = TurnResult::default();
        append(&mut all, part("Hello ", 100));
        append(&mut all, part("world", 50));
        assert_eq!(all.text, "Hello world");
        assert_eq!((all.total_ms, all.first_token_ms), (150, Some(5)));
        assert_eq!(all.usage, Some((20, 6)));
    }
}
