//! Running shells and commands. They belong to the app, not to a screen, so they go on while
//! other pages are open.

use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use tokio::io::{AsyncRead, AsyncReadExt};
#[cfg(windows)]
use tokio::process::Command;
use tokio::sync::watch;

use super::machine::{self, What};
use super::{spawn, RUNTIME};

/// Bytes of output a session remembers.
const KEPT: usize = 400_000;
/// How long output is still read after the program has ended.
const LINGER: Duration = Duration::from_millis(600);
/// Windows asks where the cursor is before it starts anything, whether or not a screen is there.
const WHERE: &[u8] = b"\x1b[6n";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Gets all output as it comes, and an empty piece when there will be no more.
pub type Tap = Box<dyn Fn(&[u8]) + Send + Sync>;

/// The newest output, and how much there has been in all.
#[derive(Default)]
struct Out {
    kept: VecDeque<u8>,
    total: u64,
    /// How much of it a screen has drawn.
    drawn: u64,
}

/// One shell or command.
pub struct Session {
    pub id: u64,
    pub title: String,
    /// The name a person gave it.
    name: Mutex<Option<String>>,
    /// The coding project it belongs to.
    pub project: Option<String>,
    pub dir: PathBuf,
    /// A person can type into it.
    pub typed: bool,
    out: Mutex<Out>,
    news: watch::Sender<u64>,
    end: watch::Sender<Option<Option<i32>>>,
    input: Mutex<Option<Box<dyn Write + Send>>>,
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    pid: Mutex<Option<u32>>,
    tap: Option<Tap>,
}

/// What a list of sessions shows about one.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: u64,
    /// What it was started as.
    pub title: String,
    /// What it is called on the screen.
    pub name: String,
    pub project: Option<String>,
    pub typed: bool,
    pub alive: bool,
    pub code: Option<i32>,
}

static SESSIONS: LazyLock<Mutex<BTreeMap<u64, Arc<Session>>>> = LazyLock::new(Mutex::default);
/// Raised whenever a session is added, removed or ends.
static CHANGES: LazyLock<watch::Sender<u64>> = LazyLock::new(|| watch::channel(0).0);

fn changed() {
    CHANGES.send_modify(|n| *n += 1);
    keep_awake();
}

/// The phone keeps the app running while a listed session is alive.
fn keep_awake() {
    static HELD: Mutex<bool> = Mutex::new(false);
    let wanted = lock(&SESSIONS).values().any(|s| s.alive());
    let mut held = lock(&HELD);
    if wanted != *held {
        *held = wanted;
        if wanted {
            crate::platform::reply_running(
                crate::config::code_strings::TERMINAL_RUNNING,
                &crate::state::session::Target::Terminal.to_string(),
            );
        } else {
            crate::platform::reply_stopped();
        }
    }
}

/// Tells when the list of sessions changes.
pub fn changes() -> watch::Receiver<u64> {
    CHANGES.subscribe()
}

pub fn rows() -> Vec<Row> {
    lock(&SESSIONS)
        .values()
        .map(|s| Row {
            id: s.id,
            title: s.title.clone(),
            name: lock(&s.name).clone().unwrap_or_else(|| s.title.clone()),
            project: s.project.clone(),
            typed: s.typed,
            alive: s.alive(),
            code: s.ended().flatten(),
        })
        .collect()
}

pub fn get(id: u64) -> Option<Arc<Session>> {
    lock(&SESSIONS).get(&id).cloned()
}

/// Gives a session another name; an empty one brings the first back.
pub fn rename(id: u64, name: &str) {
    if let Some(s) = get(id) {
        let name = name.trim();
        *lock(&s.name) = (!name.is_empty()).then(|| name.to_string());
        changed();
    }
}

/// Ends a session and takes it off the list.
pub fn close(id: u64) {
    let gone = lock(&SESSIONS).remove(&id);
    if let Some(s) = gone {
        s.kill();
        changed();
    }
}

