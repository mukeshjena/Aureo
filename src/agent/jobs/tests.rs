//! The life of a job, with real short commands.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::agent::shell::{self, Moved, Order, Ran};
use crate::storage::repos::code::{Entry, Kind};

/// Each test has a project of its own, as the jobs are shared by the whole process.
fn place(project: &str) -> Place {
    Place::new(project, 1)
}

const LONG: &str = if cfg!(windows) {
    "echo begun&& ping -n 60 127.0.0.3"
} else {
    "echo begun; sleep 60"
};
/// Prints, goes on for about two seconds, prints again and fails.
const SHORT: &str = if cfg!(windows) {
    "echo first&& ping -n 3 127.0.0.4 >nul&& echo second&& exit 4"
} else {
    "echo first; sleep 2; echo second; exit 4"
};

fn wait(mut done: impl FnMut() -> bool) -> bool {
    (0..400).any(|_| {
        std::thread::sleep(Duration::from_millis(30));
        done()
    })
}

/// Runs a line as the agent does, with `patience` in milliseconds.
fn go(at: &Place, line: &str, patience: u64, background: bool) -> (Arc<Job>, Ran) {
    let job = open(at, line, "Try it", 7);
    let ran = go_with(&job, patience, background);
    (job, ran)
}

fn go_with(job: &Arc<Job>, patience: u64, background: bool) -> Ran {
    let order = Order {
        dir: &std::env::temp_dir(),
        line: &job.line,
        project: &job.at.project,
        background,
        job: Some(job),
        patience: Duration::from_millis(patience),
    };
    let mut rt = tokio::runtime::Builder::new_current_thread();
    let rt = rt.enable_all().build().expect("runtime");
    rt.block_on(shell::run(order, |_| {}, std::future::pending()))
}

/// Sends it to the background; the counter says how often its end was told.
fn leave(job: &Arc<Job>, url: Option<&str>) -> Arc<AtomicUsize> {
    let ends = Arc::new(AtomicUsize::new(0));
    let count = ends.clone();
    let after = After {
        changed: Box::new(|| vec!["out/app.js".into()]),
        wake: Box::new(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
        }),
    };
    job.leave(url.map(str::to_string), after);
    ends
}

#[test]
fn a_command_that_takes_long_goes_to_the_background_and_ends_there() {
    let at = place("jobs-life");
    let (job, ran) = go(&at, SHORT, 700, false);
    assert_eq!(
        (ran.left.clone(), ran.moved),
        (Some(None), Some(Moved::Slow))
    );
    assert!(ran.output.contains("first") && !ran.output.contains("second"));
    let ends = leave(&job, None);
    // It is known by its name, by its file, and as the only one there is.
    for name in [
        job.name.clone(),
        job.shown(),
        format!("{}.txt", job.name),
        String::new(),
    ] {
        assert!(
            named(&at, &name).is_ok_and(|j| j.name == job.name),
            "{name}"
        );
    }
    assert!(same(&at, SHORT).is_some() && news(&at).is_empty() && !calls(&at));
    assert_eq!(awaited(&at), ["Try it"]);
    assert!(told::running(&at).contains(&job.name));
    assert!(told::stand(&job).starts_with("still running"));
    assert!(wait(|| ends.load(Ordering::SeqCst) == 1));
    let end = job.end().expect("end");
    assert_eq!((end.code, end.by), (Some(4), Ender::Itself));
    assert!(same(&at, SHORT).is_none() && awaited(&at).is_empty());
    // Told once, with what came since the last look.
    assert!(calls(&at) && news(&at).len() == 1);
    assert!(job.tell() && !job.tell() && news(&at).is_empty() && !calls(&at));
    let (words, meta) = told::notice(&job);
    assert!(
        words.contains("exit code 4") && words.contains("second"),
        "{words}"
    );
    assert!(
        !words.contains("first") && words.contains(&job.shown()),
        "{words}"
    );
    assert!(words.contains("out/app.js"));
    assert_eq!(
        (meta["end"]["code"].as_i64(), meta["end"]["by"].as_str()),
        (Some(4), Some("itself"))
    );
    let kept = files::whole(&job.shown()).expect("file");
    assert!(kept.contains("first") && kept.contains("second"));
    assert!(told::looked(&job, 1000).contains("nothing new"));
    forget(&at);
    assert!(rows(&at).is_empty() && files::whole(&job.shown()).is_err());
}

#[test]
fn started_for_the_background_it_can_be_stopped() {
    let at = place("jobs-stop");
    let (job, ran) = go(&at, LONG, 60_000, true);
    assert_eq!(ran.moved, Some(Moved::Asked));
    let ends = leave(&job, None);
    // Another one meanwhile: which is meant must be said.
    let (other, _) = go(&at, SHORT, 100, false);
    leave(&other, None);
    let err = named(&at, "").err().unwrap_or_default();
    assert!(
        err.contains(&job.name) && err.contains(&other.name),
        "{err}"
    );
    assert_eq!(rows(&at).len(), 2);
    // A server that makes room does not take other work with it.
    assert!(!make_room(&at.project, None) && job.end().is_none());
    job.stop(Ender::Agent);
    job.stop(Ender::Person);
    assert!(wait(|| ends.load(Ordering::SeqCst) == 1));
    assert_eq!(job.end().map(|e| e.by), Some(Ender::Agent));
    forget_of(Some("jobs-stop"));
    assert!(rows(&at).is_empty());
}

