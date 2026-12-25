//! How hard a model thinks before it answers: the levels each model takes, as the services list
//! them, and the one that is used until the person picks one.

pub mod catalog;
mod send;

pub use send::apply;

use crate::config::{Preset, Thinking};
use catalog::Catalog;

/// Models without levels only know these two.
const OFF: &str = "off";
const ON: &str = "on";

/// What a model takes, from the least to the most.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Efforts {
    pub levels: Vec<String>,
    /// What the service uses when nothing is said, where that is known.
    pub default: Option<String>,
    /// The levels are the model's own, not steps the service makes out of on and off.
    pub own: bool,
    rules: Thinking,
}

fn rank(rules: &Thinking, level: &str) -> usize {
    // A level nobody heard of yet is taken for more than all others, so it is never a guess.
    let at = rules.levels.iter().position(|o| o == level);
    at.unwrap_or(rules.levels.len())
}

/// True for the levels at which long thoughts are wanted.
pub fn deep(rules: &Thinking, level: Option<&str>) -> bool {
    level.is_some_and(|l| l != ON && rank(rules, l) >= rank(rules, &rules.long))
}

/// Writes `default|levels`, as the list and the saved settings have it.
pub fn line(default: Option<&str>, levels: &[String]) -> String {
    format!("{}|{}", default.unwrap_or_default(), levels.join(","))
}

impl Efforts {
    /// Reads what `line` wrote.
    fn read(rules: &Thinking, line: &str) -> Self {
        let (default, levels) = line.split_once('|').unwrap_or_default();
        let mut levels: Vec<String> = levels
            .split(',')
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();
        levels.sort_by_key(|l| rank(rules, l));
        Self {
            levels,
            default: Some(default.to_string()).filter(|d| !d.is_empty()),
            own: false,
            rules: rules.clone(),
        }
    }

    fn rank(&self, level: &str) -> usize {
        rank(&self.rules, level)
    }

    fn has(&self, level: &str) -> bool {
        self.levels.iter().any(|l| l == level)
    }

    /// Whether there is more to choose than on and off.
    fn graded(&self) -> bool {
        self.levels.iter().any(|l| l != OFF && l != ON)
    }

    /// The least thinking that still gives a sound answer; off only where nothing lies between
    /// or where the service itself begins with that.
    pub fn least(&self) -> Option<&str> {
        let low = self.rank(&self.rules.small);
        let begins = self.default.as_deref().filter(|d| self.has(d));
        if let Some(d) = begins.filter(|d| self.rank(d) < low) {
            return Some(d);
        }
        let graded = self.graded();
        let mut fit = self.levels.iter().filter(|l| match l.as_str() {
            OFF => !graded,
            l => self.rank(l) >= low,
        });
        fit.next().map(String::as_str)
    }

    /// The level for a picked one, which may have been picked for another model.
    pub fn fit(&self, picked: &str) -> Option<&str> {
        if let Some(l) = self.levels.iter().find(|l| *l == picked) {
            return Some(l);
        }
        if !self.graded() || picked == ON {
            return None;
        }
        let below = |l: &&String| *l != OFF && self.rank(l) <= self.rank(picked);
        let near = self.levels.iter().rfind(below).map(String::as_str);
        near.or_else(|| self.least())
    }

    /// The level when nobody picked one, less for small work. It never asks for more than the
    /// service would use by itself; `None` leaves the choice to the service.
    pub fn auto(&self, small: bool) -> Option<&str> {
        if !self.graded() {
            return None;
        }
        let rules = &self.rules;
        let low = self.rank(&rules.small);
        let most = if small { low } else { self.rank(&rules.usual) };
        let within = |l: &&String| (low..=most).contains(&self.rank(l));
        let level = self.levels.iter().rfind(within).map(String::as_str);
        let level = level.or_else(|| self.least())?;
        let enough = |d: &String| self.rank(d) <= self.rank(level);
        (!self.default.as_ref().is_some_and(enough)).then_some(level)
    }

    /// The level for coding and making files when nobody picked one. Quality comes first there,
    /// so it may be more than the service would use by itself.
    pub fn work(&self, small: bool) -> Option<&str> {
        let rules = &self.rules;
        let most = self.rank(if small {
            &rules.work_small
        } else {
            &rules.work
        });
        let fit = |l: &&String| *l != OFF && *l != ON && self.rank(l) <= most;
        let level = self.levels.iter().rfind(fit)?;
        (self.default.as_ref() != Some(level)).then_some(level)
    }
}

/// What a model takes on this service. `told` is what the service said itself; else it is
/// looked up in the public list.
pub fn efforts(
    rules: &Thinking,
    list: &Catalog,
    preset: &Preset,
    model: &str,
    told: Option<&str>,
) -> Efforts {
    if preset.effort_param.is_none() {
        return Efforts::default();
    }
    if !preset.effort_levels.is_empty() {
        let line = line(preset.default_effort.as_deref(), &preset.effort_levels);
        return Efforts::read(rules, &line);
    }
    let listed = list.find(model, preset.hosted);
    let listed = listed
        .map(|r| Efforts::read(rules, &r.levels))
        .unwrap_or_default();
    let mut e = match told {
        Some(line) => {
            let e = Efforts::read(rules, line);
            let default = e.default.clone().or(listed.default);
            Efforts { default, ..e }
        }
        None => listed,
    };
    if e.graded() {
        e.own = true;
    } else if !e.levels.is_empty() && !preset.effort_steps.is_empty() {
        let off = e.has(OFF).then(|| OFF.to_string());
        e.default.clone_from(&off);
        e.levels = off.into_iter().chain(preset.effort_steps.clone()).collect();
    } else if !send::switches(preset) {
        return Efforts::default();
    }
    e
}

