//! Last model test results, kept between app launches. Pure encoding and age text.

use serde::{Deserialize, Serialize};

use crate::providers::errors::ErrorClass;
use crate::services::provider_groups::ProbeStatus;

/// A stored test result with the time it ran.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredProbe {
    /// Milliseconds to first output when the model worked.
    pub ok_ms: Option<u64>,
    /// Failure class code when it did not.
    pub fail: Option<String>,
    pub ts: i64,
}

fn class_code(c: ErrorClass) -> &'static str {
    match c {
        ErrorClass::Quota => "quota",
        ErrorClass::RateLimit => "rate",
        ErrorClass::Auth => "auth",
        ErrorClass::Server => "server",
        ErrorClass::TooLarge | ErrorClass::Other => "other",
    }
}

fn class_from(s: &str) -> ErrorClass {
    match s {
        "quota" => ErrorClass::Quota,
        "rate" => ErrorClass::RateLimit,
        "auth" => ErrorClass::Auth,
        "server" => ErrorClass::Server,
        _ => ErrorClass::Other,
    }
}

/// Encodes a finished status. Untested and in-flight statuses are not stored.
pub fn encode(s: ProbeStatus, now: i64) -> Option<StoredProbe> {
    match s {
        ProbeStatus::Working(ms) => Some(StoredProbe {
            ok_ms: Some(u64::try_from(ms).unwrap_or(u64::MAX)),
            fail: None,
            ts: now,
        }),
        ProbeStatus::Failed(c) => Some(StoredProbe {
            ok_ms: None,
            fail: Some(class_code(c).to_string()),
            ts: now,
        }),
        ProbeStatus::Untested | ProbeStatus::Testing => None,
    }
}

/// Decodes a stored result back into a status.
pub fn decode(p: &StoredProbe) -> ProbeStatus {
    match (&p.ok_ms, &p.fail) {
        (Some(ms), _) => ProbeStatus::Working(u128::from(*ms)),
        (None, Some(f)) => ProbeStatus::Failed(class_from(f)),
        (None, None) => ProbeStatus::Untested,
    }
}

/// Age in whole minutes, never negative.
pub fn age_minutes(ts: i64, now: i64) -> i64 {
    (now - ts).max(0) / 60
}

/// Light "tested 5 min ago" text from translated unit words.
pub fn age_text(minutes: i64, prefix: &str, now_word: &str, units: [&str; 3]) -> String {
    let [min, hour, day] = units;
    match minutes {
        0 => now_word.to_string(),
        1..=59 => format!("{prefix} {minutes} {min}"),
        60..=1439 => format!("{prefix} {} {hour}", minutes / 60),
        _ => format!("{prefix} {} {day}", minutes / 1440),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for s in [
            ProbeStatus::Working(2600),
            ProbeStatus::Failed(ErrorClass::Quota),
            ProbeStatus::Failed(ErrorClass::Other),
        ] {
            let p = encode(s, 10).expect("stored");
            let json = serde_json::to_string(&p).expect("json");
            let back: StoredProbe = serde_json::from_str(&json).expect("parse");
            assert_eq!(decode(&back), s);
        }
        assert!(encode(ProbeStatus::Testing, 1).is_none());
        assert!(encode(ProbeStatus::Untested, 1).is_none());
    }

    #[test]
    fn age() {
        assert_eq!(age_minutes(0, 125), 2);
        assert_eq!(age_minutes(500, 100), 0);
        assert_eq!(age_text(0, "t", "now", ["m", "h", "d"]), "now");
        assert_eq!(age_text(5, "t", "now", ["m", "h", "d"]), "t 5 m");
        assert_eq!(age_text(130, "t", "now", ["m", "h", "d"]), "t 2 h");
        assert_eq!(age_text(3000, "t", "now", ["m", "h", "d"]), "t 2 d");
    }
}
