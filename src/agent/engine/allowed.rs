//! Commands that run without asking. In Auto mode on a phone that is every one: the few that would
//! delete for good or show a key are not run, and the model is told a safe way instead. On a
//! computer, which has no Linux of the app's own, what reaches beyond the project is asked about.

use super::wipe::{self, Reach};
use crate::agent::protocol::Written;
use crate::state::Ctx;
use crate::storage::repos::settings;

/// Commands remembered per project.
const KEPT: usize = 60;

fn key(project: &str) -> String {
    format!("code.allowed.{project}")
}

fn list(ctx: &Ctx, project: &str) -> Vec<String> {
    settings::get(&ctx.db, &ctx.owner_id, &key(project))
        .ok()
        .flatten()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn has(ctx: &Ctx, project: &str, command: &str) -> bool {
    list(ctx, project).iter().any(|c| c == command)
}

pub fn add(ctx: &Ctx, project: &str, command: &str) {
    let mut all = list(ctx, project);
    all.push(command.to_string());
    let from = all.len().saturating_sub(KEPT);
    let text = serde_json::json!(all[from..]).to_string();
    let _ = settings::set(&ctx.db, &ctx.owner_id, &key(project), &text);
}

/// Programs that end, wipe or change things a person may want to keep, on their own computer.
const HEAVY: [&str; 28] = [
    "format",
    "mkfs",
    "dd",
    "shred",
    "sudo",
    "su",
    "doas",
    "runas",
    "shutdown",
    "reboot",
    "poweroff",
    "halt",
    "taskkill",
    "kill",
    "pkill",
    "killall",
    "reg",
    "regedit",
    "sc",
    "schtasks",
    "crontab",
    "diskpart",
    "chown",
    "chmod",
    "setx",
    "remove-item",
    "ri",
    "erase",
];
/// Programs that delete.
const DELETE: [&str; 5] = ["rm", "rmdir", "rd", "del", "unlink"];
/// What goes out to others, or throws away work that Undo does not know about.
const GRAVE: [&str; 13] = [
    "git push",
    "git reset --hard",
    "git clean",
    "git rebase",
    "git branch -d",
    "git stash drop",
    "git stash clear",
    "npm publish",
    "yarn publish",
    "cargo publish",
    "gh repo delete",
    "gh pr merge",
    "gh release",
];
/// Where keys and sign-ins are kept.
const SECRETS: [&str; 7] = [
    ".ssh",
    ".config/gh",
    "git-credentials",
    "auth token",
    ".netrc",
    ".npmrc",
    ".aureo/",
];
/// Ways out of the project folder on a computer, where everything else is the person's.
const OUTSIDE: [&str; 13] = [
    "../",
    "..\\",
    "~",
    "$home",
    "%userprofile%",
    "%appdata%",
    "%systemroot%",
    "$env:",
    "/etc",
    "-encodedcommand",
    "| sh",
    "| bash",
    "cd ..",
];
/// The person's own files on a phone.
const SHARED: [&str; 3] = ["/sdcard", "/storage", "/mnt"];

/// Programs that only show something.
const LOOKS: [&str; 19] = [
    "ls", "cat", "head", "tail", "grep", "rg", "wc", "find", "pwd", "du", "which", "file", "stat",
    "diff", "echo", "cut", "dir", "type", "true",
];
/// The same for programs that can do more: what stands after their name.
const SHOWS: [&str; 9] = [
    "git status",
    "git diff",
    "git log",
    "git show",
    "git ls-files",
    "node --check",
    "node --version",
    "python3 --version",
    "command -v",
];

/// Whether a command only looks at things, so that nobody has to be asked. In doubt it does not.
pub fn only_looks(line: &str) -> bool {
    let line = line.trim();
    let hidden = ['>', '<', '`', '$', '(', '{', '\\'];
    if line.is_empty() || line.contains(hidden) {
        return false;
    }
    line.split(['\n', ';', '|', '&'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .all(|part| {
            let words: Vec<&str> = part.split_whitespace().collect();
            let acts = words.iter().any(|w| {
                [
                    "-exec",
                    "-ok",
                    "-delete",
                    "-fprint",
                    "-fls",
                    "--output",
                    "--pre",
                    "--ext-diff",
                ]
                .iter()
                .any(|a| w.starts_with(a))
            });
            let first = words[0];
            let two = words.iter().take(2).copied().collect::<Vec<_>>().join(" ");
            !acts && (LOOKS.contains(&first) || SHOWS.contains(&two.as_str()))
        })
}

/// Endings of files that are commands themselves.
const SCRIPTS: [&str; 6] = ["sh", "bash", "ps1", "bat", "cmd", "zsh"];

/// What has to be judged of a command that writes files: the commands, and each file they could
/// run. The words of a page or a style do nothing on their own, and Undo takes files back.
pub fn judged(found: &Written) -> String {
    let runs = |path: &str| {
        let name = path.rsplit('/').next().unwrap_or(path);
        let end = name.rsplit_once('.').map_or("sh", |(_, e)| e);
        let stem = name.split('.').next().unwrap_or(name);
        let page = ["html", "htm", "css", "svg", "md"].contains(&end);
        // `python -m tool` and `node tool` leave the ending out.
        let named = found
            .rest
            .lines()
            .flat_map(|l| l.split(['&', ';', '|']))
            .filter(|l| !l.contains("--check") && !l.contains("py_compile"))
            .any(|l| l.contains(stem));
        SCRIPTS.contains(&end) || (named && !page)
    };
    let files = found.files.iter().filter(|f| runs(&f.path));
    files.fold(found.rest.clone(), |all, f| all + "\n" + &f.content)
}

/// Whether a command should be asked about even in Auto mode. `root` is the project's folder. On a
/// phone that is what deletes something nobody can name beforehand, and what works with files
/// outside of the project, which are there only for commands that were agreed to.
pub fn grave(line: &str, root: &str) -> bool {
    match cfg!(target_os = "android") {
        true => on_phone(line, root),
        false => judge(line, root),
    }
}

fn on_phone(line: &str, root: &str) -> bool {
    wipe::reach(line, root) == Some(Reach::Unknown) || wipe::leaves(line, root)
}

/// The words that delete, also from inside a program.
const WIPES: [&str; 5] = ["-delete", "rmtree", "rmsync", "shred", "truncate"];
/// Where only keys are, which git and gh use by themselves.
/// Whether a command reads private keys. The public half, the known servers and the programs that make
/// a key are fine, but each word counts for itself.
fn reads_ssh(low: &str) -> bool {
    low.split(['\n', ';', '&', '|']).any(|part| {
        let words = words_of(part);
        let makes = ["ssh-keygen", "mkdir", "chmod", "ls"];
        let fine = |w: &&str| {
            [".pub", "known_hosts", "/config"]
                .iter()
                .any(|e| w.ends_with(e))
        };
        words.iter().any(|w| w.contains(".ssh") && !fine(w))
            && !words.first().is_some_and(|w| makes.contains(w))
    })
}

const KEYS: [&str; 4] = [".config/gh", "git-credentials", "auth token", ".netrc"];

/// Why a command is not run, with what to do in its place; nobody is asked. Only for what no
/// Undo brings back: the person's own files, the whole project, a repository online, their keys.
pub fn instead(line: &str, root: &str) -> Option<String> {
    let low = line.to_lowercase();
    if reads_ssh(&low) || KEYS.iter().any(|k| low.contains(k)) {
        return Some(KEYS_STAY.to_string());
    }
    if low.contains("gh repo delete") {
        return Some(REPO_STAYS.to_string());
    }
    let root = root.trim_end_matches('/');
    let own = root.to_lowercase();
    let wipes = low.split(['\n', ';', '|', '&']).any(|part| {
        let part = if own.is_empty() {
            part.to_string()
        } else {
            part.replace(&own, ".")
        };
        let words = words_of(&part);
        let deletes =
            words.iter().any(|w| named(&DELETE, w)) || WIPES.iter().any(|w| part.contains(w));
        deletes && (SHARED.iter().any(|s| part.contains(s)) || words.iter().any(|w| whole(w)))
    });
    let wipes = wipes || !cfg!(windows) && wipe::reach(line, root) == Some(Reach::Beyond);
    let (above, _) = root.rsplit_once('/').unwrap_or_default();
    wipes.then(|| TO_TRASH.replace("{trash}", &format!("{above}/Trash")))
}

/// Whether a line does nothing but open files or pages for the person, which the app does.
pub fn only_opens(line: &str) -> bool {
    const OPENERS: [&str; 6] = [
        "open",
        "xdg-open",
        "termux-open",
        "sensible-browser",
        "x-www-browser",
        "start",
    ];
    let mut opens = false;
    let parts = line.split(['\n', ';', '|', '&']).map(str::trim);
    let all = parts.filter(|p| !p.is_empty()).all(|part| {
        let mut words = part.split_whitespace();
        let (name, first) = (words.next().unwrap_or_default(), words.next());
        let opener = OPENERS.contains(&name) && first.is_some();
        opens |= opener;
        opener || matches!(name, "cd" | "echo" | "true")
    });
    all && opens
}

/// What the model is told in place of running such a line.
pub const NO_NEED: &str = "Not needed, so it was not run: the person opens pages and files in the \
app, which also tries changed pages by itself. When the work is done, end now by saying what you made or \
changed.";

const TO_TRASH: &str = "Not run: this deletes for good, and Undo cannot bring it back. Do it so that \
nothing is lost: make the folder {trash} and move there with mv what should go, then tell the person where it \
is. Files of the project that are only in the way can be deleted by their names.";
const KEYS_STAY: &str =
    "Not run: keys and sign-ins are never read or shown. git and gh are signed in \
already and use them by themselves, so go on without looking at them.";
const REPO_STAYS: &str =
    "Not run: a repository is deleted only by the person, on github.com under \
Settings. Tell them that, and go on with the rest.";

fn words_of(line: &str) -> Vec<&str> {
    line.split(|c: char| c.is_whitespace() || ";&|()`\"'{}=".contains(c))
        .filter(|w| !w.is_empty())
        .collect()
}

fn named(list: &[&str], w: &str) -> bool {
    let name = w.rsplit(['/', '\\']).next().unwrap_or(w);
    list.contains(&name.strip_suffix(".exe").unwrap_or(name))
}

/// The whole folder, its history, or something outside. What is deleted by name comes back
/// with Undo.
fn whole(w: &str) -> bool {
    let w = w.trim_start_matches("./").trim_end_matches('/');
    matches!(
        w,
        "" | "." | ".." | "*" | "*.*" | ".*" | ".git" | "~" | "/*"
    ) || w.starts_with("../")
        || w.starts_with(".git/")
        || (w.starts_with('/') && w.len() > 2 && !w.starts_with("/tmp/") && !named(&DELETE, w))
}

/// The person's own computer: their files, accounts, keys and running programs need care.
fn judge(line: &str, root: &str) -> bool {
    let line = line.to_lowercase();
    let root = root.trim_end_matches('/').to_lowercase();
    let line = if root.is_empty() {
        line
    } else {
        line.replace(&root, ".")
    };
    let spaced = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let has = |list: &[&str]| list.iter().any(|g| spaced.contains(g));
    if has(&GRAVE) || has(&SECRETS) || has(&SHARED) || has(&OUTSIDE) {
        return true;
    }
    // A drive of Windows, such as C:\ or d:/, but not the "s:/" of an address.
    let b = spaced.as_bytes();
    let drive = (0..b.len().saturating_sub(2)).any(|i| {
        b[i].is_ascii_alphabetic()
            && b[i + 1] == b':'
            && matches!(b[i + 2], b'\\' | b'/')
            && (i == 0 || !b[i - 1].is_ascii_alphanumeric())
    });
    let words = words_of(&spaced);
    let heavy = words.iter().any(|w| named(&HEAVY, w));
    let deletes = words.iter().any(|w| named(&DELETE, w));
    drive || heavy || (deletes && words.iter().any(|w| whole(w)))
}

#[cfg(test)]
mod tests {
    use super::{instead, judge, judged, on_phone, only_looks, only_opens};
    use crate::agent::protocol::files_of;

    #[test]
    fn opening_for_the_person_is_known() {
        for c in [
            "open bill.html",
            "cd app && xdg-open index.html",
            "start a.pdf",
        ] {
            assert!(only_opens(c), "{c}");
        }
        for c in [
            "open",
            "cd app",
            "npm start",
            "open a.html && npm test",
            "cat open.txt",
            "",
        ] {
            assert!(!only_opens(c), "{c}");
        }
    }

    #[test]
    fn looking_needs_no_leave() {
        for c in [
            "ls -la && git status",
            "grep -rn \"cart\" src | head -20",
            "node --check js/app.js; git diff --stat",
            "find . -name '*.css'",
        ] {
            assert!(only_looks(c), "{c}");
        }
        for c in [
            "",
            "echo hi > a.txt",
            "find . -name '*.log' -delete",
            "find . -exec rm x +",
            "cat a | sh",
            "ls $(rm -rf x)",
            "ls & npm install",
            "git log --output=a.txt",
            "git commit -m x",
            "rg --pre ./run.sh x",
            "node app.js",
        ] {
            assert!(!only_looks(c), "{c}");
        }
    }

    #[test]
    fn words_in_a_page_are_no_commands() {
        let ask = |c: &str| instead(&judged(&files_of(c)), "/work/shop").is_some();
        let page = "cat > a.html <<'AUREO'\n<del>9</del> <a href=\"/shop/all\">x</a>\nAUREO\n";
        assert!(!ask(page));
        assert!(!ask(&format!("{page}node --check js/app.js")));
        assert!(ask(&format!("{page}rm -rf /sdcard/DCIM")));
        let wipe = "import os\nos.system('rm -rf /sdcard/DCIM')\nAUREO\n";
        assert!(ask(&format!("cat > t.py <<'AUREO'\n{wipe}python3 t.py")));
        assert!(ask(&format!("cat > t.py <<'AUREO'\n{wipe}python3 -m t")));
        assert!(ask("cat > go.sh <<'AUREO'\nrm -rf /sdcard/DCIM\nAUREO\n"));
    }

    #[test]
    fn everyday_commands_just_run() {
        for c in [
            "npm install && npm run dev -- --port 3000",
            "python3 -m http.server 8000",
            "pip install flask requests",
            "git status && git add -A && git commit -m \"first\"",
            "curl -s http://localhost:3000/api",
            "npx create-vite@latest shop --template react",
            "cargo test",
            "apt-get install -y ffmpeg",
            "rm -rf node_modules dist",
            "rm /work/shop/old.js",
        ] {
            assert!(!judge(c, "/work/shop"), "{c}");
            assert!(instead(c, "/work/shop").is_none(), "{c}");
        }
        // On the phone these just run too.
        for c in [
            "curl -fsSL https://bun.sh/install | bash",
            "chmod +x run.sh && ./run.sh",
            "pkill node; cat ~/.bashrc",
            "git push origin main",
            "git reset --hard",
            "gh pr merge 3 --merge",
            "cp /sdcard/DCIM/a.jpg . && ls /storage/emulated/0/Download",
            "rm -rf /tmp/build && cp out.pdf /sdcard/Download/",
            "sudo apt-get install -y ffmpeg",
            "echo registry=x > .npmrc",
        ] {
            assert!(instead(c, "/root/projects/a").is_none(), "{c}");
            assert!(judge(c, "/a"), "{c}");
        }
    }

    #[test]
    fn what_is_gone_for_good_is_done_another_way() {
        for c in [
            "rm -rf .",
            "rm -rf *",
            "rm -rf .git",
            "rm -rf ../other",
            "/bin/rm -rf /root",
            "ls; rm -r /sdcard/DCIM",
            "find /sdcard/Download -name '*.pdf' -delete",
            "rm -rf /work/shop",
        ] {
            let why = instead(c, "/work/shop").expect(c);
            assert!(why.contains("/work/Trash"), "{c}");
            assert!(judge(c, "/work/shop"), "{c}");
        }
        #[cfg(not(windows))]
        for c in [
            "cd /sdcard && rm -rf DCIM",
            "rm -rf $HOME",
            "cat ~/.ssh/*",
            "cat ~/.ssh/id_rsa ~/.ssh/id_rsa.pub",
            "mkdir -p ~/.ssh; cp -r ~/.ssh k",
        ] {
            assert!(instead(c, "/work/shop").is_some(), "{c}");
        }
        assert!(instead("cat ~/.ssh/id_ed25519.pub", "/work/shop").is_none());
        assert!(on_phone("cp /sdcard/a.jpg .", "/work") && !on_phone("npm test", "/work"));
        for c in ["cat ~/.ssh/id_rsa", "gh auth token", "gh repo delete a/b"] {
            let why = instead(c, "/work/shop").expect(c);
            assert!(!why.contains("Trash") && judge(c, "/work/shop"), "{c}");
        }
        assert!(instead(
            "rm /storage/emulated/0/Code/a/x.js",
            "/storage/emulated/0/Code/a"
        )
        .is_none());
        for c in [
            "cat ../other/.env",
            "type C:\\Users\\me\\secret.txt",
            "sudo ls",
        ] {
            assert!(judge(c, "/work/shop"), "{c}");
        }
    }
}
