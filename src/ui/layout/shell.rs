//! Shell: sidebar plus main area, with phone-first view switching.

use dioxus::prelude::*;

use crate::storage::repos::{chats, code};
use crate::ui::code::{projects::shelf::AllProjects, sheets::talks::gone::SessionUndo, CodePage};

use super::chat_list::leaving::{finish, Leaving, UndoBar};
use super::sidebar::Sidebar;
use crate::config::strings;
use crate::markdown::code_block::RunLine;
use crate::state::session::outside::Outside;
use crate::state::session::taps::{self, Wish};
use crate::state::session::{Nav, Page, ProfileStore, Target};
use crate::state::Ctx;
use crate::storage::repos::settings as stored;
use crate::ui::chat_actions::runs::Runs;
use crate::ui::chat_head::brought::arrive;
use crate::ui::connections::ConnectionsPage;
use crate::ui::library::ArchivedPage;
use crate::ui::market::MarketPage;
use crate::ui::pages::chat_page::ChatPage;
use crate::ui::pages::memory_page::MemoryPage;
use crate::ui::pages::more_page::MorePage;
use crate::ui::pages::usage_page::UsagePage;
use crate::ui::search::SearchPage;
use crate::ui::settings::appearance::{accent_color, AppearancePage, KEY_ACCENT, KEY_THEME};
use crate::ui::settings::{
    about::AboutPage, add_provider::AddProviderPage, behaviour::BehaviourPage,
    data_controls::DataControlsPage, instructions::InstructionsPage, profile_page::ProfilePage,
    provider_models::ProviderModelsPage, providers_page::ProvidersPage, SettingsPage,
};
use crate::ui::sheets::ChatSheets;
use crate::ui::terminal::keys::Held;
use crate::ui::terminal::{type_line, TerminalPage};

/// Which full-width view a phone shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PhoneView {
    List,
    Chat,
}

/// Registers one Back-button listener: the WebView history carries one entry while a drawer or
/// sub-page is open, and Back pops the in-app history instead of leaving the app. Android's own
/// Back asks `aureoBack()` instead: its WebView skips history entries made without a touch, so a
/// second Back in a row would leave the app. A small menu that is open always closes first.
fn use_back_button(mut view: Signal<PhoneView>, mut nav: Nav, mut current: Signal<Option<String>>) {
    let mut pushed = use_signal(|| false);
    let mut leaving = use_signal(|| false);
    use_hook(|| {
        spawn(async move {
            let mut ev = document::eval(
                "window.addEventListener('popstate', () => dioxus.send(1));
var shut = () => { var all = document.querySelectorAll('.pop-scrim, .backdrop'); var top = all[all.length - 1]; if (top) top.click(); return !!top; };
window.aureoBack = () => { if (shut()) return true; if (!window.aureoDeep) return false; dioxus.send(0); return true; };
window.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !e.defaultPrevented && !shut()) dioxus.send(2);
  var k = (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey ? 'nkf'.indexOf(e.key) : -1;
  if (k >= 0 && !(e.target.closest && e.target.closest('.term-box'))) { e.preventDefault(); dioxus.send(3 + k); } });
await new Promise(() => {});",
            );
            while let Ok(what) = ev.recv::<i32>().await {
                if what == 2 {
                    // Escape closes what lies on top, but never leaves a page.
                    if !nav.close_top() && view() == PhoneView::List {
                        view.set(PhoneView::Chat);
                    }
                    continue;
                }
                match what {
                    // Ctrl+N, Ctrl+K and Ctrl+F.
                    3 => {
                        current.set(None);
                        nav.set(Page::Chat);
                        continue;
                    }
                    4 => {
                        nav.set(Page::Search);
                        continue;
                    }
                    5 => {
                        let talk = match nav.get() {
                            Page::Chat => current.peek().is_some(),
                            Page::Code => nav.project.peek().is_some(),
                            _ => false,
                        };
                        nav.finding.set(talk);
                        continue;
                    }
                    _ => {}
                }
                pushed.set(false);
                // The app's own step back has landed; nobody pressed Back.
                if leaving.cloned() {
                    leaving.set(false);
                    continue;
                }
                if nav.close_top() {
                    continue;
                }
                if view() == PhoneView::List {
                    view.set(PhoneView::Chat);
                } else if nav.get() != Page::Chat {
                    nav.back();
                }
            }
        });
    });
    use_effect(move || {
        let deep = view() == PhoneView::List
            || nav.get() != Page::Chat
            || (nav.popover)()
            || (nav.finding)()
            || (nav.preview)().is_some()
            || (nav.cover)().is_some()
            || (nav.sheet)().is_some();
        if cfg!(target_os = "android") {
            document::eval(&format!("window.aureoDeep = {deep};"));
            return;
        }
        if deep && !pushed() {
            pushed.set(true);
            document::eval("history.pushState({}, '')");
        } else if !deep && pushed() && !leaving() {
            // Its answer comes a moment later; until then nothing new is pushed.
            leaving.set(true);
            document::eval("history.back()");
        }
    });
}

