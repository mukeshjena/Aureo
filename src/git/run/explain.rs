//! What went wrong, in plain words.

use super::super::strings as text;

/// What git and GitHub say, and what the person is told; the first that fits counts.
const MEANINGS: [(&[&str], &str); 21] = [
    (
        &["git: not found", "git: command not found"],
        text::NOT_INSTALLED,
    ),
    (
        &[
            "tell me who you are",
            "auto-detect email address",
            "empty ident name",
        ],
        text::SIGN_IN_FIRST,
    ),
    (&["index.lock"], text::LOCKED),
    (&["without `workflow` scope"], text::WORKFLOW_RIGHTS),
    (&["GH007", "email privacy"], text::PRIVATE_EMAIL),
    (&["GH001", "file size limit"], text::TOO_LARGE),
    (&["GH006", "protected branch"], text::PROTECTED),
    (
        &["GH013", "repository rule violations"],
        text::AGAINST_RULES,
    ),
    (&[" denied to "], text::NO_WRITE),
    (
        &[
            "Authentication failed",
            "could not read Username",
            "could not read Password",
            "error: 401",
            "error: 403",
            "Permission denied (publickey)",
        ],
        text::NEEDS_ACCOUNT,
    ),
    (
        &[
            "Repository not found",
            "does not appear to be a git repository",
        ],
        text::NO_SUCH_REPO,
    ),
    (&["already exists"], text::EXISTS),
    (
        &["non-fast-forward", "fetch first", "[rejected]"],
        text::PULL_FIRST,
    ),
    (&["no such ref was fetched"], text::GONE),
    (
        &[
            "Could not resolve host",
            "unable to access",
            "Connection timed out",
        ],
        text::NO_NETWORK,
    ),
    (&["MERGE_HEAD exists"], text::IN_MERGE),
    (
        &[
            "CONFLICT",
            "fix conflicts",
            "unmerged files",
            "unmerged paths",
        ],
        text::CONFLICTS,
    ),
    (&["would be overwritten"], text::COMMIT_FIRST),
    (&["not fully merged"], text::NOT_MERGED),
    (&["refusing to merge unrelated"], text::UNRELATED),
    (&["nothing to commit", "nothing added"], text::NEED_CHANGES),
];

/// Says what went wrong in words that lead on; git's own words when none fit.
pub fn explain(said: &str) -> String {
    let fits = |list: &[&str]| list.iter().any(|w| said.contains(w));
    if let Some((_, known)) = MEANINGS.iter().find(|(list, _)| fits(list)) {
        return (*known).to_string();
    }
    // "! [remote rejected] main -> main (the reason)"
    let refused = said.lines().find(|l| l.contains("[remote rejected]"));
    if let Some((_, why)) = refused.and_then(|l| l.rsplit_once('(')) {
        return format!(
            "{}: {}",
            text::REFUSED,
            why.trim_end().trim_end_matches(')')
        );
    }
    let line = said
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("fatal:") || l.starts_with("error:"))
        .or_else(|| said.lines().map(str::trim).rfind(|l| !l.is_empty()))
        .unwrap_or(text::FAILED);
    line.trim_start_matches("fatal: ")
        .trim_start_matches("error: ")
        .chars()
        .take(300)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_lead_on() {
        assert_eq!(
            explain("remote: x\nfatal: Authentication failed for 'https://…'"),
            text::NEEDS_ACCOUNT
        );
        assert_eq!(
            explain(" ! [rejected] main -> main (fetch first)"),
            text::PULL_FIRST
        );
        for (said, meant) in [
            (
                "remote: Permission to a/b.git denied to me.\nfatal: unable to access 'https://github.com/a/b.git/': The requested URL returned error: 403",
                text::NO_WRITE,
            ),
            ("*** Please tell me who you are.", text::SIGN_IN_FIRST),
            (
                " ! [remote rejected] main -> main (push declined due to email privacy restrictions)",
                text::PRIVATE_EMAIL,
            ),
            (
                " ! [remote rejected] a -> a (hook declined)\nerror: failed to push some refs",
                "The server refused it: hook declined",
            ),
            // A commit's name may hold any number.
            ("error: pathspec 'a403' did not match", "pathspec 'a403' did not match"),
        ] {
            assert_eq!(explain(said), meant);
        }
        assert_eq!(
            explain("hint: a\nfatal: bad revision 'x'\n"),
            "bad revision 'x'"
        );
    }
}
