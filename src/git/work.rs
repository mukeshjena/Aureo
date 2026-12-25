//! Changing a repository: commits, branches and the server.

use super::read::{Change, Mark, Status};
use super::run::Repo;
use super::strings as text;

/// The name of the server's address.
const SERVER: &str = "origin";

impl Repo {
    /// An author for the repositories of tests.
    #[cfg(test)]
    pub async fn set_author(&self, name: &str, email: &str) -> Result<(), String> {
        self.git(&["config", "--local", "user.name", name]).await?;
        self.git(&["config", "--local", "user.email", email])
            .await?;
        Ok(())
    }

    /// Commits the picked files, or everything when all are picked. After a merge git takes
    /// only everything; without a message the merge's own is used.
    pub async fn commit(&self, s: &Status, picked: &[Change], message: &str) -> Result<(), String> {
        let whole = s.merging || all_of(s, picked);
        let taken = if whole { &s.files[..] } else { picked };
        if self.half_solved(taken) {
            return Err(text::NOT_SOLVED.into());
        }
        let mut line = vec!["commit", "-q"];
        match message {
            "" => line.extend(["--no-edit", "--cleanup=strip"]),
            m => line.extend(["-m", m]),
        }
        if whole {
            self.feed(&["add", "-A"], String::new()).await?;
            return self.feed(&line, String::new()).await;
        }
        self.know(picked).await?;
        line.extend(FROM_INPUT);
        self.feed(&line, listed(picked, true)).await
    }

    /// Lets git know the picked files, or it would not commit new ones. Deleted ones it knows.
    pub(super) async fn know(&self, picked: &[Change]) -> Result<(), String> {
        let there = picked.iter().filter(|c| c.mark != Mark::Deleted).cloned();
        let there: Vec<Change> = there.collect();
        if there.is_empty() {
            return Ok(());
        }
        let line = [&["add", "-A"][..], &FROM_INPUT].concat();
        self.feed(&line, listed(&there, false)).await
    }

    /// Whether a file in conflict still holds git's marks.
    fn half_solved(&self, files: &[Change]) -> bool {
        let top = self.top();
        let clash = files.iter().filter(|c| c.mark == Mark::Conflict);
        clash
            .filter_map(|c| std::fs::read(top.join(&c.path)).ok())
            .any(|body| has_marks(&String::from_utf8_lossy(&body)))
    }

    /// Goes back to how it was before a merge that is still open.
    pub async fn stop_merge(&self) -> Result<(), String> {
        self.git(&["merge", "--abort"]).await.map(|_| ())
    }

    /// Takes the newest commit back and keeps its changes in the files.
    pub async fn uncommit(&self) -> Result<(), String> {
        let before = self.git(&["rev-parse", "-q", "--verify", "HEAD~1"]).await;
        let line: &[&str] = match before {
            Ok(_) => &["reset", "--soft", "HEAD~1"],
            // The very first commit.
            Err(_) => &["update-ref", "-d", "HEAD"],
        };
        self.git(line).await.map(|_| ())
    }

    /// Puts a file back as it was at the last commit. A new file is deleted.
    pub async fn discard(&self, c: &Change, fresh: bool) -> Result<(), String> {
        let path = format!(":(literal){}", c.path);
        if fresh || c.mark == Mark::New {
            // It may be known to the next commit already.
            let _ = self
                .git(&[
                    "rm",
                    "-r",
                    "-q",
                    "--cached",
                    "--ignore-unmatch",
                    "--",
                    &path,
                ])
                .await;
            return self
                .git(&["clean", "-f", "-d", "-q", "--", &path])
                .await
                .map(|_| ());
        }
        let back = ["restore", "--source=HEAD", "--staged", "--worktree", "--"];
        if let Some(from) = &c.from {
            self.git(&[&back[..], &[&format!(":(literal){from}")]].concat())
                .await?;
            self.git(&["rm", "-q", "-f", "--ignore-unmatch", "--", &path])
                .await?;
            return Ok(());
        }
        self.git(&[&back[..], &[&path]].concat()).await.map(|_| ())
    }

    /// Goes to a branch. One that only the server has gets a local copy first.
    pub async fn switch(&self, name: &str, remote: bool) -> Result<(), String> {
        if !remote {
            return self.git(&["switch", "-q", name]).await.map(|_| ());
        }
        let local = name.split_once('/').map_or(name, |(_, n)| n);
        let known = format!("refs/heads/{local}");
        if self
            .git(&["rev-parse", "-q", "--verify", &known])
            .await
            .is_ok()
        {
            return self.git(&["switch", "-q", local]).await.map(|_| ());
        }
        self.git(&["switch", "-q", "--track", name])
            .await
            .map(|_| ())
    }

