//! What a repository looks like: changed files, branches, commits and their differences.

use super::run::Repo;

/// Between the fields of one line.
const SEP: char = '\u{1f}';
/// Commits read at a time.
pub const PAGE: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    New,
    Edited,
    Deleted,
    Renamed,
    Conflict,
}

/// One file that differs from the last commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    /// Its earlier name after a rename.
    pub from: Option<String>,
    pub mark: Mark,
}

/// Where the repository stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    /// Branch name, or the short commit when no branch is checked out.
    pub branch: String,
    pub detached: bool,
    /// There is no commit yet.
    pub fresh: bool,
    /// A merge was begun and waits for its commit.
    pub merging: bool,
    /// The branch on the server; none when it was deleted there.
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    /// Short name; branches of a server begin with the server's name.
    pub name: String,
    pub remote: bool,
    pub current: bool,
    pub when: i64,
    pub subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub short: String,
    pub author: String,
    pub when: i64,
    /// Branches and tags that point here.
    pub refs: Vec<String>,
    pub subject: String,
}

/// The changes of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    pub path: String,
    pub added: usize,
    pub removed: usize,
    pub text: String,
}

/// Reads `status --porcelain=v2 --branch -z`.
fn status_of(raw: &str) -> Status {
    let mut s = Status::default();
    let mut parts = raw.split('\0').filter(|p| !p.is_empty());
    let mut oid = "";
    let mut compared = false;
    while let Some(p) = parts.next() {
        if let Some(head) = p.strip_prefix("# branch.") {
            match head.split_once(' ') {
                Some(("oid", "(initial)")) => s.fresh = true,
                Some(("oid", id)) => oid = id,
                Some(("head", "(detached)")) => s.detached = true,
                Some(("head", name)) => s.branch = name.to_string(),
                Some(("upstream", name)) => s.upstream = Some(name.to_string()),
                Some(("ab", counts)) => {
                    compared = true;
                    for c in counts.split(' ') {
                        let n = c[1..].parse().unwrap_or(0);
                        if c.starts_with('+') {
                            s.ahead = n;
                        } else {
                            s.behind = n;
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        let (kind, rest) = p.split_at(1);
        let change = match kind {
            "?" => Some((rest.trim_start().to_string(), None, Mark::New)),
            // Fixed fields come before the path, which may hold spaces.
            "1" => p.splitn(9, ' ').nth(8).map(|path| {
                let xy = &p[2..4];
                let mark = if xy.contains('A') {
                    Mark::New
                } else if xy.contains('D') {
                    Mark::Deleted
                } else {
                    Mark::Edited
                };
                (path.to_string(), None, mark)
            }),
            "2" => {
                let from = parts.next().map(str::to_string);
                p.splitn(10, ' ')
                    .nth(9)
                    .map(|path| (path.to_string(), from, Mark::Renamed))
            }
            "u" => p
                .splitn(11, ' ')
                .nth(10)
                .map(|path| (path.to_string(), None, Mark::Conflict)),
            _ => None,
        };
        if let Some((path, from, mark)) = change {
            s.files.push(Change { path, from, mark });
        }
    }
    if !compared {
        s.upstream = None;
    }
    if s.detached {
        s.branch = oid.chars().take(7).collect();
    }
    s
}

fn branches_of(raw: &str) -> Vec<Branch> {
    raw.lines()
        .filter_map(|l| {
            let mut f = l.splitn(4, SEP);
            let (full, head, when, subject) = (f.next()?, f.next()?, f.next()?, f.next()?);
            let (name, remote) = match full.strip_prefix("refs/heads/") {
                Some(n) => (n, false),
                None => (full.strip_prefix("refs/remotes/")?, true),
            };
            // The server's own pointer to its main branch says nothing new.
            if remote && name.ends_with("/HEAD") {
                return None;
            }
            Some(Branch {
                name: name.to_string(),
                remote,
                current: head == "*",
                when: when.parse().unwrap_or(0),
                subject: subject.to_string(),
            })
        })
        .collect()
}

fn commits_of(raw: &str) -> Vec<Commit> {
    raw.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(6, SEP).collect();
            let [hash, short, author, when, refs, subject] = f[..] else {
                return None;
            };
            Some(Commit {
                hash: hash.into(),
                short: short.into(),
                author: author.into(),
                when: when.parse().unwrap_or(0),
                refs: refs
                    .split(", ")
                    .map(|r| r.trim_start_matches("HEAD -> "))
                    .filter(|r| !r.is_empty() && *r != "HEAD" && !r.ends_with("/HEAD"))
                    .map(str::to_string)
                    .collect(),
                subject: subject.into(),
            })
        })
        .collect()
}

/// Splits a patch into its files; the technical lines before the first hunk are left out.
pub fn files_of(patch: &str) -> Vec<FileDiff> {
    let mut out: Vec<FileDiff> = Vec::new();
    let mut inside = false;
    for line in patch.lines() {
        if let Some(names) = line.strip_prefix("diff --git ") {
            inside = false;
            let path = names.rsplit_once(" b/").map_or(names, |(_, p)| p);
            out.push(FileDiff {
                path: path.trim_end_matches('"').to_string(),
                added: 0,
                removed: 0,
                text: String::new(),
            });
            continue;
        }
        let Some(f) = out.last_mut() else { continue };
        if line.starts_with("@@") {
            inside = true;
        } else if !inside {
            if line.starts_with("Binary files") {
                f.text.push_str(super::strings::BINARY);
            }
            continue;
        }
        if line.starts_with('+') {
            f.added += 1;
        } else if line.starts_with('-') {
            f.removed += 1;
        } else if line.starts_with('\\') {
            continue;
        }
        f.text.push_str(line);
        f.text.push('\n');
    }
    out
}

/// The address as Git wants it: "github.com/a/b" gets its https.
pub fn full_address(typed: &str) -> String {
    let t = typed.trim();
    let hosts = [
        "github.com/",
        "www.github.com/",
        "gitlab.com/",
        "bitbucket.org/",
    ];
    match hosts.iter().any(|h| t.starts_with(h)) {
        true => format!("https://{t}"),
        false => t.to_string(),
    }
}

/// "owner/name" of an address, or the address without its protocol.
pub fn repo_name(url: &str) -> String {
    let u = url.trim().trim_end_matches('/').trim_end_matches(".git");
    let u = u.split_once("://").map_or(u, |(_, r)| r);
    let u = u.rsplit_once('@').map_or(u, |(_, r)| r);
    u.trim_start_matches("github.com/")
        .trim_start_matches("github.com:")
        .to_string()
}

impl Repo {
    pub async fn status(&self) -> Result<Status, String> {
        let raw = self
            .git(&[
                "--no-optional-locks",
                "status",
                "--porcelain=v2",
                "--branch",
                "--untracked-files=all",
                "-z",
            ])
            .await?;
        Ok(Status {
            merging: super::more::merging(&self.top()),
            ..status_of(&raw)
        })
    }

    /// Address of the server, when one is set.
    pub async fn remote(&self) -> Option<String> {
        let all = self.git(&["remote", "-v"]).await.ok()?;
        let urls: Vec<(&str, &str)> = all.lines().filter_map(|l| l.split_once('\t')).collect();
        urls.iter()
            .find(|(n, _)| *n == "origin")
            .or(urls.first())
            .and_then(|(_, u)| u.split(' ').next())
            .map(str::to_string)
    }

    pub async fn branches(&self) -> Result<Vec<Branch>, String> {
        let raw = self
            .git(&[
                "for-each-ref",
                "--sort=-committerdate",
                "--format=%(refname)%1f%(HEAD)%1f%(committerdate:unix)%1f%(subject)",
                "refs/heads",
                "refs/remotes",
            ])
            .await?;
        Ok(branches_of(&raw))
    }

    /// Commits of the current branch, newest first, after the first `skip`.
    pub async fn commits(&self, skip: usize) -> Result<Vec<Commit>, String> {
        let raw = self
            .git(&[
                "log",
                "--format=%H%x1f%h%x1f%an%x1f%at%x1f%D%x1f%s",
                &format!("--max-count={PAGE}"),
                &format!("--skip={skip}"),
            ])
            .await?;
        Ok(commits_of(&raw))
    }

    /// The rest of a commit's message, and its files.
    pub async fn commit_of(&self, hash: &str) -> Result<(String, Vec<FileDiff>), String> {
        let raw = self
            .git(&[
                "show",
                "--first-parent",
                "-m",
                "--no-ext-diff",
                "--format=%b%x1f",
                hash,
            ])
            .await?;
        let (body, patch) = raw.split_once(SEP).unwrap_or(("", &raw));
        Ok((body.trim().to_string(), files_of(patch)))
    }

    /// What changed in a file since the last commit.
    pub async fn diff(&self, change: &Change, fresh: bool) -> Result<String, String> {
        let raw = if fresh || change.mark == Mark::New {
            let none = if cfg!(windows) { "NUL" } else { "/dev/null" };
            self.ask(&[
                "diff",
                "--no-ext-diff",
                "--no-index",
                "--",
                none,
                &change.path,
            ])
            .await?
        } else {
            self.git(&[
                "diff",
                "--no-ext-diff",
                "HEAD",
                "--",
                &format!(":(literal){}", change.path),
            ])
            .await?
        };
        let text: Vec<String> = files_of(&raw).into_iter().map(|f| f.text).collect();
        Ok(text.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_is_read() {
        let raw = "# branch.oid abcdef123456\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -1\0\
1 .M N... 100644 100644 100644 a b my file.txt\0\
2 R. N... 100644 100644 100644 a b R100 new.txt\0old.txt\0\
u UU N... 1 1 1 1 a b c both.txt\0\
1 D. N... 100644 000000 000000 a b gone.txt\0? src/\0";
        let s = status_of(raw);
        assert_eq!((s.branch.as_str(), s.ahead, s.behind), ("main", 2, 1));
        let all: Vec<(&str, Mark)> = s.files.iter().map(|f| (f.path.as_str(), f.mark)).collect();
        assert_eq!(
            all,
            [
                ("my file.txt", Mark::Edited),
                ("new.txt", Mark::Renamed),
                ("both.txt", Mark::Conflict),
                ("gone.txt", Mark::Deleted),
                ("src/", Mark::New)
            ]
        );
        assert_eq!(s.files[1].from.as_deref(), Some("old.txt"));
        let d = status_of("# branch.oid abcdef123456\0# branch.head (detached)\0");
        assert!(d.detached && d.branch == "abcdef1");
        // Its branch on the server is gone: there is nothing to compare with.
        let gone = "# branch.oid a\0# branch.head x\0# branch.upstream origin/x\0";
        assert_eq!(status_of(gone).upstream, None);
        assert!(status_of("# branch.oid (initial)\0# branch.head main\0").fresh);
    }

    #[test]
    fn a_patch_is_split_into_files() {
        let raw = "diff --git a/x.txt b/x.txt\nindex 1..2 100644\n--- a/x.txt\n+++ b/x.txt\n@@ -1 +1,2 @@\n-a\n+b\n+c\n\\ No newline at end of file\ndiff --git a/i.png b/i.png\nBinary files a/i.png and b/i.png differ\n";
        let f = files_of(raw);
        assert_eq!(
            (f[0].path.as_str(), f[0].added, f[0].removed),
            ("x.txt", 2, 1)
        );
        assert_eq!(f[0].text, "@@ -1 +1,2 @@\n-a\n+b\n+c\n");
        assert_eq!(f[1].text, super::super::strings::BINARY);
    }

    #[test]
    fn addresses_become_names() {
        for url in [
            "https://github.com/me/shop.git",
            "git@github.com:me/shop.git",
            "https://user:pw@github.com/me/shop/",
        ] {
            assert_eq!(repo_name(url), "me/shop");
        }
        assert_eq!(repo_name("https://gitlab.com/a/b"), "gitlab.com/a/b");
    }
}
