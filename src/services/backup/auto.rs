//! Backups the app makes by itself, into a folder that outlives it.

use std::path::{Path, PathBuf};

use super::{create, sealed};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::settings;

/// Settings: how often in days (0 is never), and when the last one was made.
const KEY_EVERY: &str = "backup.auto.days";
const KEY_LAST: &str = "backup.auto.last";
/// The password lies with the api keys, in the phone's own key store.
const SECRET: &str = "backup_password";
const FOLDER: &str = "Documents/Aureo-Backups";
/// Files kept; older ones are deleted.
const KEPT: usize = 5;
const DAY: i64 = 86_400;
const NAME: &str = "aureo-";
const END: &str = ".aureo.json";

pub const CHOICES: [u32; 3] = [0, 1, 7];

pub fn every(ctx: &Ctx) -> u32 {
    let kept = settings::get(&ctx.db, &ctx.owner_id, KEY_EVERY);
    kept.ok()
        .flatten()
        .and_then(|t| t.parse().ok())
        .unwrap_or(0)
}

pub fn set_every(ctx: &Ctx, days: u32) {
    let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_EVERY, &days.to_string());
}

pub fn last(ctx: &Ctx) -> Option<i64> {
    let kept = settings::get(&ctx.db, &ctx.owner_id, KEY_LAST);
    kept.ok().flatten()?.parse().ok()
}

pub fn password(ctx: &Ctx) -> Option<String> {
    let kept = ctx.platform.secret_get(SECRET).ok().flatten();
    kept.filter(|p| !p.is_empty())
}

/// An empty password takes the lock away.
pub fn set_password(ctx: &Ctx, words: &str) -> bool {
    match words.is_empty() {
        true => ctx.platform.secret_delete(SECRET).is_ok(),
        false => ctx.platform.secret_set(SECRET, words).is_ok(),
    }
}

/// Everything as text, behind the password when there is one.
pub fn text(ctx: &Ctx) -> Option<String> {
    let plain = create(&ctx.db, &ctx.owner_id, now_secs()).ok()?;
    match password(ctx) {
        Some(p) => sealed::seal(&plain, &p).ok(),
        None => Some(plain),
    }
}

fn folder(ctx: &Ctx) -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        let _ = ctx;
        Some(Path::new("/storage/emulated/0").join(FOLDER))
    }
    #[cfg(not(target_os = "android"))]
    {
        Some(ctx.platform.data_dir().ok()?.join(FOLDER))
    }
}

/// Deletes all but the newest. Their names sort by time.
fn tidy(dir: &Path) {
    let names = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut own: Vec<PathBuf> = names
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            name.starts_with(NAME) && name.ends_with(END)
        })
        .collect();
    own.sort();
    let over = own.len().saturating_sub(KEPT);
    for old in &own[..over] {
        let _ = std::fs::remove_file(old);
    }
}

fn write(dir: &Path, text: &str, now: i64) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let file = dir.join(format!("{NAME}{now}{END}"));
    let part = file.with_extension("part");
    std::fs::write(&part, text)?;
    // A backup that was cut off must not stand there as a whole one.
    std::fs::rename(&part, &file)?;
    tidy(dir);
    Ok(file)
}

/// Makes one now; the answer is where it lies.
pub fn make(ctx: &Ctx) -> Option<PathBuf> {
    let now = now_secs();
    let file = write(&folder(ctx)?, &text(ctx)?, now).ok()?;
    let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_LAST, &now.to_string());
    Some(file)
}

/// Makes one when it is time. It reads everything, so never on the screen's own thread.
pub fn look(ctx: &Ctx) {
    let days = i64::from(every(ctx));
    let due = last(ctx).is_none_or(|at| now_secs() - at >= days * DAY);
    if days > 0 && due {
        make(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_newest_are_kept_and_nothing_else_is_touched() {
        let dir = std::env::temp_dir().join(format!("aureo-auto-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join("mine.txt"), "x").expect("file");
        for n in 0..8 {
            write(&dir, "{}", 1_800_000_000 + n).expect("backup");
        }
        let names = std::fs::read_dir(&dir).expect("list").flatten();
        let mut names: Vec<String> = names
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names.len(), KEPT + 1);
        assert_eq!(names[0], "aureo-1800000003.aureo.json");
        assert!(names.contains(&"mine.txt".to_string()));
        std::fs::remove_dir_all(dir).ok();
    }
}
