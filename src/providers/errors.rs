//! Error classification driven by preset data.

use serde_json::Value;

use crate::config::{strings, Preset};
use crate::providers::client::ClientError;

/// What went wrong, in terms that drive failover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorClass {
    /// Credit or quota exhausted.
    Quota,
    /// Rate limited; may recover after waiting.
    RateLimit,
    /// Invalid key or missing permission.
    Auth,
    /// Server error, overload or network failure.
    Server,
    /// The request is larger than this model or its plan takes; a larger one may do it.
    TooLarge,
    /// Anything else (bad request and so on).
    Other,
}

/// How services name a limit that lasts longer than a few minutes.
const LONG: [&str; 9] = [
    "per day",
    "per-day",
    "perday",
    "daily",
    "(rpd)",
    "(tpd)",
    "per month",
    "monthly",
    "weekly",
];

/// Classifies an HTTP failure using the preset's rules. Quota rules win over rate limit,
/// because several providers report exhausted quota as HTTP 429.
pub fn classify(preset: &Preset, status: u16, body: &str) -> ErrorClass {
    let lower = body.to_lowercase();
    let body_hit = preset
        .quota_body_patterns
        .iter()
        .any(|p| lower.contains(&p.to_lowercase()));
    // What is used up for the whole day does not come back after a moment, whoever says it.
    let for_long = status == 429 && LONG.iter().any(|p| lower.contains(p));
    if preset.quota_statuses.contains(&status) || body_hit || for_long {
        ErrorClass::Quota
    } else if too_large(status, body) {
        ErrorClass::TooLarge
    } else if preset.rate_limit_statuses.contains(&status) {
        ErrorClass::RateLimit
    } else if preset.auth_statuses.contains(&status) {
        ErrorClass::Auth
    } else if preset.server_statuses.contains(&status) || (500..600).contains(&status) {
        // Every 5xx is the server's trouble, also a proxy's own codes such as 530 (origin down).
        ErrorClass::Server
    } else {
        ErrorClass::Other
    }
}

/// True when the server says that the request does not fit.
fn too_large(status: u16, body: &str) -> bool {
    const WORDS: [&str; 5] = [
        "context",
        "too long",
        "too many tokens",
        "maximum",
        "exceed",
    ];
    let said = || server_message(body).to_lowercase();
    status == 413 || (status == 400 && WORDS.iter().any(|w| said().contains(w)))
}

/// Longest wait taken from a server hint; anything larger is treated as garbage.
const MAX_HINT_SECS: u64 = 3600;

/// Parses a `Retry-After` header value given in seconds (whole or fractional).
/// HTTP-date values are not supported and give `None`.
pub fn parse_retry_after(value: &str) -> Option<u64> {
    let secs: f64 = value.trim().parse().ok()?;
    if !secs.is_finite() || secs < 0.0 {
        return None;
    }
    Some((secs.ceil() as u64).min(MAX_HINT_SECS))
}

fn find_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m
            .get(key)
            .or_else(|| m.values().find_map(|x| find_key(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find_key(x, key)),
        _ => None,
    }
}

/// Reads Gemini's `"retryDelay": "33s"` hint out of an error body (object or array).
pub fn retry_delay_from_body(body: &str) -> Option<u64> {
    let v: Value = serde_json::from_str(body).ok()?;
    let text = find_key(&v, "retryDelay")?.as_str()?;
    parse_retry_after(text.trim().trim_end_matches('s'))
}

/// Longest server message kept.
const MAX_MESSAGE: usize = 240;

/// The human part of an error body: `error.message`, `message`, `detail` or a plain `error`.
/// Web pages and other bodies that are not JSON give nothing.
pub fn server_message(body: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(body) else {
        return String::new();
    };
    let v = match &v {
        Value::Array(a) => a.first().unwrap_or(&Value::Null),
        other => other,
    };
    let text = ["/error/message", "/message", "/detail", "/error"]
        .iter()
        .find_map(|p| v.pointer(p).and_then(Value::as_str))
        .unwrap_or_default();
    let line = without_account(&text.split_whitespace().collect::<Vec<_>>().join(" "));
    if line.chars().count() > MAX_MESSAGE {
        let cut: String = line.chars().take(MAX_MESSAGE).collect();
        return format!("{cut}\u{2026}");
    }
    line
}

/// The line without the number of the person's account, which says nothing to them.
fn without_account(line: &str) -> String {
    const NAMED: &str = " in organization ";
    match line.split_once(NAMED) {
        Some((before, after)) => {
            let rest = after.split_once(' ').map_or("", |(_, rest)| rest);
            format!("{before} {rest}").trim_end().to_string()
        }
        None => line.to_string(),
    }
}

/// An error a server reported inside an otherwise successful response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedError {
    pub status: u16,
    pub class: ErrorClass,
    pub retry_after: Option<u64>,
}

