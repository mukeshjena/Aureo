//! Which models can see, and the help of one that can for one that cannot.

use super::super::context::message;
use crate::domain::{MessageKind, Profile};
use crate::failover::chain::Triggers;
use crate::online::content::picture_block;
use crate::providers::effort::catalog;
use crate::state::stream::{run_with_failover, Route};
use crate::state::Ctx;
use crate::storage::repos::settings;

/// Pictures described at once.
const MOST: usize = 6;
const ASK: &str =
    "You are the eyes of a designer who cannot see. Describe these pictures exactly and \
judge them like a strict art director. First go from top to bottom: what is where, sizes, colours, \
type, pictures, empty areas. Then list everything that looks wrong, plain, cheap, crowded, empty, \
misaligned, cut off, overlapping or hard to read, each with its place and with what would make it \
better. Say honestly whether it looks like the work of an excellent studio.";
const READ: &str = "Describe each photo in detail for a reader who cannot see it, and write out \
all text in it. Say clearly what answers the question. With several photos, put \"Photo 1:\" and so on \
before each. Do not guess what cannot be seen.";

fn key(p: &Profile) -> String {
    format!("eye.blind.{}", p.id)
}

/// Whether an error says that the service or the model takes no pictures.
fn refuses(status: u16, message: &str) -> bool {
    let said = message.to_lowercase();
    let about = [
        "image",
        "vision",
        "multimodal",
        "multi-modal",
        "mmproj",
        "modalit",
    ];
    let plain = [
        "not support",
        "unsupported",
        "disabled",
        "cannot",
        "only text",
    ];
    let sure = matches!(status, 400 | 404 | 415 | 422 | 500 | 501)
        || status != 429 && plain.iter().any(|w| said.contains(w));
    sure && about.iter().any(|w| said.contains(w))
}

impl Ctx {
    /// What is known: a refusal, or the public list of models. Unknown is `None`.
    fn sight(&self, p: &Profile) -> Option<bool> {
        let kept = settings::get(&self.db, &self.owner_id, &key(p));
        // The model behind a connection can be changed.
        if kept.ok().flatten().is_some_and(|m| m == p.model_id) {
            return Some(false);
        }
        let sees = |related: bool| {
            catalog::current().with(|list| list.find(&p.model_id, related).and_then(|r| r.sees))
        };
        // A relative of a new model says only what it can probably do, not what it cannot.
        sees(false).or_else(|| sees(true).filter(|yes| *yes))
    }

    /// Whether pictures may be sent to it. One nobody knows is tried once.
    pub fn sees(&self, p: &Profile) -> bool {
        self.sight(p).unwrap_or(true)
    }

    /// Notes that it refused pictures, when an error to a request with some means that.
    pub fn is_blind(&self, p: &Profile, status: u16, message: &str) -> bool {
        let unknown = self.sight(p).is_none() && matches!(status, 400 | 415 | 422);
        let blind = self.sees(p) && (unknown || refuses(status, message));
        blind && settings::set(&self.db, &self.owner_id, &key(p), &p.model_id).is_ok()
    }
}

/// What another of the person's models sees; nothing when none of them can see.
pub async fn describe(ctx: &Ctx, pictures: &[String], about: &str) -> Option<String> {
    let mut routes: Vec<Route> = ctx.coding_routes(None, true);
    routes.retain(|r| ctx.sight(&r.profile) == Some(true));
    let (who, said) = look(ctx, routes, pictures, about, ASK).await?;
    Some(format!("{who} looked at it and says:\n{said}"))
}

/// What the photos of a request show, aimed at what was asked. The picked model reads them
/// itself when it can; one that nobody knows anything about is only tried without a better one.
pub async fn read_photos(
    ctx: &Ctx,
    model: Option<&str>,
    photos: &[String],
    question: &str,
) -> Option<String> {
    let (sure, maybe): (Vec<Route>, Vec<Route>) = ctx
        .coding_routes(model, true)
        .into_iter()
        .filter(|r| ctx.sees(&r.profile))
        .partition(|r| ctx.sight(&r.profile) == Some(true));
    let words = format!("The person asks: {question}");
    for routes in [sure, maybe] {
        if let Some((_, said)) = look(ctx, routes, photos, &words, READ).await {
            return Some(said);
        }
    }
    None
}

/// The name of the model that answered, and what it said about the pictures.
async fn look(
    ctx: &Ctx,
    routes: Vec<Route>,
    pictures: &[String],
    about: &str,
    ask: &str,
) -> Option<(String, String)> {
    if routes.is_empty() || pictures.is_empty() {
        return None;
    }
    let shown = pictures.iter().take(MOST).map(|p| picture_block(p));
    let words = format!("{about}\n{}", shown.collect::<String>());
    let path = [message(MessageKind::User, words)];
    let triggers = Triggers {
        background: true,
        ..Triggers::default()
    };
    let out = run_with_failover(ctx, routes, &path, Some(ask), triggers, |_| {}).await;
    let out = out.ok()?;
    let said = out.result.text.trim().to_string();
    (!said.is_empty()).then_some((out.profile.name, said))
}

#[cfg(test)]
mod tests {
    use super::refuses;

    #[test]
    fn a_refusal_of_pictures_is_understood() {
        assert!(refuses(404, "No endpoints found that support image input"));
        assert!(refuses(500, "image input is not supported - hint: mmproj"));
        let disabled = "Model 'x' does not support image or multimodal input (Vision is disabled for this model).";
        assert!(refuses(403, disabled) && refuses(400, disabled));
        assert!(!refuses(429, "image quota") && !refuses(400, "context too long"));
    }
}
