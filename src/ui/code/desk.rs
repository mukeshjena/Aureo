//! What the parts of an open project share: the open preview, the draft, the state of the work.

use dioxus::prelude::*;

use crate::agent::run::Live;
use crate::domain::Profile;
use crate::failover::crew;
use crate::state::session::{Cover, Nav, Sheet, Target};
use crate::state::Ctx;
use crate::storage::repos::code::{Place, Project};
use crate::storage::repos::{profiles, settings};

/// Setting: open the preview when the agent has finished a page. On unless switched off.
pub const KEY_AUTO_PREVIEW: &str = "code.autopreview";

/// One line the previewed page printed.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub level: String,
    pub text: String,
    /// How often it came in a row.
    pub times: u32,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Desk {
    /// The project.
    pub id: Signal<String>,
    /// The conversation of it that is on screen.
    pub talk: Signal<i64>,
    pub page: Nav,
    pub live: Signal<Live>,
    /// Raised to load the preview again.
    pub reload: Signal<u32>,
    /// What the previewed page printed.
    pub lines: Signal<Vec<Line>>,
    /// Raised when project settings changed.
    pub version: Signal<u32>,
    pub draft: Signal<String>,
}

impl Desk {
    pub fn new(page: Nav, at: &Place, live: Live, draft: String) -> Self {
        Self {
            id: Signal::new(at.project.clone()),
            talk: Signal::new(at.session),
            page,
            live: Signal::new(live),
            reload: Signal::new(0),
            lines: Signal::new(Vec::new()),
            version: page.version,
            draft: Signal::new(draft),
        }
    }

    /// The page of the conversation, as notices name it.
    pub fn go(self) -> String {
        let at = self.place();
        Target::Code(at.project, Some(at.session)).to_string()
    }

    /// Adds words to the message box and puts the cursor behind them.
    pub fn add(mut self, words: &str) {
        let all = format!("{}\n{words}", self.draft.peek().trim_end());
        self.draft.set(all.trim_start().to_string());
        crate::ui::focus_box();
    }

    pub fn place(self) -> Place {
        Place::new(&self.id.peek(), *self.talk.peek())
    }

    /// Opens a file over the conversation.
    pub fn open_file(mut self, path: String) {
        self.page.lay_over(Cover::File(path));
    }

    pub fn sheet(mut self, sheet: Sheet) {
        self.page.sheet.set(Some(sheet));
    }

    /// Opens the preview of a page, loading it anew.
    pub fn show(mut self, path: String) {
        self.lines.set(Vec::new());
        self.reload += 1;
        self.page.sheet.set(None);
        self.page.preview.set(Some(path));
    }

    pub fn hide(mut self) {
        if self.page.preview.peek().is_some() {
            self.page.preview.set(None);
        }
    }

    /// Settings of the project were changed.
    pub fn changed(mut self) {
        self.version += 1;
    }
}

/// Enabled models, and the one this project uses: the one that was picked, or that stepped in.
pub fn models(ctx: &Ctx, project: &Project) -> (Vec<Profile>, Option<Profile>) {
    let list: Vec<Profile> = profiles::list(&ctx.db, &ctx.owner_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.enabled)
        .collect();
    let picked = ctx.project_model(project.profile_id.as_ref());
    let now = crew::answering(&project.place().key(), picked.as_deref()).or(picked);
    let active = list
        .iter()
        .find(|p| Some(&p.id) == now.as_ref())
        .or(list.first())
        .cloned();
    (list, active)
}

/// The name a model is shown under.
pub fn model_label(p: &Profile) -> String {
    p.called().to_string()
}

pub fn auto_preview(ctx: &Ctx) -> bool {
    settings::get_bool(
        &ctx.db,
        &ctx.owner_id,
        KEY_AUTO_PREVIEW,
        !cfg!(target_os = "android"),
    )
}

/// "128K" style label.
pub fn short(tokens: u32) -> String {
    if tokens >= 1_000_000 {
        format!("{}M", tokens / 1_000_000)
    } else {
        format!("{}K", tokens / 1000)
    }
}

/// "42 s", "3 min 5 s".
pub fn span_of(secs: u64) -> String {
    if secs < 60 {
        format!("{secs} s")
    } else {
        format!("{} min {} s", secs / 60, secs % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_well() {
        assert_eq!(span_of(42), "42 s");
        assert_eq!(span_of(185), "3 min 5 s");
        assert_eq!(short(196_608), "196K");
    }
}
