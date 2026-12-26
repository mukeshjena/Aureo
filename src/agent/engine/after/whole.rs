//! The whole project under the eyes of its own compiler or type checker, and the steps the person
//! wants done after every change and before the end.

use std::time::Duration;

use serde_json::json;

use super::super::{Session, Step, Turn};
use super::steps;
use crate::agent::run;
use crate::agent::shell::{self, Order, Ran};
use crate::agent::workspace::Workspace;
use crate::storage::repos::code::Kind;

/// Longest a check while the work goes on may take, and one at the end.
const SOON: Duration = Duration::from_secs(60);
const LATE: Duration = Duration::from_secs(300);
/// Lines of errors passed on.
const MOST: usize = 30;
/// Times faults found at the end go back to the model.
const ROUNDS: usize = 5;

/// The folder nearest to `path` that holds one of `marks`, "" for the top.
fn home_of(ws: &Workspace, path: &str, marks: &[&str]) -> Option<(String, String)> {
    let mut dir = path.rsplit_once('/').map_or("", |(d, _)| d).to_string();
    loop {
        let at = |name: &str| match dir.is_empty() {
            true => name.to_string(),
            false => format!("{dir}/{name}"),
        };
        if let Some(m) = marks.iter().find(|m| ws.has_file(&at(m))) {
            return Some((dir, (*m).to_string()));
        }
        if dir.is_empty() {
            return None;
        }
        dir = dir.rsplit_once('/').map_or("", |(d, _)| d).to_string();
    }
}

fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

/// The command that reads the whole project for errors without building it, when what it needs
/// is there. Nothing is installed for it.
fn command(ws: &Workspace, path: &str) -> Option<String> {
    let Workspace::Dir(top) = ws else { return None };
    let ending = path.rsplit_once('.')?.1.to_lowercase();
    let there = |dir: &str, name: &str| top.join(dir).join(name).exists();
    let (dir, line) = match ending.as_str() {
        "ts" | "tsx" | "vue" => {
            let (dir, config) = home_of(ws, path, &["tsconfig.app.json", "tsconfig.json"])?;
            let program = if ending == "vue" || there(&dir, "node_modules/.bin/vue-tsc") {
                "vue-tsc"
            } else {
                "tsc"
            };
            let mut up = dir.clone();
            let found = loop {
                let name = format!("node_modules/.bin/{program}");
                if there(&up, &name) {
                    break top.join(&up).join(name);
                }
                if up.is_empty() {
                    return None;
                }
                up = up.rsplit_once('/').map_or("", |(d, _)| d).to_string();
            };
            // Links do not work in shared storage; there the command wrapper knows the way.
            let program_path = quoted(&found.to_string_lossy());
            let how = format!("{program_path} --noEmit --pretty false -p {config}");
            (dir, how)
        }
        "rs" => {
            let (dir, _) = home_of(ws, path, &["Cargo.toml"])?;
            // The first build takes many minutes; that one is left to the model.
            let built = there(&dir, "target") || there("", "target");
            let how = "cargo check --quiet --message-format short";
            (dir, built.then(|| how.to_string())?)
        }
        "go" => {
            let (dir, _) = home_of(ws, path, &["go.mod"])?;
            (dir, "go vet ./...".into())
        }
        "dart" => {
            let (dir, _) = home_of(ws, path, &["pubspec.yaml"])?;
            let ready = there(&dir, ".dart_tool/package_config.json");
            let how = "dart analyze --no-fatal-warnings";
            (dir, ready.then(|| how.to_string())?)
        }
        "py" => (String::new(), "pyright --level error".to_string()),
        "cs" | "razor" => {
            let (dir, _) = home_of(ws, "x", &["global.json"]).unwrap_or_default();
            let made = there(&dir, "obj") || there(&dir, "bin");
            let how = "dotnet build --no-restore --nologo -v q -clp:NoSummary";
            (dir, made.then(|| how.to_string())?)
        }
        _ => return None,
    };
    let program = line.split(' ').next().unwrap_or_default();
    let place = match dir.is_empty() {
        true => ".".to_string(),
        false => quoted(&format!("./{dir}")),
    };
    // 86: the program is not here, which is no fault of the project.
    Some(format!(
        "cd {place} && {{ command -v {program} >/dev/null || exit 86; }} && {line} 2>&1"
    ))
}