impl Session {
    fn new(title: &str, project: Option<&str>, dir: &Path, typed: bool) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::SeqCst),
            title: title.to_string(),
            name: Mutex::default(),
            project: project.map(str::to_string),
            dir: dir.to_path_buf(),
            typed,
            out: Mutex::default(),
            news: watch::channel(0).0,
            end: watch::channel(None).0,
            input: Mutex::default(),
            master: Mutex::default(),
            pid: Mutex::default(),
            tap: None,
        }
    }

    pub fn alive(&self) -> bool {
        self.end.borrow().is_none()
    }

    /// `Some(code)` once it has ended; the code itself may be unknown.
    pub fn ended(&self) -> Option<Option<i32>> {
        *self.end.borrow()
    }

    /// Tells when there is new output.
    pub fn news(&self) -> watch::Receiver<u64> {
        self.news.subscribe()
    }

    /// Tells when it ends.
    pub fn end(&self) -> watch::Receiver<Option<Option<i32>>> {
        self.end.subscribe()
    }

    fn add(&self, bytes: &[u8]) {
        if let Some(tap) = &self.tap {
            tap(bytes);
        }
        let total = {
            let mut out = lock(&self.out);
            out.kept.extend(bytes);
            let over = out.kept.len().saturating_sub(KEPT);
            if over > 0 {
                out.kept.drain(..over);
            }
            out.total += bytes.len() as u64;
            out.total
        };
        self.news.send_replace(total);
    }

    /// Output after the first `seen` bytes, as far as it is remembered, and the new `seen`.
    pub fn since(&self, seen: u64) -> (Vec<u8>, u64) {
        let out = lock(&self.out);
        let new = usize::try_from(out.total.saturating_sub(seen)).unwrap_or(usize::MAX);
        let from = out.kept.len().saturating_sub(new);
        (out.kept.range(from..).copied().collect(), out.total)
    }

    /// What a screen that has drawn `seen` bytes draws next, the new `seen`, and whether it was
    /// drawn before: questions programs ask the terminal in there must not be answered again.
    pub fn draw(&self, seen: u64) -> (Vec<u8>, u64, bool) {
        let (mut bytes, total) = self.since(seen);
        let mut out = lock(&self.out);
        if seen < out.drawn {
            let new = usize::try_from(total - out.drawn).unwrap_or(usize::MAX);
            bytes.truncate(bytes.len().saturating_sub(new));
            return (bytes, out.drawn, true);
        }
        out.drawn = total;
        (bytes, total, false)
    }

    /// The last `bytes` of output.
    pub fn newest(&self, bytes: usize) -> Vec<u8> {
        let out = lock(&self.out);
        let from = out.kept.len().saturating_sub(bytes);
        out.kept.range(from..).copied().collect()
    }

    /// Whether the beginning of the output has been forgotten.
    pub fn is_cut(&self) -> bool {
        let out = lock(&self.out);
        out.total > out.kept.len() as u64
    }

    pub fn write(&self, bytes: &[u8]) {
        if let Some(w) = lock(&self.input).as_mut() {
            let _ = w.write_all(bytes).and_then(|()| w.flush());
        }
    }

    pub fn resize(&self, rows: u16, cols: u16) {
        if let Some(m) = lock(&self.master).as_ref() {
            let _ = m.resize(size(rows, cols));
        }
    }

    fn finish(&self, code: Option<i32>) {
        lock(&self.pid).take();
        if let Some(tap) = &self.tap {
            tap(&[]);
        }
        self.end.send_replace(Some(code));
        // The program's side of the terminal is gone; nothing can be typed any more.
        lock(&self.input).take();
        changed();
    }

    /// The same, and it counts as ended after a while even if something of it holds on.
    pub fn end_surely(self: &Arc<Self>) {
        self.kill();
        let s = self.clone();
        RUNTIME.spawn(async move {
            tokio::time::sleep(GIVE_UP).await;
            if s.alive() {
                s.finish(None);
            }
        });
    }

    /// Ends the program and everything it started.
    pub fn kill(&self) {
        if let Some(pid) = *lock(&self.pid) {
            end_all(pid);
        }
    }
}

/// How long a program that was ended may take for it.
const GIVE_UP: Duration = Duration::from_secs(4);

/// Ends a program that leads a group of its own, and everything it started.
pub fn end_all(pid: u32) {
    RUNTIME.spawn(async move {
        #[cfg(windows)]
        {
            /// Keeps a console window from flashing up.
            const NO_WINDOW: u32 = 0x0800_0000;
            let mut k = Command::new("taskkill");
            k.args(["/PID", &pid.to_string(), "/T", "/F"])
                .creation_flags(NO_WINDOW);
            let quiet = k.stdout(Stdio::null()).stderr(Stdio::null());
            let _ = quiet.status().await;
        }
        #[cfg(not(windows))]
        {
            use nix::errno::Errno;
            use nix::sys::signal::{kill, killpg, Signal};
            use nix::unistd::Pid;
            let Ok(pid) = i32::try_from(pid) else { return };
            let pid = Pid::from_raw(pid);
            // The starter of the phone's Linux ends all it runs on QUIT, not on TERM.
            for (signal, wait) in [
                (Signal::SIGTERM, 700),
                (Signal::SIGQUIT, 500),
                (Signal::SIGKILL, 0),
            ] {
                let group = killpg(pid, signal);
                if group == Err(Errno::ESRCH) && kill(pid, signal).is_err() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(wait)).await;
            }
        }
    });
}

