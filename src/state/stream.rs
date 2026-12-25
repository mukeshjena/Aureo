//! Runs one model turn across the failover chain and reports progress.

use std::time::Duration;

use super::attempt::{try_route, Try, ENOUGH};
use super::chat_ops::join::{self, without_repeat};
use super::Ctx;
use crate::domain::{Message, MessageKind, Profile};
use crate::failover::{chain::Triggers, crew, race::beside};
use crate::memory::busy;
use crate::online::content::split_pictures;
use crate::providers::client::ClientError;
use crate::providers::effort::{self, catalog};
use crate::providers::errors::ErrorClass;

/// Longest `Retry-After` the app will wait before moving on.
const MAX_RETRY_AFTER_SECS: u64 = 60;
/// Seconds waited when a full model does not say how long: longer each time.
const WAITS: [u64; 3] = [2, 10, 30];

/// Sent to the next model after a mid-reply failure, together with the text received so far.
const CONTINUE_PROMPT: &str = "Your previous reply was cut off. Continue it from exactly where it stopped. Do not repeat anything and do not add an introduction.";

/// Said to a model that thought for too long.
const DECIDE_PROMPT: &str = "You have thought about this long enough. Decide now: give your reply, or take the next step, without going over it all again.";

/// The last part of long thoughts, from the start of a line where there is one.
fn last_thoughts(all: &str, most: usize) -> &str {
    let mut from = all.len().saturating_sub(most);
    while !all.is_char_boundary(from) {
        from += 1;
    }
    let tail = &all[from..];
    let line = tail.find('\n').filter(|_| from > 0);
    line.map_or(tail, |n| tail[n..].trim_start())
}

/// A history entry that exists only for one request.
fn synthetic(kind: MessageKind, content: String) -> Message {
    Message {
        id: String::new(),
        chat_id: String::new(),
        parent_id: None,
        kind,
        content,
        reasoning: String::new(),
        profile_id: None,
        tokens_in: None,
        tokens_out: None,
        interrupted: false,
        truncated: false,
        created_at: 0,
        first_token_ms: None,
        total_ms: None,
    }
}

/// One candidate: a profile and its key.
#[derive(Debug, Clone)]
pub struct Route {
    pub profile: Profile,
    pub api_key: String,
}

/// Output collected during a turn (complete or partial).
#[derive(Debug, Clone, Default)]
pub struct TurnResult {
    pub text: String,
    /// Total request time in milliseconds.
    pub total_ms: u128,
    /// The whole time of a reply that did more than write.
    pub worked_ms: Option<u128>,
    /// Prompt tokens estimated locally for this request.
    pub prompt_tokens_est: u32,
    pub reasoning: String,
    pub usage: Option<(u32, u32)>,
    /// The part of the prompt the service still knew.
    pub cached: u32,
    pub finish: Option<String>,
    pub first_token_ms: Option<u128>,
}

/// Partial output pushed to the UI while streaming.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Partial {
    pub text: String,
    pub reasoning: String,
    pub tokens_estimate: u32,
    pub pause: Pause,
    /// The id of the model it comes from, or that goes on with it; empty when nobody is at work.
    pub by: String,
}

/// Why nothing new is coming.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pause {
    #[default]
    None,
    /// The connection is open but has been silent for a while.
    Silent,
    /// The connection failed and is about to be tried again.
    Retrying,
    /// Too many requests for now; waiting until more are allowed.
    Limited,
    /// No model could answer; all are asked again after a pause.
    AllBusy,
}

/// A switch that happened before the first token.
#[derive(Debug, Clone)]
pub struct Switch {
    pub from: Profile,
    pub to: Profile,
    pub class: ErrorClass,
}

/// A successful turn.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub result: TurnResult,
    pub profile: Profile,
    pub switches: Vec<Switch>,
    pub exhausted: Vec<String>,
}

/// A failed turn keeps whatever text had already arrived.
#[derive(Debug, Clone)]
pub struct Failure {
    pub error: ClientError,
    /// The profile whose request produced `error` (the last one tried).
    pub profile: Option<Profile>,
    pub partial: TurnResult,
    pub switches: Vec<Switch>,
    pub exhausted: Vec<String>,
}

