//! Running a command in the project folder. The person has said yes before this is called.

use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::agent::jobs::{self, Job};
use crate::terminal::{address, session};

pub use crate::terminal::machine::{possible, ready};

/// Longest a command of a chat may take, unless it turns out to be a server.
pub const LIMIT: Duration = Duration::from_secs(600);
/// Longest the agent waits for a command; then it goes on in the background.
pub const PATIENCE: Duration = Duration::from_secs(120);
/// How long a command that goes to the background is watched first: a wrong one fails at once.
/// A chat hears nothing of it later, so there it is longer.
const SETTLE: Duration = Duration::from_secs(3);
const SETTLE_CHAT: Duration = Duration::from_secs(6);
/// What a program needs to let go of its port.
const LET_GO: Duration = Duration::from_millis(1200);
/// How long a program must have named its address before it counts as a server.
const SERVES: Duration = Duration::from_millis(1500);
/// Bytes of output looked at when it has ended, and while it runs.
const WHOLE: usize = 60_000;
const NEWEST: usize = 3_000;
/// What programs say when an earlier copy still holds their port.
const TAKEN: [&str; 3] = ["EADDRINUSE", "address already in use", "is already in use"];

/// A command that is over, or was left running.
#[derive(Debug, Default)]
pub struct Ran {
    /// Exit code; `None` when it was ended early, never began or goes on.
    pub code: Option<i32>,
    pub output: String,
    /// Why it was ended early or never began.
    pub why: Option<String>,
    /// It goes on in the background; the address when it serves one.
    pub left: Option<Option<String>>,
    /// Why it went there.
    pub moved: Option<Moved>,
}

/// Why a command went to the background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    /// It was started for it.
    Asked,
    /// It answers at an address, so it will not end.
    Serves,
    /// It took longer than the agent waits.
    Slow,
    /// The person sent it there.
    Person,
}

/// What to run, for which project.
#[derive(Clone, Copy)]
pub struct Order<'a> {
    pub dir: &'a Path,
    pub line: &'a str,
    pub project: &'a str,
    /// Leave it running.
    pub background: bool,
    /// Keeps its output and watches it in the background. A chat has none.
    pub job: Option<&'a Arc<Job>>,
    /// How long it may take here. Then it goes to the background, or ends when it has no job.
    pub patience: Duration,
}

