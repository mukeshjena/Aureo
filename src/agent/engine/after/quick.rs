//! Reading changed code for slips with the languages' own checkers, right after it was written.
//! Nothing is run, only read, so nobody is asked.

use std::time::Duration;

use super::super::Session;
use crate::agent::run;
use crate::agent::shell::{self, Order};
use crate::agent::workspace::Workspace;
use crate::storage::repos::code::Project;

/// Files checked after one round.
const MOST: usize = 12;
const PATIENCE: Duration = Duration::from_secs(25);
/// Stands before the output about a file.
const MARK: &str = "==aureo ";

/// The program that reads this kind of file and the words before its name.
fn checker(path: &str) -> Option<(&'static str, &'static str)> {
    let python = if cfg!(windows) { "py" } else { "python3" };
    let ext = path.rsplit_once('.')?.1.to_lowercase();
    Some(match ext.as_str() {
        "js" | "mjs" | "cjs" => ("node", "--check"),
        "py" => (
            python,
            "-B -c \"import sys,ast;ast.parse(open(sys.argv[1],encoding='utf8').read(),sys.argv[1])\"",
        ),
        "sh" | "bash" if cfg!(not(windows)) => ("bash", "-n"),
        "php" => ("php", "-l"),
        "rb" => ("ruby", "-c"),
        "pl" => ("perl", "-c"),
        _ => return None,
    })
}

/// One line that checks all of these files, or nothing when none can be checked.
fn order(files: &[String]) -> Option<String> {
    let plain = |p: &&String| {
        let good = |c: char| c.is_alphanumeric() || "/._- ()[]@+,".contains(c);
        p.chars().all(good) && !p.starts_with('-')
    };
    let own = |p: &&String| !p.ends_with("kit.js") && !p.ends_with(".min.js");
    let steps: Vec<String> = files
        .iter()
        .filter(plain)
        .filter(own)
        .filter_map(|p| Some((p, checker(p)?)))
        .take(MOST)
        .map(|(p, (program, how))| {
            if cfg!(windows) {
                format!("echo {MARK}{p}& {program} {how} \"{p}\" 2>&1")
            } else {
                format!(
                    "echo '{MARK}{p}'; command -v {program} >/dev/null && {program} {how} '{p}' 2>&1"
                )
            }
        })
        .collect();
    let joined = steps.join(if cfg!(windows) { " & " } else { "; " });
    (!joined.is_empty()).then(|| joined + if cfg!(windows) { "" } else { "; true" })
}

/// "line 12" or a "12" after the last colon.
fn line_in(said: &str) -> Option<u32> {
    let digits = |s: &str| -> Option<u32> {
        let d: String = s.chars().take_while(char::is_ascii_digit).collect();
        d.parse().ok()
    };
    if let Some(at) = said.rfind("line ") {
        return digits(&said[at + 5..]);
    }
    digits(said.rsplit(':').next()?.trim())
        .filter(|_| said.trim_end().ends_with(|c: char| c.is_ascii_digit()))
}

/// The slips in what the checkers printed, as "file:line: what".
fn slips(printed: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in printed.split(MARK).skip(1) {
        let (file, said) = part.split_once('\n').unwrap_or((part, ""));
        // An older Node takes a module for a plain script; that is no slip.
        if said.contains("outside a module") || said.contains("Unexpected token 'export'") {
            continue;
        }
        let wrong = said.lines().map(str::trim).rfind(|l| {
            [
                "SyntaxError:",
                "IndentationError:",
                "TabError:",
                "syntax error",
                "Parse error",
            ]
            .iter()
            .any(|w| l.contains(w))
        });
        let Some(wrong) = wrong else { continue };
        let line = line_in(wrong).or_else(|| said.lines().filter_map(line_in).next_back());
        let line = said
            .lines()
            .next()
            .and_then(|first| line_in(first).filter(|_| first.contains(file.trim())))
            .or(line);
        let at = line.map_or(String::new(), |n| format!(":{n}"));
        out.push(format!("{}{at}: {wrong}", file.trim()));
    }
    out
}

impl Session<'_> {
    /// Reads the changed files for slips; what was found, for the model.
    pub(in crate::agent::engine) async fn quick(
        &self,
        ws: &Workspace,
        project: &Project,
        changed: &[String],
    ) -> Option<String> {
        let Workspace::Dir(dir) = ws else { return None };
        if !shell::possible() || !shell::ready() {
            return None;
        }
        let there: Vec<String> = changed.iter().filter(|p| ws.has_file(p)).cloned().collect();
        let line = order(&there)?;
        let turns = run::command_turn(&project.id);
        // Another conversation's command goes first; the check can be missed.
        let _turn = turns.try_lock().ok()?;
        let order = Order {
            dir,
            line: &line,
            project: &project.id,
            background: false,
            job: None,
            patience: PATIENCE,
        };
        let ran = shell::run(order, |_| {}, self.run.stop_requested()).await;
        let found = slips(&ran.output);
        (!found.is_empty()).then(|| found.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slips_name_file_and_line() {
        let printed = "==aureo js/a.js\nC:\\x\\js/a.js:2\nconst x = {;\n           ^\n\nSyntaxError: Unexpected token ';'\n    at checkSyntax (node:internal/main:84:5)\n\
==aureo ok.js\n==aureo p.py\nTraceback (most recent call last):\n  File \"<string>\", line 1, in <module>\n  File \"p.py\", line 7\n    def a(:\n          ^\nSyntaxError: invalid syntax\n\
==aureo run.sh\nrun.sh: line 3: syntax error near unexpected token `fi'\n==aureo m.js\nm.js:1\nimport a from 'b'\nSyntaxError: Cannot use import statement outside a module\n";
        assert_eq!(
            slips(printed),
            [
                "js/a.js:2: SyntaxError: Unexpected token ';'",
                "p.py:7: SyntaxError: invalid syntax",
                "run.sh:3: run.sh: line 3: syntax error near unexpected token `fi'"
            ]
        );
    }

    #[test]
    fn only_code_with_a_plain_name_is_checked() {
        let files = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            order(&files(&["a.html", "kit.js", "a'b.js", "$(x).py", "-x.js"])),
            None
        );
        let line = order(&files(&["src/app.js", "t.py"])).expect("order");
        assert!(line.contains("--check") && line.contains("t.py") && line.contains("ast.parse"));
    }
}
