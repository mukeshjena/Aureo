//! The open project: the conversation with the agent, the message box and the preview.

pub mod blocks;
pub mod entry;
pub mod finish;
pub mod steps;
mod trial;
mod work;

use std::time::Duration;

use dioxus::prelude::*;

use super::compose::{Command, Composer};
use super::desk::{auto_preview, Desk};
use super::jobs::JobsLine;
use super::moves;
use super::sheets::CodeSheets;
use super::side::files::FilePane;
use super::side::preview::PreviewPane;
use super::side::review::ReviewPane;
use super::side::server::{is_server, ServerPane};
use crate::agent::pages::{needs_server, page_for, start_page};
use crate::agent::run::{self, Job};
use crate::agent::{jobs, undo, workspace::Workspace};
use crate::config::{code_strings as text, strings, work_strings as words};
use crate::learn::next::of_session;
use crate::markdown::code_block::RunLine;
use crate::state::session::{drafts, Cover, Nav, Page, Sheet};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::code::{self, Kind, Place};
use crate::ui::chat::under::files::WorkFolder;
use crate::ui::chat::under::learned::{Learned, MemoryNote};
use crate::ui::chat_head::find::FindBar;
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::components::logo::{Area, CodeIcon};
use crate::ui::layout::shell::PhoneView;
use crate::ui::learn::next::NextMessages;
use crate::ui::source::{use_git, GitLine};
use crate::ui::terminal::type_line;
use blocks::{
    blocks, finish as finish_of, latest, newest, open_plan, pending, served, unfinished, Block,
};
use entry::{Ask, BlockView};
use finish::{ChangesBar, Votes};
use steps::use_jobs;
use trial::Trials;
use work::{ApprovalCard, LongHint, QuestionCard, Working};

/// How often the screen reads the run's state.
const POLL: Duration = Duration::from_millis(120);
/// Blocks drawn at first in a long conversation.
const SHOWN: usize = 120;

/// Follows the run: its state, its clock and its end. `ended` runs when a request finished.
fn use_run(mut desk: Desk, ended: Callback<()>) -> Signal<i64> {
    let mut elapsed = use_signal(|| 0i64);
    use_future(move || {
        let at = desk.place();
        async move {
            loop {
                let now = run::watch(&at).unwrap_or_default();
                let seconds = if now.running {
                    now_secs() - now.since
                } else {
                    0
                };
                if *elapsed.peek() != seconds {
                    elapsed.set(seconds);
                }
                let before = desk.live.peek().running;
                let over = before && !now.running;
                if *desk.live.peek() != now {
                    desk.live.set(now);
                }
                if over {
                    ended.call(());
                }
                tokio::time::sleep(POLL).await;
            }
        }
    });
    elapsed
}

/// Carries on with a request that did not reach its end.
fn go_on(ask: Callback<Ask>) -> Element {
    rsx! {
        button { class: "outline go-on", onclick: move |_| ask.call(Ask::Continue), Icon { glyph: Glyph::Rotate } "{text::CONTINUE}" }
    }
}

/// The conversation was taken back, with `first` waiting to be sent.
fn fresh(mut desk: Desk, first: String) {
    desk.hide();
    desk.page.cover.set(None);
    if !first.is_empty() {
        desk.draft.set(first);
        crate::ui::focus_box();
    }
    desk.changed();
}

