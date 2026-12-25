//! Hands out the lines of a reply as they are completed while the model is still writing.

/// The reply so far, and how much of it was handed out.
#[derive(Default)]
pub struct Feed {
    taken: String,
    thinking: bool,
}

/// The text no longer begins the way it did: the request was made again.
#[derive(Debug, PartialEq)]
pub struct Restarted;

impl Feed {
    /// The complete lines that are new in `text`, the whole reply so far.
    pub fn push(&mut self, text: &str) -> Result<Vec<String>, Restarted> {
        let Some(new) = text.strip_prefix(self.taken.as_str()) else {
            *self = Self::default();
            return Err(Restarted);
        };
        let Some(end) = new.rfind('\n') else {
            return Ok(Vec::new());
        };
        let done = &new[..=end];
        self.taken.push_str(done);
        Ok(done.lines().filter_map(|l| self.spoken(l)).collect())
    }

    /// The line without thoughts written into the answer, which are never carried out.
    fn spoken(&mut self, line: &str) -> Option<String> {
        let mut rest = line;
        let mut out = String::new();
        loop {
            if self.thinking {
                let Some(at) = rest.find("</think>") else {
                    break;
                };
                rest = &rest[at + "</think>".len()..];
                self.thinking = false;
            } else if let Some(at) = rest.find("<think>") {
                out.push_str(&rest[..at]);
                rest = &rest[at + "<think>".len()..];
                self.thinking = true;
            } else {
                out.push_str(rest);
                break;
            }
        }
        // An empty line parts the paragraphs of a longer answer.
        let parts = line.trim().is_empty() && !self.thinking;
        (parts || !out.trim().is_empty()).then_some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_new_complete_lines_come_out() {
        let mut f = Feed::default();
        assert_eq!(f.push("open \"A\"\nta").expect("ok"), ["open \"A\""]);
        assert!(f.push("open \"A\"\ntap").expect("ok").is_empty());
        assert_eq!(f.push("open \"A\"\ntap 1\n").expect("ok"), ["tap 1"]);
        assert_eq!(f.push("ta"), Err(Restarted));
        assert_eq!(f.push("tap 2\n").expect("ok"), ["tap 2"]);
    }

    #[test]
    fn thoughts_are_skipped() {
        let mut f = Feed::default();
        let out = f
            .push("<think>\ncall \"x\"\n</think> done \"ok\"\n")
            .expect("ok");
        assert_eq!(out, [" done \"ok\""]);
    }
}
