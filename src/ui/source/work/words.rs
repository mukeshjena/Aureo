//! A commit message written by the model from what changed.

use dioxus::prelude::ReadableExt;

use super::Git;
use crate::domain::MessageKind;
use crate::failover::chain::Triggers;
use crate::git::strings as text;
use crate::state::stream::run_with_failover;
use crate::state::Ctx;

/// Characters of the changes the model gets to see.
const SEEN: usize = 14_000;

/// The message without what models like to put around it.
fn clean(said: &str) -> String {
    let said = said.rsplit("</think>").next().unwrap_or(said).trim();
    let inner = said
        .strip_prefix("```")
        .and_then(|s| s.split_once('\n'))
        .map(|(_, s)| s.trim_end().trim_end_matches("```"));
    let said = inner.unwrap_or(said).trim();
    let bare = said.trim_matches(['"', '`', '\'']);
    bare.trim().to_string()
}

pub async fn write_message(ctx: &Ctx, git: Git, model: Option<String>) -> Result<String, String> {
    let (repo, status) = (git.repo.peek().clone(), git.status.peek().clone());
    let (repo, status) = repo.zip(status).ok_or(text::NO_REPO)?;
    let diff = repo.whole_diff(&status, SEEN).await?;
    let mut routes = ctx.routes(model.as_deref());
    if routes.is_empty() {
        return Err(crate::config::code_strings::NO_MODEL_SHORT.into());
    }
    for r in &mut routes {
        ctx.quick(&mut r.profile);
    }
    let words = format!("{}\n\n{diff}", text::WRITE_MESSAGE);
    let ask = crate::agent::context::message(MessageKind::User, words);
    let out = run_with_failover(ctx, routes, &[ask], None, Triggers::default(), |_| {}).await;
    let said = clean(&out.map_err(|f| f.error.to_string())?.result.text);
    match said.is_empty() {
        true => Err(text::NO_WORDS.into()),
        false => Ok(said),
    }
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn only_the_message_is_kept() {
        assert_eq!(
            clean("```\nAdd login\n\n- form\n```"),
            "Add login\n\n- form"
        );
        assert_eq!(clean("<think>x</think>\n\"Fix it\""), "Fix it");
        assert_eq!(clean("Add `a` to b"), "Add `a` to b");
    }
}
