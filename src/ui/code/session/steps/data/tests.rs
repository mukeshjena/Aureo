//! Tests of what a step says.

use super::*;
use serde_json::json;

#[test]
fn steps_say_what_happened() {
    let run = |more: Value| {
        let mut v = json!({"op": "run", "path": "npm test", "about": "Run the tests", "ok": true, "printed": "a\nb"});
        for (k, x) in more.as_object().expect("object") {
            v[k] = x.clone();
        }
        step(&v)
    };
    let ok = run(json!({}));
    assert_eq!(
        (ok.title.as_str(), ok.tool, &ok.side),
        ("The tests", "Run", &Side::Said("2 lines".into()))
    );
    assert_eq!(without_verb("Run fib.rb again"), "fib.rb again");
    assert_eq!(without_verb("Install ruby"), "Install ruby");
    let bad = run(json!({"ok": false, "ended": "exit code 2, 4 s", "about": ""}));
    assert_eq!((bad.side, bad.code), (Side::Failed("Exit 2".into()), true));
    let no =
        run(json!({"ok": false, "note": "rejected: npm test", "why": "This was not allowed."}));
    assert_eq!(
        (no.side, no.why.as_str()),
        (Side::Failed("Rejected".into()), "This was not allowed.")
    );
    let read = step(
        &json!({"op": "read", "path": "src/a.js", "ok": true, "note": "read src/a.js (lines 5\u{2013}9)"}),
    );
    assert_eq!((read.title.as_str(), read.folder.as_str()), ("a.js", "src"));
    assert_eq!(read.part, "(lines 5\u{2013}9)");
    let none = step(
        &json!({"op": "search", "path": "x", "ok": true, "printed": "no matches", "lines": 1}),
    );
    assert_eq!(none.side, Side::Said(text::NOTHING_FOUND.into()));
}

#[test]
fn what_was_read_stands_beside_the_name() {
    let read = |path: &str, note: &str| {
        step(&json!({"op": "read", "path": path, "ok": true, "note": note}))
    };
    let out = read(
        "/var/aureo/ab12-3/bivzhpwiv.txt",
        "read bivzhpwiv.txt (from line 60)",
    );
    assert_eq!(
        (out.title.as_str(), out.part.as_str(), out.folder.as_str()),
        ("bivzhpwiv.txt", "(from line 60)", "/var/aureo/ab12-3")
    );
    let win = read(
        "C:\\out\\ab-3\\bivzhpwiv.txt",
        "read bivzhpwiv.txt (12 lines)",
    );
    assert_eq!(
        (win.title.as_str(), win.folder.as_str()),
        ("bivzhpwiv.txt", "C:\\out\\ab-3")
    );
    assert_eq!(win.part, "(12 lines)");
    // Names of files may hold brackets too.
    assert_eq!(read("a (copy).txt", "read a (copy)").part, "");
}

#[test]
fn jobs_say_how_they_stand() {
    let left = json!({"op": "run", "path": "make", "about": "Build", "ok": true, "left": true,
        "job": "b1", "file": "/x/b1.txt", "end": null});
    let job = step(&left).job.expect("job");
    assert_eq!((job.name.as_str(), job.end), ("b1", None));
    let ended = |code: i64, by: &str| {
        let end = json!({"code": code, "secs": 65, "by": by});
        step(
            &json!({"op": "ended", "path": "Run the build", "ok": code == 0, "job": "b1",
            "end": end, "printed": "x"}),
        )
    };
    let good = ended(0, "itself");
    assert_eq!(
        (good.title.as_str(), good.side),
        ("The build", Side::Said("1 min 5 s".into()))
    );
    assert_eq!(ended(2, "itself").side, Side::Failed("Exit 2".into()));
    assert_eq!(
        ended(1, "person").side,
        Side::Failed(text::WAS_STOPPED.into())
    );
    let look = |printed: &str| {
        step(
            &json!({"op": "job", "about": "look", "path": "Build", "ok": true, "job": "b1",
            "end": null, "printed": printed}),
        )
    };
    assert_eq!(
        look("b1 (Build): runs.\n(nothing new was printed)").body,
        Body::Nothing
    );
    assert_eq!(
        look("b1 (Build): runs.\nNew:\na").body,
        Body::Plain("New:\na".into())
    );
}

#[test]
fn programs_stand_out_in_a_command() {
    let p = parts("CI=1 npm test -- \"a && b\" && git add . | wc -l\ncd x");
    let names: Vec<_> = p
        .iter()
        .filter(|(n, _)| *n)
        .map(|(_, w)| w.as_str())
        .collect();
    assert_eq!(names, ["npm", "git", "wc", "cd"]);
    let whole: String = p.into_iter().map(|(_, w)| w).collect();
    assert_eq!(
        whole,
        "CI=1 npm test -- \"a && b\" && git add . | wc -l\ncd x"
    );
}
