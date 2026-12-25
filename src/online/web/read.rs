//! The part of a page that speaks about what was searched.

/// Shorter lines are menus, buttons and captions.
const LINE: usize = 40;

fn words(query: &str) -> Vec<String> {
    let low = query.to_lowercase();
    let mut out: Vec<String> = low
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 2 || w.parse::<u32>().is_ok())
        .map(str::to_string)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The lines of `text` that hold most of the words of `query`, in their order, up to `most`
/// characters. Empty when the page does not speak about it.
pub fn passage(text: &str, query: &str, most: usize) -> String {
    let words = words(query);
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.chars().count() >= LINE)
        .collect();
    let mut scored: Vec<(usize, usize)> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let low = l.to_lowercase();
            (words.iter().filter(|w| low.contains(w.as_str())).count(), i)
        })
        .filter(|(n, _)| *n > 0)
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let (mut left, mut kept) = (most, Vec::new());
    for (_, i) in scored {
        let part: String = lines[i].chars().take(left).collect();
        left -= part.chars().count();
        kept.push((i, part));
        if left < LINE {
            break;
        }
    }
    kept.sort_by_key(|(i, _)| *i);
    let kept: Vec<String> = kept.into_iter().map(|(_, l)| l).collect();
    kept.join("\n")
}

#[cfg(test)]
mod tests {
    use super::passage;

    #[test]
    fn the_lines_about_the_question_are_kept_in_order() {
        let page =
            "Home\nPricing of rust\nA long line about gardening and nothing else at all here.\n\
Rust 1.90 was released in September and brings faster builds.\n\
The release of Rust 1.90 also changes how linking works on Linux.";
        let got = passage(page, "rust 1.90 release", 1_000);
        assert!(
            got.starts_with("Rust 1.90 was") && got.ends_with("on Linux."),
            "{got}"
        );
        assert!(!got.contains("gardening") && !got.contains("Pricing"));
        assert_eq!(passage(page, "rust 1.90 release", 50).chars().count(), 50);
        assert_eq!(passage(page, "bananas", 100), "");
    }
}
