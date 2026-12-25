//! Whole requests with a scripted phone and a scripted model.

mod between;
mod desk;
mod messages;
mod phone;
mod talk;
mod tasks;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{lock, Pilot};
use crate::config::{AppConfig, PresetCatalog};
use crate::pilot::brain::{Model, News, Request, Stop};
use crate::pilot::hands::Hands;
use crate::pilot::live::Live;
use crate::state::Ctx;
use crate::storage::repos::{owners, pilot as history, settings};
use crate::storage::Db;
use desk::Office;

fn screen(package: &str, items: &[(&str, &str)]) -> Value {
    let items: Vec<Value> = items
        .iter()
        .enumerate()
        .map(|(i, (role, label))| {
            let top = 200 * (i + 1);
            json!({"n": i + 1, "role": role, "text": label, "box": [0, top, 800, top + 100]})
        })
        .collect();
    let app = match package {
        "com.whatsapp" => "WhatsApp",
        other => other,
    };
    json!({"app": app, "package": package, "w": 1080, "h": 2340, "items": items})
}

fn home() -> Value {
    screen(
        "launcher",
        &[
            ("button", "Phone"),
            ("button", "Camera"),
            ("button", "Maps"),
        ],
    )
}

type OnAct = Box<dyn Fn(&Value) -> Option<Value> + Send + Sync>;

struct Phone {
    calls: Mutex<Vec<(String, Value)>>,
    /// What it allows and how it is.
    state: Mutex<Value>,
    screen: Mutex<Value>,
    /// The screen an action leads to.
    on_act: OnAct,
}

impl Phone {
    fn of(&self, op: &str) -> Vec<Value> {
        let calls = lock(&self.calls);
        calls
            .iter()
            .filter(|c| c.0 == op)
            .map(|c| c.1.clone())
            .collect()
    }

    /// What was done, as `verb` or `verb:argument`.
    fn acts(&self) -> Vec<String> {
        self.of("act")
            .iter()
            .map(|a| {
                let what = ["n", "name", "who", "text", "on", "dir"]
                    .iter()
                    .find_map(|k| a.get(*k));
                let verb = a["do"].as_str().unwrap_or_default();
                match what {
                    Some(Value::String(s)) => format!("{verb}:{s}"),
                    Some(other) => format!("{verb}:{other}"),
                    None => verb.to_string(),
                }
            })
            .collect()
    }
}

impl Hands for Phone {
    fn call(&self, op: &str, data: Value) -> Result<Value, String> {
        lock(&self.calls).push((op.to_string(), data.clone()));
        Ok(match op {
            "state" => lock(&self.state).clone(),
            "apps" => json!({"names": ["WhatsApp", "YouTube"]}),
            "screen" => lock(&self.screen).clone(),
            "words" => json!({"text": "All of the page.\nYour code is 483920"}),
            "shot" => json!({"image": "data:image/jpeg;base64,QUJD"}),
            "act" => {
                if let Some(next) = (self.on_act)(&data) {
                    *lock(&self.screen) = next;
                }
                json!({"note": "done"})
            }
            _ => json!({}),
        })
    }
}