/// The errors in what a checker printed.
fn errors(printed: &str) -> Vec<String> {
    let wrong = |l: &&str| {
        let low = l.to_lowercase();
        let place = l.contains(':') || l.contains('(');
        place
            && (low.contains("error") || low.contains(".go:"))
            && !low.contains("0 error")
            && !low.starts_with("error: could not compile")
            && !low.contains("aborting due to")
    };
    let mut out: Vec<String> = Vec::new();
    for l in printed.lines().map(str::trim).filter(wrong) {
        let l: String = l.chars().take(300).collect();
        if !out.contains(&l) {
            out.push(l);
        }
    }
    let more = out.len().saturating_sub(MOST);
    out.truncate(MOST);
    if more > 0 {
        out.push(format!("[and {more} more]"));
    }
    out
}

/// What a check came to.
#[derive(Debug, PartialEq)]
enum Verdict {
    Clean,
    Wrong(Vec<String>),
    /// It could not be run, or took too long.
    Unknown,
}

fn verdict(ran: &Ran) -> Verdict {
    let found = errors(&ran.output);
    match ran.code {
        Some(0) => Verdict::Clean,
        Some(86) | Some(127) | None => Verdict::Unknown,
        Some(_) if found.is_empty() => Verdict::Unknown,
        Some(_) => Verdict::Wrong(found),
    }
}

