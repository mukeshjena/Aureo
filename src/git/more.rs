//! Less common work on a repository: amending, stashes, tags, work trees and a look at
//! everything that changed.

use std::path::{Path, PathBuf};

use super::read::{Change, Status};
use super::run::Repo;
use super::strings as text;
use super::work::{all_of, listed, FROM_INPUT};

/// Changes that were put aside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stash {
    pub at: usize,
    pub words: String,
}

/// Reads `stash list` lines such as "stash@{0}: On main: half done".
fn stashes_of(raw: &str) -> Vec<Stash> {
    raw.lines()
        .enumerate()
        .map(|(at, l)| Stash {
            at,
            words: l.split_once(": ").map_or(l, |(_, w)| w).to_string(),
        })
        .collect()
}

/// Reads `worktree list --porcelain`: folder and branch of each.
fn trees_of(raw: &str) -> Vec<(PathBuf, String)> {
    raw.split("\n\n")
        .filter(|block| !block.lines().any(|l| l == "bare"))
        .filter_map(|block| {
            let of = |key: &str| block.lines().find_map(|l| l.strip_prefix(key));
            let branch = of("branch ").map(|b| b.trim_start_matches("refs/heads/"));
            Some((
                PathBuf::from(of("worktree ")?),
                branch.unwrap_or_default().to_string(),
            ))
        })
        .collect()
}

/// Where git keeps its data about the repository `dir` is in.
fn data_of(dir: &Path) -> Option<PathBuf> {
    // The folder may be a part of a larger repository.
    let dir = dir.ancestors().find(|d| d.join(".git").exists())?;
    let git = dir.join(".git");
    if git.is_dir() {
        return Some(git);
    }
    // A work tree's folder points to where its data is.
    let text = std::fs::read_to_string(&git).ok()?;
    Some(dir.join(text.strip_prefix("gitdir: ")?.trim()))
}

/// The branch of the repository in `dir` without starting git; `None` when there is none.
pub fn head_of(dir: &Path) -> Option<String> {
    let head = std::fs::read_to_string(data_of(dir)?.join("HEAD")).ok()?;
    let head = head.trim();
    Some(match head.strip_prefix("ref: refs/heads/") {
        Some(name) => name.to_string(),
        None => head.chars().take(7).collect(),
    })
}

/// Whether a merge was begun and not finished.
pub(super) fn merging(dir: &Path) -> bool {
    data_of(dir).is_some_and(|g| g.join("MERGE_HEAD").exists())
}

/// A number that changes when somebody commits, stages, switches, merges or fetches. Cheap
/// enough to look at all the time.
pub fn pulse(dir: &Path) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    if let Some(git) = data_of(dir) {
        for name in [
            "HEAD",
            "index",
            "logs/HEAD",
            "MERGE_HEAD",
            "FETCH_HEAD",
            "packed-refs",
            "config",
        ] {
            let about = std::fs::metadata(git.join(name)).ok();
            about.map(|m| (m.len(), m.modified().ok())).hash(&mut h);
        }
    }
    h.finish()
}

/// After going back there is nothing left to solve, whatever git said before.
fn undone(why: String, said: &str) -> String {
    match why == text::CONFLICTS {
        true => said.into(),
        false => why,
    }
}

impl Repo {
    /// Adds the picked files to the newest commit; an empty message keeps the old one.
    pub async fn amend(&self, s: &Status, picked: &[Change], message: &str) -> Result<(), String> {
        let mut line = vec!["commit", "-q", "--amend"];
        match message {
            "" => line.push("--no-edit"),
            m => line.extend(["-m", m]),
        }
        if all_of(s, picked) {
            self.feed(&["add", "-A"], String::new()).await?;
            return self.feed(&line, String::new()).await;
        }
        // What was staged elsewhere but not picked here stays out.
        line.push("--only");
        if picked.is_empty() {
            return self.feed(&line, String::new()).await;
        }
        self.know(picked).await?;
        line.extend(FROM_INPUT);
        self.feed(&line, listed(picked, true)).await
    }

