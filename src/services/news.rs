//! Whether a newer version of the app was published. Asked at GitHub once a day at most, and
//! nothing but the question goes there.

use serde_json::Value;

use crate::state::{now_secs, Ctx};
use crate::storage::repos::settings;

const LATEST: &str = "https://api.github.com/repos/mukeshjena/Aureo/releases/latest";
pub const PAGE: &str = "https://github.com/mukeshjena/Aureo/releases/latest";
/// Settings: whether to ask, when it was asked, and what the answer was.
pub const KEY_ON: &str = "updates.on";
const KEY_ASKED: &str = "updates.asked";
const KEY_FOUND: &str = "updates.found";
const DAY: i64 = 86_400;

fn parts(version: &str) -> Option<[u32; 3]> {
    let plain = version.trim().trim_start_matches('v');
    let mut all = plain.split('.').map(|p| p.parse::<u32>().ok());
    let out = [all.next()??, all.next()??, all.next()??];
    all.next().is_none().then_some(out)
}

/// Whether `there` is newer than `here`. A preview such as 1.2.0-beta.1 is none.
fn newer(there: &str, here: &str) -> bool {
    match (parts(there), parts(here)) {
        (Some(t), Some(h)) => t > h,
        _ => false,
    }
}

/// The newer version that is known, if there is one.
pub fn known(ctx: &Ctx) -> Option<String> {
    let found = settings::get(&ctx.db, &ctx.owner_id, KEY_FOUND);
    let found = found.ok().flatten()?;
    newer(&found, env!("CARGO_PKG_VERSION")).then(|| found.trim_start_matches('v').to_string())
}

async fn ask() -> Option<String> {
    let client = reqwest::Client::builder()
        .user_agent("Aureo")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .ok()?;
    let answer = client.get(LATEST).send().await.ok()?;
    let v: Value = answer.error_for_status().ok()?.json().await.ok()?;
    Some(v["tag_name"].as_str()?.to_string())
}

/// Asks when it is time, or at once with `now`.
pub async fn look(ctx: &Ctx, now: bool) -> Option<String> {
    let on = settings::get_bool(&ctx.db, &ctx.owner_id, KEY_ON, true);
    let asked = settings::get(&ctx.db, &ctx.owner_id, KEY_ASKED);
    let asked: i64 = asked
        .ok()
        .flatten()
        .and_then(|t| t.parse().ok())
        .unwrap_or(0);
    if now || on && now_secs() - asked > DAY {
        if let Some(found) = ask().await {
            let at = now_secs().to_string();
            let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_ASKED, &at);
            let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_FOUND, &found);
        }
    }
    known(ctx)
}

#[cfg(test)]
mod tests {
    use super::newer;

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(newer("v1.10.0", "1.9.3") && newer("2.0.0", "1.99.99"));
        assert!(!newer("1.1.0", "1.1.0") && !newer("v1.0.9", "1.1.0"));
        assert!(!newer("v1.2.0-beta.1", "1.1.0") && !newer("", "1.1.0"));
    }
}
