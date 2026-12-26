//! Helpers shared by the chat page: persistence of turns, notices, path selection.

use uuid::Uuid;

use crate::config::strings;
use crate::domain::{Chat, Message, MessageKind};
use crate::failover::crew;
use crate::failover::notice::{all_failed_text, switch_text};
use crate::learn::words::told;
use crate::online::content;
use crate::providers::errors::error_text;
use crate::providers::errors::ErrorClass;
use crate::services::context::Budget;
use crate::services::metrics::{estimate_tokens, measure};
use crate::services::profile_cfg;
use crate::state::session::Tool;
use crate::state::stream::{stopped_by_length, Failure, Outcome};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::stats::{self, Observation};
use crate::storage::repos::{messages, profiles, settings, usage};
use crate::ui::chat::message_list::Compacted;

pub const TITLE_MAX_CHARS: usize = 48;

/// Every profile that failed this turn, in the order tried, with the failure class.
fn failed_profiles(f: &Failure) -> Vec<(String, ErrorClass)> {
    let mut list: Vec<(String, ErrorClass)> = f
        .switches
        .iter()
        .map(|s| (s.from.called().to_string(), s.class))
        .collect();
    if let Some(p) = &f.profile {
        list.push((p.called().to_string(), f.error.class()));
    }
    list
}

/// The stored text of a new request: the words, the photo and the tool picked.
pub fn compose(ctx: &Ctx, text: &str, tool: Tool, photos: Vec<String>) -> String {
    let mut body = text.to_string();
    let saved = photos
        .iter()
        .filter_map(|p| content::save_picture(&ctx.platform.data_dir().ok()?, p));
    for id in saved {
        if body.is_empty() {
            body = strings::PHOTO_QUESTION.to_string();
        }
        body = format!("{body}\n{}", content::picture_ref(&id));
    }
    let mark = match tool {
        Tool::Search => content::FIND,
        Tool::Draw => content::DRAW,
        Tool::None => return body,
    };
    body = format!("{body}\n{mark}");
    body
}

/// A new message in a chat.
pub fn new_message(
    chat_id: &str,
    parent: Option<String>,
    kind: MessageKind,
    content: String,
) -> Message {
    Message {
        id: Uuid::new_v4().to_string(),
        chat_id: chat_id.to_string(),
        parent_id: parent,
        kind,
        content,
        reasoning: String::new(),
        profile_id: None,
        tokens_in: None,
        tokens_out: None,
        interrupted: false,
        truncated: false,
        created_at: now_secs(),
        first_token_ms: None,
        total_ms: None,
    }
}

/// Setting: whether a chat was last compacted without being asked to.
pub fn key_auto(chat: &str) -> String {
    format!("chat.compacted_auto.{chat}")
}

/// What the chat's summary covers, and how much smaller it made the context.
pub fn folded(ctx: &Ctx, chat: Option<&Chat>, all: &[Message], cpt: f64) -> Option<Compacted> {
    let chat = chat?;
    let (upto, summary) = (chat.summary_upto.clone()?, chat.summary.clone()?);
    let size = |t: &str| u64::from(estimate_tokens(t, cpt));
    let (mut before, mut after, mut covered) = (0, size(&summary), true);
    for m in visible_path_refs(all, None) {
        let tokens = size(&m.content);
        before += tokens;
        after += if covered { 0 } else { tokens };
        covered &= m.id != upto;
    }
    let auto = settings::get(&ctx.db, &ctx.owner_id, &key_auto(&chat.id));
    Some(Compacted {
        upto,
        auto: auto.ok().flatten().as_deref() == Some("1"),
        from: before,
        to: after,
        summary,
    })
}

/// Context budget for the given profile's provider, or the configured default.
pub fn budget(ctx: &Ctx, profile: Option<&crate::domain::Profile>) -> Budget {
    let lim = &ctx.cfg.limits;
    Budget {
        context_window: profile.map_or(lim.context_default_tokens, |p| {
            crate::agent::context::window_for(ctx, p)
        }),
        reply_reserve: lim.reply_reserve_tokens,
        memory_cap: lim.memory_cap_tokens,
        chars_per_token: ctx.cfg.estimator.chars_per_token,
    }
}