    /// Puts every file back as it was at the last commit and deletes new ones.
    pub async fn discard_all(&self, fresh: bool) -> Result<(), String> {
        if !fresh {
            self.git(&["reset", "-q", "--hard", "HEAD"]).await?;
        }
        self.git(&["clean", "-f", "-d", "-q"]).await.map(|_| ())
    }

    pub async fn stash(&self, words: &str) -> Result<(), String> {
        let mut line = vec!["stash", "push", "-q", "--include-untracked"];
        if !words.is_empty() {
            line.extend(["-m", words]);
        }
        self.git(&line).await.map(|_| ())
    }

    pub async fn stashes(&self) -> Result<Vec<Stash>, String> {
        Ok(stashes_of(&self.git(&["stash", "list"]).await?))
    }

    /// `what` is "pop", "apply" or "drop".
    pub async fn stash_do(&self, what: &str, at: usize) -> Result<(), String> {
        let name = format!("stash@{{{at}}}");
        self.git(&["stash", what, "-q", &name]).await.map(|_| ())
    }

    pub async fn tags(&self) -> Result<Vec<String>, String> {
        let raw = self.git(&["tag", "--sort=-creatordate"]).await?;
        Ok(raw.lines().map(str::to_string).collect())
    }

    pub async fn tag(&self, name: &str) -> Result<(), String> {
        self.git(&["tag", "--", name]).await.map(|_| ())
    }

    pub async fn drop_tag(&self, name: &str) -> Result<(), String> {
        self.git(&["tag", "-d", "--", name]).await.map(|_| ())
    }

    pub async fn push_tags(&self, token: &str) -> Result<(), String> {
        let to = self.server().await?;
        let line = ["push", "-q", &to, "--tags"];
        self.far(&line, token).await.map(|_| ())
    }

    /// Replaces the branch on the server, unless somebody else has pushed to it meanwhile.
    pub async fn push_over(&self, token: &str) -> Result<(), String> {
        let to = self.server().await?;
        // The second word also covers commits that were fetched but never brought in.
        let line = [
            "push",
            "-q",
            "--force-with-lease",
            "--force-if-includes",
            "-u",
            &to,
            "HEAD",
        ];
        self.far(&line, token).await.map(|_| ())
    }

    /// Brings the server's commits in and puts the own ones after them.
    pub async fn pull_rebase(&self, token: &str) -> Result<(), String> {
        let line = ["pull", "-q", "--rebase", "--autostash"];
        let done = self.far(&line, token).await.map(|_| ());
        if done.is_err() {
            // A half-done rebase would leave a state this app has no screen for.
            let _ = self.git(&["rebase", "--abort"]).await;
        }
        done.map_err(|e| undone(e, text::WENT_BACK))
    }

    pub async fn drop_remote(&self) -> Result<(), String> {
        let name = self.server().await?;
        self.git(&["remote", "remove", &name]).await.map(|_| ())
    }

    pub async fn rename_branch(&self, name: &str) -> Result<(), String> {
        self.git(&["branch", "-m", "--", name]).await.map(|_| ())
    }

    /// Makes a commit that undoes an earlier one.
    pub async fn revert(&self, hash: &str) -> Result<(), String> {
        let done = self.git(&["revert", "--no-edit", hash]).await.map(|_| ());
        if done.is_err() {
            let _ = self.git(&["revert", "--abort"]).await;
        }
        done.map_err(|e| undone(e, text::NOT_UNDONE))
    }

    /// Subject and body of the commits `base` on the server does not have, newest first.
    pub async fn beyond(&self, base: &str) -> Vec<(String, String)> {
        let to = self.server().await.unwrap_or_default();
        let range = format!("{to}/{base}..HEAD");
        let line = [
            "log",
            "--no-merges",
            "--max-count=50",
            "-z",
            "--format=%s%x1f%b",
            &range,
        ];
        let raw = self.git(&line).await.unwrap_or_default();
        raw.split('\0')
            .filter_map(|c| c.split_once('\u{1f}'))
            .map(|(s, b)| (s.trim().to_string(), b.trim().to_string()))
            .collect()
    }

