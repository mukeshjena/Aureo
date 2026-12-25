//! Per-profile spend or token cap, prices and cost math. Pure logic.

use serde::{Deserialize, Serialize};

const DAY_SECS: i64 = 86_400;

/// Length of the window a cap applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Period {
    #[default]
    Day,
    Week,
    Month,
}

impl Period {
    /// Window length in seconds (a rolling window ending now).
    pub fn secs(self) -> i64 {
        match self {
            Self::Day => DAY_SECS,
            Self::Week => 7 * DAY_SECS,
            Self::Month => 30 * DAY_SECS,
        }
    }

    /// Short stable code used by the editor.
    pub fn code(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
        }
    }

    /// Inverse of `code`; unknown codes fall back to a day.
    pub fn from_code(s: &str) -> Self {
        match s {
            "week" => Self::Week,
            "month" => Self::Month,
            _ => Self::Day,
        }
    }
}

/// What the cap counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CapKind {
    #[default]
    Tokens,
    Money,
}

/// Optional cap, prices and list prices of one profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ProfileCfg {
    /// Cap amount: tokens or money, by `kind`. `None` means no cap.
    pub cap: Option<f64>,
    pub kind: CapKind,
    pub period: Period,
    /// User-entered prices per million tokens.
    pub price_in: Option<f64>,
    pub price_out: Option<f64>,
    /// Prices the provider's models list reported, used when the user entered none.
    pub list_in: Option<f64>,
    pub list_out: Option<f64>,
    /// Tokens the model can read, from the same list.
    #[serde(default)]
    pub window: Option<u32>,
    /// The thinking levels that list gave for the model.
    #[serde(default)]
    pub efforts: Option<String>,
    /// Levels the service refused, and when it last did.
    #[serde(default)]
    pub refused: Vec<String>,
    #[serde(default)]
    pub refused_at: i64,
}

impl ProfileCfg {
    /// Input and output prices per million tokens, user-entered first. Both or nothing.
    pub fn prices(&self) -> Option<(f64, f64)> {
        let pin = self.price_in.or(self.list_in)?;
        let pout = self.price_out.or(self.list_out)?;
        Some((pin, pout))
    }

    /// Cost of a request, or `None` when prices are unknown.
    pub fn cost(&self, tokens_in: u32, tokens_out: u32) -> Option<f64> {
        let (pin, pout) = self.prices()?;
        crate::services::metrics::cost(tokens_in, tokens_out, Some(pin), Some(pout))
    }

    /// True when the cap is set and the usage in its window has reached it.
    /// A money cap with no recorded cost never trips.
    pub fn reached(&self, tokens_used: i64, cost_used: f64) -> bool {
        let Some(cap) = self.cap.filter(|c| *c > 0.0) else {
            return false;
        };
        match self.kind {
            CapKind::Tokens => tokens_used as f64 >= cap,
            CapKind::Money => cost_used >= cap,
        }
    }

    /// Start of the cap window ending at `now`.
    pub fn window_start(&self, now: i64) -> i64 {
        now - self.period.secs()
    }
}

/// Parses an editor field: empty clears, otherwise a non-negative number.
/// Returns `Err(())` for text that is not a number.
pub fn parse_amount(s: &str) -> Result<Option<f64>, ()> {
    let t = s.trim();
    if t.is_empty() {
        return Ok(None);
    }
    match t.replace(',', ".").parse::<f64>() {
        Ok(v) if v.is_finite() && v >= 0.0 => Ok(Some(v)),
        _ => Err(()),
    }
}

/// Number as shown in an editor field.
pub fn amount_text(v: Option<f64>) -> String {
    v.map(|x| format!("{x}")).unwrap_or_default()
}

/// Cost per chat from per-chat token rows. A chat is listed only when every profile
/// used in it has known prices, so a total is never partial or invented.
pub fn chat_costs(
    rows: &[crate::storage::repos::usage::ChatTokens],
    cfgs: &std::collections::HashMap<String, ProfileCfg>,
) -> Vec<(String, f64)> {
    let mut out: Vec<(String, Option<f64>)> = Vec::new();
    for r in rows {
        let c = cfgs.get(&r.profile_id).and_then(|cfg| {
            cfg.cost(
                u32::try_from(r.tokens_in).unwrap_or(u32::MAX),
                u32::try_from(r.tokens_out).unwrap_or(u32::MAX),
            )
        });
        match out.iter_mut().find(|(t, _)| *t == r.chat_title) {
            Some((_, acc)) => *acc = acc.zip(c).map(|(a, b)| a + b),
            None => out.push((r.chat_title.clone(), c)),
        }
    }
    out.into_iter()
        .filter_map(|(t, c)| c.map(|c| (t, c)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_cap_trips_at_limit() {
        let c = ProfileCfg {
            cap: Some(1000.0),
            ..Default::default()
        };
        assert!(!c.reached(999, 0.0));
        assert!(c.reached(1000, 0.0));
        assert!(!ProfileCfg::default().reached(i64::MAX, 1e9));
    }

    #[test]
    fn money_cap_uses_cost() {
        let c = ProfileCfg {
            cap: Some(1.0),
            kind: CapKind::Money,
            ..Default::default()
        };
        assert!(!c.reached(10_000_000, 0.5));
        assert!(c.reached(0, 1.0));
    }

    #[test]
    fn prices_prefer_user_then_list_and_need_both() {
        let mut c = ProfileCfg {
            list_in: Some(1.0),
            list_out: Some(2.0),
            ..Default::default()
        };
        assert_eq!(c.prices(), Some((1.0, 2.0)));
        c.price_in = Some(3.0);
        assert_eq!(c.prices(), Some((3.0, 2.0)));
        let only_in = ProfileCfg {
            price_in: Some(1.0),
            ..Default::default()
        };
        assert_eq!(only_in.prices(), None);
        assert_eq!(only_in.cost(10, 10), None);
    }

    #[test]
    fn cost_math() {
        let c = ProfileCfg {
            price_in: Some(2.0),
            price_out: Some(4.0),
            ..Default::default()
        };
        assert!((c.cost(1_000_000, 500_000).expect("c") - 4.0).abs() < 1e-9);
    }

    #[test]
    fn parsing_and_windows() {
        assert_eq!(parse_amount(" "), Ok(None));
        assert_eq!(parse_amount("2,5"), Ok(Some(2.5)));
        assert!(parse_amount("-1").is_err());
        assert!(parse_amount("abc").is_err());
        assert_eq!(Period::from_code("week").secs(), 7 * 86_400);
        assert_eq!(Period::from_code("zzz"), Period::Day);
        assert_eq!(
            ProfileCfg::default().window_start(100_000),
            100_000 - 86_400
        );
    }

    #[test]
    fn chat_cost_needs_all_prices() {
        use crate::storage::repos::usage::ChatTokens;
        let row = |t: &str, p: &str| ChatTokens {
            chat_title: t.into(),
            profile_id: p.into(),
            tokens_in: 1_000_000,
            tokens_out: 0,
        };
        let mut cfgs = std::collections::HashMap::new();
        cfgs.insert(
            "a".to_string(),
            ProfileCfg {
                price_in: Some(2.0),
                price_out: Some(2.0),
                ..Default::default()
            },
        );
        cfgs.insert("b".to_string(), ProfileCfg::default());
        let got = chat_costs(
            &[
                row("one", "a"),
                row("one", "a"),
                row("two", "a"),
                row("two", "b"),
            ],
            &cfgs,
        );
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, "one");
        assert!((got[0].1 - 4.0).abs() < 1e-9);
    }
}
