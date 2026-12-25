//! Tests of what the screen shows of a history.

use super::*;
use crate::storage::repos::code;

fn e(id: i64, kind: Kind, content: &str, meta: &str) -> Entry {
    Entry {
        id,
        kind,
        content: content.into(),
        meta: meta.into(),
        compacted: false,
        at: 0,
    }
}

#[test]
fn every_step_is_a_line_of_its_own() {
    let list = [
        e(1, Kind::User, "do it", ""),
        e(
            2,
            Kind::Assistant,
            "<aureo:plan>\n- [~] a\n</aureo:plan>\n<aureo:read path=\"a\"/>",
            "",
        ),
        e(
            3,
            Kind::Result,
            "",
            r#"[{"op":"read","note":"read a","ok":true}]"#,
        ),
        e(4, Kind::Assistant, "<aureo:list path=\"\"/>", ""),
        e(
            5,
            Kind::Result,
            "",
            r#"[{"op":"list","note":"listed .","ok":true},{"op":"write","path":"b","ok":true,"added":2}]"#,
        ),
        e(
            6,
            Kind::Assistant,
            "<aureo:plan>\n- [x] a\n</aureo:plan>\nAll done.",
            "",
        ),
        e(
            7,
            Kind::Done,
            "",
            r#"{"turn":1,"end":"done","secs":4,"files":[{"path":"b","state":"new","added":2}],"made":["cv.pdf"]}"#,
        ),
    ];
    let b: Vec<Block> = blocks(&list, false).into_iter().map(|(_, b)| b).collect();
    assert_eq!(b.len(), 7, "{b:?}");
    assert!(matches!(&b[1], Block::Step(s) if s.ok && s.tool == "Read"));
    assert!(matches!(&b[3], Block::Step(s) if s.title == "b" && s.tool == "Write"));
    assert!(matches!(&b[4], Block::Plan(p) if p[0].state == protocol::StepState::Done));
    assert!(matches!(&b[6], Block::Finish(f) if f.files[0].op == "new" && !f.undone));
    assert_eq!(finish(&list[6].meta).made, ["cv.pdf"]);
    assert!(finish("").made.is_empty(), "sessions from before");
    // What went wrong on the way no longer matters once the work is done.
    let past = |list: &[Entry]| {
        let row = blocks(list, false).into_iter().find_map(|(_, b)| match b {
            Block::Step(row) => Some(row.past),
            _ => None,
        });
        row.expect("a step")
    };
    assert!(past(&list) && !past(&list[..6]));
    assert_eq!(
        blocks(&list[..5], true).len() + 1,
        blocks(&list[..5], false).len()
    );
    assert!(!unfinished(&list) && unfinished(&list[..5]) && unfinished(&list[..1]));
    assert!(unfinished(&list[..4]) && !unfinished(&list[..6]));
    assert_eq!(open_plan(&list[..5]).len(), 1);
}

#[test]
fn a_job_ends_where_it_was_started() {
    let left = |id, job: &str| {
        let meta = format!(
            r#"[{{"op":"run","path":"make","ok":true,"left":true,"job":"{job}","file":"/x"}}]"#
        );
        e(id, Kind::Result, "", &meta)
    };
    let end = |id, op: &str, job: &str, by: &str| {
        let meta = format!(
            r#"[{{"op":"{op}","path":"make","job":"{job}","end":{{"code":0,"secs":9,"by":"{by}"}}}}]"#
        );
        e(id, Kind::Result, "", &meta)
    };
    let list = [
        left(1, "b1"),
        left(2, "b2"),
        left(3, "b3"),
        end(4, "ended", "b1", "itself"),
        end(5, "ended", "b2", "closed"),
        end(6, "job", "b3", "agent"),
    ];
    let rows: Vec<StepRow> = blocks(&list, false)
        .into_iter()
        .filter_map(|(_, b)| match b {
            Block::Step(row) => Some(row),
            _ => None,
        })
        .collect();
    // The end by itself and the stopping by the agent have a line, the closed app has none.
    assert_eq!(rows.len(), 5);
    let by = |i: usize| rows[i].job.as_ref()?.end.as_ref().map(|e| e.by.as_str());
    assert_eq!(
        [by(0), by(1), by(2)],
        [Some("itself"), Some("closed"), Some("agent")]
    );
    assert_eq!(rows[3].tool, "Ended");
}

#[test]
fn trying_several_models_leaves_one_line() {
    let note = |id, words: &str| e(id, Kind::Note, words, code::MODEL_NOTE);
    let done = e(1, Kind::Done, "", r#"{"turn":1,"end":"done"}"#);
    let mut list = vec![done, note(2, "A \u{2192} B"), note(3, "B \u{2192} C")];
    let lines = |l: &[Entry]| {
        let all = blocks(l, false).into_iter().map(|(_, b)| b);
        all.filter_map(|b| match b {
            Block::Model(t) => Some(t),
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    assert_eq!(lines(&list), ["A \u{2192} C"]);
    assert!(!unfinished(&list));
    list.push(note(4, "C \u{2192} A"));
    assert!(lines(&list).is_empty());
}

#[test]
fn undoing_marks_the_request_and_everything_after_it() {
    let done = |id, turn| {
        let meta = format!(r#"{{"turn":{turn},"end":"done","files":[{{"path":"b"}}]}}"#);
        e(id, Kind::Done, "", &meta)
    };
    let undo = r#"[{"op":"undo","turn":5,"note":"undone","ok":true}]"#;
    let list = [
        done(2, 1),
        done(6, 5),
        done(9, 8),
        e(10, Kind::Result, "", undo),
    ];
    let state: Vec<_> = blocks(&list, false)
        .into_iter()
        .filter_map(|(_, b)| match b {
            Block::Finish(f) => Some((f.undone, f.later)),
            _ => None,
        })
        .collect();
    assert_eq!(state, [(false, 2), (true, 1), (true, 0)]);
    let all = blocks(&list, false);
    let (turn, files) = pending(&all, 0).expect("one request is open");
    assert_eq!((turn, files.len()), (1, 1));
    assert!(pending(&all, 1).is_none());
    let one = r#"[{"op":"undo","turn":1,"path":"b","note":"put back","ok":true}]"#;
    let list = [done(2, 1), e(3, Kind::Result, "", one)];
    assert!(pending(&blocks(&list, false), 0).is_none());
    assert!(!unfinished(&list));
}

#[test]
fn the_page_made_right_now_is_the_newest() {
    let done = |id, path: &str| {
        let meta = format!(r#"{{"turn":1,"end":"done","files":[{{"path":"{path}"}}]}}"#);
        e(id, Kind::Done, "", &meta)
    };
    let mut list = vec![e(1, Kind::User, "a shop", ""), done(2, "shop/index.html")];
    assert_eq!(newest(&blocks(&list, false)), ["shop/index.html"]);
    list.push(e(3, Kind::User, "a bakery", ""));
    assert_eq!(newest(&blocks(&list, true)), ["shop/index.html"]);
    let wrote = r#"[{"op":"write","path":"bakery/index.html","ok":true,"added":2,"diff":"+a"}]"#;
    list.push(e(4, Kind::Result, "", wrote));
    assert_eq!(newest(&blocks(&list, true)), ["bakery/index.html"]);
}
