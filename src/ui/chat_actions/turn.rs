//! One reply: whatever the request needs first (search, photo, new picture), then the model.

use std::time::Instant;

use dioxus::prelude::*;

use super::commands::{told, wanted, Order, ROUNDS};
use super::runs::Runs;
use super::search;
use super::{is_temporary, keep_facts, loose, notice};
use crate::agent::context::{skills, window_for};
use crate::agent::dialect::stray;
use crate::agent::eye::{marks as pictures, sight};
use crate::config::{care_strings as text, strings};
use crate::domain::{Chat, Message, MessageKind};
use crate::failover::{chain::Triggers, crew};
use crate::learn;
use crate::memory::{self, Heard};
use crate::online::{content, draw, ran};
use crate::pilot::brain::prompt::TALK;
use crate::services::context::usage_percent;
use crate::services::metrics::{estimate_tokens, eta_remaining_secs};
use crate::services::summarizer::system_prompt;
use crate::state::compact::summarize;
use crate::state::session::Target;
use crate::state::stream::{run_with_failover, Partial, Pause, Route};
use crate::state::{now_secs, versions, Ctx};
use crate::storage::repos::memory::Origin;
use crate::storage::repos::stats::{self};
use crate::storage::repos::{chats, library, marks, messages, settings};
use crate::ui::chat_panels::metrics_bar::Live;
use crate::ui::pages::chat_support::{
    budget, finish_err, finish_ok, key_auto, mark_exhausted, new_message, visible_path,
    visible_path_refs,
};

/// Added to the system prompt while the answer is being read out.
const VOICE_HINT: &str = "You are talking out loud with the user in a live voice conversation. Usually say one to three sentences. Answer first, and ask a short follow-up only when it helps. No code; if the answer needs code or a long list, give the gist and offer to write it out in the chat.";

/// Passages of the person's own files that go with a request.
const OWN_PASSAGES: usize = 5;

/// One request for a reply. It works on its own copy of the chat, so opening another chat or
/// screen changes nothing for it.
pub struct Turn {
    pub runs: Runs,
    pub chat_id: String,
    /// The selected path, ending with the request.
    pub path: Vec<Message>,
    /// Model picked for this chat, or just for this reply.
    pub model: Option<String>,
    /// The voice screen is open, so the answer will be spoken.
    pub spoken: bool,
    /// The sidebar's list counter.
    pub reload: Signal<u32>,
    /// When it was asked for.
    pub since: Instant,
}

/// What the photos show, read by one of the person's own models.
async fn photos_read(
    ctx: &Ctx,
    model: Option<&str>,
    photos: &[String],
    question: &str,
) -> Result<String, String> {
    sight::read_photos(ctx, model, photos, question)
        .await
        .ok_or_else(|| strings::NO_EYES.to_string())
}

/// The messages with the pictures the model looked at.
fn with_pictures(ctx: &Ctx, routes: &[Route], path: &[Message]) -> Vec<Message> {
    let mut sent = path.to_vec();
    if let (Some(first), Ok(dir)) = (routes.first(), ctx.platform.data_dir()) {
        pictures::show(&mut sent, &dir, window_for(ctx, &first.profile));
    }
    sent
}

impl Turn {
    pub fn start(self, ctx: &Ctx) {
        let (runs, chat_id, ctx) = (self.runs, self.chat_id.clone(), ctx.clone());
        // Coming back to this chat shows it up to the request, with the reply below.
        versions::sync(&ctx, &chat_id, &self.path);
        runs.begin(&chat_id, self.work(ctx));
    }

    async fn work(mut self, ctx: Ctx) {
        let temporary = is_temporary(&ctx, &self.chat_id);
        let asked = self.path.last().filter(|m| m.kind == MessageKind::User);
        // "Remember that ..." works at once, whatever becomes of the reply.
        let kept = asked.filter(|_| !temporary).and_then(|m| {
            let words = content::plain(&m.content);
            memory::at_once(&ctx, &self.chat_id, &words, Origin::Chat)
        });
        let ready = self.prepare(&ctx).await;
        self.runs.update(&self.chat_id, |r| r.status = None);
        let done = match ready {
            Ok(Some(start)) => self.answer(&ctx, start, kept.as_ref()).await,
            Ok(None) => Ok(()),
            Err(why) => Err(why),
        };
        let (title, words) = notice(&ctx, &self.chat_id, temporary, &done, self.path.last());
        self.runs.set_error(&self.chat_id, done.err());
        let _ = chats::touch(&ctx.db, &ctx.owner_id, &self.chat_id, now_secs());
        versions::sync(&ctx, &self.chat_id, &self.path);
        self.runs.mark_saved(&self.chat_id);
        crate::platform::notify_done(
            &title,
            &words,
            &Target::Chat(self.chat_id.clone()).to_string(),
        );
        self.reload += 1;
        self.learn(&ctx, kept.unwrap_or_default(), temporary);
    }