    /// Starts a branch here and goes to it.
    pub async fn branch(&self, name: &str) -> Result<(), String> {
        self.git(&["switch", "-q", "-c", name]).await.map(|_| ())
    }

    /// Deletes a branch whose commits are all kept elsewhere.
    pub async fn drop_branch(&self, name: &str) -> Result<(), String> {
        self.git(&["branch", "-q", "-d", "--", name])
            .await
            .map(|_| ())
    }

    /// Brings another branch's commits into the current one.
    pub async fn merge(&self, name: &str) -> Result<(), String> {
        self.git(&["merge", "-q", "--no-edit", name])
            .await
            .map(|_| ())
    }

    pub async fn set_remote(&self, url: &str) -> Result<(), String> {
        if self.git(&["remote", "add", SERVER, url]).await.is_err() {
            self.git(&["remote", "set-url", SERVER, url]).await?;
        }
        Ok(())
    }

    pub async fn fetch(&self, token: &str) -> Result<(), String> {
        self.far(&["fetch", "-q", "--all", "--prune"], token)
            .await
            .map(|_| ())
    }

    pub async fn pull(&self, token: &str) -> Result<(), String> {
        self.far(&["pull", "-q", "--no-rebase", "--no-edit"], token)
            .await
            .map(|_| ())
    }

    /// The name of the server this branch works with: nearly always there is just one.
    pub(super) async fn server(&self) -> Result<String, String> {
        let raw = self.git(&["remote"]).await?;
        let all: Vec<&str> = raw.lines().collect();
        if let [one] = all[..] {
            return Ok(one.to_string());
        }
        let branch = self.git(&["symbolic-ref", "-q", "--short", "HEAD"]).await;
        let key = format!("branch.{}.remote", branch.unwrap_or_default().trim());
        let own = self.git(&["config", "--get", &key]).await;
        let own = own.unwrap_or_default().trim().to_string();
        Ok(match all.contains(&own.as_str()) {
            true => own,
            false => SERVER.to_string(),
        })
    }

    pub async fn push(&self, token: &str) -> Result<(), String> {
        let to = self.server().await?;
        self.far(&["push", "-q", "-u", &to, "HEAD"], token)
            .await
            .map(|_| ())
    }

    /// Ties this branch to the one of the same name on the server, if there is one, and brings
    /// its commits in. A project and a repository made on the website have nothing in common.
    async fn join(&self, branch: &str, token: &str) -> Result<(), String> {
        let to = self.server().await?;
        self.fetch(token).await?;
        let theirs = format!("{to}/{branch}");
        let known = format!("refs/remotes/{theirs}");
        let there = self.git(&["rev-parse", "-q", "--verify", &known]).await;
        if there.is_err() {
            return Ok(());
        }
        self.git(&["branch", "-q", "-u", &theirs]).await?;
        self.git(&[
            "merge",
            "-q",
            "--no-edit",
            "--allow-unrelated-histories",
            &theirs,
        ])
        .await
        .map(|_| ())
    }

    /// Brings both sides in step: first theirs here, then ours there.
    pub async fn sync(&self, token: &str) -> Result<(), String> {
        let s = self.status().await?;
        match s.upstream {
            Some(_) => self.pull(token).await?,
            None => self.join(&s.branch, token).await?,
        }
        self.push(token).await
    }
}

/// Makes git read the files from its input: their names may be too many for a command line.
pub(super) const FROM_INPUT: [&str; 2] = ["--pathspec-from-file=-", "--pathspec-file-nul"];

/// The names of files for git's input, those from before a rename too if wanted.
pub(super) fn listed(files: &[Change], before: bool) -> String {
    let from = |c: &Change| c.from.clone().filter(|_| before);
    files
        .iter()
        .flat_map(|c| [Some(c.path.clone()), from(c)])
        .flatten()
        .map(|p| format!(":(literal){p}\0"))
        .collect()
}

/// Whether nothing was left out.
pub(super) fn all_of(s: &Status, picked: &[Change]) -> bool {
    s.files
        .iter()
        .all(|f| picked.iter().any(|p| p.path == f.path))
}

/// Both of git's marks at the beginning of a line; one alone may be a heading.
fn has_marks(body: &str) -> bool {
    let has = |mark: &str| body.lines().any(|l| l.starts_with(mark));
    has("<<<<<<< ") && has(">>>>>>> ")
}