fn status_from_name(name: &str) -> Option<u16> {
    Some(match name {
        "RESOURCE_EXHAUSTED" | "rate_limit_error" => 429,
        "UNAVAILABLE" | "overloaded_error" => 503,
        "INTERNAL" | "api_error" => 500,
        "UNAUTHENTICATED" | "authentication_error" => 401,
        "PERMISSION_DENIED" | "permission_error" => 403,
        "INVALID_ARGUMENT" | "invalid_request_error" => 400,
        _ => return None,
    })
}

/// Recognises `{"error":{...}}` or `[{"error":{...}}]` payloads (Gemini, OpenAI, Anthropic `error`
/// events) and classifies them. Returns `None` when the payload carries no error.
pub fn embedded_error(preset: &Preset, data: &str) -> Option<EmbeddedError> {
    let v: Value = serde_json::from_str(data).ok()?;
    let err = match &v {
        Value::Array(a) => a
            .iter()
            .filter_map(|x| x.get("error"))
            .find(|e| !e.is_null())?,
        other => other.get("error").filter(|e| !e.is_null())?,
    };
    let status = err
        .get("code")
        .and_then(Value::as_u64)
        .and_then(|c| u16::try_from(c).ok())
        .or_else(|| {
            ["status", "type"]
                .iter()
                .filter_map(|k| err.get(*k).and_then(Value::as_str))
                .find_map(status_from_name)
        })
        .unwrap_or(0);
    Some(EmbeddedError {
        status,
        class: classify(preset, status, data),
        retry_after: retry_delay_from_body(data),
    })
}

