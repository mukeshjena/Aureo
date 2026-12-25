//! What the app's own modules say about a file they made. A model may pass over it, so it is
//! kept until the file is made again and nothing is left to say.

/// Begins the list of what makes a file look cheap, in the output of a module.
const LOW: &str = "Not good enough to hand over yet";
/// Begins the line of a file that was made.
const SAVED: &str = "Saved ";

/// What the last file made in this output still lacks; `None` when it made none.
pub fn verdict(output: &str) -> Option<Vec<String>> {
    let last = output.rfind(SAVED)?;
    let said = &output[last..];
    let Some(at) = said.find(LOW) else {
        return Some(Vec::new());
    };
    let lines = said[at..].lines().skip(1);
    let lacks = lines.map_while(|l| l.trim().strip_prefix("- "));
    Some(lacks.map(str::to_string).collect())
}

/// The same after several commands, oldest first.
pub fn latest<'a>(outputs: impl Iterator<Item = &'a str>) -> Vec<String> {
    outputs.filter_map(verdict).last().unwrap_or_default()
}

/// Goes with the look at the file.
pub fn told(lacks: &[String]) -> String {
    if lacks.is_empty() {
        return String::new();
    }
    format!(
        "\n\nThe check of the file itself still says that it is not good enough to hand over:\n- {}\nThis is \
counted, not a matter of taste. Repair each of these points with real content, make the file again, and \
go on until the check no longer says so.",
        lacks.join("\n- ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_file_counts() {
        let poor = "Saved a.pptx: 9 slides\nNot good enough to hand over yet, a studio would \
send it back:\n- half empty: slide 3\n- 1 picture on 9 slides\nCould be better: notes.";
        let good = "Saved a.pptx: 9 slides\nChecked: words fit.";
        let lacks = ["half empty: slide 3", "1 picture on 9 slides"];
        assert_eq!(verdict(poor).expect("made"), lacks);
        assert_eq!(verdict("ls\nnotes.txt"), None);
        assert_eq!(latest([poor, "nothing here"].into_iter()), lacks);
        assert!(latest([poor, good].into_iter()).is_empty());
        assert_eq!(verdict(&format!("{good}\n{poor}")).expect("made"), lacks);
        assert!(told(&[]).is_empty() && told(&verdict(poor).expect("made")).contains("slide 3"));
    }

    #[test]
    fn the_modules_use_these_words() {
        for name in ["aureodeck", "aureodoc", "aureoword"] {
            let path = format!("{}/assets/python/{name}.py", env!("CARGO_MANIFEST_DIR"));
            let text = std::fs::read_to_string(path).expect("module");
            assert!(text.contains(LOW) && text.contains("\"Saved {"), "{name}");
        }
    }
}