/// Tries on one connection before the next is used, or before giving up on the last one.
const RETRIES: usize = 4;

/// Times one reply is carried on after a cut or the length limit.
const MAX_PARTS: usize = 8;

/// True when the provider stopped the reply because it hit the token limit.
pub fn stopped_by_length(finish: Option<&str>) -> bool {
    finish.is_some_and(|f| matches!(f, "length" | "max_tokens"))
}

/// Seconds until all models are asked again when every one is busy.
const PAUSES: [u64; 6] = [5, 10, 20, 45, 75, 120];

/// Seconds a full model rests when it does not say how long, and the shortest and longest.
const FULL: (u64, u64, u64) = (40, 15, 180);

/// Runs the turn over `routes`. When all of them are only busy for now, it starts over after a
/// pause as often as `triggers` allows. Large work, the patient kind, waits a little for a good
/// model before a much weaker one steps in.
pub async fn run_with_failover(
    ctx: &Ctx,
    mut routes: Vec<Route>,
    path: &[Message],
    system: Option<&str>,
    triggers: Triggers,
    mut on_partial: impl FnMut(Partial),
) -> Result<Outcome, Box<Failure>> {
    let mut exhausted: Vec<String> = Vec::new();
    let first = routes.first().map(|r| r.profile.clone());
    routes.sort_by_key(|r| crew::rests(&r.profile.id));
    // One that rests is passed over without a try; the person is told all the same.
    let over = first.filter(|p| routes.first().is_some_and(|r| r.profile.id != p.id));
    let mut paused = 0;
    for round in 0.. {
        let mut asked = match triggers.patience {
            0 => routes.clone(),
            _ => good_enough(&routes, round),
        };
        let mut some = asked.len() < routes.len();
        if triggers.patience > 0 && round <= crew::ROUNDS {
            // One that has just said it is full would only say it again.
            asked.retain(|r| !crew::rests(&r.profile.id));
            if asked.is_empty() && round < crew::ROUNDS {
                continue;
            }
            some |= asked.len() < routes.len() && !asked.is_empty();
            if asked.is_empty() {
                asked.clone_from(&routes);
            }
        }
        let turn = beside(ctx, asked, some, path, system, triggers, &mut on_partial);
        let mut failure = match turn.await {
            Ok(mut out) => {
                crew::reached(&out.profile.id);
                if let Some(from) = over.filter(|p| p.id != out.profile.id) {
                    let (to, class) = (out.profile.clone(), ErrorClass::Server);
                    out.switches = vec![Switch { from, to, class }];
                }
                out.exhausted.extend(exhausted);
                return Ok(out);
            }
            Err(f) => f,
        };
        exhausted.append(&mut failure.exhausted);
        routes.retain(|r| !exhausted.contains(&r.profile.id));
        let class = failure.error.class();
        if matches!(class, ErrorClass::Other | ErrorClass::Auth) {
            // It would refuse the same again.
            let refused = failure.profile.as_ref().map(|p| p.id.as_str());
            routes.retain(|r| Some(r.profile.id.as_str()) != refused);
        }
        let limited = |c: ErrorClass| matches!(c, ErrorClass::RateLimit | ErrorClass::Server);
        let passes = failure.error.transient()
            || class == ErrorClass::RateLimit
            || failure.switches.iter().any(|s| limited(s.class));
        let nothing = failure.partial.text.trim().is_empty();
        let enough = paused >= triggers.patience || !passes;
        if (enough && !some) || !nothing || routes.is_empty() {
            failure.exhausted = exhausted;
            return Err(failure);
        }
        if !passes {
            // Waiting would not help these; the others are asked at once.
            continue;
        }
        on_partial(Partial {
            pause: Pause::AllBusy,
            ..Partial::default()
        });
        let secs = PAUSES[paused.min(PAUSES.len() - 1)];
        paused += 1;
        tokio::time::sleep(Duration::from_secs(secs)).await;
    }
    unreachable!("the loop above only ends with an answer")
}

