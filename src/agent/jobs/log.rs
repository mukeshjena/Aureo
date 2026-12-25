//! What one command prints, written to its file as it comes: plain text in whole lines, without
//! colours and without lines that were drawn over.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::agent::shell::plain;

/// Bytes a file may hold. Of what comes after that, the newest is added when the command ends.
const FULL: u64 = 16 * 1024 * 1024;
const NEWEST: usize = 256 * 1024;
/// A line this long is written before it has ended.
const LONG: usize = 64 * 1024;

#[derive(Default)]
struct Inner {
    file: Option<File>,
    /// The line that has not ended yet, as it came.
    open: Vec<u8>,
    /// Plain bytes and whole lines there have been.
    bytes: u64,
    lines: u64,
    /// The file takes no more.
    full: bool,
    /// The newest of what did not fit.
    rest: String,
}

pub struct Log {
    pub path: PathBuf,
    inner: Mutex<Inner>,
}

/// A part of the output, up to its present end.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub text: String,
    /// Number of its first line.
    pub first: u64,
    /// More had come than fits.
    pub cut: bool,
    /// Where the next look begins.
    pub seen: u64,
}

/// The last `cap` bytes of `text`, beginning with a whole line where there is one.
pub fn ending(text: &str, cap: usize) -> &str {
    if text.len() <= cap {
        return text;
    }
    let from = (text.len() - cap..=text.len()).find(|i| text.is_char_boundary(*i));
    let part = &text[from.unwrap_or(text.len())..];
    match part.split_once('\n') {
        Some((_, rest)) if !rest.is_empty() => rest,
        _ => part,
    }
}

impl Inner {
    fn put(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.bytes += text.len() as u64;
        self.lines += text.bytes().filter(|b| *b == b'\n').count() as u64;
        if !self.full {
            let written = self.file.as_mut().map(|f| f.write_all(text.as_bytes()));
            // Without a file, or on a full disk, the newest part is all there is.
            self.full = !matches!(written, Some(Ok(()))) || self.bytes >= FULL;
            return;
        }
        self.rest.push_str(text);
        if self.rest.len() > NEWEST * 2 {
            self.rest = ending(&self.rest, NEWEST).to_string();
        }
    }

    fn close(&mut self) {
        let open = std::mem::take(&mut self.open);
        self.put(&plain(&open));
        if let (Some(mut f), true) = (self.file.take(), !self.rest.is_empty()) {
            let rest = ending(&self.rest, NEWEST);
            let _ = write!(f, "\n[too long to keep; a part is missing here]\n{rest}");
        }
    }
}