enum Say {
    /// Written a few characters at a time.
    Text(&'static str),
    /// The whole reply so far, at each step.
    Steps(Vec<&'static str>),
    /// Written, then nothing until Stop.
    Hang(&'static str),
    /// Written after a moment, unless it is stopped before.
    Slow(&'static str),
}

#[derive(Default)]
struct Script {
    replies: Mutex<VecDeque<Say>>,
    asked: Mutex<Vec<String>>,
    blind: bool,
    /// Requests left that fail before a word is written.
    broken: Mutex<u32>,
}

impl Model for Script {
    fn name(&self) -> String {
        "m".into()
    }

    fn reply(
        &self,
        request: &Request,
        stop: &Stop,
        on_news: &mut dyn FnMut(News),
    ) -> Result<String, String> {
        lock(&self.asked).push(request.user.clone());
        if self.blind && request.user.contains("data:image") {
            return Err("no pictures".into());
        }
        let broken = std::mem::take(&mut *lock(&self.broken));
        if broken > 0 {
            *lock(&self.broken) = broken - 1;
            return Err("the line dropped".into());
        }
        let next = lock(&self.replies).pop_front();
        match next.unwrap_or(Say::Text("done \"ok\"")) {
            Say::Text(reply) => {
                let mut end = 0;
                for (i, c) in reply.char_indices() {
                    end = i + c.len_utf8();
                    if end % 3 == 0 {
                        on_news(News::Text(reply[..end].to_string()));
                    }
                }
                Ok(reply[..end].to_string())
            }
            Say::Steps(steps) => {
                for s in &steps {
                    on_news(News::Text(s.to_string()));
                }
                Ok(steps.last().copied().unwrap_or_default().to_string())
            }
            Say::Hang(reply) => {
                on_news(News::Text(reply.to_string()));
                while !stop.is_stopped() {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err("stopped".into())
            }
            Say::Slow(reply) => {
                for _ in 0..40 {
                    std::thread::sleep(Duration::from_millis(5));
                    if stop.is_stopped() {
                        return Err("stopped".into());
                    }
                }
                on_news(News::Text(reply.to_string()));
                Ok(reply.to_string())
            }
        }
    }
}

struct Bench {
    pilot: Arc<Pilot>,
    phone: Arc<Phone>,
    model: Arc<Script>,
    desk: Arc<Office>,
    ctx: Ctx,
}

fn ctx() -> Ctx {
    let db = Db::open_in_memory().expect("db");
    owners::create(&db, "o", "h", 1).expect("owner");
    Ctx {
        cfg: Arc::new(AppConfig::load().expect("config")),
        presets: Arc::new(PresetCatalog::load(None).expect("presets")),
        db,
        owner_id: "o".into(),
        platform: Arc::from(crate::platform::current()),
    }
}

fn bench_with(replies: Vec<Say>, start: Value, on_act: OnAct, blind: bool) -> Bench {
    let phone = Arc::new(Phone {
        calls: Mutex::default(),
        state: Mutex::new(json!({"service": true, "sound": false, "level": 63})),
        screen: Mutex::new(start),
        on_act,
    });
    let model = Arc::new(Script {
        replies: Mutex::new(replies.into()),
        blind,
        ..Script::default()
    });
    let ctx = ctx();
    let desk = Arc::new(Office::default());
    let pilot = Pilot::new(ctx.clone(), phone.clone(), model.clone(), desk.clone());
    Bench {
        pilot,
        phone,
        model,
        desk,
        ctx,
    }
}

fn bench(replies: Vec<Say>) -> Bench {
    bench_with(replies, home(), Box::new(|_| None), false)
}

impl Bench {
    fn until(&self, what: impl Fn(&Live) -> bool) -> Live {
        let began = Instant::now();
        loop {
            let live = self.pilot.snapshot();
            if what(&live) {
                return live;
            }
            assert!(began.elapsed() < Duration::from_secs(10), "stuck: {live:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn finished(&self) -> Live {
        self.until(|l| !l.running)
    }

    fn question(&self) -> String {
        let live = self.until(|l| l.question.is_some());
        live.question.map(|q| q.text).unwrap_or_default()
    }

    /// Waits until the model has been asked once.
    fn thinking(&self) {
        let began = Instant::now();
        while lock(&self.model.asked).is_empty() {
            assert!(began.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Waits until the model has been asked so many times.
    fn turns(&self, count: usize) {
        let began = Instant::now();
        while self.asked().len() < count {
            assert!(
                began.elapsed() < Duration::from_secs(5),
                "{:?}",
                self.asked()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Waits until this was spoken.
    fn hears(&self, words: &str) {
        let began = Instant::now();
        while !self.spoken().iter().any(|s| s == words) {
            assert!(
                began.elapsed() < Duration::from_secs(5),
                "{:?}",
                self.spoken()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// What the model was asked, turn by turn.
    fn asked(&self) -> Vec<String> {
        lock(&self.model.asked).clone()
    }

    /// Everything that was spoken.
    fn spoken(&self) -> Vec<String> {
        let said = self.phone.of("say");
        said.iter()
            .map(|v| v["text"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    /// The person has a setting switched on or off.
    fn set(&self, key: &str, on: bool) {
        settings::set_bool(&self.ctx.db, &self.ctx.owner_id, key, on).expect("set");
    }

    /// All that was said is over, and what is due happens.
    fn quiet(&self) {
        lock(&self.pilot.shared).speaking = 0;
        self.pilot.tick();
    }

    fn history(&self) -> Vec<history::Task> {
        history::list(&self.ctx.db, &self.ctx.owner_id, 10).expect("history")
    }
}