/// Text without colour codes and without lines that were overwritten in place.
pub fn plain(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' if chars.peek() == Some(&'[') => {
                chars.next();
                while chars.next().is_some_and(|c| !c.is_ascii_alphabetic()) {}
            }
            '\r' if chars.peek() == Some(&'\n') => {}
            '\r' => {
                let line = out.rfind('\n').map_or(0, |n| n + 1);
                out.truncate(line);
            }
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// Runs the order. `tell` gets the newest output as it comes; `stop` ends it early. A program
/// that turns out to be a server is left running in the terminal.
pub async fn run(order: Order<'_>, tell: impl Fn(String), stop: impl Future<Output = ()>) -> Ran {
    tokio::pin!(stop);
    // Starting the same thing again means replacing it.
    if jobs::make_room(order.project, Some(order.line)) {
        tokio::time::sleep(LET_GO).await;
    }
    let first = once(order, &tell, stop.as_mut()).await;
    let taken = TAKEN.iter().any(|t| first.output.contains(t));
    // An earlier server of this project may hold the port: it makes room.
    if first.code.is_some_and(|c| c != 0) && taken && jobs::make_room(order.project, None) {
        tokio::time::sleep(LET_GO).await;
        return once(order, &tell, stop).await;
    }
    first
}

/// Resolves once the person sends the command to the background.
async fn pushed(job: Option<&Arc<Job>>) {
    match job {
        Some(job) => job.pushed().await,
        None => std::future::pending().await,
    }
}

async fn once(
    order: Order<'_>,
    tell: &impl Fn(String),
    mut stop: impl Future<Output = ()> + Unpin,
) -> Ran {
    // Of several lines, those after one that failed are not run.
    let several = cfg!(not(windows)) && order.line.contains('\n');
    let line = if several {
        format!("{}{}", jobs::STRICT, order.line)
    } else {
        order.line.to_string()
    };
    let tap = order
        .job
        .cloned()
        .map(|job| -> session::Tap { Box::new(move |bytes| job.log.add(bytes)) });
    let s = match session::quiet(order.dir, &line, Some(order.project), tap) {
        Ok(s) => s,
        Err(e) => {
            return Ran {
                why: Some(format!("It could not be started: {e}")),
                ..Ran::default()
            }
        }
    };
    if let Some(job) = order.job {
        job.begin(&s);
    }
    let (mut news, mut end) = (s.news(), s.end());
    let began = tokio::time::Instant::now();
    let mut named: Option<tokio::time::Instant> = None;
    let mut tick = tokio::time::interval(Duration::from_millis(250));
    let mut fresh = false;
    let mut pushed = std::pin::pin!(pushed(order.job));
    let mut by_hand = false;
    let settle = match order.job {
        Some(_) => SETTLE,
        None => SETTLE_CHAT,
    };
    let whole = || {
        if let Some(job) = order.job {
            return job.log.after(0, WHOLE).text;
        }
        let text = plain(&s.newest(WHOLE));
        if s.is_cut() || text.len() >= WHOLE {
            format!("[earlier output left out]\n{text}")
        } else {
            text
        }
    };
    // The same as a result: what is in it need not be shown again.
    let result = || match order.job {
        Some(job) => job.look(WHOLE).text,
        None => whole(),
    };
    let ended = |why: String| Ran {
        why: Some(why),
        output: result(),
        ..Ran::default()
    };
    loop {
        tokio::select! {
            _ = end.changed() => {}
            _ = news.changed() => { fresh = true; continue; }
            () = &mut stop => {
                s.kill();
                return ended("The person stopped it.".into());
            }
            () = &mut pushed, if !by_hand => by_hand = true,
            _ = tick.tick() => {}
        }
        if let Some(code) = s.ended() {
            return Ran {
                code,
                output: result(),
                ..Ran::default()
            };
        }
        let newest = plain(&s.newest(NEWEST));
        if fresh {
            fresh = false;
            tell(newest.clone());
            if named.is_none() && !address::find(&newest).is_empty() {
                named = Some(tokio::time::Instant::now());
            }
        }
        let serves = named.is_some_and(|t| t.elapsed() > SERVES);
        let slow = began.elapsed() > order.patience;
        let moved = if by_hand {
            Some(Moved::Person)
        } else if order.background && began.elapsed() > settle {
            Some(Moved::Asked)
        } else if slow && order.job.is_some() {
            Some(Moved::Slow)
        } else {
            None
        };
        if serves || moved.is_some() {
            let at = address::serving(&whole()).await;
            // It may have ended while its address was tried.
            if s.alive() && (at.is_some() || moved.is_some()) {
                session::list(&s);
                return Ran {
                    output: result(),
                    left: Some(at.map(|a| a.url)),
                    moved: moved.or(Some(Moved::Serves)),
                    ..Ran::default()
                };
            }
        }
        if slow && order.job.is_none() {
            s.kill();
            return ended(format!(
                "It was still running after {} seconds and was ended. Use <aureo:run background=\"yes\"> \
for programs that go on for ever.",
                order.patience.as_secs()
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(line: &str, background: bool, stop_after: Option<u64>) -> Ran {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let stop = async move {
            match stop_after {
                Some(ms) => tokio::time::sleep(Duration::from_millis(ms)).await,
                None => std::future::pending().await,
            }
        };
        let order = Order {
            dir: &std::env::temp_dir(),
            line,
            project: "shell-tests",
            background,
            job: None,
            patience: LIMIT,
        };
        rt.block_on(run(order, |_| {}, stop))
    }

    #[test]
    fn output_and_exit_code_come_back() {
        let r = go(
            "echo \"two words\" && echo wrong 1>&2 && exit 3",
            false,
            None,
        );
        assert_eq!(r.code, Some(3), "{r:?}");
        assert!(r.output.contains("two words") && r.output.contains("wrong"));
        assert!(go("no-such-program-here", false, None).code != Some(0));
    }

    #[test]
    fn stopping_ends_everything_it_started() {
        let long = if cfg!(windows) {
            "ping -n 30 127.0.0.1"
        } else {
            "sleep 30; echo x"
        };
        let began = std::time::Instant::now();
        let r = go(long, false, Some(400));
        assert!(r.code.is_none() && r.why.is_some());
        assert!(began.elapsed().as_secs() < 10);
    }

    #[test]
    fn a_background_command_is_left_running() {
        let long = if cfg!(windows) {
            "ping -n 60 127.0.0.2"
        } else {
            "sleep 60"
        };
        let r = go(long, true, None);
        assert_eq!(r.left, Some(None), "{r:?}");
        let running = || session::rows().iter().any(|r| r.title == long && r.alive);
        assert!(running());
        assert!(jobs::make_room("shell-tests", Some(long)));
        assert!(!running());
    }

    #[test]
    fn colours_and_progress_bars_are_left_out() {
        assert_eq!(
            plain(b"\x1b[31mred\x1b[0m\r\n10%\r90%\rdone\n"),
            "red\ndone\n"
        );
    }
}
