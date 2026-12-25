//! Deleting a chat with a short time to change one's mind. A chat on its way out is noted in the
//! store, so that it is gone at the next start even when the app is closed in between.

use std::collections::HashMap;
use std::time::Duration;

use dioxus::core::Task;
use dioxus::prelude::*;

use super::words;
use crate::state::Ctx;
use crate::storage::repos::{chats, settings};
use crate::storage::Db;
use crate::ui::chat_actions::runs::Runs;

/// Setting: the chats on their way out, one id a line.
const KEY_LEAVING: &str = "chats.leaving";
/// How long "Undo" is offered.
const GRACE: Duration = Duration::from_millis(4500);

/// The chats that are on their way out.
pub fn waiting(db: &Db, me: &str) -> Vec<String> {
    let kept = settings::get(db, me, KEY_LEAVING).ok().flatten();
    let kept = kept.unwrap_or_default();
    kept.lines().map(String::from).collect()
}

/// Puts a chat on the list of those, or takes it off.
fn note(db: &Db, me: &str, id: &str, leaves: bool) {
    let mut all = waiting(db, me);
    all.retain(|w| w != id);
    if leaves {
        all.push(id.to_string());
    }
    let _ = settings::set(db, me, KEY_LEAVING, &all.join("\n"));
}

/// Deletes what an earlier run of the app left on its way out.
pub fn finish(db: &Db, me: &str) {
    for id in waiting(db, me) {
        if chats::delete(db, me, &id).is_ok() {
            note(db, me, &id, false);
        }
    }
}

/// Kept above the pages, so the time goes on whatever is on screen.
#[derive(Clone, Copy, PartialEq)]
pub struct Leaving {
    clocks: Signal<HashMap<String, Task>>,
    /// The chat that can be brought back now, and whether it was the open one.
    last: Signal<Option<(String, bool)>>,
    /// Raised when one was brought back: its row is drawn anew, the old one fell to dust.
    pub back: Signal<u32>,
    current: Signal<Option<String>>,
    reload: Signal<u32>,
    runs: Runs,
}

impl Leaving {
    /// Creates the state inside the component that outlives every page.
    pub fn new(current: Signal<Option<String>>, reload: Signal<u32>, runs: Runs) -> Self {
        Self {
            clocks: Signal::new(HashMap::new()),
            last: Signal::new(None),
            back: Signal::new(0),
            current,
            reload,
            runs,
        }
    }

    /// Sends a chat away. The caller takes its row off the screen.
    pub fn begin(mut self, ctx: &Ctx, id: &str) {
        if self.runs.is_running(id) {
            self.runs.stop(ctx, id);
        }
        note(&ctx.db, &ctx.owner_id, id, true);
        let open = self.current.peek().as_deref() == Some(id);
        if open {
            self.current.set(None);
        }
        self.last.set(Some((id.to_string(), open)));
        let (ctx, gone) = (ctx.clone(), id.to_string());
        let clock = dioxus::core::spawn_forever(async move {
            tokio::time::sleep(GRACE).await;
            self.end(&ctx, &gone);
        });
        self.clocks.write().insert(id.to_string(), clock);
    }

    fn end(mut self, ctx: &Ctx, id: &str) {
        self.clocks.write().remove(id);
        if self.last.peek().as_ref().is_some_and(|l| l.0 == id) {
            self.last.set(None);
        }
        let (db, me) = (&ctx.db, &ctx.owner_id);
        // Somebody who found and opened it meanwhile wants to keep it.
        if self.current.peek().as_deref() == Some(id) {
            note(db, me, id, false);
            self.back += 1;
            self.reload += 1;
            return;
        }
        self.runs.discard(id);
        if chats::delete(db, me, id).is_ok() {
            note(db, me, id, false);
        }
    }

    fn undo(mut self, ctx: &Ctx) {
        let Some((id, open)) = self.last.take() else {
            return;
        };
        if let Some(clock) = self.clocks.write().remove(&id) {
            clock.cancel();
        }
        note(&ctx.db, &ctx.owner_id, &id, false);
        if open && self.current.peek().is_none() {
            self.current.set(Some(id));
        }
        self.back += 1;
        self.reload += 1;
    }
}

