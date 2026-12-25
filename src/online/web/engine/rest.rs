//! Which services are left alone for a while, and why.

use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use reqwest::StatusCode;
use serde_json::Value;

use super::keys::{Door, Service, FREE};

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
/// The free page takes a few searches in a row and then refuses.
const DUCK: u64 = 5 * MINUTE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Ready,
    /// The limit is reached; this many seconds are left.
    Resting(u64),
    /// The service does not accept the key.
    WrongKey,
}

/// How long to leave a service alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct How {
    pub seconds: u64,
    pub wrong_key: bool,
}

type Row = (Door, SystemTime, bool);
static RESTS: Mutex<Vec<Row>> = Mutex::new(Vec::new());

fn left(until: SystemTime) -> Option<u64> {
    let left = until.duration_since(SystemTime::now()).ok()?.as_secs();
    (left > 0).then_some(left)
}

pub fn state(door: &Door) -> State {
    let Ok(rows) = RESTS.lock() else {
        return State::Ready;
    };
    let row = rows.iter().find(|r| r.0 == *door);
    match row.and_then(|r| Some((left(r.1)?, r.2))) {
        Some((_, true)) => State::WrongKey,
        Some((seconds, false)) => State::Resting(seconds),
        None => State::Ready,
    }
}

pub fn rests(door: &Door) -> bool {
    state(door) != State::Ready
}

pub fn send(door: &Door, how: How) {
    if let Ok(mut rows) = RESTS.lock() {
        rows.retain(|r| r.0 != *door && left(r.1).is_some());
        let until = SystemTime::now() + Duration::from_secs(how.seconds);
        rows.push((door.clone(), until, how.wrong_key));
    }
}

/// It answers again after all.
pub fn wake(door: &Door) {
    if let Ok(mut rows) = RESTS.lock() {
        rows.retain(|r| r.0 != *door);
    }
}

/// A new key or address, new luck. The free ones gain nothing by it.
pub fn forget(id: &str) {
    if let Ok(mut rows) = RESTS.lock() {
        rows.retain(|r| r.0.id() != id || id == FREE);
    }
}

/// Seconds until the next day begins in UTC, when daily allowances come back.
fn until_tomorrow() -> u64 {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    DAY - now.map_or(0, |n| n.as_secs()) % DAY
}

/// What a refusal means. `None` when it is no refusal but a failure of this one search.
pub fn how(service: Service, status: StatusCode, after: Option<u64>, body: &Value) -> Option<How> {
    let rest = |seconds: u64| {
        Some(How {
            seconds: seconds.clamp(1, 31 * DAY),
            wrong_key: false,
        })
    };
    if service == Service::Duck {
        return (status != StatusCode::OK).then_some(DUCK).and_then(rest);
    }
    let said = body.to_string();
    // Some services say with a general "bad request" that their searches are used up.
    let used_up = ["credits", "quota", "exceeded", "limit reached"];
    let used_up = service == Service::Own && {
        let said = said.to_lowercase();
        used_up.iter().any(|w| said.contains(w))
    };
    let after = after.or_else(|| body.get("retry_after_seconds")?.as_u64());
    match status.as_u16() {
        400 | 403 if used_up => rest(6 * HOUR),
        401 | 403 => Some(How {
            seconds: DAY,
            wrong_key: service != Service::Open,
        }),
        // Tavily has numbers of its own for a plan that is used up.
        402 | 432 | 433 => rest(6 * HOUR),
        429 if after.is_some() => rest(after.unwrap_or(MINUTE)),
        429 if said.contains("free_allowance_exhausted") => rest(until_tomorrow()),
        429 if said.contains("monthly") => rest(DAY),
        429 if said.contains("hourly") => rest(HOUR / 2),
        429 => rest(MINUTE),
        500..=599 => rest(30),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn told(status: u16, after: Option<u64>, body: Value) -> Option<How> {
        how(
            Service::TinyFish,
            StatusCode::from_u16(status).unwrap(),
            after,
            &body,
        )
    }

    #[test]
    fn a_limit_says_how_long_to_wait() {
        let seconds = |h: Option<How>| h.unwrap().seconds;
        assert_eq!(seconds(told(429, Some(7), json!({}))), 7);
        assert_eq!(
            seconds(told(429, None, json!({ "retry_after_seconds": 2 }))),
            2
        );
        let day = json!({ "error": { "details": { "reason": "free_allowance_exhausted" } } });
        assert!((1..=DAY).contains(&seconds(told(429, None, day))));
        assert_eq!(seconds(told(402, None, json!({}))), 6 * HOUR);
        assert!(told(401, None, json!({})).unwrap().wrong_key);
        assert_eq!(told(400, None, json!({})), None);
        let own = |status: u16, body: Value| {
            let status = StatusCode::from_u16(status).unwrap();
            how(Service::Own, status, None, &body)
        };
        let none_left = json!({ "message": "Not enough credits", "statusCode": 400 });
        assert_eq!(seconds(own(400, none_left)), 6 * HOUR);
        assert_eq!(own(400, json!({ "message": "bad body" })), None);
        let duck = |s| how(Service::Duck, s, None, &Value::Null);
        assert!(duck(StatusCode::ACCEPTED).is_some() && duck(StatusCode::OK).is_none());
    }

    #[test]
    fn a_door_rests_and_comes_back() {
        let door = Door::new(Service::Tavily, "tvly-rest-test");
        let how = How {
            seconds: 90,
            wrong_key: false,
        };
        send(&door, how);
        assert!(rests(&door) && matches!(state(&door), State::Resting(80..=90)));
        send(&door, How { seconds: 0, ..how });
        assert!(!rests(&door));
        send(&door, how);
        wake(&door);
        assert!(!rests(&door));
    }
}
