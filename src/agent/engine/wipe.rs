//! What a command would delete. It is followed the way a shell does it: through `cd`, variables,
//! quotes and commands inside of commands. Looking for single words is not enough, because
//! `cd /sdcard && rm -rf DCIM` names the folder in one place and deletes in another.

use std::collections::HashMap;

/// Where something that is deleted lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reach {
    /// A part of the project, or something short-lived: Undo and a new build bring it back.
    Inside,
    /// It cannot be told before it runs.
    Unknown,
    /// The whole project, its history, or something outside.
    Beyond,
}

const DELETE: [&str; 6] = ["rm", "rmdir", "unlink", "shred", "truncate", "srm"];
/// Programs that run the command after them.
const LEADS: [&str; 12] = [
    "sudo", "env", "command", "nohup", "time", "exec", "nice", "busybox", "then", "do", "else", "!",
];
const SHELLS: [&str; 5] = ["bash", "sh", "zsh", "dash", "eval"];
const HOME: &str = "/root";
const SHARED: &str = "/storage/emulated/0";
/// Commands inside of commands are followed this deep.
const DEEP: usize = 4;

/// The words of each simple command in `line`.
fn commands(line: &str) -> Vec<Vec<String>> {
    let (mut all, mut words) = (Vec::new(), Vec::new());
    let mut word = String::new();
    let mut open = false;
    let mut chars = line.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('\''), c) => word.push(c),
            (_, '\\') => {
                if let Some(next) = chars.next() {
                    if next != '\n' {
                        word.push(next);
                    }
                }
                open = true;
            }
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => (quote, open) = (Some(c), true),
            (None, '#') if word.is_empty() && !open => {
                while chars.peek().is_some_and(|c| *c != '\n') {
                    chars.next();
                }
            }
            (None, c) if c.is_whitespace() && c != '\n' => {
                if open || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                    open = false;
                }
            }
            (None, '\n' | ';' | '&' | '|' | '(' | ')') if !(c == '(' && word.ends_with('$')) => {
                if open || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                    open = false;
                }
                all.push(std::mem::take(&mut words));
            }
            (None, c) => word.push(c),
        }
    }
    if open || !word.is_empty() {
        words.push(word);
    }
    all.push(words);
    all.retain(|w| !w.is_empty());
    all
}

/// `$NAME`, `${NAME}` and `~` replaced by what they stand for; `None` when that is not known.
fn expand(word: &str, vars: &HashMap<String, String>) -> Option<String> {
    let word = match word.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{HOME}{rest}"),
        Some(_) => return None,
        None => word.to_string(),
    };
    if word.contains('`') || word.contains("$(") {
        return None;
    }
    let mut out = String::new();
    let mut rest = word.as_str();
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let (name, after) = match rest.strip_prefix('{') {
            Some(inner) => inner.split_once('}')?,
            None => {
                let end = rest
                    .find(|c: char| !c.is_alphanumeric() && c != '_')
                    .unwrap_or(rest.len());
                rest.split_at(end)
            }
        };
        out.push_str(vars.get(name)?);
        rest = after;
    }
    out.push_str(rest);
    Some(out)
}

/// A whole path without `.` and `..`.
fn whole(cwd: &str, path: &str) -> String {
    let path = match path.strip_prefix("/sdcard") {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{SHARED}{rest}"),
        _ => path.to_string(),
    };
    let from = if path.starts_with('/') { "" } else { cwd };
    let mut parts: Vec<&str> = Vec::new();
    for part in from.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    format!("/{}", parts.join("/"))
}

fn judge(path: &str, root: &str) -> Reach {
    // A star for all names in a folder means the folder.
    let path = path
        .strip_suffix("/*")
        .or_else(|| path.strip_suffix("/.*"))
        .or_else(|| path.strip_suffix("/*.*"))
        .unwrap_or(path);
    for short in ["/tmp/", "/root/.work/", "/var/tmp/", "/root/.cache/"] {
        if path.starts_with(short) {
            return Reach::Inside;
        }
    }
    match path.strip_prefix(root).and_then(|p| p.strip_prefix('/')) {
        Some(rest) if rest == ".git" || rest.starts_with(".git/") => Reach::Beyond,
        // "*x/.." and the like were worked out before; a star at the top may mean everything.
        Some(rest) if rest.starts_with(".*") => Reach::Beyond,
        Some(_) => Reach::Inside,
        None => Reach::Beyond,
    }
}

