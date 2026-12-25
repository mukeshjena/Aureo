//! The conditions of SUMIF, COUNTIFS and their like: "Food", ">=100", "<>x".

use std::cmp::Ordering;

use super::Val;

pub struct Rule {
    sign: &'static str,
    wanted: Val,
}

impl Rule {
    /// Nothing for patterns with stars, which are not understood here.
    pub fn of(said: &Val) -> Option<Self> {
        let Val::Text(text) = said else {
            let wanted = said.clone();
            return Some(Self { sign: "=", wanted });
        };
        if text.contains(['*', '?', '~']) {
            return None;
        }
        let signs = ["<=", ">=", "<>", "<", ">", "="];
        let sign = signs.into_iter().find(|s| text.starts_with(s));
        let rest = text[sign.map_or(0, str::len)..].trim();
        let wanted = match rest.parse() {
            Ok(n) => Val::Num(n),
            Err(_) => Val::Text(rest.to_string()),
        };
        let sign = sign.unwrap_or("=");
        Some(Self { sign, wanted })
    }

    /// Whether an empty cell can be meant, which nobody hands over.
    pub fn means_empty(&self) -> bool {
        self.sign == "<>" || matches!(&self.wanted, Val::Text(t) if t.is_empty())
    }

    pub fn fits(&self, cell: &Val) -> bool {
        let order = match (cell, &self.wanted) {
            (Val::Num(a), Val::Num(b)) => a.partial_cmp(b),
            (Val::Text(a), Val::Text(b)) => Some(a.to_lowercase().cmp(&b.to_lowercase())),
            (Val::Empty, Val::Text(t)) if t.is_empty() => Some(Ordering::Equal),
            // Words are never larger or smaller than numbers.
            _ => None,
        };
        match self.sign {
            "=" => order == Some(Ordering::Equal),
            "<>" => order != Some(Ordering::Equal),
            "<" => order == Some(Ordering::Less),
            ">" => order == Some(Ordering::Greater),
            "<=" => order.is_some_and(Ordering::is_le),
            _ => order.is_some_and(Ordering::is_ge),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditions_are_understood() {
        let text = |t: &str| Val::Text(t.into());
        for (rule, cell, wanted) in [
            (text("food"), text("Food"), true),
            (text("food"), Val::Empty, false),
            (text(">=100"), Val::Num(100.0), true),
            (text(">100"), Val::Num(100.0), false),
            (text(">100"), text("many"), false),
            (text("<>x"), Val::Empty, true),
            (text("5"), Val::Num(5.0), true),
            (Val::Num(5.0), Val::Num(5.0), true),
        ] {
            let got = Rule::of(&rule).expect("rule").fits(&cell);
            assert_eq!(got, wanted, "{rule:?} {cell:?}");
        }
        assert!(Rule::of(&text("Fo*")).is_none());
    }
}