impl Log {
    pub fn new(path: PathBuf, file: Option<File>) -> Self {
        let inner = Inner {
            full: file.is_none(),
            file,
            ..Inner::default()
        };
        Self {
            path,
            inner: Mutex::new(inner),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes what was printed. An empty piece says that nothing more comes.
    pub fn add(&self, bytes: &[u8]) {
        let mut l = self.lock();
        if bytes.is_empty() {
            return l.close();
        }
        if l.file.is_none() && !l.full {
            // The command was started a second time.
            l.file = OpenOptions::new().append(true).open(&self.path).ok();
        }
        l.open.extend_from_slice(bytes);
        let upto = match l.open.iter().rposition(|b| *b == b'\n') {
            Some(end) => end + 1,
            None if l.open.len() < LONG => return,
            None => {
                let last = l.open.len() - 1;
                if let Some(over) = l.open[..last].iter().rposition(|b| *b == b'\r') {
                    // A progress bar: what was drawn over is gone.
                    l.open.drain(..=over);
                }
                if l.open.len() < LONG {
                    return;
                }
                // Not through the middle of a letter.
                let cut = l.open.iter().rposition(|b| b & 0xC0 != 0x80);
                cut.filter(|c| *c > 0).unwrap_or(l.open.len())
            }
        };
        let whole: Vec<u8> = l.open.drain(..upto).collect();
        l.put(&plain(&whole));
    }

    /// Whether all of it is in the file.
    pub fn is_kept(&self) -> bool {
        self.path.is_file()
    }

    /// Bytes and lines so far, with the line that has not ended.
    pub fn size(&self) -> (u64, u64) {
        let l = self.lock();
        let open = plain(&l.open).len() as u64;
        (l.bytes + open, l.lines + u64::from(open > 0))
    }

    /// Whether whole lines came after the first `seen` bytes.
    pub fn has_after(&self, seen: u64) -> bool {
        self.lock().bytes > seen
    }

    /// What came after the first `seen` bytes, the newest `cap` bytes of it.
    pub fn after(&self, seen: u64, cap: usize) -> Part {
        let l = self.lock();
        let from = seen.max(l.bytes.saturating_sub(cap as u64)).min(l.bytes);
        let mut text = String::new();
        if l.full {
            text.push_str(ending(&l.rest, (l.bytes - from) as usize));
        } else if from < l.bytes {
            let read = || -> std::io::Result<Vec<u8>> {
                let mut f = File::open(&self.path)?;
                f.seek(SeekFrom::Start(from))?;
                let mut raw = Vec::new();
                f.take(l.bytes - from).read_to_end(&mut raw)?;
                Ok(raw)
            };
            text = String::from_utf8_lossy(&read().unwrap_or_default()).into_owned();
        }
        let cut = from > seen;
        if cut && !l.full {
            // The first line is probably not whole.
            text = text
                .split_once('\n')
                .map_or(text.clone(), |(_, r)| r.into());
        }
        let first = l.lines + 1 - text.bytes().filter(|b| *b == b'\n').count() as u64;
        text.push_str(&plain(&l.open));
        Part {
            text,
            first,
            cut,
            seen: l.bytes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log() -> Log {
        let path = std::env::temp_dir().join(format!("aureo-log-{}.txt", uuid::Uuid::new_v4()));
        let file = File::create(&path).expect("file");
        Log::new(path, Some(file))
    }

    fn kept(l: &Log) -> String {
        std::fs::read_to_string(&l.path).expect("read")
    }

    #[test]
    fn the_file_holds_plain_whole_lines() {
        let l = log();
        l.add(b"\x1b[32mone\x1b[0m\r\nt");
        assert_eq!(kept(&l), "one\n");
        assert_eq!(l.size(), (5, 2));
        l.add(b"wo\n10%\r50%\r");
        l.add("90% \u{e9}".as_bytes());
        assert_eq!(kept(&l), "one\ntwo\n");
        l.add(b"");
        assert_eq!(kept(&l), "one\ntwo\n90% \u{e9}");
        // Started a second time, it goes on in the same file.
        l.add(b"\nagain\n");
        assert!(kept(&l).ends_with("\u{e9}\nagain\n"));
        std::fs::remove_file(&l.path).ok();
    }

    #[test]
    fn each_look_shows_only_what_is_new() {
        let l = log();
        l.add(b"a\nb\n");
        let one = l.after(0, 100);
        assert_eq!(
            (one.text.as_str(), one.first, one.cut),
            ("a\nb\n", 1, false)
        );
        assert!(!l.has_after(one.seen));
        l.add(b"c\nd\nhalf");
        let two = l.after(one.seen, 100);
        assert_eq!((two.text.as_str(), two.first), ("c\nd\nhalf", 3));
        // The line that had not ended comes again, whole.
        l.add(b" done\n");
        assert_eq!(l.after(two.seen, 100).text, "half done\n");
        let end = l.after(0, 12);
        assert_eq!(
            (end.text.as_str(), end.first, end.cut),
            ("half done\n", 5, true)
        );
        std::fs::remove_file(&l.path).ok();
    }

    #[test]
    fn a_line_without_end_does_not_pile_up() {
        let l = log();
        for i in 0..40_000 {
            l.add(format!("{i}%\r").as_bytes());
        }
        assert!(l.lock().open.len() <= LONG);
        assert_eq!(kept(&l), "");
        l.add(&vec![b'x'; LONG * 2]);
        assert!(kept(&l).len() >= LONG);
        std::fs::remove_file(&l.path).ok();
    }

    #[test]
    fn a_full_file_still_gets_the_end() {
        let l = log();
        l.lock().bytes = FULL - 4;
        l.add(b"first\n");
        for i in 0..30_000 {
            l.add(format!("later line {i}\n").as_bytes());
        }
        assert!(l.lock().rest.len() <= NEWEST * 2);
        assert!(l.after(0, 100).text.ends_with("later line 29999\n"));
        l.add(b"");
        let all = kept(&l);
        assert!(all.starts_with("first\n\n[too long") && all.ends_with("line 29999\n"));
        std::fs::remove_file(&l.path).ok();
    }

    #[test]
    fn without_a_file_the_newest_is_still_there() {
        let l = Log::new(PathBuf::from("/nowhere/at/all.txt"), None);
        l.add(b"a\nb\n");
        assert_eq!(l.after(0, 100).text, "a\nb\n");
        assert!(!l.is_kept());
    }
}