/// Why `name` cannot be a branch, or nothing.
pub fn bad_branch(name: &str) -> bool {
    name.is_empty()
        || name.starts_with(['-', '/', '.'])
        || name.ends_with(['/', '.'])
        || name.ends_with(".lock")
        || ["..", "//", "@{"].iter().any(|b| name.contains(b))
        || name
            .chars()
            .any(|c| c.is_control() || " ~^:?*[\\".contains(c))
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::*;

    async fn write(dir: &std::path::Path, name: &str, body: &str) {
        std::fs::write(dir.join(name), body).unwrap();
    }

    /// The whole way with a real git: first commit, partial commit, branches, a server, a merge
    /// that conflicts, and taking things back.
    #[tokio::test]
    async fn a_repository_can_be_worked_on() {
        let base = std::env::temp_dir().join(format!("aureo-git-{}", uuid::Uuid::new_v4()));
        let dir = base.join("work");
        std::fs::create_dir_all(&dir).unwrap();
        if let Ok(Some(_)) = Repo::open(&dir).await {
            return; // The temp folder lies inside a repository.
        }
        let r = Repo::init(&dir).await.unwrap();
        r.set_author("Test", "test@example.com").await.unwrap();
        r.git(&["config", "core.autocrlf", "false"]).await.unwrap();
        write(&dir, "a file.txt", "one\n").await;
        write(&dir, "b.txt", "b\n").await;
        let s = r.status().await.unwrap();
        assert!(s.fresh && s.files.len() == 2);
        assert_eq!(
            r.diff(&s.files[0], true).await.unwrap(),
            "@@ -0,0 +1 @@\n+one\n"
        );
        r.commit(&s, &s.files, "first").await.unwrap();

        write(&dir, "a file.txt", "two\n").await;
        write(&dir, "c.txt", "c\n").await;
        let s = r.status().await.unwrap();
        let only: Vec<Change> = s
            .files
            .iter()
            .filter(|f| f.path == "c.txt")
            .cloned()
            .collect();
        r.commit(&s, &only, "add c\n\nwith a body").await.unwrap();
        let s = r.status().await.unwrap();
        assert_eq!(s.files.len(), 1);
        assert!(r
            .diff(&s.files[0], false)
            .await
            .unwrap()
            .contains("-one\n+two"));
        let log = r.commits(0).await.unwrap();
        assert_eq!((log.len(), log[0].subject.as_str()), (2, "add c"));
        let (body, files) = r.commit_of(&log[0].hash).await.unwrap();
        assert_eq!(
            (body.as_str(), files[0].path.as_str()),
            ("with a body", "c.txt")
        );
        r.discard(&s.files[0], false).await.unwrap();
        assert!(r.status().await.unwrap().files.is_empty());

        // A server, and a branch that changes the same line.
        let server = base.join("server.git");
        let there = server.to_string_lossy().replace('\\', "/");
        r.git(&["init", "-q", "--bare", "-b", "main", &there])
            .await
            .unwrap();
        r.set_remote(&there).await.unwrap();
        r.push("").await.unwrap();
        r.branch("other").await.unwrap();
        write(&dir, "b.txt", "other\n").await;
        let s = r.status().await.unwrap();
        r.commit(&s, &s.files, "other b").await.unwrap();
        r.switch("main", false).await.unwrap();
        write(&dir, "b.txt", "mine\n").await;
        let s = r.status().await.unwrap();
        r.commit(&s, &s.files, "my b").await.unwrap();
        assert_eq!(r.status().await.unwrap().ahead, 1);
        let all = r.branches().await.unwrap();
        assert!(all.iter().any(|b| b.current && b.name == "main"));
        assert!(all.iter().any(|b| b.remote && b.name == "origin/main"));
        assert_eq!(
            r.drop_branch("other").await,
            Err(super::super::strings::NOT_MERGED.into())
        );
        assert_eq!(
            r.merge("other").await,
            Err(super::super::strings::CONFLICTS.into())
        );
        assert_eq!(r.status().await.unwrap().files[0].mark, Mark::Conflict);
        let s = r.status().await.unwrap();
        assert!(s.merging);
        assert_eq!(
            r.commit(&s, &[], "merged").await,
            Err(text::NOT_SOLVED.into())
        );
        r.stop_merge().await.unwrap();
        let s = r.status().await.unwrap();
        assert!(!s.merging && s.files.is_empty());
        let _ = r.merge("other").await;
        // Solved the way it was here: no file differs, and the merge still has to be finished.
        write(&dir, "b.txt", "mine\n").await;
        r.git(&["add", "b.txt"]).await.unwrap();
        let s = r.status().await.unwrap();
        assert!(s.merging && s.files.is_empty());
        r.commit(&s, &[], "").await.unwrap();
        let s = r.status().await.unwrap();
        assert!(!s.merging && s.files.is_empty());

        // A copy sees the server's branches, and a project further down finds the top.
        super::super::clone(&base, &there, "copy", "", |_| {})
            .await
            .unwrap();
        let copy = base.join("copy");
        std::fs::create_dir_all(copy.join("deep/er")).unwrap();
        write(&copy, "deep/er/x.txt", "x\n").await;
        let low = Repo::open(&copy.join("deep/er")).await.unwrap().unwrap();
        let s = low.status().await.unwrap();
        assert_eq!(s.files[0].path, "deep/er/x.txt");
        low.discard(&s.files[0], false).await.unwrap();
        assert!(!copy.join("deep/er/x.txt").exists());

        // The server is ahead: the push is refused, and both together bring it in step.
        let c = Repo::open(&copy).await.unwrap().unwrap();
        c.set_author("Copy", "copy@example.com").await.unwrap();
        r.push("").await.unwrap();
        write(&copy, "theirs.txt", "t\n").await;
        let s = c.status().await.unwrap();
        c.commit(&s, &s.files, "theirs").await.unwrap();
        assert_eq!(c.push("").await, Err(text::PULL_FIRST.into()));
        c.sync("").await.unwrap();
        let s = c.status().await.unwrap();
        assert_eq!((s.ahead, s.behind), (0, 0));

        // A project that knows nothing of what the server already has.
        let own = base.join("own");
        std::fs::create_dir_all(&own).unwrap();
        let o = Repo::init(&own).await.unwrap();
        o.set_author("Own", "own@example.com").await.unwrap();
        write(&own, "own.txt", "o\n").await;
        let s = o.status().await.unwrap();
        o.commit(&s, &s.files, "own").await.unwrap();
        o.set_remote(&there).await.unwrap();
        assert_eq!(o.push("").await, Err(text::PULL_FIRST.into()));
        o.sync("").await.unwrap();
        let s = o.status().await.unwrap();
        assert!(s.upstream.is_some() && s.ahead + s.behind == 0);
        assert!(own.join("theirs.txt").exists());

        // The branch is deleted on the server: it can be published again.
        o.branch("gone").await.unwrap();
        o.push("").await.unwrap();
        o.git(&["push", "-q", "origin", ":gone"]).await.unwrap();
        assert_eq!(o.status().await.unwrap().upstream, None);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Some of the files, among them renamed, deleted and oddly named ones.
    #[tokio::test]
    async fn the_picked_files_alone_are_committed() {
        let dir = std::env::temp_dir().join(format!("aureo-pick-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let r = Repo::init(&dir).await.unwrap();
        r.set_author("Test", "test@example.com").await.unwrap();
        for name in ["old.txt", "gone.txt", "stay.txt", "[a].txt"] {
            write(&dir, name, &format!("{name}\nsome lines\nof text\n")).await;
        }
        let s = r.status().await.unwrap();
        r.commit(&s, &s.files, "first").await.unwrap();
        r.git(&["mv", "old.txt", "new.txt"]).await.unwrap();
        r.git(&["rm", "-q", "gone.txt"]).await.unwrap();
        write(&dir, "stay.txt", "changed\n").await;
        write(&dir, "[a].txt", "changed\n").await;
        write(&dir, "a.txt", "new\n").await;
        let s = r.status().await.unwrap();
        let but = |names: &[&str]| -> Vec<Change> {
            let kept = s.files.iter().filter(|f| !names.contains(&f.path.as_str()));
            kept.cloned().collect()
        };
        r.commit(&s, &but(&["stay.txt", "a.txt"]), "some")
            .await
            .unwrap();
        let s = r.status().await.unwrap();
        let left: Vec<&str> = s.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(left, ["stay.txt", "a.txt"]);

        // Amending leaves out what was not picked, too.
        let one = &s.files[1..];
        r.amend(&s, one, "").await.unwrap();
        let s = r.status().await.unwrap();
        assert_eq!((s.files.len(), s.files[0].path.as_str()), (1, "stay.txt"));
        r.amend(&s, &[], "other words").await.unwrap();
        assert_eq!(r.status().await.unwrap().files.len(), 1);
        assert_eq!(r.commits(0).await.unwrap()[0].subject, "other words");

        // Back to before the very first commit.
        r.uncommit().await.unwrap();
        r.uncommit().await.unwrap();
        assert!(r.status().await.unwrap().fresh);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn marks_of_a_conflict_are_seen() {
        assert!(has_marks("a\n<<<<<<< HEAD\nb\n=======\nc\n>>>>>>> other\n"));
        assert!(!has_marks("Title\n=======\n"));
    }

    #[test]
    fn branch_names_are_checked() {
        for good in ["feature/x", "fix-1", "v1.2"] {
            assert!(!bad_branch(good), "{good}");
        }
        for bad in ["", "-x", "a b", "a..b", "x/", "a:b", "x.lock"] {
            assert!(bad_branch(bad), "{bad}");
        }
    }
}