/// Opens the page of a tapped notification and does what was asked from outside the app, both
/// when that started the app and while it runs.
fn use_notices(
    ctx: &Ctx,
    mut view: Signal<PhoneView>,
    mut nav: Nav,
    mut current: Signal<Option<String>>,
) {
    let ctx = ctx.clone();
    use_hook(|| {
        spawn(async move {
            // In debug builds the event may carry the target itself, which is how tests ask.
            let mut ev = document::eval(
                "window.addEventListener('aureogo', (e) => dioxus.send(String(e.detail || '')));
dioxus.send('');
await new Promise(() => {});",
            );
            while let Ok(told) = ev.recv::<String>().await {
                let asked = crate::platform::outside().or_else(|| {
                    (cfg!(debug_assertions) && told.starts_with('{')).then(|| told.clone())
                });
                let go = crate::platform::opened_for()
                    .or_else(|| cfg!(debug_assertions).then_some(told));
                if let Some(asked) = asked.as_deref().and_then(Outside::parse) {
                    view.set(PhoneView::Chat);
                    arrive(asked, nav, current);
                    continue;
                }
                let Some(target) = go.as_deref().and_then(Target::parse) else {
                    continue;
                };
                // Any app can ask for a page, and what a notification is about may be gone by now.
                let there = match &target {
                    Target::Chat(id) => chats::list(&ctx.db, &ctx.owner_id)
                        .is_ok_and(|all| all.iter().any(|c| c.id == *id)),
                    Target::Code(id, _) => code::get(&ctx.db, &ctx.owner_id, id).is_some(),
                    _ => true,
                };
                if !there || !nav.clear() {
                    continue;
                }
                view.set(PhoneView::Chat);
                match target {
                    Target::Chat(id) => {
                        current.set(Some(id));
                        nav.set(Page::Chat);
                    }
                    Target::Code(id, session) => {
                        if let Some(session) = session {
                            let _ = code::open(&ctx.db, &ctx.owner_id, &id, session);
                        }
                        nav.cover.set(None);
                        nav.preview.set(None);
                        nav.version += 1;
                        nav.project.set(Some(id));
                        nav.set(Page::Code);
                    }
                    Target::Terminal => nav.set(Page::Terminal),
                    Target::Pilot => nav.set(Page::Pilot),
                    Target::Page(_, page) => {
                        // The list of projects, not the one that was open last.
                        if page == Page::Code {
                            nav.project.set(None);
                        }
                        nav.set(page);
                    }
                }
            }
        });
    });
}

/// What was asked of a chat on its notification: Stop, or an answer to it.
fn use_wishes(ctx: &Ctx, runs: Runs, page: Nav, current: Signal<Option<String>>) {
    let ctx = ctx.clone();
    use_hook(|| {
        let (mut nav, mut current) = (page, current);
        spawn(async move {
            let mut news = taps::news();
            loop {
                for wish in taps::take() {
                    match wish {
                        Wish::Stop(id) => runs.stop(&ctx, &id),
                        // The page of a chat asks for its answer once it is there.
                        Wish::Answer(id) => {
                            nav.set(Page::Chat);
                            current.set(None);
                            current.set(Some(id.clone()));
                            runs.mark_saved(&id);
                        }
                    }
                }
                if news.changed().await.is_err() {
                    break;
                }
            }
        });
    });
}

