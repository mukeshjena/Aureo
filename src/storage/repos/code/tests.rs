use super::*;
use crate::storage::repos::owners;

fn project(db: &Db) -> Project {
    owners::create(db, "a", "h", 1).expect("owner");
    let p = Project {
        id: "p".into(),
        name: "site".into(),
        root: "/tmp/site".into(),
        auto: false,
        plan: false,
        session: 0,
        profile_id: None,
        updated_at: 1,
    };
    create(db, "a", &p).expect("create");
    p
}

fn said(db: &Db, session: i64) -> Vec<String> {
    let all = entries(db, "a", &Place::new("p", session)).expect("entries");
    all.into_iter().map(|e| e.content).collect()
}

fn add(db: &Db, session: i64, kind: Kind, words: &str, now: i64) -> i64 {
    append(db, "a", &Place::new("p", session), kind, words, "", now).expect("append")
}

#[test]
fn projects_and_history_persist_and_cascade() {
    let db = Db::open_in_memory().expect("db");
    let mut p = project(&db);
    p.auto = true;
    update(&db, "a", &p).expect("update");
    assert_eq!(get(&db, "a", "p"), Some(p.clone()));
    add(&db, 0, Kind::User, "hi", 1);
    add(&db, 0, Kind::Assistant, "yo", 2);
    let all = entries(&db, "a", &p.place()).expect("entries");
    compact(&db, "a", &p.place(), all[0].id).expect("compact");
    let all = entries(&db, "a", &p.place()).expect("entries");
    assert!(all[0].compacted && !all[1].compacted);
    assert!(entries(&db, "b", &p.place())
        .expect("other owner")
        .is_empty());
    rename(&db, "a", &p.place(), "A name").expect("name");
    delete(&db, "a", "p").expect("delete");
    assert!(entries(&db, "a", &p.place()).expect("gone").is_empty());
}

#[test]
fn two_conversations_written_at_once_stay_apart() {
    let db = Db::open_in_memory().expect("db");
    let p = project(&db);
    add(&db, 0, Kind::User, "first", 1);
    add(&db, 1, Kind::User, "second", 2);
    // The person looks at another one while both go on.
    open(&db, "a", "p", 1).expect("switch");
    add(&db, 0, Kind::Assistant, "to first", 3);
    add(&db, 1, Kind::Assistant, "to second", 4);
    // Saving the mode with what was read before the switch leaves the open one alone.
    update(&db, "a", &p).expect("mode");
    assert_eq!(get(&db, "a", "p").expect("p").session, 1);
    assert_eq!(said(&db, 0), ["first", "to first"]);
    assert_eq!(said(&db, 1), ["second", "to second"]);
    let list = talks(&db, "a", "p").expect("talks");
    let titles: Vec<_> = list.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(titles, ["second", "first"]);
    assert_eq!(fresh(&db, "p").expect("next"), 2);
}

#[test]
fn a_conversation_keeps_the_name_it_was_given() {
    let db = Db::open_in_memory().expect("db");
    project(&db);
    add(&db, 0, Kind::User, "first words", 1);
    let at = Place::new("p", 0);
    let title = || talks(&db, "a", "p").expect("talks")[0].title.clone();
    rename(&db, "a", &at, "  Login page ").expect("name");
    assert_eq!(title(), "Login page");
    rename(&db, "a", &at, "Sign in").expect("again");
    assert_eq!(title(), "Sign in");
    rename(&db, "a", &at, " ").expect("none");
    assert_eq!(title(), "first words");
}

