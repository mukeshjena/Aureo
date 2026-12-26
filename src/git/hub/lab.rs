//! GitLab: a token of its own for cloning, pulling and pushing. It never leaves for another host,
//! and the one for GitHub never goes to GitLab.

use super::account;
use crate::state::Ctx;

/// Secure-storage name of the token.
const TOKEN: &str = "gitlab-token";
/// How personal tokens of GitLab begin. Git is told by it which host may have the token.
pub const PREFIX: &str = "glpat-";

/// "group/name" when the address is one of gitlab.com.
pub fn repo(url: &str) -> Option<String> {
    let u = url.trim();
    let u = u.split_once("://").map_or(u, |(_, r)| r);
    let u = u.rsplit_once('@').map_or(u, |(_, r)| r);
    let rest = u.strip_prefix("gitlab.com")?.strip_prefix(['/', ':'])?;
    let name = rest.trim_end_matches('/').trim_end_matches(".git");
    let whole = name.split('/').count() > 1 && name.split('/').all(|p| !p.is_empty());
    whole.then(|| name.to_string())
}

pub fn token(ctx: &Ctx) -> String {
    let kept = ctx.platform.secret_get(TOKEN).ok().flatten();
    kept.filter(|t| t.starts_with(PREFIX)).unwrap_or_default()
}

/// Keeps a token; an empty one signs out. `false` for something that is none.
pub fn keep(ctx: &Ctx, token: &str) -> bool {
    match token.trim() {
        "" => ctx.platform.secret_delete(TOKEN).is_ok(),
        t if t.starts_with(PREFIX) => ctx.platform.secret_set(TOKEN, t).is_ok(),
        _ => false,
    }
}

/// The token for the server at this address, empty without one.
pub async fn key_for(ctx: &Ctx, remote: Option<&str>) -> String {
    match remote.and_then(repo) {
        Some(_) => token(ctx),
        None => account::current(ctx).await,
    }
}

/// The page that makes a merge request of a branch.
pub fn request_page(repo: &str, branch: &str) -> String {
    let safe: String = branch
        .bytes()
        .map(
            |b| match b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                true => char::from(b).to_string(),
                false => format!("%{b:02X}"),
            },
        )
        .collect();
    format!(
        "https://gitlab.com/{repo}/-/merge_requests/new?merge_request%5Bsource_branch%5D={safe}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_gitlab_is_gitlab() {
        assert_eq!(
            repo("https://gitlab.com/a/b/c.git").as_deref(),
            Some("a/b/c")
        );
        assert_eq!(repo("git@gitlab.com:a/b.git").as_deref(), Some("a/b"));
        for u in [
            "https://github.com/a/b",
            "https://gitlab.com.evil.org/a/b",
            "https://gitlab.com/a",
        ] {
            assert_eq!(repo(u), None, "{u}");
        }
        assert!(request_page("a/b", "fix/x").ends_with("=fix%2Fx"));
    }
}
