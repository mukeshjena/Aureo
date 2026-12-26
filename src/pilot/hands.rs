//! The phone as the brain sees it: one call with an operation and JSON, and what comes back.

use serde::Deserialize;
use serde_json::{json, Value};

/// Does things on the phone. The call may block and may come from any thread.
pub trait Hands: Send + Sync {
    fn call(&self, op: &str, data: Value) -> Result<Value, String>;
}

/// The real phone.
pub struct Phone;

impl Hands for Phone {
    fn call(&self, op: &str, data: Value) -> Result<Value, String> {
        answer(&crate::platform::pilot(op, &data.to_string())?)
    }
}

/// Reads an answer: JSON, possibly led by `+`; a leading `-` is the reason it failed.
fn answer(text: &str) -> Result<Value, String> {
    if let Some(why) = text.strip_prefix('-') {
        return Err(why.trim().to_string());
    }
    let body = text.strip_prefix('+').unwrap_or(text).trim();
    if body.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(body).map_err(|e| e.to_string())
}

/// One thing on the screen.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Item {
    pub n: u32,
    pub role: String,
    pub text: String,
    pub state: String,
    /// Left, top, right, bottom.
    #[serde(rename = "box")]
    pub bounds: [i32; 4],
    pub does: Vec<String>,
    /// A password field.
    pub secret: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Screen {
    pub app: String,
    pub package: String,
    pub w: i32,
    pub h: i32,
    pub keyboard: bool,
    /// Music, a video or a voice can be heard.
    pub sound: bool,
    pub locked: bool,
    pub items: Vec<Item>,
}

/// What the phone allows the app.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Access {
    pub service: bool,
    /// The app turns the service on and off itself, so it is on only during a task.
    pub auto: bool,
    pub mic: bool,
    pub contacts: bool,
    pub phone: bool,
    pub notify: bool,
    /// The place, also while the app is not open.
    pub place: bool,
    /// The phone can hear "Hey Flora".
    pub call: bool,
    /// All files of the phone, for projects outside the app's own folder.
    pub files: bool,
    /// Android does not put the app to sleep.
    pub battery: bool,
    /// Brightness and rotation may be changed.
    pub write: bool,
    /// Do not disturb may be switched.
    pub dnd: bool,
    pub bubble: bool,
    pub locked: bool,
    pub sdk: i32,
}

/// What happened on the phone.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Wake,
    /// A voice was heard while it was speaking, so it fell silent and listens.
    Cut,
    /// The microphone is on, whoever asked for it.
    Listening,
    Partial(String),
    Heard(String),
    Silence,
    Stop,
    Answer(bool),
    Spoke,
    Denied(String),
    Service(bool),
    /// Stop was pressed on the notice about this page.
    Halt(String),
    /// "Hey Flora" was turned off on its notice.
    Deaf,
    /// Something was typed into a notice; the phone keeps it until it is fetched.
    Reply,
    /// A saved request is to be run.
    Routine(String),
    None,
}

impl Event {
    pub fn read(v: &Value) -> Self {
        let text = |key: &str| v[key].as_str().unwrap_or_default().to_string();
        match v["kind"].as_str().unwrap_or_default() {
            "wake" => Self::Wake,
            "cut" => Self::Cut,
            "listening" => Self::Listening,
            "partial" => Self::Partial(text("text")),
            "heard" => Self::Heard(text("text")),
            "silence" => Self::Silence,
            "stop" => Self::Stop,
            "answer" => Self::Answer(v["yes"].as_bool().unwrap_or(false)),
            "spoke" => Self::Spoke,
            "denied" => Self::Denied(text("what")),
            "routine" => Self::Routine(text("id")),
            "halt" => Self::Halt(text("go")),
            "reply" => Self::Reply,
            "deaf" => Self::Deaf,
            "service" => Self::Service(v["on"].as_bool().unwrap_or(false)),
            _ => Self::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_and_events_are_read() {
        assert_eq!(answer("+{\"a\":1}").expect("ok")["a"], 1);
        assert_eq!(answer("{}").expect("ok"), json!({}));
        assert_eq!(answer("-stale"), Err("stale".to_string()));
        assert_eq!(
            Event::read(&json!({"kind":"heard","text":"hi"})),
            Event::Heard("hi".into())
        );
        assert_eq!(Event::read(&json!({"kind":"none"})), Event::None);
        assert_eq!(
            Event::read(&json!({"kind":"routine","id":"r1"})),
            Event::Routine("r1".into())
        );
        let s: Screen = serde_json::from_value(
            json!({"app":"X","items":[{"n":1,"role":"button","box":[1,2,3,4]}]}),
        )
        .expect("screen");
        assert_eq!(s.items[0].bounds, [1, 2, 3, 4]);
    }
}