#[test]
fn every_conversation_undoes_its_own_changes() {
    let db = Db::open_in_memory().expect("db");
    project(&db);
    let (one, two) = (Place::new("p", 0), Place::new("p", 1));
    let a = add(&db, 0, Kind::User, "a", 1);
    let b = add(&db, 1, Kind::User, "b", 2);
    keep_before(&db, "a", &one, a, "x", None).expect("keep");
    keep_before(&db, "a", &one, a, "x", Some("later")).expect("kept once");
    keep_before(&db, "a", &two, b, "x", Some("v1")).expect("keep");
    keep_before(&db, "a", &two, b, "y", Some("y0")).expect("keep");
    assert_eq!(
        before(&db, "a", &one, 0).expect("one"),
        [("x".into(), None)]
    );
    assert_eq!(before(&db, "a", &two, 0).expect("two").len(), 2);

    // A copy can undo what was done up to where it was made, and no more.
    let c = add(&db, 0, Kind::User, "c", 3);
    keep_before(&db, "a", &one, c, "z", Some("z0")).expect("keep");
    let copy = Place::new("p", fork_talk(&db, "a", &one, c, 9).expect("fork"));
    assert_eq!(
        before(&db, "a", &copy, 0).expect("copy"),
        [("x".into(), None)]
    );
    assert_eq!(get(&db, "a", "p").expect("p").session, copy.session);

    trim_before(&db, "a", &one, 1).expect("trim");
    assert_eq!(before(&db, "a", &one, 0).expect("newest")[0].0, "z");
    forget_before(&db, "a", &two, b).expect("forget");
    assert!(before(&db, "a", &two, 0).expect("none").is_empty());
    assert_eq!(before(&db, "a", &copy, 0).expect("copy").len(), 1);

    set_aside(&db, "a", &one).expect("aside");
    drop_aside(&db, "a", Some(&one)).expect("delete");
    assert!(before(&db, "a", &one, 0).expect("gone").is_empty());
    assert_eq!(said(&db, 1), ["b"]);
    assert_eq!(said(&db, copy.session), ["a"]);
}

#[test]
fn a_deleted_talk_can_come_back() {
    let db = Db::open_in_memory().expect("db");
    project(&db);
    let (zero, two) = (Place::new("p", 0), Place::new("p", 2));
    add(&db, 0, Kind::User, "first", 1);
    add(&db, 2, Kind::User, "second", 2);
    rename(&db, "a", &two, "Named").expect("name");
    let listed = || -> Vec<i64> {
        let list = talks(&db, "a", "p").expect("list");
        list.iter().map(|t| t.session).collect()
    };
    set_aside(&db, "a", &two).expect("aside");
    set_aside(&db, "a", &zero).expect("aside");
    assert!(listed().is_empty() && !has_entries(&db, "a", "p"));
    // Its number is not given to another one meanwhile.
    assert_eq!(fresh(&db, "p").expect("fresh"), 3);
    bring_back(&db, "a", &two).expect("back");
    assert_eq!(listed(), [2]);
    assert_eq!(talks(&db, "a", "p").expect("list")[0].title, "Named");
    // The time of one that came back does not end.
    assert!(!drop_aside(&db, "a", Some(&two)).expect("kept"));
    // One the app was closed on is deleted at the next start, and nothing else.
    assert!(drop_aside(&db, "a", None).expect("start"));
    bring_back(&db, "a", &zero).expect("nothing");
    assert_eq!(listed(), [2]);
}

#[test]
fn a_copy_is_marked_and_cutting_leaves_the_other_whole() {
    let db = Db::open_in_memory().expect("db");
    project(&db);
    let at = Place::new("p", 0);
    add(&db, 0, Kind::User, "first", 1);
    let reply = add(&db, 0, Kind::Assistant, "reply", 3);
    add(&db, 0, Kind::User, "third", 4);
    let copy = Place::new("p", fork_talk(&db, "a", &at, reply + 1, 9).expect("fork"));
    let all = entries(&db, "a", &copy).expect("copy");
    assert_eq!(all.len(), 2);
    assert_eq!((all[1].content.as_str(), all[1].at), ("reply", 9));
    let list = talks(&db, "a", "p").expect("talks");
    let forked: Vec<_> = list.iter().map(|t| t.forked).collect();
    assert_eq!(forked, [true, false]);
    cut_talk(&db, "a", &copy, all[1].id).expect("cut");
    assert_eq!(said(&db, copy.session), ["first"]);
    assert_eq!(said(&db, 0).len(), 3);
}
