//! Commands: asked about when that is needed, run, and their changes kept for Undo.

use std::sync::Arc;
use std::time::Duration;

use super::super::{allowed, Session};
use super::{doing, Done, PRINTED};
use crate::agent::jobs::{self, files, told, After, End, Ender, Job};
use crate::agent::protocol::{files_of, shell_line, Action, Written};
use crate::agent::run::{self, stamp, Approval, Decision};
use crate::agent::shell::Moved;
use crate::agent::workspace::Workspace;
use crate::agent::{shell, undo};
use crate::config::code_strings as text;
use crate::made;
use crate::storage::repos::code::Project;
use crate::terminal::setup;

/// Changed files named to the model after a command.
const NAMED: usize = 12;
/// Most bytes of output the model gets at once; the rest stays in the file.
const GIVEN: usize = 40_000;
/// After a job that took longer, changed files are more likely the person's own work.
const ITS_OWN: Duration = Duration::from_secs(1800);

/// A command as it is shown and stored: without the text of the files it writes.
fn brief(found: &Written) -> String {
    let mut out: Vec<String> = Vec::new();
    for f in &found.files {
        let way = if f.append { ">>" } else { ">" };
        let lines = f.content.lines().count();
        let word = if lines == 1 { text::LINE } else { text::LINES };
        out.push(format!("cat {way} {}  # {lines} {word}", f.path));
    }
    out.extend((!found.rest.is_empty()).then(|| found.rest.clone()));
    out.join("\n")
}

/// What the model is told about a command that went on in the background.
fn goes_on(job: &Job, moved: Option<Moved>, url: Option<String>) -> String {
    let name = &job.name;
    let file = match job.log.is_kept() {
        true => format!(" Its output goes to {}.", job.shown()),
        false => String::new(),
    };
    if let Some(url) = url {
        return format!(
            "It keeps running in the background as job {name} and answers at {url}. The person can \
open it in the app. Sending the same command again restarts it.{file}"
        );
    }
    let how = match moved {
        Some(Moved::Slow) => format!(
            "It takes longer than {} seconds, so it went to the background as job {name}.",
            shell::PATIENCE.as_secs()
        ),
        Some(Moved::Person) => {
            format!("The person sent it to the background, where it goes on as job {name}.")
        }
        _ => format!("It runs in the background as job {name}."),
    };
    format!(
        "{how}{file} You are told when it ends. Go on with other work, or end your reply; do not \
start it again."
    )
}

