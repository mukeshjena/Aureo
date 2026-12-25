//! One request to one model: what is sent, and what is collected while it answers.

use std::time::{Duration, Instant};

use tokio::sync::mpsc::channel;

use super::stream::{Partial, Pause, Route, TurnResult};
use super::Ctx;
use crate::domain::{Message, MessageKind};
use crate::online::content::split_pictures;
use crate::online::web::engine::reader::outside;
use crate::providers::client::{stream_chat, ClientError, StreamRequest, WireMessage};
use crate::providers::thoughts::unopened;
use crate::providers::StreamEvent;
use crate::services::context::{fit_history, Budget};

/// Events buffered between the network task and the consumer before the download is slowed.
const EVENT_QUEUE: usize = 256;

/// Every this many accumulated characters the UI push interval grows by one base interval,
/// so cloning a long reply stays cheap (cost per second stays roughly constant).
const CHARS_PER_INTERVAL_STEP: usize = 4000;

/// The push interval never exceeds this many times the configured base.
const MAX_INTERVAL_FACTOR: u32 = 8;

/// Silence after which the person is told that the app still waits.
const SILENCE: Duration = Duration::from_secs(12);

/// The end of a reply that was all thoughts for too long.
pub(super) const ENOUGH: &str = "enough";

fn request_for(
    ctx: &Ctx,
    route: &Route,
    path: &[Message],
    system: Option<&str>,
) -> Option<StreamRequest> {
    let preset = ctx.presets.get(&route.profile.preset_id).cloned()?;
    let lim = &ctx.cfg.limits;
    let budget = Budget {
        context_window: crate::agent::context::window_for(ctx, &route.profile),
        reply_reserve: lim.reply_reserve_tokens,
        memory_cap: lim.memory_cap_tokens,
        chars_per_token: ctx.cfg.estimator.chars_per_token,
    };
    let (kept, _dropped) = fit_history(path, &budget);
    let sees = ctx.sees(&route.profile);
    let messages = kept
        .iter()
        .map(|m| WireMessage {
            role: if m.kind == MessageKind::User {
                "user"
            } else {
                "assistant"
            },
            content: match sees {
                true => m.content.clone(),
                false => split_pictures(&m.content).0.into_owned(),
            },
        })
        .collect();
    let t = &ctx.cfg.timeouts;
    Some(StreamRequest {
        preset,
        base_url: route.profile.base_url.clone(),
        api_key: route.api_key.clone(),
        model: route.profile.model_id.clone(),
        system: system.map(str::to_string),
        messages,
        max_tokens: None,
        own_level: ctx.efforts(&route.profile).own,
        effort: ctx.effort(&route.profile, false),
        connect_timeout: Duration::from_secs(t.connect_secs),
        first_token_timeout: Duration::from_secs(t.first_token_secs),
        idle_timeout: Duration::from_secs(t.stream_idle_secs),
    })
}

/// Which try this is, and whether other models could take over.
#[derive(Debug, Clone, Copy)]
pub(super) struct Try {
    pub failures: usize,
    pub others: bool,
}

/// Whether an address leads to a service on the internet, not to somebody's own computer.
fn is_service(url: &str, slow: &[String]) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', ':']).next().unwrap_or(rest);
    let known = |s: &String| {
        host.strip_suffix(s.as_str())
            .is_some_and(|h| h.is_empty() || h.ends_with('.'))
    };
    outside(host) && !slow.iter().any(known)
}

/// How long to wait for the first word. A person's own server may need minutes to begin; a
/// company's service that says nothing for a tenth of that has lost the request, so it is asked
/// again, with more time each try in case it was only slow.
/// With other models at hand it is not given more time, as one of them answers sooner.
fn patience(limit: Duration, soon: bool, turn: Try) -> Duration {
    match turn.failures {
        _ if !soon => limit,
        0 => limit / 10,
        _ if turn.others => limit / 10,
        1 => limit * 3 / 10,
        _ => limit,
    }
}

/// Sends one request over this route and collects what comes back.
pub(super) async fn try_route(
    ctx: &Ctx,
    route: &Route,
    path: &[Message],
    system: Option<&str>,
    turn: Try,
    most_thoughts: Option<usize>,
    on_partial: &mut impl FnMut(Partial),
) -> (Result<(), ClientError>, TurnResult) {
    let cfg = &ctx.cfg;
    let Some(mut req) = request_for(ctx, route, path, system) else {
        return (Err(ClientError::Malformed), TurnResult::default());
    };
    let soon = req.preset.hosted || is_service(&req.base_url, &cfg.timeouts.slow_hosts);
    req.first_token_timeout = patience(req.first_token_timeout, soon, turn);
    attempt(ctx, req, most_thoughts, on_partial).await
}

