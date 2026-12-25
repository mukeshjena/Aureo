//! A conversation and its commands in the background, with real short ones and no model.

use std::path::PathBuf;

use super::*;
use crate::agent::run::Run;
use crate::agent::workspace::Workspace;
use crate::config::{AppConfig, PresetCatalog};
use crate::state::Ctx;
use crate::storage::repos::code::{self, Entry, Place, Project};
use crate::storage::repos::owners;
use crate::storage::Db;

/// Prints, goes on for more than the time a job is watched first, makes a file and ends.
const BUILD: &str = if cfg!(windows) {
    "echo begun&& ping -n 6 127.0.0.5 >nul&& echo made> made.txt&& echo done"
} else {
    "echo begun; sleep 5; echo made > made.txt; echo done"
};

struct Bench {
    ctx: Ctx,
    run: Run,
    at: Place,
    dir: PathBuf,
}

fn bench(project: &str) -> Bench {
    let db = Db::open_in_memory().expect("db");
    owners::create(&db, "o", "h", 1).expect("owner");
    let ctx = Ctx {
        cfg: Arc::new(AppConfig::load().expect("config")),
        presets: Arc::new(PresetCatalog::load(None).expect("presets")),
        db,
        owner_id: "o".into(),
        platform: Arc::from(crate::platform::current()),
    };
    let dir = std::env::temp_dir().join(format!("aureo-{project}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("dir");
    let p = Project {
        id: project.into(),
        name: "Test".into(),
        root: dir.to_string_lossy().into_owned(),
        auto: true,
        plan: false,
        session: 0,
        profile_id: None,
        updated_at: 1,
    };
    code::create(&ctx.db, "o", &p).expect("project");
    let at = Place::new(project, 0);
    let run = Run::default();
    Bench { ctx, run, at, dir }
}

fn starts(line: &str) -> Action {
    Action::Run {
        command: line.into(),
        background: true,
        about: "Build it".into(),
    }
}

fn job(name: &str, wait: Option<u64>, stop: bool) -> Action {
    let name = name.into();
    Action::Job { name, wait, stop }
}

fn results(s: &Session<'_>) -> Vec<Entry> {
    let mut all = s.entries();
    all.retain(|e| e.kind == Kind::Result);
    all
}

#[tokio::test]
async fn the_agent_works_on_and_hears_of_the_end_once() {
    let b = bench("engine-build");
    let ws = Workspace::Dir(b.dir.clone());
    let s = Session {
        ctx: &b.ctx,
        run: &b.run,
        at: &b.at,
    };
    s.add(Kind::User, "Build it", "");
    let turn = s.entries()[0].id;
    let started = s.perform(&ws, &starts(BUILD), 10_000, turn).await;
    let meta = started.meta();
    let name = meta["job"].as_str().unwrap_or_default().to_string();
    assert!(
        started.ok && meta["left"] == true && files::is_name(&name),
        "{meta}"
    );
    assert!(started.output.contains(&name) && started.output.contains("begun"));
    // The same thing is not started twice.
    let twice = s.perform(&ws, &starts(BUILD), 10_000, turn).await;
    assert!(
        !twice.ok && twice.output.contains(&name),
        "{}",
        twice.output
    );
    // The file is read while it is written, by its bare name too.
    let path = format!("{name}.txt");
    let read = Action::Read {
        path: path.clone(),
        from: None,
        to: None,
    };
    let seen = s.perform(&ws, &read, 10_000, turn).await;
    assert!(seen.output.contains("1\tbegun") && seen.output.contains("still running"));
    s.add(Kind::Assistant, "It is being built.", "");
    assert!(s.woken().is_none());
    // Another request waits for it, and is told how it ended.
    let waited = s
        .perform(&ws, &job(&name, Some(60), false), 10_000, turn)
        .await;
    assert!(waited.output.contains("exit code 0"), "{}", waited.output);
    assert!(waited.output.contains("done"), "{}", waited.output);
    assert_eq!(waited.meta()["end"]["code"], 0);
    assert!(s.woken().is_none() && results(&s).is_empty());
    let search = Action::Search {
        query: "DONE".into(),
        path,
        around: 0,
    };
    let hits = s.perform(&ws, &search, 10_000, turn).await;
    assert!(hits.output.ends_with("txt:2: done"), "{}", hits.output);
    // What it changed after it was left can be undone with the request.
    let kept = code::before(&b.ctx.db, "o", &b.at, turn).expect("before");
    assert!(kept.iter().any(|(p, _)| p == "made.txt"), "{kept:?}");
    jobs::forget(&b.at);
    std::fs::remove_dir_all(&b.dir).ok();
}

#[tokio::test]
async fn an_end_nobody_waited_for_begins_new_work() {
    let b = bench("wakes-up-later");
    let ws = Workspace::Dir(b.dir.clone());
    let s = Session {
        ctx: &b.ctx,
        run: &b.run,
        at: &b.at,
    };
    s.add(Kind::User, "Build it", "");
    let turn = s.entries()[0].id;
    let started = s.perform(&ws, &starts(BUILD), 10_000, turn).await;
    assert!(started.ok);
    s.add(Kind::Assistant, "It is being built.", "");
    let until = Instant::now() + Duration::from_secs(20);
    while !jobs::calls(&b.at) && Instant::now() < until {
        tokio::time::sleep(TICK).await;
    }
    let id = s.woken().expect("woken");
    let told = results(&s);
    assert_eq!(told.len(), 1);
    assert!(told[0].id == id && told::is_end(&told[0]));
    assert!(told[0].content.contains("made.txt"), "{}", told[0].content);
    assert!(s.woken().is_none() && results(&s).len() == 1);
    jobs::forget(&b.at);
    std::fs::remove_dir_all(&b.dir).ok();
}

#[tokio::test]
async fn only_output_of_this_conversation_can_be_read() {
    let b = bench("reads-its-own");
    let ws = Workspace::Dir(b.dir.clone());
    let s = Session {
        ctx: &b.ctx,
        run: &b.run,
        at: &b.at,
    };
    let other = Place::new("reads-its-own", 9);
    let theirs = jobs::open(&other, "ls", "", 1).shown();
    let mine = jobs::open(&b.at, "ls", "", 1);
    let folder = files::folder(&b.at).expect("folder");
    let up = |tail: &str| format!("{}/{tail}", files::shown(&folder));
    for path in [
        theirs,
        up("../../secret.txt"),
        up(&format!("../{}/x.txt", "other")),
        "../x.txt".to_string(),
        "/etc/passwd".to_string(),
    ] {
        let read = Action::Read {
            path: path.clone(),
            from: None,
            to: None,
        };
        assert!(!s.perform(&ws, &read, 1000, 1).await.ok, "{path}");
        let write = Action::Write {
            path: path.clone(),
            content: "x".into(),
        };
        assert!(!s.perform(&ws, &write, 1000, 1).await.ok, "{path}");
    }
    // Its own can be read, but not changed.
    let read = Action::Read {
        path: mine.shown(),
        from: Some(60),
        to: None,
    };
    let d = s.perform(&ws, &read, 1000, 1).await;
    assert!(d.ok && d.note.ends_with("(from line 60)"), "{}", d.note);
    let delete = Action::Delete { path: mine.shown() };
    assert!(!s.perform(&ws, &delete, 1000, 1).await.ok);
    // A file of the project with such a name goes first.
    let name = format!("{}.txt", mine.name);
    ws.write(&name, "from the project").expect("write");
    let read = Action::Read {
        path: name,
        from: None,
        to: None,
    };
    let d = s.perform(&ws, &read, 1000, 1).await;
    assert!(d.output.contains("from the project"));
    jobs::forget_of(Some("reads-its-own"));
    std::fs::remove_dir_all(&b.dir).ok();
}
