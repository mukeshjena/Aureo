//! Tests of running shells and commands.

use super::*;

fn wait(mut done: impl FnMut() -> bool) -> bool {
    (0..300).any(|_| {
        std::thread::sleep(Duration::from_millis(30));
        done()
    })
}

fn text(s: &Session) -> String {
    String::from_utf8_lossy(&s.newest(KEPT)).into_owned()
}

#[test]
fn a_shell_answers_what_is_typed() {
    let s = open(&std::env::temp_dir(), "shell", None, What::Shell).expect("shell");
    assert!(rows().iter().any(|r| r.id == s.id && r.alive && r.typed));
    s.resize(20, 100);
    // The sum is written differently in PowerShell and in a Unix shell.
    s.write(if cfg!(windows) {
        b"echo aureo-$(6*7)\r\n".as_slice()
    } else {
        b"echo aureo-$((6*7))\r"
    });
    assert!(wait(|| text(&s).contains("aureo-42")), "{}", text(&s));
    let (all, seen) = s.since(0);
    assert!(!all.is_empty() && s.since(seen).0.len() < all.len());
    close(s.id);
    assert!(wait(|| !s.alive()));
    assert!(get(s.id).is_none());
}

#[test]
fn a_line_runs_in_a_terminal_of_its_own() {
    let line = "echo \"two words\" && echo done";
    let s = open(&std::env::temp_dir(), "line", None, What::Line(line)).expect("line");
    assert!(wait(|| !s.alive()));
    assert!(text(&s).contains("two words"), "{}", text(&s));
    assert_eq!(s.ended(), Some(Some(0)));
    close(s.id);
}

#[test]
fn all_output_goes_to_the_tap() {
    let (send, got) = std::sync::mpsc::channel();
    let tap: Tap = Box::new(move |b| send.send(b.to_vec()).unwrap_or_default());
    let line = "echo one && echo two";
    let s = quiet(&std::env::temp_dir(), line, None, Some(tap)).expect("quiet");
    assert!(wait(|| !s.alive()));
    let all: Vec<Vec<u8>> = got.try_iter().collect();
    // The empty piece at the end came before the end was told.
    assert_eq!(all.last(), Some(&Vec::new()));
    let said = String::from_utf8_lossy(&all.concat()).into_owned();
    assert!(said.contains("one") && said.contains("two"), "{said}");
}

#[test]
fn only_the_newest_output_is_remembered() {
    let s = Session::new("x", None, Path::new("."), false);
    s.add(&vec![b'a'; KEPT]);
    s.add(b"end");
    assert!(s.is_cut() && s.newest(3) == b"end");
    assert_eq!(s.since(KEPT as u64), (b"end".to_vec(), KEPT as u64 + 3));
    assert_eq!(s.since(0).0.len(), KEPT);
}

#[test]
fn what_was_drawn_before_is_marked() {
    let s = Session::new("x", None, Path::new("."), false);
    s.add(b"one");
    assert_eq!(s.draw(0), (b"one".to_vec(), 3, false));
    s.add(b"two");
    // A second screen: first what the other one had, then the news.
    assert_eq!(s.draw(0), (b"one".to_vec(), 3, true));
    assert_eq!(s.draw(3), (b"two".to_vec(), 6, false));
    assert_eq!(s.draw(6), (Vec::new(), 6, false));
}