impl Session<'_> {
    /// Writes the files of a command, each kept for Undo. Their names.
    fn save(&self, ws: &Workspace, found: &Written, turn: i64) -> Result<Vec<String>, String> {
        let mut names: Vec<String> = Vec::new();
        for f in &found.files {
            undo::keep(self.ctx, self.at, turn, ws, &f.path);
            self.run.wrote(&f.path);
            let mut body = match f.append && ws.has_file(&f.path) {
                true => ws.read(&f.path)?,
                false => String::new(),
            };
            body.push_str(&f.content);
            ws.write(&f.path, &body)?;
            if !names.contains(&f.path) {
                names.push(f.path.clone());
            }
        }
        for dir in &found.dirs {
            let _ = ws.mkdir(dir);
        }
        self.run.update(|l| l.changed += names.len());
        Ok(names)
    }

    /// Sets the terminal up, the first time something needs it. The person agreed to the
    /// command, so to this as well.
    async fn set_up(&self) -> Result<(), String> {
        let told = |line: String| self.run.update(|l| l.status = line);
        tokio::select! {
            done = setup::wait(told) => done,
            () = self.run.stop_requested() => Err("The person stopped it.".into()),
        }
    }

    /// Leaves the command to itself: its changes are kept for Undo when it ends, and the
    /// conversation goes on then.
    fn leave(
        &self,
        job: &Arc<Job>,
        url: Option<String>,
        ws: &Workspace,
        seen: (undo::Before, u64),
    ) {
        let (before, mark) = seen;
        let (ctx, at, turn) = (self.ctx.clone(), self.at.clone(), job.turn);
        let (Workspace::Dir(root), began) = (ws, std::time::Instant::now()) else {
            return;
        };
        let ws = Workspace::Dir(root.clone());
        let changed = move || {
            if began.elapsed() > ITS_OWN {
                return Vec::new();
            }
            // What anyone wrote meanwhile, this conversation too, is kept already.
            let theirs = |path: &str| run::anyone_wrote(&at.project, path, mark);
            let touched = undo::keep_changed(&ctx, &at, turn, &ws, &before, theirs);
            run::mark(&at, &touched);
            touched
        };
        let (ctx, at, title) = (self.ctx.clone(), self.at.clone(), job.title());
        let wake = move |end: End| {
            if end.by == Ender::Itself {
                run::job_ended(&ctx, &at, &title);
            }
        };
        let after = After {
            changed: Box::new(changed),
            wake: Box::new(wake),
        };
        job.leave(url, after);
        self.run.goes_on();
    }

    /// Runs a command once the person agrees to it, or agreed to the same one before.
    pub(super) async fn command(
        &self,
        ws: &Workspace,
        action: &Action,
        project: &Project,
        cap: usize,
        turn: i64,
    ) -> Done {
        let whole = action.target();
        // The app saves the files itself; the shell gets what is left.
        let found = files_of(whole);
        let short = match found.files.is_empty() {
            true => whole.to_string(),
            false => brief(&found),
        };
        let rest = shell_line(&found.rest, !cfg!(windows));
        let line = match found.files.is_empty() {
            true => whole,
            false => rest.as_str(),
        };
        let failed = |note: &str, why: &str| {
            let mut d = Done::new(action, false, format!("{note}: {short}"), why.to_string());
            d.path.clone_from(&short);
            d
        };
        let Workspace::Dir(dir) = ws else {
            return failed("cannot run", "Commands cannot run in this kind of folder.");
        };
        if !shell::possible() {
            return failed("cannot run", text::LINUX_FIRST);
        }
        if project.plan {
            return failed(
                "not run",
                "Plan mode is on, so nothing can be run. Finish the plan.",
            );
        }
        if let Some(job) = jobs::same(self.at, line).filter(|_| !line.is_empty()) {
            let why = format!(
                "Job {} does exactly this right now, so it was not started again. {}",
                job.name,
                told::looked(&job, cap.min(GIVEN))
            );
            return failed("runs already", &why);
        }
        // Looking into its own output is no reason to ask.
        let judged = match found.files.is_empty() {
            true => whole.to_string(),
            false => allowed::judged(&found),
        };
        let judged = files::without_folder(&judged, self.at);
        if found.files.is_empty() && allowed::only_opens(whole) {
            let mut d = Done::new(
                action,
                true,
                format!("no need: {short}"),
                allowed::NO_NEED.into(),
            );
            d.path.clone_from(&short);
            return d;
        }
        if let Some(why) = allowed::instead(&judged, &project.root) {
            return failed("not run", &why);
        }
        let grave = allowed::grave(&judged, &project.root);
        let free = !grave && (project.auto || allowed::only_looks(whole));
        if !free && !allowed::has(self.ctx, &project.id, whole) {
            let approval = Approval {
                op: "run",
                path: whole.to_string(),
                added: 0,
                removed: 0,
                preview: action.about().to_string(),
            };
            match self.run.ask(approval).await {
                Decision::Allow => {}
                Decision::AllowAll => allowed::add(self.ctx, &project.id, whole),
                Decision::Reject => {
                    let mut d = failed("rejected", "This command was not allowed.");
                    d.rejected = true;
                    return d;
                }
            }
        }
        let mut saved = Vec::new();
        if !found.files.is_empty() {
            match self.save(ws, &found, turn) {
                Ok(list) => saved = list,
                Err(why) => return failed("failed", &why),
            }
            if line.is_empty() {
                let list: Vec<String> = found
                    .files
                    .iter()
                    .map(|f| format!("{} ({} lines)", f.path, f.content.lines().count()))
                    .collect();
                let told = format!("Written: {}", list.join(", "));
                let mut d = Done::new(action, true, format!("wrote {}", saved.join(", ")), told);
                (d.path, d.touched) = (short.clone(), saved);
                return d;
            }
        }
        if !shell::ready() {
            if let Err(why) = self.set_up().await {
                return failed("cannot run", &why);
            }
        }
        let shown: String = match action.about() {
            "" => line.chars().take(80).collect(),
            about => about.to_string(),
        };
        self.run.update(|l| {
            l.status = doing("run", &shown);
            l.about = action.about().to_string();
            l.output.clear();
            l.command = Some(short.clone());
        });
        let turns = run::command_turn(&project.id);
        if turns.try_lock().is_err() {
            self.run
                .update(|l| l.status = text::OTHERS_COMMAND.to_string());
        }
        let _turn = tokio::select! {
            held = turns.lock() => held,
            () = self.run.stop_requested() => return failed("not run", "The person stopped it."),
        };
        let job = jobs::open(self.at, line, action.about(), turn);
        self.run.update(|l| {
            l.status = doing("run", &shown);
            l.job.clone_from(&job.name);
        });
        // Commands say nothing about the files they change, so those are looked at before and after.
        let before = undo::look(ws);
        let mark = stamp();
        let began = std::time::Instant::now();
        let tell = |newest: String| self.run.update(|l| l.output = newest);
        let order = shell::Order {
            dir,
            line,
            project: &project.id,
            background: matches!(
                action,
                Action::Run {
                    background: true,
                    ..
                }
            ),
            job: Some(&job),
            patience: shell::PATIENCE,
        };
        let ran = shell::run(order, tell, self.run.stop_requested()).await;
        // What another conversation wrote meanwhile is its own change, not this command's.
        let theirs = |path: &str| run::others_wrote(self.at, path, mark);
        let touched = undo::keep_changed(self.ctx, self.at, turn, ws, &before, theirs);
        for path in &touched {
            self.run.wrote(path);
        }
        self.run.update(|l| {
            l.output.clear();
            l.command = None;
            l.job.clear();
            l.about.clear();
            l.changed += touched.len();
        });
        let secs = began.elapsed().as_secs();
        let ok = ran.code == Some(0) || ran.left.is_some();
        let head = match (&ran.why, ran.code) {
            _ if ran.left.is_some() => goes_on(&job, ran.moved, ran.left.clone().flatten()),
            (Some(why), _) => why.clone(),
            (None, Some(c)) => {
                if secs > 0 {
                    format!("exit code {c}, {secs} s")
                } else {
                    format!("exit code {c}")
                }
            }
            (None, None) => "it ended without an exit code".to_string(),
        };
        let output = told::output(&job, &ran.output, cap.min(GIVEN));
        let mut told = format!("{head}\n{output}");
        if !touched.is_empty() {
            let more = touched.len().saturating_sub(NAMED);
            let list = touched[..touched.len() - more].join(", ");
            told.push_str(&format!("\nFiles changed by it: {list}"));
            if more > 0 {
                told.push_str(&format!(" and {more} more"));
            }
        }
        let folder = match ws {
            Workspace::Dir(dir) => Some(dir.clone()),
            Workspace::Tree { .. } => None,
        };
        told.push_str(&made::formulas(folder, &touched).await);
        let note = match &ran.left {
            // A condensed history keeps only this line.
            Some(_) => format!("ran {short} (in the background as job {})", job.name),
            None => format!("ran {short}"),
        };
        let mut d = Done::new(action, ok, note, told);
        d.path.clone_from(&short);
        d.printed = Some((head, jobs::ending(ran.output.trim(), PRINTED).to_string()));
        d.of_job(&job);
        saved.extend(touched);
        saved.dedup();
        d.touched = saved;
        match &ran.left {
            Some(url) => self.leave(&job, url.clone(), ws, (before, mark)),
            None => job.over(),
        }
        d.left = ran.left;
        d
    }
}