/// "Chat deleted", with the way back.
#[component]
pub fn UndoBar(ctx: Ctx) -> Element {
    let leaving = use_context::<Leaving>();
    let Some((id, _)) = (leaving.last)() else {
        return rsx! {};
    };
    rsx! {
        // One of a list, so the next one comes in anew.
        for id in [id] {
            div { key: "{id}", class: "undo-bar", role: "status",
                span { "{words::CHAT_DELETED}" }
                button { onclick: { let ctx = ctx.clone(); move |_| leaving.undo(&ctx) }, "{words::UNDO}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::config::{presets::PresetCatalog, AppConfig};
    use crate::domain::Chat;
    use crate::storage::repos::owners;

    /// A store with the chats c1, c2 and c3 of owner "a".
    fn three() -> Db {
        let db = Db::open_in_memory().expect("db");
        owners::create(&db, "a", "h", 1).expect("owner");
        for id in ["c1", "c2", "c3"] {
            let chat = Chat {
                id: id.into(),
                title: "t".into(),
                pinned: false,
                profile_id: None,
                summary: None,
                summary_upto: None,
                instructions: None,
                origin_chat_id: None,
                created_at: 1,
                updated_at: 1,
            };
            chats::insert(&db, "a", &chat).expect("insert");
        }
        db
    }

    #[test]
    fn a_deleted_chat_can_be_brought_back_until_its_time_is_over() {
        let ctx = Ctx {
            cfg: Arc::new(AppConfig::load().expect("config")),
            presets: Arc::new(PresetCatalog::load(None).expect("presets")),
            db: three(),
            owner_id: "a".into(),
            platform: Arc::from(crate::platform::current()),
        };
        let count = || chats::list(&ctx.db, "a").expect("list").len();
        let away = || waiting(&ctx.db, "a");
        let dom = VirtualDom::new(|| rsx! {});
        dom.in_scope(ScopeId::ROOT, || {
            let mut current = Signal::new(Some("c1".to_string()));
            let leaving = Leaving::new(current, Signal::new(0), Runs::new());
            leaving.begin(&ctx, "c1");
            assert_eq!((current.cloned(), away()), (None, vec!["c1".to_string()]));
            leaving.undo(&ctx);
            assert_eq!(current.cloned().as_deref(), Some("c1"));
            assert!(away().is_empty() && leaving.clocks.peek().is_empty());
            // Only the last one is offered; the time of the other goes on.
            leaving.begin(&ctx, "c2");
            leaving.begin(&ctx, "c3");
            leaving.undo(&ctx);
            leaving.undo(&ctx);
            assert_eq!(away(), ["c2"]);
            assert_eq!(count(), 3);
            leaving.end(&ctx, "c2");
            assert!(away().is_empty() && count() == 2);
            // Found by a search and opened meanwhile, it stays.
            leaving.begin(&ctx, "c3");
            current.set(Some("c3".into()));
            leaving.end(&ctx, "c3");
            assert!(away().is_empty() && count() == 2);
        });
    }

    #[test]
    fn a_chat_on_its_way_out_is_gone_at_the_next_start() {
        let db = three();
        note(&db, "a", "c1", true);
        note(&db, "a", "c2", true);
        note(&db, "a", "c1", true);
        assert_eq!(waiting(&db, "a"), ["c2", "c1"]);
        // Until then nothing is lost, and one of them is brought back.
        assert_eq!(chats::list(&db, "a").expect("list").len(), 3);
        note(&db, "a", "c2", false);
        finish(&db, "a");
        let left = chats::list(&db, "a").expect("list");
        let mut left: Vec<_> = left.into_iter().map(|c| c.id).collect();
        left.sort();
        assert_eq!(left, ["c2", "c3"]);
        assert!(waiting(&db, "a").is_empty());
        finish(&db, "a");
        assert_eq!(chats::list(&db, "a").expect("list").len(), 2);
    }
}