/// Top-level layout. On phones the sidebar is a drawer over the chat.
#[component]
pub fn Shell(ctx: Ctx, profile: ProfileStore) -> Element {
    let mut view = use_signal(|| PhoneView::Chat);
    let current = use_signal(|| None::<String>);
    let reload = use_signal(|| 0u32);
    let page = use_hook(Nav::new);
    let runs = use_context_provider(Runs::new);
    use_context_provider(|| Leaving::new(current, reload, runs));
    use_hook(|| {
        // Before anything opens a project.
        finish(&ctx.db, &ctx.owner_id);
        let _ = code::drop_aside(&ctx.db, &ctx.owner_id, None);
    });
    use_context_provider(|| Held(Signal::new(String::new())));
    crate::ui::chat::under::learned::use_news(page);
    use_context_provider(|| crate::ui::chat::under::files::ChatFolder(ctx.clone()));
    use_back_button(view, page, current);
    let mut nav = page;
    use_context_provider(move || {
        RunLine(Callback::new(move |line: String| {
            nav.set(Page::Terminal);
            type_line(nav, &line);
        }))
    });
    use_notices(&ctx, view, page, current);
    use_wishes(&ctx, runs, page, current);
    crate::ui::use_later_lines();
    use_hook(|| crate::pilot::start(&ctx));
    use_hook(|| {
        // Both have time until the first screen stands.
        let (ctx, ask) = (ctx.clone(), ctx.clone());
        spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(8)).await;
            let _ = tokio::task::spawn_blocking(move || crate::services::backup::auto::look(&ctx))
                .await;
            crate::services::news::look(&ask, false).await;
        });
    });
    use_hook(|| {
        crate::online::web::engine::plan::apply(&ctx);
        crate::online::photos::apply(&ctx);
    });
    let theme = use_signal({
        let c = ctx.clone();
        move || {
            stored::get(&c.db, &c.owner_id, KEY_THEME)
                .ok()
                .flatten()
                .unwrap_or_else(|| "system".into())
        }
    });
    let accent = use_signal({
        let c = ctx.clone();
        move || {
            stored::get(&c.db, &c.owner_id, KEY_ACCENT)
                .ok()
                .flatten()
                .unwrap_or_else(|| "blue".into())
        }
    });
    use_effect(move || {
        let (t, a) = (theme(), accent_color(&accent()));
        let mut shade = document::eval(&format!("const r=document.documentElement; r.dataset.theme='{t}'; r.style.setProperty('--accent','{a}'); dioxus.send('{t}'==='dark'||('{t}'!=='light'&&matchMedia('(prefers-color-scheme: dark)').matches));"));
        spawn(async move {
            if let Ok(dark) = shade.recv::<bool>().await {
                crate::platform::system_bars(dark);
            }
        });
    });
    let class = match view() {
        PhoneView::List => "shell drawer-open",
        PhoneView::Chat => "shell",
    };
    rsx! {
        div { class, role: "application", "aria-label": strings::APP_NAME,
            Sidebar { ctx: ctx.clone(), view, current, reload, page }
            div { class: "scrim", onclick: move |_| view.set(PhoneView::Chat) }
            ChatSheets { ctx: ctx.clone(), page, current, reload }
            match page.get() {
                Page::Chat => rsx! { ChatPage { ctx: ctx.clone(), view, current, reload, page } },
                Page::Settings => rsx! { SettingsPage { ctx: ctx.clone(), page, profile } },
                Page::Profile => rsx! { ProfilePage { ctx: ctx.clone(), page, profile } },
                Page::Providers => rsx! { ProvidersPage { ctx: ctx.clone(), page } },
                Page::ProviderModels => rsx! { ProviderModelsPage { ctx: ctx.clone(), page } },
                Page::AddProvider => rsx! { AddProviderPage { ctx: ctx.clone(), page } },
                Page::Behaviour => rsx! { BehaviourPage { ctx: ctx.clone(), page } },
                Page::WebSearch => rsx! { crate::ui::settings::web_search::WebSearchPage { ctx: ctx.clone(), page } },
                Page::Instructions => rsx! { InstructionsPage { ctx: ctx.clone(), page } },
                Page::Memory => rsx! { MemoryPage { ctx: ctx.clone(), page } },
                Page::Usage => rsx! { UsagePage { ctx: ctx.clone(), page } },
                Page::Appearance => rsx! { AppearancePage { ctx: ctx.clone(), page, theme, accent } },
                Page::DataControls => rsx! { DataControlsPage { ctx: ctx.clone(), page, profile, current, reload } },
                Page::Search => rsx! { SearchPage { ctx: ctx.clone(), page, current, view } },
                Page::About => rsx! { AboutPage { ctx: ctx.clone(), page } },
                Page::More => rsx! { MorePage { ctx: ctx.clone(), view, current, page } },
                Page::Code => rsx! { CodePage { ctx: ctx.clone(), view, page } },
                Page::Projects => rsx! { AllProjects { ctx: ctx.clone(), page } },
                Page::Source => rsx! { crate::ui::source::SourcePage { ctx: ctx.clone(), view, page } },
                Page::Pilot => rsx! { crate::ui::pilot::PilotPage { ctx: ctx.clone(), view, page } },
                Page::Permissions => rsx! { crate::ui::settings::permissions::PermissionsPage { page } },
                Page::Routines => rsx! { crate::ui::pilot::RoutinesPage { ctx: ctx.clone(), page } },
                Page::Review => rsx! { crate::ui::learn::review::ReviewPage { ctx: ctx.clone(), page } },
                Page::Terminal => rsx! { TerminalPage { ctx: ctx.clone(), view, page } },
                Page::Market => rsx! { MarketPage { ctx: ctx.clone(), page } },
                Page::Connections => rsx! { ConnectionsPage { ctx: ctx.clone(), page } },
                Page::Archived => rsx! { ArchivedPage { ctx: ctx.clone(), page, current, reload, view } },
            }
            UndoBar { ctx: ctx.clone() }
            SessionUndo { ctx: ctx.clone(), page }
            crate::ui::chat::under::viewer::Viewer {}
        }
    }
}
