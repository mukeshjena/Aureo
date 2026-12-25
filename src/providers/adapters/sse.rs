//! Incremental Server-Sent Events parser that tolerates split chunks.

use thiserror::Error;

/// Largest amount of unfinished event data the parser holds (a malformed endless line stops here).
pub const MAX_PENDING_BYTES: usize = 1024 * 1024;

/// The stream broke the SSE framing rules.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum SseError {
    #[error("event larger than {MAX_PENDING_BYTES} bytes without a terminator")]
    TooLarge,
}

/// One complete SSE event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseEvent {
    /// Value of the `event:` field, if present.
    pub event: Option<String>,
    /// Joined `data:` lines.
    pub data: String,
}

/// Buffers bytes and yields complete events.
#[derive(Debug, Default)]
pub struct SseParser {
    /// Text with line endings normalised to `\n` (a trailing `\r` may wait for its `\n`).
    buf: String,
    /// Bytes of a UTF-8 character split across chunks.
    tail: Vec<u8>,
    /// Where the next search for a blank line starts.
    scanned: usize,
}

impl SseParser {
    /// Creates an empty parser.
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds raw bytes; characters split across chunk boundaries are kept intact.
    pub fn feed_bytes(&mut self, chunk: &[u8]) -> Result<Vec<SseEvent>, SseError> {
        let mut bytes = std::mem::take(&mut self.tail);
        bytes.extend_from_slice(chunk);
        let valid = match std::str::from_utf8(&bytes) {
            Ok(s) => s.len(),
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            Err(_) => {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                return self.feed(&text);
            }
        };
        self.tail = bytes.split_off(valid);
        let text = String::from_utf8_lossy(&bytes).into_owned();
        self.feed(&text)
    }

    /// Feeds a chunk and returns every event completed by it.
    pub fn feed(&mut self, chunk: &str) -> Result<Vec<SseEvent>, SseError> {
        self.push_normalised(chunk);
        let mut out = Vec::new();
        while let Some(rel) = self.buf[self.scanned..].find("\n\n") {
            let end = self.scanned + rel + 2;
            let block: String = self.buf.drain(..end).collect();
            self.scanned = 0;
            if let Some(ev) = parse_block(&block) {
                out.push(ev);
            }
        }
        // A blank line may still complete with the next byte, so back up two (a held `\r` too).
        self.scanned = self.buf.len().saturating_sub(2);
        while !self.buf.is_char_boundary(self.scanned) {
            self.scanned -= 1;
        }
        if self.buf.len() > MAX_PENDING_BYTES {
            self.buf.clear();
            self.scanned = 0;
            return Err(SseError::TooLarge);
        }
        Ok(out)
    }

    /// Appends `chunk`, turning `\r\n` and lone `\r` into `\n`. A final `\r` is held back.
    fn push_normalised(&mut self, chunk: &str) {
        let mut prev_cr = self.buf.ends_with('\r');
        if prev_cr {
            self.buf.pop();
        }
        for c in chunk.chars() {
            match c {
                '\r' => {
                    if prev_cr {
                        self.buf.push('\n');
                    }
                    prev_cr = true;
                }
                '\n' => {
                    self.buf.push('\n');
                    prev_cr = false;
                }
                other => {
                    if prev_cr {
                        self.buf.push('\n');
                        prev_cr = false;
                    }
                    self.buf.push(other);
                }
            }
        }
        if prev_cr {
            self.buf.push('\r');
        }
    }
}

fn parse_block(block: &str) -> Option<SseEvent> {
    let mut event = None;
    let mut data: Vec<&str> = Vec::new();
    for line in block.lines() {
        if line.starts_with(':') {
            continue;
        }
        if let Some(v) = line.strip_prefix("event:") {
            event = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("data:") {
            data.push(v.strip_prefix(' ').unwrap_or(v));
        }
    }
    if data.is_empty() {
        None
    } else {
        Some(SseEvent {
            event,
            data: data.join("\n"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_events_split_across_chunks() {
        let mut p = SseParser::new();
        assert!(p.feed("data: {\"a\"").expect("ok").is_empty());
        let evs = p.feed(":1}\n\ndata: [DONE]\n\n").expect("ok");
        assert_eq!(evs.len(), 2);
        assert_eq!(evs[0].data, "{\"a\":1}");
        assert_eq!(evs[1].data, "[DONE]");
    }

    #[test]
    fn handles_crlf_comments_and_event_names() {
        let mut p = SseParser::new();
        let evs = p
            .feed(": ping\r\n\r\nevent: message_start\r\ndata: {}\r\n\r\n")
            .expect("ok");
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].event.as_deref(), Some("message_start"));
    }

    #[test]
    fn crlf_split_between_chunks_still_terminates_the_event() {
        let mut p = SseParser::new();
        assert!(p.feed("data: x\r\n\r").expect("ok").is_empty());
        let evs = p.feed("\ndata: y\r").expect("ok");
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].data, "x");
        let evs = p.feed("\n\r\n").expect("ok");
        assert_eq!(evs[0].data, "y");
    }

    #[test]
    fn lone_cr_line_endings_work() {
        let mut p = SseParser::new();
        let evs = p.feed("data: a\r\rdata: b\r\rdata: c").expect("ok");
        assert_eq!(evs.len(), 2);
        assert_eq!(evs[1].data, "b");
    }

    #[test]
    fn byte_by_byte_feeding_keeps_multibyte_characters() {
        let mut p = SseParser::new();
        let raw = "data: h\u{e9}llo \u{1f600}\n\n".as_bytes();
        let mut got = Vec::new();
        for b in raw {
            got.extend(p.feed_bytes(&[*b]).expect("ok"));
        }
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].data, "h\u{e9}llo \u{1f600}");
    }

    #[test]
    fn endless_line_without_newline_is_rejected() {
        let mut p = SseParser::new();
        let piece = "x".repeat(64 * 1024);
        let mut result = Ok(Vec::new());
        for _ in 0..40 {
            result = p.feed(&piece);
            if result.is_err() {
                break;
            }
        }
        assert_eq!(result, Err(SseError::TooLarge));
    }

    #[test]
    fn big_but_terminated_events_are_fine() {
        let mut p = SseParser::new();
        let body = format!("data: {}\n\n", "y".repeat(MAX_PENDING_BYTES / 2));
        let evs = p.feed(&body).expect("ok");
        assert_eq!(evs.len(), 1);
    }
}
