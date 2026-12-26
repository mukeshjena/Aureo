//! Setting up the phone's terminal: fetch the system, unpack it, make it usable, add the basic
//! tools. More tools are listed in `tools`.

#[cfg(any(target_os = "android", test))]
mod files;
mod list;
#[cfg(target_os = "android")]
mod phone;
mod scripts;
pub mod tools;

/// How far the set-up is.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Default)]
pub enum State {
    /// Nothing is there yet.
    #[default]
    Missing,
    Busy {
        step: Step,
        /// 0.0 to 1.0 of everything there is to do. It never goes back.
        done: f32,
        /// What is going on.
        line: String,
    },
    Removing,
    Failed(String),
    Ready,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Fetch,
    Unpack,
    Tools,
}

/// Where in the whole a step begins and ends, by how long it usually takes.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn whole(step: Step, part: f32, only_tools: bool) -> f32 {
    let (from, to) = match (step, only_tools) {
        (Step::Fetch, _) => (0.0, 0.3),
        (Step::Unpack, _) => (0.3, 0.45),
        (Step::Tools, false) => (0.45, 1.0),
        (Step::Tools, true) => (0.0, 1.0),
    };
    from + (to - from) * part.clamp(0.0, 1.0)
}

/// A line of the installer in words for people; nothing for the many that say little.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn plainly(line: &str) -> Option<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let name = |at: usize| words.get(at).map(|w| w.split(':').next().unwrap_or(w));
    match *words.first()? {
        "Setting" => Some(format!("Setting up {}", name(2)?)),
        "Unpacking" => Some(format!("Adding {}", name(1)?)),
        w if w.starts_with("Get:") => {
            match words.iter().position(|w| w.ends_with("64") || *w == "all") {
                Some(at)
                    if words.len() > at + 1
                        && !line.contains("InRelease")
                        && !line.contains("Packages") =>
                {
                    Some(format!("Downloading {}", name(at + 1)?))
                }
                _ => Some("Reading the list of packages".into()),
            }
        }
        _ => None,
    }
}

#[cfg(not(target_os = "android"))]
mod computer {
    use super::State;

    /// A computer has its own shell; there is nothing to set up.
    pub fn state() -> State {
        State::Ready
    }

    pub fn start() {}

    pub fn remove() {}

    pub fn size() -> Option<u64> {
        None
    }

    pub fn save() {}

    pub fn saved() -> Option<(String, u64)> {
        None
    }

    pub fn restore() {}
}
#[cfg(not(target_os = "android"))]
pub use computer::{remove, restore, save, saved, size, start, state};

#[cfg(target_os = "android")]
pub use phone::{ready, refresh, remove, restore, save, saved, size, start, state};

/// Bytes that are free where the app keeps its things.
pub fn free() -> Option<u64> {
    #[cfg(unix)]
    {
        let at = crate::terminal::machine::home();
        let place = at.ancestors().find(|p| p.exists())?;
        let v = nix::sys::statvfs::statvfs(place).ok()?;
        #[allow(clippy::unnecessary_cast)]
        Some(v.blocks_available() as u64 * v.fragment_size() as u64)
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// Sets everything up and says how far it is, until commands can be run.
pub async fn wait(tell: impl Fn(String)) -> Result<(), String> {
    start();
    loop {
        match state() {
            State::Ready => return Ok(()),
            State::Failed(why) => return Err(why),
            State::Missing | State::Removing => start(),
            State::Busy { done, .. } => {
                let name = crate::config::code_strings::SETTING_UP_LINUX;
                tell(format!("{name} {:.0}%", (done * 100.0).floor()));
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_only_goes_forward() {
        let all = [
            whole(Step::Fetch, 0.0, false),
            whole(Step::Fetch, 1.0, false),
            whole(Step::Unpack, 0.5, false),
            whole(Step::Tools, 0.0, false),
            whole(Step::Tools, 2.0, false),
        ];
        assert!(all.windows(2).all(|w| w[0] <= w[1]), "{all:?}");
        assert_eq!((all[0], all[4]), (0.0, 1.0));
    }

    #[test]
    fn installer_lines_become_words() {
        let say = |l: &str| plainly(l).unwrap_or_default();
        assert_eq!(
            say("Get:12 http://ports.ubuntu.com/ubuntu-ports noble/main arm64 git arm64 1:2.43 [3 MB]"),
            "Downloading git"
        );
        assert_eq!(
            say("Get:1 http://ports.ubuntu.com/ubuntu-ports noble InRelease [256 kB]"),
            "Reading the list of packages"
        );
        assert_eq!(say("Setting up libc6:arm64 (2.39) ..."), "Setting up libc6");
        assert_eq!(say("Unpacking curl (8.5) ..."), "Adding curl");
        assert_eq!(say("Reading state information..."), "");
    }
}