#[test]
fn the_person_can_send_it_to_the_background() {
    let at = place("jobs-push");
    let job = open(&at, LONG, "", 7);
    let name = job.name.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        push(&name);
    });
    let ran = go_with(&job, 60_000, false);
    assert_eq!(ran.moved, Some(Moved::Person));
    leave(&job, None);
    assert_eq!(job.title(), LONG);
    stop(&job.name);
    assert!(wait(|| job.end().is_some_and(|e| e.by == Ender::Person)));
    forget(&at);
}

#[test]
fn a_server_is_replaced_and_not_waited_for() {
    let at = place("jobs-serve");
    let (job, _) = go(&at, LONG, 300, false);
    let ends = leave(&job, Some("http://localhost:4321"));
    assert!(awaited(&at).is_empty() && same(&at, LONG).is_none());
    assert_eq!(serving(&at, 7).as_deref(), Some("http://localhost:4321"));
    assert!(serving(&at, 8).is_none());
    assert!(make_room(&at.project, Some(LONG)));
    assert!(wait(|| ends.load(Ordering::SeqCst) == 1));
    assert_eq!(job.end().map(|e| e.by), Some(Ender::Again));
    assert!(!calls(&at) && serving(&at, 7).is_none());
    forget(&at);
}

#[test]
fn a_command_that_ends_in_time_is_no_job() {
    let at = place("jobs-quick");
    let (job, ran) = go(&at, "echo quick", 60_000, true);
    assert_eq!((ran.code, ran.left), (Some(0), None));
    job.over();
    assert!(rows(&at).is_empty() && !is_known(&job.name));
    // Its output can still be read.
    assert!(files::whole(&job.shown()).is_ok_and(|t| t.contains("quick")));
    assert!(named(&at, "").is_err());
    forget(&at);
}

#[test]
fn long_output_comes_with_its_newest_part_and_the_file() {
    let at = place("jobs-long");
    let job = open(&at, "make", "", 1);
    let all: String = (1..=5000).map(|i| format!("line {i}\n")).collect();
    job.log.add(all.as_bytes());
    let said = told::output(&job, &job.look(60_000).text, 1000);
    let (first, rest) = said.split_once('\n').expect("two parts");
    assert!(
        first.contains("all 5000 lines") && first.contains(&job.shown()),
        "{first}"
    );
    assert!(rest.starts_with("line ") && rest.ends_with("line 5000"));
    assert!(rest.len() <= 1000);
    job.log.add(b"new\n");
    let look = told::looked(&job, 1000);
    assert!(look.contains("New output, lines 5001-5001:\nnew"), "{look}");
    // Short output comes alone.
    let short = open(&at, "ls", "", 1);
    short.log.add(b"a\nb\n\n");
    assert_eq!(told::output(&short, "a\nb\n\n", 1000), "a\nb");
    assert_eq!(
        told::output(&open(&at, "true", "", 1), "", 1000),
        "(no output)"
    );
    forget(&at);
}

#[test]
fn jobs_of_a_closed_app_are_told_once() {
    let entry = |id: i64, meta: String| Entry {
        id,
        kind: Kind::Result,
        content: String::new(),
        meta,
        compacted: false,
        at: 0,
    };
    let left = |job: &str| {
        let v = serde_json::json!([{"op": "run", "path": "make", "about": "Build", "left": true,
            "job": job, "file": "/x.txt", "end": null}]);
        entry(1, v.to_string())
    };
    let ended = serde_json::json!([{"op": "ended", "job": "bended000", "end": {"code": 0}}]);
    let mut all = vec![
        left("bended000"),
        left("bclosed00"),
        entry(2, ended.to_string()),
    ];
    assert!(told::is_end(&all[2]) && !told::is_end(&all[0]));
    let (words, meta) = told::lost(&all).expect("lost");
    assert!(
        words.contains("bclosed00 (Build)") && !words.contains("bended000"),
        "{words}"
    );
    assert_eq!(meta[0]["end"]["by"], "closed");
    all.push(entry(3, meta.to_string()));
    assert!(told::lost(&all).is_none());
}

#[test]
fn stopping_reaches_every_job_and_leaves_servers_when_asked() {
    let at = place("jobs-stop-all");
    let build = open(&at, "make", "", 1);
    let server = open(&at, "serve", "", 1);
    let other = open(&Place::new(&at.project, at.session + 1), "watch", "", 1);
    build.leave(None, nothing());
    server.leave(Some("http://localhost:5173".into()), nothing());
    other.leave(None, nothing());
    assert_eq!(running(&at), 2);
    // What another conversation of the project left running can be seen from here.
    assert_eq!(rows(&at).len(), 3);
    assert!(stop_all(&at, false));
    let ender = |j: &Arc<Job>| lock(&j.state).ender;
    assert_eq!(ender(&build), Some(Ender::Person));
    assert_eq!(ender(&server), None);
    assert!(stop_all(&at, true) && ender(&server) == Some(Ender::Person));
    assert_eq!(ender(&other), None);
    forget_of(Some(&at.project));
}

fn nothing() -> After {
    After {
        changed: Box::new(Vec::new),
        wake: Box::new(|_| {}),
    }
}
