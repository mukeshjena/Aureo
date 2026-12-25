//! The beginning of a text without its marks, for places that show plain words only.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// The first words of `text` on one line, at most `most` letters. Code blocks, tables and
/// pictures are left out.
pub fn gist(text: &str, most: usize) -> String {
    let mut out = String::new();
    let mut hidden = 0usize;
    for event in Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH) {
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::Table(_) | Tag::Image { .. }) => hidden += 1,
            Event::End(TagEnd::CodeBlock | TagEnd::Table | TagEnd::Image) => {
                hidden = hidden.saturating_sub(1);
            }
            Event::Text(t) | Event::Code(t) if hidden == 0 => out.push_str(&t),
            Event::End(TagEnd::Heading(_)) if hidden == 0 && ends_open(&out) => out.push_str(": "),
            Event::SoftBreak | Event::HardBreak | Event::End(_) if hidden == 0 => {
                // The end of bold words is no gap, the end of a line is.
                if !matches!(
                    event,
                    Event::End(
                        TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough | TagEnd::Link
                    )
                ) {
                    out.push(' ');
                }
            }
            _ => {}
        }
        if out.chars().count() > most * 2 {
            break;
        }
    }
    let line = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= most {
        return line;
    }
    let cut: String = line.chars().take(most).collect();
    let whole = cut.rsplit_once(' ').map_or(cut.as_str(), |(w, _)| w);
    format!("{}\u{2026}", whole.trim_end_matches([',', ';', ':', '.']))
}

/// Whether nothing closes the last words yet.
fn ends_open(text: &str) -> bool {
    text.trim_end().ends_with(|c: char| c.is_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::gist;

    #[test]
    fn only_the_first_plain_words_are_left() {
        let text = "## Result\n\nYou have **6 plants** for `900`.\n\n```sh\nls\n```\n\n| a | b |\n|--|--|\n| 1 | 2 |\n\n- one\n- two";
        assert_eq!(gist(text, 80), "Result: You have 6 plants for 900. one two");
        assert_eq!(gist(text, 20), "Result: You have 6\u{2026}");
        assert_eq!(gist("```\nonly code\n```", 20), "");
    }
}