fn size(rows: u16, cols: u16) -> PtySize {
    PtySize {
        rows: rows.max(2),
        cols: cols.max(2),
        ..PtySize::default()
    }
}

/// Opens a shell, or runs a line, in a terminal a person can type into.
pub fn open(
    dir: &Path,
    title: &str,
    project: Option<&str>,
    what: What,
) -> Result<Arc<Session>, String> {
    let plan = machine::launch(dir, what)?;
    let pair = native_pty_system()
        .openpty(size(30, 80))
        .map_err(|e| e.to_string())?;
    let mut c = CommandBuilder::new(&plan.program);
    c.args(&plan.args);
    #[cfg(windows)]
    if let What::Line(line) = what {
        // This way of starting quotes each word, so the line goes in through a variable.
        c.args(["/D", "/C", "%AUREO_LINE%"]);
        c.env("AUREO_LINE", format!("chcp 65001>nul & {line}"));
    }
    if let Some(d) = &plan.dir {
        c.cwd(d);
    }
    for (k, v) in &plan.env {
        c.env(k, v);
    }
    for (name, _) in std::env::vars_os().filter(|(n, _)| spawn::private(n)) {
        c.env_remove(name);
    }
    let mut child = pair.slave.spawn_command(c).map_err(|e| e.to_string())?;
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let session = Session::new(title, project, dir, true);
    *lock(&session.input) = Some(pair.master.take_writer().map_err(|e| e.to_string())?);
    *lock(&session.master) = Some(pair.master);
    *lock(&session.pid) = child.process_id();
    let session = Arc::new(session);
    let to = session.clone();
    let _ = std::thread::Builder::new()
        .name("terminal-read".into())
        .spawn(move || {
            let mut buf = vec![0u8; 16 * 1024];
            let mut first = cfg!(windows);
            while let Ok(n @ 1..) = reader.read(&mut buf) {
                let mut new = &buf[..n];
                if std::mem::take(&mut first) {
                    if let Some(rest) = new.strip_prefix(WHERE) {
                        to.write(b"\x1b[1;1R");
                        new = rest;
                    }
                }
                to.add(new);
            }
        });
    let of = session.clone();
    let _ = std::thread::Builder::new()
        .name("terminal-wait".into())
        .spawn(move || {
            let code = child.wait().ok().map(|s| s.exit_code() as i32);
            // The last output is still on its way.
            std::thread::sleep(Duration::from_millis(120));
            of.finish(code);
            // Closing the terminal ends the reading thread.
            lock(&of.master).take();
        });
    list(&session);
    Ok(session)
}

/// Puts a session on the list, so it can be seen and ended.
pub fn list(session: &Arc<Session>) {
    lock(&SESSIONS).insert(session.id, session.clone());
    changed();
}

async fn pour(from: Option<impl AsyncRead + Unpin>, to: &Session) {
    let Some(mut from) = from else { return };
    let mut buf = [0u8; 8192];
    while let Ok(n @ 1..) = from.read(&mut buf).await {
        to.add(&buf[..n]);
    }
}

/// Runs a line nobody types into. It is not on the list unless it is put there. All of its
/// output goes to `tap` too.
pub fn quiet(
    dir: &Path,
    line: &str,
    project: Option<&str>,
    tap: Option<Tap>,
) -> Result<Arc<Session>, String> {
    let mut c = spawn::piped(dir, line)?;
    c.stdin(Stdio::null());
    let _here = RUNTIME.enter();
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    machine::tie(&child);
    let session = Arc::new(Session {
        tap,
        ..Session::new(line, project, dir, false)
    });
    *lock(&session.pid) = child.id();
    let of = session.clone();
    RUNTIME.spawn(async move {
        let (out, err) = (child.stdout.take(), child.stderr.take());
        let reading = async { tokio::join!(pour(out, &of), pour(err, &of)) };
        tokio::pin!(reading);
        let mut all_read = false;
        let code = loop {
            tokio::select! {
                _ = &mut reading, if !all_read => all_read = true,
                status = child.wait() => break status.ok().and_then(|s| s.code()),
            }
        };
        if !all_read {
            // Something left in the background may hold the output open for ever.
            let _ = tokio::time::timeout(LINGER, reading).await;
        }
        of.finish(code);
    });
    Ok(session)
}

#[cfg(test)]
mod tests;