#[component]
pub fn Session(ctx: Ctx, view: Signal<PhoneView>, page: Nav, id: String, talk: i64) -> Element {
    // The screen is made anew for every conversation, so its place never changes.
    let at = use_hook(|| Place::new(&id, talk));
    let mut desk = use_hook(|| {
        let live = run::state(&at).unwrap_or_default();
        Desk::new(page, &at, live, drafts::get(&at.key()))
    });
    use_context_provider(|| desk);
    use_context_provider(|| Area::Code);
    let left = use_jobs(&at);
    use_context_provider(|| left);
    let mut votes = use_context_provider({
        let (ctx, id) = (ctx.clone(), id.clone());
        move || Votes(Signal::new(moves::votes(&ctx, &id)))
    });
    let mut kept = use_signal({
        let (ctx, at) = (ctx.clone(), at.clone());
        move || moves::accepted(&ctx, &at)
    });
    let mut stored = use_signal(|| 0u32);
    let mut all = use_signal(|| false);
    // The page shown last, for changes that touch only its styles or scripts.
    let mut shown = use_signal(|| None::<String>);
    use_effect(move || {
        if let Some(p) = (page.preview)().filter(|p| !is_server(p)) {
            shown.set(Some(p));
        }
    });
    use_effect(move || drafts::set(&desk.place().key(), &desk.draft.read()));
    use_context_provider(|| {
        let project = code::get(&ctx.db, &ctx.owner_id, &id);
        WorkFolder(project.and_then(|p| crate::made::folder(&p.root)))
    });
    let learned = try_use_context::<Learned>();
    use_effect(move || {
        // The note belongs to the request before this one.
        if let Some(learned) = learned.filter(|_| desk.live.read().running) {
            learned.over(&desk.place().key());
        }
    });
    use_hook(|| crate::pilot::watching(&desk.place(), true));
    use_hook(|| crate::platform::on_screen(&desk.go()));
    use_drop(move || {
        crate::platform::off_screen(&desk.go());
        crate::pilot::watching(&desk.place(), false);
        desk.hide();
    });

    // History is read again only when the run says it changed, not on every streamed word.
    let history = use_memo(move || desk.live.read().history);
    let entries = use_memo({
        let (ctx, at) = (ctx.clone(), at.clone());
        move || {
            let _ = (history(), stored(), (desk.version)());
            code::entries(&ctx.db, &ctx.owner_id, &at).unwrap_or_default()
        }
    });
    let plan = use_memo(move || open_plan(&entries.read()));
    let running = use_memo(move || desk.live.read().running);
    let list = use_memo(move || blocks(&entries.read(), running()));

    let ended = use_callback({
        let (ctx, id, at) = (ctx.clone(), id.clone(), at.clone());
        move |()| {
            let all = code::entries(&ctx.db, &ctx.owner_id, &at).unwrap_or_default();
            let Some(last) = latest(&all).filter(|e| e.kind == Kind::Done) else {
                return;
            };
            let f = finish_of(&last.meta);
            let Some(project) = code::get(&ctx.db, &ctx.owner_id, &id) else {
                return;
            };
            if f.end != "done" || !auto_preview(&ctx) {
                return;
            }
            // A server started for this request is what the person wants to see.
            if let Some(url) = served(&all, f.turn).or_else(|| jobs::serving(&at, f.turn)) {
                desk.show(url);
                return;
            }
            if f.files.is_empty() {
                return;
            }
            let changed: Vec<String> = f.files.iter().map(|c| c.path.clone()).collect();
            let ws = Workspace::open(&project.root);
            if let Some(p) = page_for(&ws, &changed, shown.peek().as_deref()) {
                desk.show(p);
            }
        }
    });
    let elapsed = use_run(desk, ended);
    let news = use_memo(move || {
        let l = desk.live.read();
        (l.running, l.changed)
    });

    let version = (desk.version)();
    let Some(project) = code::get(&ctx.db, &ctx.owner_id, &id) else {
        return rsx! {};
    };
    let git = use_git(&ctx, &project.root, news.into());
    let send = use_callback({
        let (ctx, at) = (ctx.clone(), at.clone());
        move |message: String| {
            let message = message.trim();
            if message.is_empty() {
                return;
            }
            // The conversation is what matters now; the preview returns when there is news.
            desk.hide();
            crate::platform::ask_notify_permission();
            run::send_to(&ctx, &at, message);
            stored += 1;
            let mut live = desk.live;
            live.set(run::state(&at).unwrap_or_default());
        }
    });
    let preview = use_callback({
        let (root, at) = (project.root.clone(), at.clone());
        move |mut changed: Vec<String>| {
            // A server that runs shows the app as it is.
            if let Some(url) = jobs::serving(&at, 0) {
                desk.show(url);
                return;
            }
            let ws = Workspace::open(&root);
            if changed.is_empty() {
                // The newest pages of this session, not the first ones of the folder.
                changed = newest(&list.peek());
            }
            let page = page_for(&ws, &changed, shown.peek().as_deref()).or_else(|| start_page(&ws));
            match page {
                Some(p) => desk.show(p),
                None if needs_server(&ws) => crate::ui::toast(text::NEEDS_SERVER),
                None => crate::ui::toast(text::NO_PAGE),
            }
        }
    });
    let set_mode = use_callback({
        let (ctx, id) = (ctx.clone(), id.clone());
        move |(auto, plan): (bool, bool)| {
            if let Some(mut p) = code::get(&ctx.db, &ctx.owner_id, &id) {
                (p.auto, p.plan) = (auto, plan);
                let _ = code::update(&ctx.db, &ctx.owner_id, &p);
                desk.changed();
            }
        }
    });
    let undo_from = use_callback({
        let (ctx, at) = (ctx.clone(), at.clone());
        move |turn: i64| {
            let project = code::get(&ctx.db, &ctx.owner_id, &at.project);
            match project.map(|p| moves::undo_turn(&ctx, &p, &at, turn)) {
                Some(Ok(n)) => crate::ui::toast(&format!("{} ({n})", text::DID_UNDO)),
                Some(Err(e)) => crate::ui::toast(&e),
                None => {}
            }
            stored += 1;
            let mut desk = desk;
            desk.reload += 1;
        }
    });
    let waiting = use_memo({
        let (ctx, at) = (ctx.clone(), at.clone());
        move || {
            // Files can also be changed by hand, in the file list or in the editor.
            let _ = (desk.version)() + (desk.reload)();
            let (turn, files) = pending(&list.read(), kept()).filter(|_| !running())?;
            let files = moves::still_open(&ctx, &at, turn, files);
            (!files.is_empty()).then_some((turn, files))
        }
    });
    let ask = use_callback({
        let (auto, ctx, id, at) = (project.auto, ctx.clone(), id.clone(), at.clone());
        let project = project.clone();
        move |what: Ask| match what {
            Ask::Undo(turn) if !running() => undo_from.call(turn),
            Ask::Undo(_) | Ask::Fork(..) | Ask::Rewind(..) | Ask::Revert(..) if running() => {
                crate::ui::toast(text::STOP_FIRST);
            }
            Ask::Undo(_) => {}
            Ask::Preview(paths) => preview.call(paths),
            Ask::Continue => send.call(text::CONTINUE_PROMPT.into()),
            Ask::Build => {
                set_mode.call((auto, false));
                send.call(text::BUILD_PROMPT.into());
            }
            Ask::Fork(from, first) => {
                match code::fork_talk(&ctx.db, &ctx.owner_id, &at, from, now_secs()) {
                    Ok(session) => {
                        crate::ui::toast(words::FORKED);
                        drafts::set(&Place::new(&id, session).key(), &first);
                        // The copy is the open one now; its screen is made with that draft.
                        desk.hide();
                        desk.page.cover.set(None);
                        desk.changed();
                    }
                    Err(e) => crate::ui::toast(&e.to_string()),
                }
            }
            Ask::Rewind(from, files) => match undo::rewind(&ctx, &project, &at, from, files) {
                Ok(first) => {
                    crate::ui::toast(words::REWOUND);
                    fresh(desk, first);
                }
                Err(e) => crate::ui::toast(&e),
            },
            Ask::Vote(entry, good) => {
                match good {
                    Some(g) => votes.0.write().insert(entry, g),
                    None => votes.0.write().remove(&entry),
                };
                moves::keep_votes(&ctx, &id, &votes.0.peek());
                let mut draft = desk.draft;
                match good {
                    // What was wrong is worth more to the agent than the thumb.
                    Some(false) if draft.peek().trim().is_empty() => {
                        draft.set(words::NOT_WANTED.into());
                        crate::ui::focus_box();
                    }
                    Some(_) => crate::ui::toast(words::THANKS),
                    None => {}
                }
            }
            Ask::Review(turn, all) => {
                let mut nav = page;
                nav.lay_over(Cover::Review(turn, all));
            }
            Ask::Accept => {
                let last = list.peek().iter().rev().find_map(|(_, b)| match b {
                    Block::Finish(f) => Some(f.turn),
                    _ => None,
                });
                if let Some(turn) = last {
                    moves::accept(&ctx, &at, turn);
                    kept.set(turn);
                    crate::ui::toast(words::ACCEPTED);
                }
            }
            Ask::Revert(turn, path) => {
                match moves::put_back(&ctx, &project, &at, turn, &path) {
                    Ok(()) => crate::ui::toast(&format!("{} {path}", words::REVERTED)),
                    Err(e) => crate::ui::toast(&e),
                }
                stored += 1;
                let mut desk = desk;
                desk.reload += 1;
            }
        }
    });
    let mut nav = page;
    let command = use_callback({
        let (ctx, id, at) = (ctx.clone(), id.clone(), at.clone());
        move |c: Command| match c {
            Command::New => {
                super::sheets::talks::start_new(&ctx, &id);
                desk.hide();
                desk.changed();
            }
            Command::Undo => {
                let last = entries
                    .peek()
                    .iter()
                    .rev()
                    .filter(|e| e.kind == Kind::Done)
                    .map(|e| finish_of(&e.meta))
                    .find(|f| !f.files.is_empty())
                    .map(|f| f.turn);
                match last {
                    Some(turn) => ask.call(Ask::Undo(turn)),
                    None => crate::ui::toast(text::NOTHING_TO_UNDO),
                }
            }
            Command::Compact if running() => crate::ui::toast(text::STOP_FIRST),
            Command::Compact => run::start(&ctx, &at, Job::Compact),
            Command::Preview => preview.call(Vec::new()),
            Command::Files => {
                let mut view = view;
                view.set(PhoneView::List);
            }
            Command::Source => nav.set(Page::Source),
            Command::Terminal => moves::shell_here(&ctx, &id, nav),
            Command::Mode(auto, plan) => set_mode.call((auto, plan)),
            Command::Sheet(s) => desk.sheet(s),
            Command::Say(words) => send.call(words.into()),
        }
    });

    // Commands in replies go to a shell in this project's folder.
    use_context_provider(|| {
        let (ctx, id) = (ctx.clone(), id.clone());
        RunLine(Callback::new(move |line: String| {
            moves::shell_here(&ctx, &id, page);
            type_line(page, &line);
        }))
    });
    let suggests = use_hook(|| ctx.suggests_next());
    let empty = list.read().is_empty() && !running();
    let hidden = if all() || (page.finding)() {
        0
    } else {
        list.read().len().saturating_sub(SHOWN)
    };
    let last_finish = list
        .read()
        .iter()
        .rposition(|(_, b)| matches!(b, Block::Finish(_)));
    let count = list.read().len();
    let broken = !running()
        && unfinished(&entries.read())
        && !list
            .read()
            .iter()
            .rfind(|(_, b)| !matches!(b, Block::Model(_)))
            .is_some_and(|(_, b)| matches!(b, Block::Finish(_)));
    let split = (page.preview)().is_some();
    let root = project.root.clone();
    rsx! {
        main { class: if split { "main code-main split" } else { "main code-main" },
            div { class: "code-talk",
                header { class: "code-head",
                    button { class: "icon phone-only menu-btn", "aria-label": words::EXPLORER, title: words::EXPLORER, onclick: move |_| { let mut view = view; view.set(PhoneView::List); }, Icon { glyph: Glyph::Menu } }
                    button { class: "code-title", title: "{project.root}", onclick: move |_| desk.sheet(Sheet::CodeTalks),
                        span { "{project.name}" } Icon { glyph: Glyph::ChevronDown }
                    }
                    div { class: "head-pill",
                        button { class: "icon", "aria-label": text::NEW_TALK, title: text::NEW_TALK, onclick: move |_| command.call(Command::New), Icon { glyph: Glyph::Compose } }
                        button { class: "icon", "aria-label": text::TERMINAL_HERE, title: text::TERMINAL_HERE, onclick: move |_| command.call(Command::Terminal), Icon { glyph: Glyph::Terminal } }
                        button { class: "icon", "aria-label": text::PREVIEW, title: text::PREVIEW, onclick: move |_| if split { desk.hide() } else { preview.call(Vec::new()) }, Icon { glyph: Glyph::Play } }
                        button { class: "icon", "aria-label": text::OPTIONS, title: text::OPTIONS, onclick: move |_| desk.sheet(Sheet::CodeOptions), Icon { glyph: Glyph::DotsUp } }
                    }
                }
                GitLine { git, page }
                if (page.finding)() { FindBar { page } }
                div { class: "messages code-log",
                    div { class: "column",
                        if empty {
                            div { class: "code-empty",
                                CodeIcon {}
                                h2 { "{text::EMPTY_TITLE}" }
                                p { class: "muted", "{text::EMPTY_HINT}" }
                                div { class: "ideas",
                                    for idea in text::IDEAS {
                                        button { key: "{idea}", class: "idea", onclick: move |_| send.call(idea.to_string()), "{idea}" }
                                    }
                                }
                            }
                        }
                        if hidden > 0 { button { class: "link-btn older-blocks", onclick: move |_| all.set(true), "{text::SHOW_EARLIER} ({hidden})" } }
                        for (i, (key, block)) in list.read().iter().enumerate().skip(hidden) {
                            BlockView { key: "{key}", block: block.clone(), last: Some(i) == last_finish && i + 2 > count, busy: running(), desk, on_ask: ask }
                        }
                        Working { desk, elapsed, plan }
                        if !running() { MemoryNote { reply: desk.place().key() } }
                        if suggests && !running() && !broken { NextMessages { key: "next-{count}", list: of_session(&entries.read()), on_say: move |words| send.call(words), on_edit: move |words: String| desk.add(&words) } }
                        if broken {
                            {go_on(ask)}
                        }
                    }
                }
                div { class: "code-foot",
                    div { class: "jump-wrap", button { class: "jump-btn", "aria-label": strings::JUMP_TO_LATEST, Icon { glyph: Glyph::ChevronDown } } }
                    if let Some((turn, files)) = waiting().filter(|_| !running()) { ChangesBar { key: "{turn}", turn, files, desk, on_ask: ask } }
                    JobsLine { desk }
                    LongHint { ctx: ctx.clone(), desk, entries, on_new: move |()| command.call(Command::New) }
                    ApprovalCard { desk }
                    QuestionCard { desk }
                    Composer { ctx: ctx.clone(), id: id.clone(), desk, entries, version, on_send: send, on_command: command }
                }
            }
            if let Some(path) = (page.preview)() {
                if is_server(&path) {
                    ServerPane { url: path, desk }
                } else {
                    PreviewPane { ctx: ctx.clone(), id: id.clone(), root, path, desk, on_fix: send }
                }
            }
            Trials { root: project.root.clone(), desk }
            match (page.cover)() {
                Some(Cover::File(path)) => rsx! { FilePane { key: "{path}", root: project.root.clone(), path, desk } },
                Some(Cover::Review(turn, whole)) => rsx! {
                    ReviewPane { ctx: ctx.clone(), turn, all: whole, news: stored() + version, desk, waits: waiting().map(|(t, _)| t), on_ask: ask }
                },
                None => rsx! {},
            }
            CodeSheets { ctx: ctx.clone(), id: id.clone(), desk, on_command: command, on_ask: ask }
        }
    }
}