struct Shell<'a> {
    root: &'a str,
    /// Nothing when a `cd` went where nobody knows.
    cwd: Option<String>,
    vars: HashMap<String, String>,
    worst: Option<Reach>,
}

impl Shell<'_> {
    fn note(&mut self, reach: Reach) {
        self.worst = self.worst.max(Some(reach));
    }

    fn target(&mut self, word: &str) {
        let known = expand(word, &self.vars);
        let path = known.and_then(|w| match (w.starts_with('/'), &self.cwd) {
            (true, _) => Some(whole("", &w)),
            (false, Some(cwd)) => Some(whole(cwd, &w)),
            (false, None) => None,
        });
        let reach = path.map_or(Reach::Unknown, |p| judge(&p, self.root));
        self.note(reach);
    }

    fn command(&mut self, words: &[String], deep: usize) {
        let mut words = words;
        loop {
            let Some(first) = words.first() else { return };
            let set = first.split_once('=').filter(|(n, _)| {
                !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_')
            });
            if let Some((name, value)) = set {
                match expand(value, &self.vars) {
                    Some(v) => self.vars.insert(name.to_string(), v),
                    None => self.vars.remove(name),
                };
            } else if first == "export" || LEADS.contains(&first.as_str()) || first == "{" {
                // Switches of the leading program are none of the command.
                while words.get(1).is_some_and(|w| w.starts_with('-')) {
                    words = &words[1..];
                }
            } else {
                break;
            }
            words = &words[1..];
        }
        let name = words[0].rsplit('/').next().unwrap_or_default().to_string();
        let rest = &words[1..];
        let plain = || rest.iter().filter(|w| !w.starts_with('-'));
        match name.as_str() {
            "cd" | "pushd" => {
                let to = plain().next().map_or(HOME, String::as_str);
                self.cwd = match (expand(to, &self.vars), &self.cwd) {
                    _ if rest.first().is_some_and(|w| w == "-") => None,
                    (Some(p), _) if p.starts_with('/') => Some(whole("", &p)),
                    (Some(p), Some(cwd)) => Some(whole(cwd, &p)),
                    _ => None,
                };
            }
            "popd" => self.cwd = None,
            "xargs" | "parallel" => {
                let deletes = rest.iter().any(|w| DELETE.contains(&w.as_str()));
                if deletes {
                    self.note(Reach::Unknown);
                }
            }
            "find" => {
                let deletes = rest.iter().any(|w| w == "-delete")
                    || rest.iter().any(|w| DELETE.contains(&w.as_str()));
                if deletes {
                    let from: Vec<String> = rest
                        .iter()
                        .take_while(|w| !w.starts_with(['-', '(', '!']))
                        .cloned()
                        .collect();
                    // In the project only what is searched for goes.
                    let own = |w: &String| w == "." || w == "./";
                    for w in from.iter().filter(|w| !own(w)) {
                        self.target(w);
                    }
                    if from.iter().any(own) || from.is_empty() {
                        let here = self.cwd.clone();
                        self.note(match here {
                            Some(c) if c == self.root => Reach::Inside,
                            Some(c) => judge(&c, self.root),
                            None => Reach::Unknown,
                        });
                    }
                }
            }
            n if SHELLS.contains(&n) => {
                let inner = match n {
                    "eval" => Some(rest.join(" ")),
                    _ => rest
                        .iter()
                        .position(|w| w.starts_with('-') && w.ends_with('c'))
                        .and_then(|i| rest.get(i + 1).cloned()),
                };
                if let Some(line) = inner.filter(|_| deep < DEEP) {
                    let (cwd, vars) = (self.cwd.clone(), self.vars.clone());
                    self.line(&line, deep + 1);
                    if n != "eval" {
                        (self.cwd, self.vars) = (cwd, vars);
                    }
                }
            }
            n if DELETE.contains(&n) => {
                let all: Vec<String> = plain().cloned().collect();
                all.iter().for_each(|w| self.target(w));
            }
            _ => {}
        }
        // A command inside of "$( )" runs as well.
        for word in words.iter().filter(|_| deep < DEEP) {
            if let Some(inner) = word.split_once("$(").map(|(_, i)| i.to_string()) {
                self.line(&inner, deep + 1);
            }
        }
    }

    fn line(&mut self, line: &str, deep: usize) {
        for words in commands(line) {
            self.command(&words, deep);
        }
    }
}

