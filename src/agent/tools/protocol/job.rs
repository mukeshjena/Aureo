//! `<aureo:job name="b1x…"/>`: a look at a command in the background, waiting for it, or its end.

use super::body::attr;
use super::Action;

/// Seconds waited when no number is given, and the most.
const WAIT: u64 = 60;
const MOST: u64 = 600;
/// Numbers above this are meant as milliseconds.
const MILLIS: u64 = 3600;

/// Other names models give the tag, without `_` and in small letters.
const LOOKS: [&str; 9] = [
    "job",
    "jobs",
    "output",
    "joboutput",
    "bashoutput",
    "taskoutput",
    "getoutput",
    "tail",
    "logs",
];
const WAITS: [&str; 4] = ["wait", "waitjob", "jobwait", "waitfor"];
const STOPS: [&str; 10] = [
    "stop",
    "kill",
    "killshell",
    "killbash",
    "killjob",
    "stopjob",
    "jobstop",
    "jobkill",
    "taskstop",
    "killtask",
];
/// Attributes that may hold the name.
const NAMES: [&str; 8] = [
    "name", "id", "job", "job_id", "bash_id", "shell_id", "task_id", "path",
];

fn plain(name: &str) -> String {
    name.replace('_', "").to_lowercase()
}

pub fn is_job(name: &str) -> bool {
    let n = plain(name);
    let n = n.as_str();
    LOOKS.contains(&n) || WAITS.contains(&n) || STOPS.contains(&n)
}

fn is_yes(value: &str) -> bool {
    !matches!(value.trim(), "no" | "false" | "0" | "")
}

/// Whether one of these attributes says yes.
pub fn says_yes(tag: &str, names: &[&str]) -> bool {
    let mut values = names.iter().filter_map(|n| attr(tag, n));
    values.any(|v| is_yes(&v))
}

fn seconds(value: &str) -> u64 {
    let digits: String = value
        .trim()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let n = match digits.parse::<u64>() {
        Ok(n) if n > MILLIS || value.trim().ends_with("ms") => n / 1000,
        Ok(n) if value.trim().ends_with('m') => n * 60,
        Ok(n) => n,
        Err(_) => WAIT,
    };
    n.clamp(1, MOST)
}

/// The action of a tag for which `is_job` is true.
pub fn read(name: &str, tag: &str) -> Action {
    let kind = plain(name);
    let stop = STOPS.contains(&kind.as_str()) || says_yes(tag, &["stop", "kill"]);
    let given = ["wait", "timeout", "seconds"]
        .iter()
        .find_map(|n| attr(tag, n))
        .filter(|v| is_yes(v));
    let wait = match given {
        Some(v) => Some(seconds(&v)),
        None => WAITS.contains(&kind.as_str()).then_some(WAIT),
    };
    Action::Job {
        name: NAMES
            .iter()
            .find_map(|n| attr(tag, n))
            .unwrap_or_default()
            .trim()
            .to_string(),
        wait: wait.filter(|_| !stop),
        stop,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{parse, Action};

    fn job(name: &str, wait: Option<u64>, stop: bool) -> Action {
        let name = name.into();
        Action::Job { name, wait, stop }
    }

    #[test]
    fn looks_waits_and_stops_are_read() {
        for (tag, want) in [
            ("<aureo:job name=\"b1\"/>", job("b1", None, false)),
            (
                "<aureo:job name=\"b1\" wait=\"120\"/>",
                job("b1", Some(120), false),
            ),
            (
                "<aureo:job name=\"b1\" wait=\"yes\"/>",
                job("b1", Some(60), false),
            ),
            (
                "<aureo:job name=\"b1\" wait=\"no\"/>",
                job("b1", None, false),
            ),
            (
                "<aureo:job name=\"b1\" stop=\"yes\"/>",
                job("b1", None, true),
            ),
            ("<aureo:job/>", job("", None, false)),
            ("<aureo:BashOutput bash_id=\"b1\"/>", job("b1", None, false)),
            (
                "<aureo:wait job=\"b1\" timeout=\"30000\"/>",
                job("b1", Some(30), false),
            ),
            (
                "<aureo:wait name=\"b1\" timeout=\"5m\"/>",
                job("b1", Some(300), false),
            ),
            (
                "<aureo:wait name=\"b1\" seconds=\"9999999\"/>",
                job("b1", Some(600), false),
            ),
            (
                "<aureo:kill_shell shell_id=\"b1\">\n</aureo:kill_shell>",
                job("b1", None, true),
            ),
        ] {
            let p = parse(tag);
            assert_eq!(p.actions, [want], "{tag}");
            assert!(p.errors.is_empty() && p.prose.is_empty(), "{tag}");
        }
        assert!(!job("b1", None, true).needs_a_yes());
    }

    #[test]
    fn a_command_can_be_sent_to_the_background_in_two_ways() {
        for (tag, want) in [
            ("background=\"yes\"", true),
            ("run_in_background=\"true\"", true),
            ("background=\"no\"", false),
            ("about=\"x\"", false),
        ] {
            let p = parse(&format!("<aureo:run {tag}>\nmake\n</aureo:run>"));
            let is = matches!(&p.actions[0], Action::Run { background, .. } if *background == want);
            assert!(is, "{tag}");
        }
    }
}