/// The words of a service that does not take the level it was sent.
pub fn refused(status: u16, message: &str) -> bool {
    let words = message.to_lowercase();
    let about = ["reasoning", "effort", "thinking", "output_config"];
    matches!(status, 400 | 422) && about.iter().any(|w| words.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{presets::OWN_SERVER, AppConfig, PresetCatalog};

    /// A made-up list: what the app knows comes from such lists only.
    const LIST: &str = "one-5|||max|low,high,max\none-5-2025-08-07|||max|low,high\n\
        two-3|||medium|low,medium,high,max\ntwo-2||||off,on\ntwo-pro||||on\n\
        lite-1|||minimal|minimal,low,medium,high\nplain-1||||\nnew-1|||high|low,high,ultra";

    fn rules() -> Thinking {
        AppConfig::load().expect("config").thinking
    }

    fn of(preset: &str, model: &str, told: Option<&str>) -> Efforts {
        let all = PresetCatalog::load(Some(OWN_SERVER)).expect("presets");
        let list = Catalog::read(LIST);
        efforts(
            &rules(),
            &list,
            all.get(preset).expect("preset"),
            model,
            told,
        )
    }

    #[test]
    fn levels_come_from_the_lists() {
        assert_eq!(
            of("zai", "maker/One-5:free", None).levels,
            ["low", "high", "max"]
        );
        assert_eq!(
            of("openai", "one-5", Some("|low,high")).levels,
            ["low", "high"]
        );
        // What a service leaves out about itself is taken from the public list.
        let told = of("openai", "one-5", Some("|low,high"));
        assert_eq!(told.default.as_deref(), Some("max"));
        assert!(of("openai", "plain-1", None).levels.is_empty());
        assert!(of("custom", "my-own-model", None).levels.is_empty());
        assert!(of("siliconflow", "one-5", None).levels.is_empty());
        // A level that is new to the app can be picked, but is never a guess.
        let new = of("openai", "new-1", None);
        assert_eq!(new.levels, ["low", "high", "ultra"]);
        assert_eq!(
            (new.auto(false), new.fit("max")),
            (Some("low"), Some("high"))
        );
    }

    #[test]
    fn on_and_off_become_what_the_service_makes_of_them() {
        assert_eq!(of("zai", "two-2", None).levels, ["off", "on"]);
        let steps = of("anthropic", "two-2", None);
        assert_eq!(steps.levels, ["off", "low", "medium", "high"]);
        assert!(!steps.own && of("anthropic", "two-3", None).own);
        // It does not think unless asked to, and that stays so.
        assert_eq!((steps.auto(false), steps.least()), (None, Some("off")));
        assert_eq!(
            of("gemini", "two-pro", None).levels,
            ["low", "medium", "high"]
        );
        assert!(of("custom", "two-2", None).levels.is_empty());
    }

    #[test]
    fn nobody_picked_a_level() {
        // It would think as long as it can.
        assert_eq!(of("zai", "one-5", None).auto(false), Some("low"));
        // Medium is its own choice already, and small work needs less.
        let two = of("anthropic", "two-3", None);
        assert_eq!((two.auto(false), two.auto(true)), (None, Some("low")));
        // What thinks little by itself is not made to think more.
        let lite = of("gemini", "lite-1", None);
        assert_eq!((lite.auto(false), lite.least()), (None, Some("minimal")));
        // Work may ask for more than that.
        assert_eq!(
            (lite.work(false), lite.work(true)),
            (Some("high"), Some("medium"))
        );
        assert_eq!((two.work(false), two.work(true)), (Some("high"), None));
        assert_eq!(of("zai", "two-2", None).work(false), None);
        // A server of the person's own has its levels in its preset.
        let own = of("own_server", "any", None);
        assert_eq!((own.auto(false), own.auto(true)), (None, Some("low")));
    }

    #[test]
    fn a_level_picked_for_another_model_fits() {
        let one = of("zai", "one-5", None);
        assert_eq!(
            (one.fit("medium"), one.fit("xhigh")),
            (Some("low"), Some("high"))
        );
        assert_eq!((one.fit("off"), one.fit("on")), (Some("low"), None));
        assert_eq!(Efforts::default().fit("high"), None);
        assert_eq!(of("zai", "two-2", None).least(), Some("off"));
        assert!(deep(&rules(), Some("high")) && !deep(&rules(), Some("medium")));
        assert!(!deep(&rules(), Some("on")) && !deep(&rules(), None));
    }

    #[test]
    fn a_refused_level_is_known_by_its_words() {
        assert!(refused(400, "Unsupported value: 'reasoning_effort'"));
        assert!(!refused(400, "maximum context length") && !refused(500, "thinking"));
    }
}
