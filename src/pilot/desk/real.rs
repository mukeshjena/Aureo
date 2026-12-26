//! The app's own search, projects and agent.

use std::time::Duration;

use serde_json::Value;

use super::{Desk, Ending, How, Project};
use crate::agent::protocol::ask::plain;
use crate::agent::run::{self, Decision};
use crate::config::pilot_strings as text;
use crate::domain::chat::title_from_text;
use crate::domain::{Chat, MessageKind};
use crate::made::{self, Deed};
use crate::online::web::{self, Look};
use crate::state::session::errand;
use crate::state::{now_secs, Ctx};
use crate::storage::repos::code::{self, Kind, Place};
use crate::storage::repos::{chats, messages};
use crate::ui::code::projects::create;
use crate::ui::pages::chat_support::{new_message, TITLE_MAX_CHARS};

/// A search that takes longer counts as one that found nothing.
const PATIENCE: Duration = Duration::from_secs(25);

pub struct Office {
    ctx: Ctx,
}

impl Office {
    pub fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }

    fn project(&self, id: &str) -> Option<code::Project> {
        code::get(&self.ctx.db, &self.ctx.owner_id, id)
    }

    fn named(&self, id: &str) -> Result<Project, String> {
        let p = self.project(id).ok_or(text::NO_PROJECT)?;
        Ok(Project {
            id: p.id,
            name: p.name,
        })
    }
}

/// How the closing entry says the work ended.
fn how(end: &str) -> How {
    match end {
        "stopped" => How::Stopped,
        "paused" => How::Paused,
        "failed" => How::Failed,
        _ => How::Done,
    }
}

/// The agent's reply without its tags, which are not for people.
fn words(reply: &str) -> String {
    let (reply, _) = made::take(&plain(reply));
    let mut out = String::new();
    let mut tag = false;
    for line in reply.lines() {
        let opens = line.trim_start().starts_with("<aureo:");
        tag |= opens;
        if !tag {
            out.push_str(line);
            out.push('\n');
        }
        if line.contains("</aureo:") || opens && line.trim_end().ends_with("/>") {
            tag = false;
        }
    }
    out.trim().to_string()
}

impl Desk for Office {
    fn find(&self, what: &str) -> Look {
        let nothing = || Look {
            query: what.to_string(),
            ..Look::default()
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        let Ok(runtime) = runtime else {
            return nothing();
        };
        runtime.block_on(async {
            let look = web::look(what, 0, |_| {});
            tokio::time::timeout(PATIENCE, look)
                .await
                .unwrap_or_else(|_| nothing())
        })
    }

    fn projects(&self) -> Vec<Project> {
        let all = code::list(&self.ctx.db, &self.ctx.owner_id).unwrap_or_default();
        let used = |id: &str| code::has_entries(&self.ctx.db, &self.ctx.owner_id, id);
        create::listed(all, used)
            .into_iter()
            .map(|p| Project {
                id: p.id,
                name: p.name,
            })
            .collect()
    }

    fn new_project(&self, name: &str) -> Result<Project, String> {
        let folder = create::folder_name(name);
        if folder.is_empty() {
            return Err(text::NO_NAME.into());
        }
        let home = create::home(&self.ctx);
        let id = create::create(&self.ctx, &home.to_string_lossy(), &folder, true)?;
        self.named(&id)
    }

    fn shelf(&self) -> Result<Project, String> {
        self.named(&create::workspace(&self.ctx)?)
    }

    fn fresh(&self, project: &str) -> Result<Place, String> {
        // The conversation the person has open stays open; this one is a new one beside it.
        let next = code::fresh(&self.ctx.db, project).map_err(|e| e.to_string())?;
        Ok(Place::new(project, next))
    }

    fn send(&self, at: &Place, words: &str) {
        run::send_to(&self.ctx, at, words);
    }

    fn state(&self, at: &Place) -> Option<run::Live> {
        run::state(at)
    }

    fn ending(&self, at: &Place) -> Ending {
        let all = code::entries(&self.ctx.db, &self.ctx.owner_id, at).unwrap_or_default();
        // Only what came after the newest request.
        let from = all.iter().rposition(|e| e.kind == Kind::User).unwrap_or(0);
        let last = |kind: Kind| all[from.min(all.len())..].iter().rfind(|e| e.kind == kind);
        let meta: Value = last(Kind::Done)
            .and_then(|e| serde_json::from_str(&e.meta).ok())
            .unwrap_or_default();
        let said = last(Kind::Assistant).map(|e| words(&e.content));
        let how = match meta["end"].as_str() {
            Some(end) => how(end),
            // A short answer leaves no closing entry, and neither does a model without a key.
            None if said.as_deref().unwrap_or_default().is_empty() => How::Failed,
            None => How::Done,
        };
        Ending {
            how,
            said: said.unwrap_or_default(),
            made: meta["made"][0].as_str().map(str::to_string),
        }
    }

    fn decide(&self, at: &Place, decision: Decision) {
        run::answer(at, decision);
    }

    fn reply(&self, at: &Place, number: u64, words: &str) {
        run::reply(at, number, Some(words.to_string()));
    }

    fn stop(&self, at: &Place) {
        run::stop(at);
        // Whoever stops the work means its builds and servers too.
        crate::agent::jobs::stop_all(at, true);
    }

    fn show(&self, at: &Place, file: &str) -> bool {
        let root = self
            .project(&at.project)
            .and_then(|p| made::folder(&p.root));
        root.is_some_and(|r| made::act(&r, file, Deed::Open).is_ok())
    }

    fn chat(&self, question: &str) -> Result<String, String> {
        let (c, now) = (&self.ctx, now_secs());
        let chat = Chat {
            id: uuid::Uuid::new_v4().to_string(),
            title: title_from_text(question, TITLE_MAX_CHARS),
            pinned: false,
            profile_id: None,
            summary: None,
            summary_upto: None,
            instructions: None,
            origin_chat_id: None,
            created_at: now,
            updated_at: now,
        };
        chats::insert(&c.db, &c.owner_id, &chat).map_err(|e| e.to_string())?;
        let first = new_message(&chat.id, None, MessageKind::User, question.to_string());
        messages::insert(&c.db, &c.owner_id, &first).map_err(|e| e.to_string())?;
        errand::add(&chat.id);
        Ok(chat.id)
    }
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn tags_are_left_out_of_the_closing_words() {
        let reply = "The app is ready.\n<aureo:write path=\"a.html\">\n<p>x</p>\n</aureo:write>\nOpen a.html.\n<aureo:read path=\"b\"/>";
        assert_eq!(words(reply), "The app is ready.\nOpen a.html.");
    }
}
