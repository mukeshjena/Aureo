//! Which language the person speaks, for the few sentences Pilot says without a model.

pub mod strings;
pub mod work;

use crate::pilot::gate::{has, words};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tongue {
    #[default]
    English,
    Hindi,
    /// Hindi in Latin letters, as most people type and many recognisers write it.
    Hinglish,
}

/// Words that hardly ever stand in an English sentence.
const HINGLISH: &str = "hai|hain|kya|karo|kar|kardo|karna|mera|meri|mujhe|mujhko|nahi|nahin|aur|\
kitna|kitni|kitne|baje|bajao|lagao|laga|batao|bata|dikhao|kholo|khol|chalao|chalu|bhejo|kaise|\
kahan|kaun|kaunsa|abhi|aaj|thoda|phir|dobara|haan|ruko|bolo|sunao|padho|karke|wala|wali|yeh|woh|\
tareekh|hoga|raha|rahi|banao|bana|bas|theek|jao|kyun|kab";

pub fn of(said: &str) -> Tongue {
    if said
        .chars()
        .any(|c| ('\u{900}'..='\u{97f}').contains(&c) && c != '\u{964}')
    {
        Tongue::Hindi
    } else if has(&words(said), HINGLISH) {
        Tongue::Hinglish
    } else {
        Tongue::English
    }
}

impl Tongue {
    /// The sentence in this language, out of English, Hindi and Hinglish.
    pub fn pick(self, all: [&'static str; 3]) -> &'static str {
        match self {
            Self::English => all[0],
            Self::Hindi => all[1],
            Self::Hinglish => all[2],
        }
    }

    /// The same with `{}` filled in.
    pub fn fill(self, all: [&'static str; 3], what: &str) -> String {
        self.pick(all).replace("{}", what)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_is_told_from_the_words() {
        for (said, tongue) in [
            ("what time is it", Tongue::English),
            ("play some music", Tongue::English),
            ("kitne baje hain", Tongue::Hinglish),
            ("torch jalao aur volume kam karo", Tongue::Hinglish),
            ("समय क्या हुआ", Tongue::Hindi),
        ] {
            assert_eq!(of(said), tongue, "{said}");
        }
    }
}
