//! News from outside of the page: the app came back to the front, somebody signed in, or the
//! terminal and the coding agent did something.

use std::path::Path;
use std::time::Duration;

use dioxus::prelude::*;

use crate::git::hub::account::token;
use crate::git::hub::who;
use crate::git::more::pulse;
use crate::state::Ctx;
use crate::terminal::{session, RUNTIME};

/// Raised when the person comes back to the app.
pub static BACK: GlobalSignal<u32> = Signal::global(|| 0);
/// Raised when the GitHub sign-in is another one.
pub static SIGNED: GlobalSignal<u32> = Signal::global(|| 0);

/// How often the terminal's sign-in is compared while it is on screen.
const COMPARED: Duration = Duration::from_secs(4);

/// Follows the app's way to the front. Phones tell by what is visible, computers by the focus;
/// one return is told once.
pub fn use_returns() {
    use_hook(|| {
        spawn(async {
            let mut ev = document::eval(
                "let away = false, last = 0;
const gone = () => { away = true; };
const back = () => { const now = Date.now(); if (!away || document.hidden || now - last < 1000) return; away = false; last = now; dioxus.send(1); };
document.addEventListener('visibilitychange', () => document.hidden ? gone() : back());
window.addEventListener('blur', () => setTimeout(() => { if (!document.hasFocus()) gone(); }, 0));
window.addEventListener('focus', back);
await new Promise(() => {});",
            );
            while ev.recv::<i32>().await.is_ok() {
                *BACK.write() += 1;
            }
        });
    });
}

/// Gives git the author of the sign-in, wherever the next commit is made.
pub fn settle(ctx: &Ctx) {
    let ctx = ctx.clone();
    RUNTIME.spawn(async move { who::settle(&ctx).await });
}

/// Keeps the app and the terminal on one sign-in while the terminal is on screen, so that a
/// commit made right after `gh auth login` has its author.
pub fn use_shared_sign_in(ctx: &Ctx) {
    let (first, last) = (ctx.clone(), ctx.clone());
    use_hook(move || settle(&first));
    use_drop(move || settle(&last));
    let ctx = ctx.clone();
    use_future(move || {
        let ctx = ctx.clone();
        async move {
            let mut was = None::<String>;
            loop {
                let c = ctx.clone();
                let Ok(now) = RUNTIME.spawn_blocking(move || token(&c)).await else {
                    return;
                };
                if was.as_ref().is_some_and(|w| *w != now) {
                    *SIGNED.write() += 1;
                    settle(&ctx);
                }
                was = Some(now);
                tokio::time::sleep(COMPARED).await;
            }
        }
    });
}

/// How much all terminals have printed; it stands still when their commands are done.
pub fn printed() -> u64 {
    let all = session::rows().into_iter();
    all.filter_map(|r| session::get(r.id))
        .map(|s| *s.news().borrow() + u64::from(s.alive()))
        .sum()
}

/// What tells that a repository may look different, without starting git.
pub fn signs(dir: &Path) -> (u64, u64) {
    (pulse(dir), printed())
}

/// Whether it is time to read again: git's own files changed, or terminals fell silent after
/// printing. One that never falls silent, such as a server's, is not waited for.
pub fn due(seen: (u64, u64), before: (u64, u64), now: (u64, u64)) -> bool {
    now.0 != seen.0 || (now.1 != seen.1 && now.1 == before.1)
}

#[cfg(test)]
mod tests {
    use super::due;

    #[test]
    fn a_page_reads_again_when_something_is_done() {
        assert!(!due((1, 5), (1, 5), (1, 5)));
        assert!(due((1, 5), (1, 5), (2, 5)));
        // Still printing, then silent.
        assert!(!due((1, 5), (1, 5), (1, 9)));
        assert!(due((1, 5), (1, 9), (1, 9)));
        assert!(!due((1, 5), (1, 9), (1, 12)));
    }
}