    /// Lets the memory look at what was said, in its own time.
    fn learn(&self, ctx: &Ctx, kept: memory::Done, temporary: bool) {
        let replied = self
            .path
            .last()
            .is_some_and(|m| m.kind == MessageKind::Assistant);
        if temporary || !replied {
            return;
        }
        let heard = Heard::chat(&self.chat_id, &self.path, self.model.clone());
        memory::tell(memory::News {
            origin: heard.origin,
            place: heard.place.clone(),
            reply: heard.reply.clone(),
            tally: kept.tally,
        });
        memory::look(ctx, heard);
    }

    /// Does what the newest request asks before the model sees it. `Ok(None)` means the
    /// reply is already complete (a new picture); otherwise the text is how the reply starts.
    async fn prepare(&mut self, ctx: &Ctx) -> Result<Option<String>, String> {
        let last = self.path.last().cloned();
        let Some(m) = last.filter(|m| m.kind == MessageKind::User) else {
            return Ok(Some(String::new()));
        };
        let v = content::view(&m.content);
        let dir = ctx.platform.data_dir().map_err(|e| e.to_string())?;
        let mut body = m.content.clone();
        if !v.seen && !v.images.is_empty() {
            self.say(strings::LOOKING);
            let mut photos = Vec::new();
            for picture in &v.images {
                let data = content::load_picture(&dir, picture);
                photos.push(data.ok_or_else(|| strings::PICTURE_MISSING.to_string())?);
            }
            let seen = photos_read(ctx, self.model.as_deref(), &photos, &v.text).await?;
            body = format!("{body}\n{}", content::seen_block(&seen));
            self.keep_body(ctx, &m.id, &body);
        }
        if v.draw {
            return self.draw(ctx, &body).await.map(|()| None);
        }
        if v.find && v.sources.is_empty() {
            return self.research(ctx, &v.text).await.map(Some);
        }
        Ok(Some(String::new()))
    }

    /// Has a new picture made; it is the whole reply.
    async fn draw(&mut self, ctx: &Ctx, body: &str) -> Result<(), String> {
        self.say(text::DRAWING);
        let begun = Instant::now();
        let words = content::for_model(body).replace("[image]\n", "");
        let (data, by) = draw::make(ctx, self.model.as_deref(), &words).await?;
        let dir = ctx.platform.data_dir().map_err(|e| e.to_string())?;
        let id = content::save_picture(&dir, &data).ok_or(strings::PICTURE_MISSING)?;
        let parent = self.path.last().map(|m| m.id.clone());
        let picture = content::picture_ref(&id);
        let mut m = new_message(&self.chat_id, parent, MessageKind::Assistant, picture);
        m.profile_id = Some(by.id);
        m.total_ms = Some(begun.elapsed().as_millis() as u32);
        messages::insert(&ctx.db, &ctx.owner_id, &m).map_err(|e| e.to_string())?;
        self.path.push(m);
        Ok(())
    }

    fn say(&self, status: &'static str) {
        self.runs.update(&self.chat_id, |r| r.status = Some(status));
    }

    fn keep_body(&mut self, ctx: &Ctx, id: &str, body: &str) {
        let _ = messages::set_content(&ctx.db, &ctx.owner_id, id, body);
        if let Some(m) = self.path.iter_mut().find(|m| m.id == id) {
            m.content = body.to_string();
        }
        self.runs.mark_saved(&self.chat_id);
    }

    fn system(&self, ctx: &Ctx, chat: Option<&Chat>, about: &str) -> Option<String> {
        if is_temporary(ctx, &self.chat_id) {
            // No memory in a temporary chat.
            return system_prompt(&ctx.personal_instructions(), None, &[], None, 0);
        }
        ctx.system_for(chat, about)
    }