/// Flags quota-exhausted profiles for the configured cooldown.
pub fn mark_exhausted(ctx: &Ctx, ids: &[String]) {
    let until = now_secs() + ctx.cfg.limits.exhausted_cooldown_secs;
    for id in ids {
        let _ = profiles::set_exhausted(&ctx.db, &ctx.owner_id, id, Some(until));
    }
}

/// Stores switch notices, returning the id of the last stored message to chain from.
pub fn store_notices(
    ctx: &Ctx,
    chat_id: &str,
    mut parent: Option<String>,
    switches: &[crate::state::stream::Switch],
    msgs: &mut Vec<Message>,
) -> Option<String> {
    for sw in switches {
        let n = new_message(
            chat_id,
            parent.clone(),
            MessageKind::Notice,
            switch_text(sw.from.called(), sw.to.called(), sw.class),
        );
        let _ = messages::insert(&ctx.db, &ctx.owner_id, &n);
        parent = Some(n.id.clone());
        msgs.push(n);
    }
    parent
}

pub fn finish_ok(
    ctx: &Ctx,
    chat_id: &str,
    parent: Option<String>,
    out: Outcome,
    msgs: &mut Vec<Message>,
) {
    mark_exhausted(ctx, &out.exhausted);
    let parent = store_notices(ctx, chat_id, parent, &out.switches, msgs);
    let r = out.result;
    let cpt = ctx.cfg.estimator.chars_per_token;
    let tokens_out = r
        .usage
        .map(|u| u.1)
        .filter(|n| *n > 0)
        .unwrap_or_else(|| estimate_tokens(&r.text, cpt));
    let tokens_in = r
        .usage
        .map(|u| u.0)
        .filter(|n| *n > 0)
        .unwrap_or(r.prompt_tokens_est);
    let mut m = new_message(chat_id, parent, MessageKind::Assistant, r.text);
    m.reasoning = r.reasoning;
    m.profile_id = Some(out.profile.id.clone());
    m.tokens_in = Some(tokens_in);
    m.tokens_out = Some(tokens_out);
    m.first_token_ms = r.first_token_ms.map(|v| v as u32);
    m.total_ms = Some(r.worked_ms.unwrap_or(r.total_ms) as u32);
    m.truncated = stopped_by_length(r.finish.as_deref());
    let speeds = measure(tokens_in, tokens_out, r.first_token_ms, r.total_ms);
    let obs = Observation {
        prompt_tps: speeds.prompt_tps,
        gen_tps: speeds.gen_tps,
        output_tokens: f64::from(tokens_out),
        chars_per_token: None,
    };
    let _ = stats::record(
        &ctx.db,
        &ctx.owner_id,
        &out.profile.id,
        obs,
        ctx.cfg.estimator.ema_alpha,
    );
    let _ = usage::log(
        &ctx.db,
        &ctx.owner_id,
        &out.profile.id,
        &out.profile.name,
        now_secs(),
        tokens_in,
        tokens_out,
        profile_cfg::store::load(&ctx.db, &ctx.owner_id, &out.profile.id)
            .cost(tokens_in, tokens_out),
    );
    let _ = messages::insert(&ctx.db, &ctx.owner_id, &m);
    msgs.push(m);
}

pub fn finish_err(
    ctx: &Ctx,
    chat_id: &str,
    parent: Option<String>,
    f: Failure,
    msgs: &mut Vec<Message>,
) -> String {
    mark_exhausted(ctx, &f.exhausted);
    let failed = failed_profiles(&f);
    let parent = store_notices(ctx, chat_id, parent, &f.switches, msgs);
    if !f.partial.text.is_empty() {
        let mut m = new_message(chat_id, parent, MessageKind::Assistant, f.partial.text);
        m.reasoning = f.partial.reasoning;
        m.interrupted = true;
        let _ = messages::insert(&ctx.db, &ctx.owner_id, &m);
        msgs.push(m);
    }
    if f.switches.is_empty() {
        error_text(&f.error)
    } else {
        all_failed_text(&failed)
    }
}