/// User-facing text for a failed request: what went wrong, then what the server said.
pub fn error_text(e: &ClientError) -> String {
    let what = match e.class() {
        ErrorClass::Quota => strings::ERROR_QUOTA,
        ErrorClass::RateLimit => strings::ERROR_RATE,
        ErrorClass::Auth => strings::ERROR_AUTH,
        ErrorClass::Server => strings::ERROR_SERVER,
        ErrorClass::TooLarge => return strings::ERROR_LARGE.to_string(),
        ErrorClass::Other => strings::ERROR_REQUEST,
    };
    match e {
        ClientError::Http { message, .. } if !message.is_empty() => format!("{what}. {message}"),
        ClientError::Http { status, .. } if *status > 0 => format!("{what} ({status})."),
        ClientError::Timeout => format!("{what}. {}", strings::ERROR_SLOW),
        ClientError::Cut => format!("{what}. {}", strings::ERROR_CUT),
        ClientError::Empty => strings::ERROR_EMPTY.to_string(),
        _ => format!("{what}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PresetCatalog;

    #[test]
    fn a_limit_for_the_day_is_no_short_pause() {
        let of = |id: &str, body: &str| classify(&preset(id), 429, body);
        let free = r#"{"error":{"message":"Rate limit exceeded: free-models-per-day","code":429}}"#;
        assert_eq!(of("custom", free), ErrorClass::Quota);
        let tokens = "Rate limit reached on tokens per day (TPD): Limit 100000";
        assert_eq!(of("custom", tokens), ErrorClass::Quota);
        let minute = "Rate limit reached on requests per minute (RPM)";
        assert_eq!(of("custom", minute), ErrorClass::RateLimit);
    }

    #[test]
    fn every_server_code_hands_over_and_says_its_number() {
        for id in ["groq", "openai", "custom"] {
            for status in [500, 507, 522, 530, 599] {
                assert_eq!(classify(&preset(id), status, ""), ErrorClass::Server);
            }
        }
        let e = ClientError::Http {
            status: 530,
            class: ErrorClass::Server,
            retry_after: None,
            message: String::new(),
        };
        assert!(error_text(&e).ends_with("(530)."));
    }

    fn preset(id: &str) -> Preset {
        PresetCatalog::load(None)
            .expect("catalog")
            .get(id)
            .expect("preset")
            .clone()
    }

    #[test]
    fn a_request_that_does_not_fit_is_told_apart() {
        let body = r#"{"error":{"message":"Request too large for model `q` in organization `org_01j5` service tier `on_demand`: Limit 8000, Requested 8676","code":"rate_limit_exceeded"}}"#;
        let p = preset("custom");
        assert_eq!(classify(&p, 413, body), ErrorClass::TooLarge);
        assert_eq!(
            server_message(body),
            "Request too large for model `q` service tier `on_demand`: Limit 8000, Requested 8676"
        );
        let long = r#"{"error":{"message":"This model's maximum context length is 8192 tokens"}}"#;
        assert_eq!(classify(&p, 400, long), ErrorClass::TooLarge);
        let other = r#"{"error":{"message":"no such option"}}"#;
        assert_eq!(classify(&p, 400, other), ErrorClass::Other);
        assert_eq!(classify(&p, 429, long), ErrorClass::RateLimit);
    }

    #[test]
    fn openai_quota_arrives_as_429_with_code() {
        let body = r#"{"error":{"code":"insufficient_quota","message":"You exceeded your current quota"}}"#;
        assert_eq!(classify(&preset("openai"), 429, body), ErrorClass::Quota);
        assert_eq!(
            classify(
                &preset("openai"),
                429,
                r#"{"error":{"code":"rate_limit_exceeded"}}"#
            ),
            ErrorClass::RateLimit
        );
    }

    #[test]
    fn deepseek_and_openrouter_402_is_quota() {
        assert_eq!(
            classify(&preset("deepseek"), 402, "Insufficient Balance"),
            ErrorClass::Quota
        );
        assert_eq!(classify(&preset("openrouter"), 402, ""), ErrorClass::Quota);
    }

    #[test]
    fn anthropic_credit_message_is_quota_and_529_is_server() {
        let body =
            r#"{"error":{"message":"Your credit balance is too low to access the Anthropic API"}}"#;
        assert_eq!(classify(&preset("anthropic"), 400, body), ErrorClass::Quota);
        assert_eq!(
            classify(&preset("anthropic"), 529, "overloaded"),
            ErrorClass::Server
        );
    }

    #[test]
    fn auth_server_and_other() {
        assert_eq!(classify(&preset("custom"), 401, ""), ErrorClass::Auth);
        assert_eq!(classify(&preset("custom"), 502, ""), ErrorClass::Server);
        assert_eq!(classify(&preset("custom"), 400, ""), ErrorClass::Other);
    }

    const GEMINI_ARRAY: &str = r#"[{"error":{"code":429,"message":"Quota exceeded","status":"RESOURCE_EXHAUSTED","details":[{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"33s"}]}}]"#;

    #[test]
    fn gemini_json_array_error_body_is_classified_by_status_and_body() {
        let p = preset("gemini");
        // A per-minute limit is a rate limit; only daily caps or billing messages are quota.
        assert_eq!(classify(&p, 429, GEMINI_ARRAY), ErrorClass::RateLimit);
        let daily = r#"[{"error":{"code":429,"status":"RESOURCE_EXHAUSTED","message":"Quota exceeded for metric GenerateRequestsPerDayPerProject"}}]"#;
        assert_eq!(classify(&p, 429, daily), ErrorClass::Quota);
        // Without a body hit the 429 status alone is a rate limit.
        assert_eq!(classify(&p, 429, "[]"), ErrorClass::RateLimit);
        assert_eq!(classify(&p, 503, "[{\"error\":{}}]"), ErrorClass::Server);
    }

    #[test]
    fn embedded_error_reads_array_and_object_payloads() {
        let p = preset("gemini");
        let e = embedded_error(&p, GEMINI_ARRAY).expect("error");
        assert_eq!(
            (e.status, e.class, e.retry_after),
            (429, ErrorClass::RateLimit, Some(33))
        );
        let e = embedded_error(&p, r#"{"error":{"code":503,"status":"UNAVAILABLE"}}"#).expect("e");
        assert_eq!((e.status, e.class), (503, ErrorClass::Server));
        assert!(embedded_error(&p, r#"{"choices":[]}"#).is_none());
        assert!(embedded_error(&p, "not json").is_none());
    }

    #[test]
    fn anthropic_error_event_maps_type_to_status() {
        let p = preset("anthropic");
        let e = embedded_error(
            &p,
            r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#,
        )
        .expect("error");
        assert_eq!(e.class, ErrorClass::Server);
    }

    #[test]
    fn server_messages_are_found_and_shortened() {
        assert_eq!(
            server_message(r#"{"error":{"message":"no  such\nmodel"}}"#),
            "no such model"
        );
        assert_eq!(server_message(r#"[{"error":{"message":"a"}}]"#), "a");
        assert_eq!(server_message(r#"{"error":"b"}"#), "b");
        assert_eq!(server_message("<html>502</html>"), "");
        let long = format!(r#"{{"message":"{}"}}"#, "x".repeat(900));
        assert_eq!(server_message(&long).chars().count(), MAX_MESSAGE + 1);
    }

    #[test]
    fn retry_after_header_parsing() {
        assert_eq!(parse_retry_after("5"), Some(5));
        assert_eq!(parse_retry_after(" 12 "), Some(12));
        assert_eq!(parse_retry_after("1.2"), Some(2));
        assert_eq!(parse_retry_after("0"), Some(0));
        assert_eq!(parse_retry_after("-3"), None);
        assert_eq!(parse_retry_after("NaN"), None);
        assert_eq!(parse_retry_after("Wed, 21 Oct 2026 07:28:00 GMT"), None);
        assert_eq!(parse_retry_after("99999999"), Some(MAX_HINT_SECS));
        assert_eq!(retry_delay_from_body(GEMINI_ARRAY), Some(33));
        assert_eq!(retry_delay_from_body("{}"), None);
    }
}
