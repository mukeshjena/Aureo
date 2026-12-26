use std::sync::Arc;

use super::*;
use crate::agent::protocol::ask::Question;
use crate::agent::run::{Answer, Approval};

/// A running run of one conversation. Each test uses a project of its own, as the runs are
/// shared by the whole process.
fn running(project: &str, session: i64) -> (Place, Arc<Run>) {
    let at = Place::new(project, session);
    let run = Arc::new(Run::default());
    run.update(|l| l.running = true);
    lock(&RUNS).insert(at.clone(), run.clone());
    (at, run)
}

#[test]
fn each_conversation_has_its_own_run() {
    let (one, first) = running("run-apart", 1);
    let (two, second) = running("run-apart", 2);
    second.update(|l| {
        l.pending = Some(Approval {
            op: "write",
            path: "a.txt".into(),
            added: 1,
            removed: 0,
            preview: String::new(),
        })
    });
    assert_eq!(active("run-apart"), [(1, false), (2, true)]);
    stop(&one);
    assert!(first.is_stopped() && !second.is_stopped());
    first.update(|l| l.running = false);
    // Forgetting a finished one leaves the other at work.
    forget(&one);
    forget(&two);
    assert!(state(&one).is_none() && is_working(&two));
    assert!(is_running("run-apart") && !is_running("run-other"));
    stop_all("run-apart");
    assert!(second.is_stopped());
}

#[test]
fn another_runs_files_are_left_alone() {
    let (one, _) = running("run-files", 1);
    let (two, second) = running("run-files", 2);
    let mark = stamp();
    second.wrote("./src\\app.js");
    assert!(others_wrote(&one, "src/app.js", mark));
    assert!(!others_wrote(&two, "src/app.js", mark));
    assert!(clash(&one, &["src/app.js"]));
    assert!(!clash(&one, &["src/other.js"]));
    // While it runs a command anything may change.
    second.update(|l| l.command = Some("make".into()));
    assert!(clash(&one, &["src/other.js"]));
    second.update(|l| l.running = false);
    assert!(!clash(&one, &["src/app.js"]));
}

#[tokio::test]
async fn a_question_waits_for_its_own_answer() {
    let (at, run) = running("run-ask", 1);
    let question = Question {
        question: "Which?".into(),
        multi: false,
        options: Vec::new(),
    };
    let asking = run.inquire(question.clone());
    let answering = async {
        let number = state(&at).and_then(|l| l.question).map(|q| q.number);
        // A tap meant for an earlier question does nothing.
        reply(&at, 0, Some("late".into()));
        reply(&at, number.unwrap_or_default(), Some("this".into()));
    };
    let (answer, ()) = tokio::join!(asking, answering);
    assert_eq!(answer, Answer::Said("this".into()));
    assert!(!state(&at).is_some_and(|l| l.waits()));

    let asking = run.inquire(question);
    let stopping = async { stop(&at) };
    let (answer, ()) = tokio::join!(asking, stopping);
    assert_eq!(answer, Answer::Stopped);
    assert!(state(&at).is_some_and(|l| l.question.is_none()));
}

#[test]
fn the_notification_mentions_commands_that_still_run() {
    assert_eq!(said(false, &[], "").0, text::NOTIFY_DONE);
    assert_eq!(said(false, &[], "It works.").1, "It works.");
    let (title, body) = said(false, &["Build the app".into()], "Built.");
    assert_eq!(title, text::NOTIFY_WAITS);
    assert!(body.ends_with("Build the app"));
    let (title, body) = said(true, &["a".into(), "b".into()], "");
    assert_eq!(title, text::NOTIFY_STOPPED);
    assert!(body.starts_with("2 "));
}

#[test]
fn files_of_a_background_command_belong_to_its_conversation() {
    let (one, _) = running("run-mark", 1);
    let (two, _) = running("run-mark", 2);
    let since = stamp();
    mark(&one, &["out/a.js".to_string()]);
    assert!(others_wrote(&two, "out/a.js", since) && !others_wrote(&one, "out/a.js", since));
    assert!(anyone_wrote("run-mark", "out/a.js", since));
    assert!(state(&one).is_some_and(|l| l.changed == 1));
}

#[test]
fn stop_reaches_all_who_wait_for_it() {
    let (one, run) = running("run-stop-all", 1);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let all = async {
        // Three helpers side by side, and one that begins to wait only after the stop.
        let three = futures_util::future::join_all((0..3).map(|_| run.stop_requested()));
        let press = async {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            stop(&one);
        };
        tokio::join!(three, press);
        run.stop_requested().await;
    };
    let soon = std::time::Duration::from_secs(5);
    let ended = rt.block_on(async { tokio::time::timeout(soon, all).await });
    assert!(ended.is_ok(), "somebody was not told");
    forget_run(&one, &run);
}

fn forget_run(at: &Place, run: &Run) {
    run.update(|l| l.running = false);
    forget(at);
}