/// A new chat with everything up to the message `at`.
pub fn fork(ctx: &Ctx, chat: &str, at: &str) -> Option<String> {
    let all = crate::storage::repos::chats::list(&ctx.db, &ctx.owner_id).ok()?;
    let origin = all.into_iter().find(|c| c.id == chat)?;
    let path = crate::state::versions::load(ctx, chat).1;
    let new = crate::state::branch::branch(ctx, &origin, &path, at)?;
    crate::ui::toast(crate::config::work_strings::FORKED);
    Some(new)
}

/// Keeps what had streamed when the user pressed Stop, marked as interrupted.
pub fn keep_stopped(
    ctx: &Ctx,
    chat_id: &str,
    text: String,
    reasoning: String,
    msgs: &mut Vec<Message>,
) {
    if text.is_empty() {
        return;
    }
    let parent = msgs.last().map(|m| m.id.clone());
    let mut m = new_message(chat_id, parent, MessageKind::Assistant, text);
    m.reasoning = reasoning;
    m.interrupted = true;
    let _ = messages::insert(&ctx.db, &ctx.owner_id, &m);
    msgs.push(m);
}

/// Messages that still count toward the context: everything after the compacted point.
pub fn visible_path_refs<'a>(all: &'a [Message], chat: Option<&Chat>) -> Vec<&'a Message> {
    let start = chat
        .and_then(|c| c.summary_upto.as_deref())
        .and_then(|id| all.iter().position(|m| m.id == id))
        .map_or(0, |i| i + 1);
    all[start..]
        .iter()
        .filter(|m| m.kind != MessageKind::Notice)
        .collect()
}

/// The same as the model gets it, without what was ticked.
pub fn visible_path(all: &[Message], chat: Option<&Chat>) -> Vec<Message> {
    let path = visible_path_refs(all, chat).into_iter().cloned().collect();
    told(path, &std::collections::HashMap::new())
}

/// Known per-million prices by profile id, for the reply footer. Profiles without prices are left out.
pub fn reply_prices(ctx: &Ctx) -> std::collections::HashMap<String, (f64, f64)> {
    crate::storage::repos::profiles::list(&ctx.db, &ctx.owner_id)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| {
            let pr = crate::services::profile_cfg::store::load(&ctx.db, &ctx.owner_id, &p.id)
                .prices()?;
            Some((p.id, pr))
        })
        .collect()
}

/// True when the newest real message is the user's: the app was closed or updated before the
/// reply was saved, so the chat should offer Retry instead of silently waiting.
pub fn dangling_user(msgs: &[Message]) -> bool {
    msgs.iter()
        .rev()
        .find(|m| m.kind != MessageKind::Notice)
        .is_some_and(|m| m.kind == MessageKind::User)
}

/// Text on the model chip.
pub fn chip_label(p: &crate::domain::Profile) -> String {
    p.called().to_string()
}

/// A model was picked in this chat, or for new ones.
pub fn picked_anew(chat: Option<&str>) {
    crew::picked_anew(&[crew::CHATS, chat.unwrap_or(crew::CHATS)]);
}

/// The model a chat is shown with: the one that was picked, or that stepped in for it. A new
/// chat goes by what happened in the others.
pub fn in_use(chat: Option<String>, picked: Option<String>) -> Option<String> {
    let place = chat.as_deref().unwrap_or(crew::CHATS);
    crew::answering(place, picked.as_deref()).or(picked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_stops_are_recognised() {
        assert!(stopped_by_length(Some("length")));
        assert!(stopped_by_length(Some("max_tokens")));
        assert!(!stopped_by_length(Some("stop")));
        assert!(!stopped_by_length(None));
    }
}