/// The models that take part in this round.
fn good_enough(routes: &[Route], round: usize) -> Vec<Route> {
    let skills: Vec<u32> = catalog::current().with(|list| {
        let skill = |r: &Route| list.skill(&r.profile.model_id);
        routes.iter().map(skill).collect()
    });
    let part = crew::takes_part(&skills, round);
    let both = routes.iter().zip(part);
    both.filter(|(_, p)| *p).map(|(r, _)| r.clone()).collect()
}

/// Runs the turn over `routes` in order. Passing trouble is retried, a reply that was cut off is
/// carried on, and lasting trouble switches to the next model with the text so far. `more` when
/// others are left for a later round, so not even the last one is waited for at length.
pub async fn once(
    ctx: &Ctx,
    mut routes: Vec<Route>,
    more: bool,
    path: &[Message],
    system: Option<&str>,
    triggers: Triggers,
    on_partial: &mut impl FnMut(Partial),
) -> Result<Outcome, Box<Failure>> {
    let mut switches = Vec::new();
    let mut exhausted = Vec::new();
    let last = routes.len().saturating_sub(1);
    let ids: Vec<String> = routes.iter().map(|r| r.profile.id.clone()).collect();
    let mut pending: Option<(Profile, ErrorClass)> = None;
    let mut so_far = TurnResult::default();
    let mut parts = 0;
    let mut decide: Option<String> = None;
    for (i, route) in routes.iter_mut().enumerate() {
        if let Some((from, class)) = pending.take() {
            switches.push(Switch {
                from,
                to: route.profile.clone(),
                class,
            });
        }
        let _busy = (!triggers.background).then(|| busy::mark(&route.profile.base_url));
        let mut waited = 0;
        let mut failures = 0;
        loop {
            let mut history: Vec<Message> = path.to_vec();
            if let Some(thoughts) = &decide {
                history.push(synthetic(MessageKind::Assistant, thoughts.clone()));
                history.push(synthetic(MessageKind::User, DECIDE_PROMPT.to_string()));
            }
            if !so_far.text.is_empty() {
                history.push(synthetic(MessageKind::Assistant, so_far.text.clone()));
                history.push(synthetic(MessageKind::User, CONTINUE_PROMPT.to_string()));
            }
            let (before, thought) = (so_far.text.clone(), so_far.reasoning.clone());
            let mut shown = |mut p: Partial| {
                p.by.clone_from(&ids[i]);
                if !before.is_empty() {
                    p.text = format!("{before}{}", without_repeat(&before, &p.text));
                }
                if !thought.is_empty() {
                    p.reasoning.insert_str(0, &thought);
                }
                on_partial(p);
            };
            let guarded = triggers.thoughts
                && decide.is_none()
                && so_far.text.is_empty()
                && !effort::deep(&ctx.cfg.thinking, route.profile.effort.as_deref());
            let most = guarded.then_some(ctx.cfg.thinking.most_letters);
            let turn = Try {
                failures,
                others: i < last,
            };
            let (res, mut out) =
                try_route(ctx, route, &history, system, turn, most, &mut shown).await;
            if out.finish.as_deref() == Some(ENOUGH) {
                decide = Some(format!(
                    "My thoughts so far:\n{}",
                    last_thoughts(&out.reasoning, ctx.cfg.thinking.kept_letters)
                ));
                join::append(&mut so_far, out);
                ctx.quick(&mut route.profile);
                continue;
            }
            if out.text.trim().is_empty() && res.is_err() {
                // Thoughts without an answer are thrown away with the request that failed.
                out.reasoning.clear();
            }
            let length = so_far.text.trim_end().len();
            join::append(&mut so_far, out);
            // Words that were not there before; a part that only repeats is no progress.
            let fresh = so_far.text.trim_end().len() > length;
            let error = match res {
                Ok(()) if so_far.text.trim().is_empty() => {
                    // All the room went into thinking: ask once more for just the answer.
                    if ctx.quick(&mut route.profile) {
                        continue;
                    }
                    ClientError::Empty
                }
                Ok(()) => {
                    let cut = stopped_by_length(so_far.finish.as_deref())
                        && fresh
                        && triggers.resume
                        && parts < MAX_PARTS;
                    if cut {
                        parts += 1;
                        ctx.quick(&mut route.profile);
                        continue;
                    }
                    return Ok(Outcome {
                        result: so_far,
                        profile: route.profile.clone(),
                        switches,
                        exhausted,
                    });
                }
                Err(e) => e,
            };
            // A level this model does not take after all: the next best one is used.
            if let ClientError::Http {
                status, message, ..
            } = &error
            {
                if effort::refused(*status, message) && ctx.without_level(&route.profile) {
                    continue;
                }
                // The same once more in words only.
                let shown = path
                    .iter()
                    .any(|m| !split_pictures(&m.content).1.is_empty());
                if shown && ctx.is_blind(&route.profile, *status, message) {
                    continue;
                }
            }
            if let ClientError::Http {
                class: ErrorClass::RateLimit,
                retry_after,
                ..
            } = &error
            {
                let secs = retry_after
                    .unwrap_or(WAITS[waited.min(WAITS.len() - 1)])
                    .min(MAX_RETRY_AFTER_SECS);
                let worth_it = (i == last && !more) || secs <= triggers.longest_wait;
                if !fresh && waited < triggers.waits && triggers.rate_limit && worth_it {
                    waited += 1;
                    on_partial(Partial {
                        text: so_far.text.clone(),
                        reasoning: so_far.reasoning.clone(),
                        tokens_estimate: 0,
                        pause: Pause::Limited,
                        by: ids[i].clone(),
                    });
                    tokio::time::sleep(Duration::from_secs(secs)).await;
                    continue;
                }
            }
            if fresh {
                failures = 0;
                parts += 1;
            }
            let goes_on = so_far.text.is_empty() || (triggers.resume && parts < MAX_PARTS);
            // With somebody else to answer, silence is not waited out again.
            let others = i < last || more;
            let tries = match matches!(error, ClientError::Timeout) {
                true if others => 1,
                _ if others => 2,
                _ => RETRIES,
            };
            if error.transient() && goes_on && failures + 1 < tries {
                failures += 1;
                on_partial(Partial {
                    text: so_far.text.clone(),
                    reasoning: so_far.reasoning.clone(),
                    tokens_estimate: 0,
                    pause: Pause::Retrying,
                    by: ids[i].clone(),
                });
                tokio::time::sleep(Duration::from_millis(700 * (1 << failures))).await;
                continue;
            }
            if matches!(error.class(), ErrorClass::Server | ErrorClass::Auth) {
                crew::rest(&route.profile.id, crew::UNREACHED);
            }
            if let ClientError::Http {
                class: ErrorClass::RateLimit,
                retry_after,
                ..
            } = &error
            {
                let (usual, least, most) = FULL;
                crew::rest(
                    &route.profile.id,
                    retry_after.unwrap_or(usual).clamp(least, most),
                );
            }
            if error.class() == ErrorClass::Quota {
                exhausted.push(route.profile.id.clone());
            }
            let handed_on = so_far.text.is_empty() || triggers.resume;
            // Trouble of a stand-in, such as its key, is no reason to keep the others from trying.
            let moves_on = i > 0 || triggers.switches_on(error.class());
            if i < last && handed_on && moves_on {
                // The next one starts afresh, and what was said about this one is over.
                on_partial(Partial {
                    text: so_far.text.clone(),
                    reasoning: so_far.reasoning.clone(),
                    by: ids[i + 1].clone(),
                    ..Partial::default()
                });
                pending = Some((route.profile.clone(), error.class()));
                break;
            }
            return Err(Box::new(Failure {
                error,
                profile: Some(route.profile.clone()),
                partial: so_far,
                switches,
                exhausted,
            }));
        }
    }
    Err(Box::new(Failure {
        error: ClientError::Malformed,
        profile: None,
        partial: TurnResult::default(),
        switches,
        exhausted,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_of_long_thoughts_is_kept() {
        assert_eq!(last_thoughts("short", 50), "short");
        let long = format!("{}\nThe port is 8080.", "\u{e9}".repeat(50));
        assert_eq!(last_thoughts(&long, 50), "The port is 8080.");
        assert!(last_thoughts(&"\u{e9}".repeat(50), 49).len() <= 49);
    }
}