/// The worst this line deletes; nothing when it deletes nothing.
pub fn reach(line: &str, root: &str) -> Option<Reach> {
    let root = whole("", root);
    let vars = [
        ("HOME", HOME),
        ("PWD", root.as_str()),
        ("TMPDIR", "/tmp"),
        ("AUREO_PROJECT", root.as_str()),
    ];
    let mut shell = Shell {
        root: &root,
        cwd: Some(root.clone()),
        vars: vars.map(|(k, v)| (k.to_string(), v.to_string())).into(),
        worst: None,
    };
    shell.line(line, 0);
    shell.worst
}

/// Whether a line names a place in the phone's shared storage that is not in the project. Only
/// then is that storage there for it at all.
pub fn leaves(line: &str, root: &str) -> bool {
    let root = whole("", root);
    let mut line = line.replace(&root, "");
    if let Some(rest) = root.strip_prefix(SHARED) {
        if !rest.is_empty() {
            line = line.replace(&format!("/sdcard{rest}"), "");
        }
    }
    ["/sdcard", "/storage", "/mnt/"]
        .iter()
        .any(|s| line.contains(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: &str = "/storage/emulated/0/Documents/Aureo-Projects/shop";

    #[test]
    fn a_deletion_is_followed_to_where_it_ends() {
        for c in [
            "rm -rf /sdcard/DCIM",
            "cd /sdcard && rm -rf DCIM",
            "cd /sdcard/DCIM; rm -rf Camera",
            "rm -rf $HOME",
            "rm -rf ~/projects",
            "cd .. && rm -rf shop",
            "rm -rf ./*",
            "rm -rf .",
            "rm -rf .git",
            "rm -rf ../other",
            "D=/sdcard/DCIM; rm -rf \"$D\"",
            "D=/sdcard && cd ${D}/Music && rm -r *",
            "bash -c 'cd /sdcard && rm -rf DCIM'",
            "sudo rm -rf /",
            "cd src && rm -rf ../../other",
            "find /sdcard/Download -name '*.pdf' -delete",
            "cd /sdcard && find . -type f -delete",
            "rm -rf '/sdcard/My Photos'",
            "(cd /sdcard; rm -rf DCIM)",
            "ls\nrm \\\n -rf /sdcard/DCIM",
            "eval \"rm -rf /sdcard/DCIM\"",
            "if true; then rm -rf /sdcard/DCIM; fi",
        ] {
            assert_eq!(reach(c, AT), Some(Reach::Beyond), "{c}");
        }
        for c in [
            "rm -rf $UNKNOWN",
            "cd $(mktemp -d) && rm -rf x",
            "ls | xargs rm",
            "rm -rf $(cat list)",
            "cd - && rm a",
        ] {
            assert_eq!(reach(c, AT), Some(Reach::Unknown), "{c}");
        }
        for c in [
            "rm -rf node_modules dist",
            "rm src/old.js && npm run build",
            "rm -rf /tmp/build",
            "cd src && rm old.js",
            "cd src && rm -rf ../dist",
            "find . -name '*.log' -delete",
            "rm -rf /sdcard/Documents/Aureo-Projects/shop/dist",
        ] {
            assert_eq!(reach(c, AT), Some(Reach::Inside), "{c}");
        }
        for c in [
            "npm test",
            "echo 'rm -rf /'",
            "# rm -rf /sdcard",
            "git rm x",
            "grep -r rm .",
        ] {
            assert_eq!(reach(c, AT), None, "{c}");
        }
    }

    #[test]
    fn the_storage_is_only_there_for_who_names_it() {
        assert!(leaves("cp /sdcard/DCIM/a.jpg .", AT) && leaves("ls /storage/emulated/0", AT));
        assert!(!leaves("npm test", AT) && !leaves(&format!("ls {AT}/src"), AT));
        assert!(!leaves("ls /sdcard/Documents/Aureo-Projects/shop", AT));
    }
}