    /// Folds older messages into the chat's summary once the context window is nearly full, so
    /// a long chat goes on without forgetting how it started. Trouble here is not fatal: the
    /// oldest messages are then simply left out.
    async fn make_room(&mut self, ctx: &Ctx, chat: &mut Chat, routes: &[Route]) {
        let room = budget(ctx, routes.first().map(|r| &r.profile));
        let seen = visible_path(&self.path, Some(chat));
        if usage_percent(&seen, &room) < ctx.cfg.limits.compact_threshold_pct {
            return;
        }
        let fold = seen
            .len()
            .saturating_sub(ctx.cfg.limits.keep_recent_messages);
        if fold == 0 {
            return;
        }
        self.say(strings::COMPACTING);
        let mut quick = routes.to_vec();
        for r in &mut quick {
            ctx.quick(&mut r.profile);
        }
        let older: Vec<&Message> = seen[..fold].iter().collect();
        if let Ok(s) = summarize(ctx, quick, &older, chat.summary.as_deref()).await {
            let upto = seen[fold - 1].id.clone();
            let _ = chats::set_summary(&ctx.db, &ctx.owner_id, &chat.id, &s.summary, &upto);
            let _ = settings::set(&ctx.db, &ctx.owner_id, &key_auto(&chat.id), "1");
            keep_facts(ctx, &chat.id, &s);
            chat.summary = Some(s.summary);
            chat.summary_upto = Some(upto);
        }
        self.runs.update(&self.chat_id, |r| r.status = None);
    }