    /// The folders this repository is checked out in, the main one first.
    pub async fn trees(&self) -> Vec<(PathBuf, String)> {
        let raw = self.git(&["worktree", "list", "--porcelain"]).await;
        raw.map(|r| trees_of(&r)).unwrap_or_default()
    }

    /// Everything that changed since the last commit, in at most `cap` characters.
    pub async fn whole_diff(&self, s: &Status, cap: usize) -> Result<String, String> {
        let names: String = s.files.iter().take(200).fold(String::new(), |all, f| {
            format!("{all}{:?} {}\n", f.mark, f.path)
        });
        let mut out = format!("Files:\n{names}\nChanges:\n");
        if !s.fresh {
            out.push_str(&self.git(&["diff", "--no-ext-diff", "HEAD"]).await?);
        }
        let new = |f: &&Change| s.fresh || f.mark == super::read::Mark::New;
        for f in s.files.iter().filter(new).take(8) {
            if out.len() > cap {
                break;
            }
            let text = self.diff(f, true).await.unwrap_or_default();
            let start: String = text.chars().take(2500).collect();
            out.push_str(&format!("\nNew file {}\n{start}", f.path));
        }
        Ok(out.chars().take(cap).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_read() {
        let s = stashes_of("stash@{0}: On main: half done\nstash@{1}: WIP on main: 1a2 x\n");
        assert_eq!((s.len(), s[0].words.as_str()), (2, "On main: half done"));
        let t = trees_of(
            "worktree /a\nHEAD 1\nbranch refs/heads/main\n\nworktree /b\nHEAD 2\ndetached\n\n",
        );
        assert_eq!(t[0], (PathBuf::from("/a"), "main".into()));
        assert_eq!(t[1], (PathBuf::from("/b"), String::new()));
    }

    #[cfg(not(target_os = "android"))]
    #[tokio::test]
    async fn work_can_be_put_aside_amended_and_tagged() {
        let dir = std::env::temp_dir().join(format!("aureo-more-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(head_of(&dir), None);
        if let Ok(Some(_)) = Repo::open(&dir).await {
            return;
        }
        let r = Repo::init(&dir).await.unwrap();
        assert_eq!(head_of(&dir).as_deref(), Some("main"));
        r.set_author("Test", "test@example.com").await.unwrap();
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        let s = r.status().await.unwrap();
        assert!(r.whole_diff(&s, 9000).await.unwrap().contains("+one"));
        let before = pulse(&dir);
        r.commit(&s, &s.files, "first").await.unwrap();
        let after = pulse(&dir);
        r.status().await.unwrap();
        // Looking changes nothing, or the page would never come to rest.
        assert!(before != after && pulse(&dir) == after);

        std::fs::write(dir.join("a.txt"), "two\n").unwrap();
        std::fs::write(dir.join("b.txt"), "new\n").unwrap();
        r.stash("half done").await.unwrap();
        assert!(r.status().await.unwrap().files.is_empty());
        assert!(r.stashes().await.unwrap()[0].words.contains("half done"));
        r.stash_do("pop", 0).await.unwrap();
        let s = r.status().await.unwrap();
        assert_eq!(s.files.len(), 2);
        r.amend(&s, &s.files, "better").await.unwrap();
        let log = r.commits(0).await.unwrap();
        assert_eq!((log.len(), log[0].subject.as_str()), (1, "better"));

        r.tag("v1").await.unwrap();
        assert_eq!(r.tags().await.unwrap(), ["v1"]);
        r.drop_tag("v1").await.unwrap();
        r.rename_branch("trunk").await.unwrap();
        assert_eq!(r.trees().await[0].1, "trunk");
        std::fs::write(dir.join("a.txt"), "three\n").unwrap();
        std::fs::write(dir.join("c.txt"), "c\n").unwrap();
        r.discard_all(false).await.unwrap();
        assert!(r.status().await.unwrap().files.is_empty());
        assert!(super::super::printed().iter().any(|l| l.contains("tag -d")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