impl Session<'_> {
    async fn quiet_run(&self, ws: &Workspace, line: &str, patience: Duration) -> Option<Ran> {
        let Workspace::Dir(dir) = ws else { return None };
        if !shell::possible() || !shell::ready() {
            return None;
        }
        let turns = run::command_turn(&self.at.project);
        let _turn = turns.try_lock().ok()?;
        let order = Order {
            dir,
            line,
            project: &self.at.project,
            background: false,
            job: None,
            patience,
        };
        Some(shell::run(order, |_| {}, self.run.stop_requested()).await)
    }

    /// Checks the project after a small change, where errors are not expected in between.
    pub(in crate::agent::engine) async fn types(
        &self,
        ws: &Workspace,
        turn: &mut Turn,
        changed: &[String],
        last: bool,
    ) -> Option<String> {
        if turn.no_types && !last {
            return None;
        }
        let mut lines: Vec<String> = changed.iter().filter_map(|p| command(ws, p)).collect();
        lines.sort();
        lines.dedup();
        let (mut all, mut clean) = (Vec::new(), 0);
        let patience = if last { LATE } else { SOON };
        for line in lines.iter().take(3) {
            self.run
                .update(|l| l.status = crate::config::care_strings::CHECKING_TYPES.to_string());
            let Some(ran) = self.quiet_run(ws, line, patience).await else {
                continue;
            };
            match verdict(&ran) {
                Verdict::Clean => clean += 1,
                Verdict::Wrong(found) => all.extend(found),
                Verdict::Unknown => turn.no_types = true,
            }
        }
        if clean > 0 && clean == lines.len() {
            turn.unproved = false;
        }
        (!all.is_empty()).then(|| all.join("\n"))
    }

    /// The person's own step after changes; what it says when it fails.
    pub(in crate::agent::engine) async fn step_after(&self, ws: &Workspace) -> Option<String> {
        let own = steps::of(self.ctx, &self.at.project).after;
        self.own_step(ws, &own, SOON * 2).await
    }

    async fn own_step(&self, ws: &Workspace, line: &str, patience: Duration) -> Option<String> {
        if line.trim().is_empty() {
            return None;
        }
        self.run.update(|l| l.status = format!("$ {line}"));
        let ran = self.quiet_run(ws, line, patience).await?;
        if ran.code == Some(0) || self.run.is_stopped() {
            return None;
        }
        let why = ran.why.unwrap_or_else(|| match ran.code {
            Some(c) => format!("It ended with code {c}."),
            None => String::new(),
        });
        let said = crate::agent::jobs::ending(&ran.output, 4_000);
        Some(format!("`{line}`: {why}\n{said}"))
    }

    /// Before the work counts as done: the whole project is checked, and the person's last step
    /// is done. `None` when all is well.
    pub(in crate::agent::engine) async fn last_checks(
        &self,
        ws: &Workspace,
        turn: &mut Turn,
        changed: &[String],
    ) -> Option<Step> {
        if turn.checks >= ROUNDS || changed.is_empty() {
            return None;
        }
        let mark = self.run.snapshot().changed;
        if turn.checks > 0 && turn.checked_at == mark {
            return None;
        }
        turn.checked_at = mark;
        let mut found = self.types(ws, turn, changed, true).await;
        if found.is_none() {
            let own = steps::of(self.ctx, &self.at.project).end;
            found = self
                .own_step(ws, &own, LATE)
                .await
                .map(|f| format!("The person wants this to pass before the work is done.\n{f}"));
        }
        turn.checks += 1;
        let found = found?;
        let note = crate::config::care_strings::ERRORS_LEFT;
        let meta = json!([{"op": "check", "ok": false, "path": "", "note": note, "why": found}]);
        self.add(
            Kind::Result,
            &format!(
                "Check of the whole project:\n{found}\nFix the causes, not the messages: no `any`, no ignoring, \
no test made weaker. The app checks again by itself. End with your message about the whole work, not about this repair."
            ),
            &meta.to_string(),
        );
        Some(Step::Next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_told_from_other_lines() {
        let tsc = "src/a.ts(3,5): error TS2322: Type 'x'.\nsrc/a.ts(3,5): error TS2322: Type 'x'.\nFound 1 error.";
        assert_eq!(errors(tsc), ["src/a.ts(3,5): error TS2322: Type 'x'."]);
        let cargo = "src/main.rs:2:5: error[E0425]: cannot find value\nerror: could not compile `x` (bin) due to 1 previous error";
        assert_eq!(
            errors(cargo),
            ["src/main.rs:2:5: error[E0425]: cannot find value"]
        );
        assert_eq!(
            errors("# app\n./main.go:7:2: undefined: x"),
            ["./main.go:7:2: undefined: x"]
        );
        assert!(errors("0 errors, 0 warnings").is_empty());
        let ran = |code, output: &str| Ran {
            code,
            output: output.into(),
            ..Ran::default()
        };
        assert_eq!(verdict(&ran(Some(0), tsc)), Verdict::Clean);
        assert_eq!(verdict(&ran(Some(86), "")), Verdict::Unknown);
        assert!(matches!(verdict(&ran(Some(2), tsc)), Verdict::Wrong(_)));
        assert_eq!(verdict(&ran(Some(1), "npm crashed")), Verdict::Unknown);
    }

    #[test]
    fn a_project_is_checked_with_what_it_has() {
        let dir = std::env::temp_dir().join(format!("aureo-whole-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("web/src")).expect("dir");
        std::fs::create_dir_all(dir.join("web/node_modules/.bin")).expect("dir");
        std::fs::write(dir.join("web/tsconfig.json"), "{}").expect("file");
        let ws = Workspace::Dir(dir.clone());
        assert_eq!(command(&ws, "web/src/a.ts"), None);
        std::fs::write(dir.join("web/node_modules/.bin/tsc"), "").expect("file");
        let line = command(&ws, "web/src/a.ts").expect("line");
        assert!(line.starts_with("cd './web' &&") && line.contains("-p tsconfig.json"));
        // Not built before: that takes too long to do unasked.
        std::fs::write(dir.join("Cargo.toml"), "").expect("file");
        assert_eq!(command(&ws, "src/main.rs"), None);
        assert_eq!(command(&ws, "index.html"), None);
        std::fs::remove_dir_all(dir).ok();
    }
}