async fn attempt(
    ctx: &Ctx,
    req: StreamRequest,
    most_thoughts: Option<usize>,
    on_partial: &mut impl FnMut(Partial),
) -> (Result<(), ClientError>, TurnResult) {
    let (tx, mut rx) = channel(EVENT_QUEUE);
    let started = Instant::now();
    let prompt_chars: usize = req
        .messages
        .iter()
        .map(|m| split_pictures(&m.content).0.chars().count())
        .sum::<usize>()
        + req.system.as_ref().map_or(0, |s| s.chars().count());
    let prompt_est = (prompt_chars as f64 / ctx.cfg.estimator.chars_per_token).ceil() as u32;
    let worker = stream_chat(req, tx);
    let consume = async {
        let mut out = TurnResult {
            prompt_tokens_est: prompt_est,
            ..TurnResult::default()
        };
        let mut last_push = Instant::now();
        let base = Duration::from_millis(ctx.cfg.ui.update_interval_ms);
        // Characters counted as they arrive, and the count at the last push (send only on change).
        let mut chars = 0usize;
        let mut pushed_chars = 0usize;
        let mut text_chars = 0usize;
        let mut silent = false;
        loop {
            let ev = match tokio::time::timeout(SILENCE, rx.recv()).await {
                Ok(Some(ev)) => ev,
                Ok(None) => break,
                Err(_) => {
                    if !silent {
                        silent = true;
                        on_partial(Partial {
                            text: out.text.clone(),
                            reasoning: out.reasoning.clone(),
                            tokens_estimate: 0,
                            pause: Pause::Silent,
                            ..Partial::default()
                        });
                    }
                    continue;
                }
            };
            silent = false;
            if out.first_token_ms.is_none()
                && matches!(ev, StreamEvent::Text(_) | StreamEvent::Reasoning(_))
            {
                out.first_token_ms = Some(started.elapsed().as_millis());
            }
            match ev {
                StreamEvent::Text(t) => {
                    let n = t.chars().count();
                    chars += n;
                    text_chars += n;
                    out.text.push_str(&t);
                    // Only looked for when a tag may just have ended.
                    if t.contains('>') {
                        if let Some(thoughts) = unopened(&mut out.text) {
                            out.reasoning.push_str(&thoughts);
                        }
                    }
                }
                StreamEvent::Reasoning(t) => {
                    chars += t.chars().count();
                    out.reasoning.push_str(&t);
                }
                StreamEvent::Usage { input, output } => {
                    let (i, o) = out.usage.unwrap_or((0, 0));
                    out.usage = Some((i.max(input), o.max(output)));
                }
                StreamEvent::Cached(n) => out.cached = out.cached.max(n),
                StreamEvent::Finish(r) => out.finish = Some(r),
            }
            if out.text.trim().is_empty() && most_thoughts.is_some_and(|m| out.reasoning.len() > m)
            {
                out.finish = Some(ENOUGH.to_string());
                break;
            }
            let step = u32::try_from(out.text.len() / CHARS_PER_INTERVAL_STEP).unwrap_or(u32::MAX);
            let interval = base * step.saturating_add(1).min(MAX_INTERVAL_FACTOR);
            if chars != pushed_chars && last_push.elapsed() >= interval {
                last_push = Instant::now();
                pushed_chars = chars;
                let est = (text_chars as f64 / ctx.cfg.estimator.chars_per_token) as u32;
                on_partial(Partial {
                    text: out.text.clone(),
                    reasoning: out.reasoning.clone(),
                    tokens_estimate: est,
                    ..Partial::default()
                });
            }
        }
        // Whatever still comes is not wanted; the connection is let go.
        rx.close();
        out.total_ms = started.elapsed().as_millis();
        out
    };
    let (res, out) = tokio::join!(worker, consume);
    if out.finish.as_deref() == Some(ENOUGH) {
        return (Ok(()), out);
    }
    (res, out)
}

#[cfg(test)]
mod tests {
    use super::{is_service, patience, Try};
    use std::time::Duration;

    #[test]
    fn only_company_services_are_asked_again_soon() {
        let most = Duration::from_secs(600);
        let turn = |failures, others| Try { failures, others };
        assert_eq!(patience(most, false, turn(0, true)), most);
        let waits = |others| [0, 1, 2].map(|n| patience(most, true, turn(n, others)).as_secs());
        assert_eq!(waits(false), [60, 180, 600]);
        assert_eq!(waits(true), [60, 60, 60]);
    }

    #[test]
    fn own_computers_are_told_from_services() {
        let slow = ["ngrok.app".to_string()];
        for (url, wanted) in [
            ("https://api.example.com/v1", true),
            ("https://api.example.com:8443/v1", true),
            ("http://api.example.com/v1", false),
            ("https://192.168.1.4:8080/v1", false),
            ("https://my-pc.local/v1", false),
            ("https://ab12.ngrok.app/v1", false),
            ("https://notngrok.app/v1", true),
        ] {
            assert_eq!(is_service(url, &slow), wanted, "{url}");
        }
    }
}