    /// Streams the model's reply and stores it, or says why it failed.
    /// `start` is what the reply already holds: the searches the person asked for.
    async fn answer(
        &mut self,
        ctx: &Ctx,
        start: String,
        kept: Option<&memory::Done>,
    ) -> Result<(), String> {
        let spoken = self.spoken;
        let mut chat = chats::list(&ctx.db, &ctx.owner_id)
            .unwrap_or_default()
            .into_iter()
            .find(|c| c.id == self.chat_id);
        // Making something well takes more thought, and a better model, than an answer. One
        // picked just for this reply stays.
        let asked = self.path.iter().rfind(|m| m.kind == MessageKind::User);
        let large = !spoken && asked.is_some_and(|m| skills::is_work(&m.content));
        let usual = chat.as_ref().is_none_or(|c| c.profile_id == self.model);
        let mut routes = ctx.chat_routes(self.model.clone(), large, usual);
        if spoken {
            for r in &mut routes {
                ctx.quick(&mut r.profile);
            }
        }
        if routes.is_empty() {
            return Err(strings::NO_PROFILE_KEY.to_string());
        }
        let stand_in = routes
            .first()
            .and_then(|r| ctx.passed_over(self.model.as_deref(), &r.profile));
        if let Some(why) = stand_in.filter(|w| !self.path.iter().any(|m| m.content == *w)) {
            let parent = self.path.last().map(|m| m.id.clone());
            let note = new_message(&self.chat_id, parent, MessageKind::Notice, why);
            let _ = messages::insert(&ctx.db, &ctx.owner_id, &note);
            self.path.push(note);
            self.runs.mark_saved(&self.chat_id);
        }
        if let Some(c) = chat.as_mut() {
            self.make_room(ctx, c, &routes).await;
        }
        let ticked = marks::of_chat(&ctx.db, &ctx.owner_id, &self.chat_id).unwrap_or_default();
        let path = visible_path_refs(&self.path, chat.as_ref());
        let path = learn::words::told(path.into_iter().cloned().collect(), &ticked);
        let mut parent = path.last().map(|m| m.id.clone());
        let mut path = ran::spread(path, false);
        for m in &mut path {
            m.content = content::for_model(&m.content);
        }
        let last = path.iter().rfind(|m| m.kind == MessageKind::User);
        let asked_words = last.map(|m| m.content.clone()).unwrap_or_default();
        let system = self.system(ctx, chat.as_ref(), &asked_words);
        let mut system = system.unwrap_or_default();
        if !system.is_empty() {
            system.push_str("\n\n");
        }
        if spoken {
            system.push_str(VOICE_HINT);
            system.push_str("\n\n");
            system.push_str(TALK);
        } else {
            system.push_str(&crate::markdown::rich::render_hint());
            system.push_str("\n\n");
            system.push_str(crate::state::chat_ops::prompt::ASK_HINT);
            system.push_str("\n\n");
            system.push_str(&learn::hints::chat(ctx.suggests_next()));
        }
        if let Some(how_far) = learn::words::progress(&self.path, &ticked) {
            system.push_str("\n\n");
            system.push_str(&how_far);
        }
        let terminal = told(ctx).filter(|_| !spoken);
        if let Some(how) = &terminal {
            system.push_str("\n\n");
            system.push_str(how);
        }
        let web = search::told(ctx, spoken);
        if let Some(how) = &web {
            system.push_str("\n\n");
            system.push_str(how);
        }
        if let Some(kept) = kept {
            system.push_str("\n\n");
            system.push_str(&kept.tell);
        }
        let system = Some(system);
        // Know-how goes next to the message that needs it; the instructions stay as they were.
        let last = path.iter_mut().rfind(|m| m.kind == MessageKind::User);
        if let Some(m) = last.filter(|_| !spoken) {
            if let Some(how) = skills::for_chat(ctx, &m.content, terminal.is_some()) {
                m.content.push_str("\n\n");
                m.content.push_str(&how);
            }
        }
        let last = path.iter_mut().rfind(|m| m.kind == MessageKind::User);
        if let Some(m) = last.filter(|_| !is_temporary(ctx, &self.chat_id)) {
            let asked: String = asked_words.chars().take(1_000).collect();
            let found = library::find(&ctx.db, &ctx.owner_id, &asked, OWN_PASSAGES);
            if let Some(own) = library::block(&found.unwrap_or_default()) {
                m.content.push_str("\n\n");
                m.content.push_str(&own);
            }
        }
        if !start.is_empty() {
            let begun = new_message(&self.chat_id, None, MessageKind::Assistant, start.clone());
            path.extend(ran::spread(vec![begun], true));
        }
        let first_id = routes
            .first()
            .map(|r| r.profile.id.clone())
            .unwrap_or_default();
        let known = stats::get(&ctx.db, &ctx.owner_id, &first_id).unwrap_or_default();
        let expected = known
            .expected_out
            .map_or(ctx.cfg.estimator.default_expected_output_tokens, |e| {
                e as u32
            });
        let max_reply = ctx.cfg.limits.reply_reserve_tokens;
        let (started, mut first_seen) = (Instant::now(), None::<Instant>);
        let (runs, chat_id, picked) = (self.runs, self.chat_id.clone(), self.model.clone());
        // What came before in this reply, when it ran commands: words, thoughts, tokens.
        let (mut before, mut thoughts) = (start, String::new());
        let (mut used, mut tries) = ((0, 0), 0);
        let mut reviews = search::Reviews::default();
        for round in 0..=ROUNDS {
            let sent = with_pictures(ctx, &routes, &path);
            let result = run_with_failover(
                ctx,
                routes.clone(),
                &sent,
                system.as_deref(),
                match round > 0 || large {
                    true => Triggers::default().patient(),
                    false => Triggers::default(),
                },
                |mut p: Partial| {
                    crew::answers(&[&chat_id, crew::CHATS], picked.as_deref(), &p.by);
                    p.text = stray::so_far(&p.text).into_owned();
                    p.text.insert_str(0, &reviews.shown(&before));
                    p.reasoning.insert_str(0, &thoughts);
                    let first = *first_seen.get_or_insert_with(Instant::now);
                    let tokens = estimate_tokens(
                        &format!("{}{}", p.text, p.reasoning),
                        ctx.cfg.estimator.chars_per_token,
                    );
                    // Speed is only meaningful after a short warm-up; the first chunk arrives instantly.
                    let since_first = first.elapsed().as_secs_f64();
                    let tps = if since_first >= 1.0 {
                        f64::from(tokens) / since_first
                    } else {
                        0.0
                    };
                    let figures = Live {
                        tokens,
                        tok_per_sec: tps,
                        elapsed_secs: started.elapsed().as_secs(),
                        eta_secs: if tps > 0.0 {
                            eta_remaining_secs(tokens, expected, max_reply, tps)
                        } else {
                            None
                        },
                    };
                    runs.update(&chat_id, |r| {
                        let waits = match p.pause {
                            Pause::None => None,
                            Pause::Silent => Some(strings::STILL_WAITING),
                            Pause::Retrying => Some(strings::RECONNECTING),
                            Pause::Limited => Some(strings::LIMITED),
                            Pause::AllBusy => Some(strings::ALL_BUSY),
                        };
                        if waits.is_some() {
                            r.status = waits;
                            let any = !(p.text.is_empty() && p.reasoning.is_empty());
                            r.partial = any.then_some(p);
                            return;
                        }
                        r.status = None;
                        r.live = Some(figures);
                        r.partial = Some(p);
                    });
                },
            )
            .await;
            match result {
                Ok(mut out) => {
                    loose::tidy(&mut out.result.text);
                    let (id, all) = (&self.chat_id, &mut self.path);
                    parent = loose::moved(ctx, id, parent, &mut out, &mut routes, all);
                    let may = |what: bool| what && round < ROUNDS;
                    let (words, orders) = wanted(
                        &out.result.text,
                        may(terminal.is_some()),
                        may(web.is_some()),
                    );
                    let usage = out.result.usage.unwrap_or_default();
                    used = (used.0 + usage.0, used.1 + usage.1);
                    let tools = may(terminal.is_some() || web.is_some());
                    let (said, fresh) = (&out.result.text, large && round == 0);
                    let lost = orders.is_empty() && loose::is_lost(said, tools, fresh);
                    if lost && tries < loose::TRIES && round < ROUNDS {
                        // The model learns that nothing came of this, instead of the person.
                        tries += 1;
                        mark_exhausted(ctx, &out.exhausted);
                        let (cmd, net) = (terminal.is_some(), web.is_some());
                        path.extend(loose::again(&self.chat_id, &out.result.text, cmd, net));
                        continue;
                    }
                    if lost && loose::is_blank(&out.result.text) {
                        let f = loose::no_end(out, &before);
                        return Err(finish_err(ctx, &self.chat_id, parent, f, &mut self.path));
                    }
                    let by = out.profile.clone();
                    if orders.is_empty() && may(terminal.is_some()) {
                        let end = (out.result.text.as_str(), before.as_str());
                        if let Some(again) = self.review(ctx, &by, end, &mut reviews).await {
                            mark_exhausted(ctx, &out.exhausted);
                            path.extend(again);
                            continue;
                        }
                    }
                    if orders.is_empty() {
                        out.result.text = loose::handed_over(ctx, &out.result.text, &before);
                        before = reviews.calmed(before, &out.result.text);
                        out.result.text.insert_str(0, &before);
                        out.result.worked_ms =
                            ran::has(&before).then(|| self.since.elapsed().as_millis());
                        out.result.reasoning.insert_str(0, &thoughts);
                        out.result.usage = out.result.usage.map(|_| used);
                        finish_ok(ctx, &self.chat_id, parent, out, &mut self.path);
                        return Ok(());
                    }
                    mark_exhausted(ctx, &out.exhausted);
                    if !out.result.reasoning.is_empty() {
                        thoughts.push_str(&out.result.reasoning);
                        thoughts.push_str("\n\n");
                    }
                    before.push_str(&words);
                    let mut asked = words;
                    for order in orders {
                        let so_far = Partial {
                            text: reviews.shown(&before),
                            reasoning: thoughts.clone(),
                            ..Partial::default()
                        };
                        self.runs
                            .update(&self.chat_id, |r| r.partial = Some(so_far));
                        let block = match order {
                            Order::Run(about, line, stays) => {
                                ran::block(&self.command(ctx, (about, line, stays)).await)
                            }
                            Order::Look(query) => self.look(&query, &before).await,
                            Order::See(target, pages) => {
                                let [kept, whole] = self.see(ctx, &by, (&target, &pages)).await;
                                asked.push_str(&ran::block(&whole));
                                before.push_str(&ran::block(&kept));
                                continue;
                            }
                        };
                        before.push_str(&block);
                        asked.push_str(&block);
                    }
                    let so_far = Partial {
                        text: reviews.shown(&before),
                        reasoning: thoughts.clone(),
                        ..Partial::default()
                    };
                    self.runs
                        .update(&self.chat_id, |r| r.partial = Some(so_far));
                    let done = new_message(&self.chat_id, None, MessageKind::Assistant, asked);
                    path.extend(ran::spread(vec![done], true));
                }
                Err(f) => {
                    let mut f = *f;
                    if !before.is_empty() {
                        // What was done stays, though the end is missing.
                        f.partial.text.insert_str(0, &before);
                        f.partial.reasoning.insert_str(0, &thoughts);
                    }
                    return Err(finish_err(ctx, &self.chat_id, parent, f, &mut self.path));
                }
            }
        }
        Ok(())
    }
}
