//! Tries a finished page unseen when the agent asks for it, and says what went wrong.

use dioxus::prelude::*;

use crate::agent::preview;
use crate::agent::run::{self, Verdict};
use crate::agent::workspace::Workspace;
use crate::ui::code::desk::Desk;

const TRIAL_JS: &str = include_str!("../../../../assets/trial.js");

/// Opens `page` in a frame nobody sees. Its storage starts empty and is thrown away.
async fn attempt(root: String, page: String) -> Verdict {
    let build = move || preview::build(&Workspace::open(&root), &page, "{}");
    let html = match tokio::task::spawn_blocking(build).await {
        Ok(Ok(html)) => html,
        Ok(Err(e)) => {
            return Verdict {
                faults: vec![e],
                pressed: 0,
            }
        }
        Err(_) => return Verdict::default(),
    };
    let mut ev = document::eval(TRIAL_JS);
    if ev.send(html).is_err() {
        return Verdict::default();
    }
    match ev.recv::<(Vec<String>, u32)>().await {
        Ok((faults, pressed)) => Verdict { faults, pressed },
        Err(_) => Verdict::default(),
    }
}

#[component]
pub fn Trials(root: String, desk: Desk) -> Element {
    let asked = use_memo(move || desk.live.read().trial.clone());
    use_effect(move || {
        let Some(trial) = asked() else { return };
        let (at, root) = (desk.place(), root.clone());
        spawn(async move {
            let verdict = attempt(root, trial.page).await;
            run::tried(&at, verdict);
        });
    });
    rsx! {}
}
