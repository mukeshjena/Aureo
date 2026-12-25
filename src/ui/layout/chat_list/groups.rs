//! Which heading a chat stands under: pinned, a recent day, or its month.

use super::words;
use crate::config::strings;
use crate::domain::Chat;
use crate::pilot::civil_from_days;
use crate::state::Ctx;
use crate::storage::repos::chats;

const DAY: i64 = 86_400;

/// How far the clock on the wall is from UTC, in seconds.
pub fn offset(ctx: &Ctx, now: i64) -> i64 {
    if cfg!(target_os = "android") {
        crate::platform::utc_offset_secs(now * 1000)
    } else {
        chats::local_offset(&ctx.db, now)
    }
}

/// The heading for something last used on `day`, both counted in days since 1970.
fn heading(day: i64, today: i64) -> String {
    let word = match today - day {
        ..=0 => words::TODAY,
        1 => words::YESTERDAY,
        2..=7 => words::LAST_7_DAYS,
        8..=30 => words::LAST_30_DAYS,
        _ => {
            let ((year, month, _), (this_year, ..)) =
                (civil_from_days(day), civil_from_days(today));
            let name = words::MONTHS[(month as usize + 11) % 12];
            return match year == this_year {
                true => name.to_string(),
                false => format!("{name} {year}"),
            };
        }
    };
    word.to_string()
}

/// The first `most` chats under their headings, and whether there are more. `items` come newest
/// first; the pinned ones move to the top.
pub fn sections(
    items: Vec<Chat>,
    most: usize,
    now: i64,
    offset: i64,
) -> (Vec<(String, Vec<Chat>)>, bool) {
    let more = items.len() > most;
    let today = (now + offset).div_euclid(DAY);
    let (pinned, rest): (Vec<Chat>, Vec<Chat>) = items.into_iter().partition(|c| c.pinned);
    let mut out: Vec<(String, Vec<Chat>)> = Vec::new();
    for chat in pinned.into_iter().chain(rest).take(most) {
        let label = match chat.pinned {
            true => strings::GROUP_PINNED.to_string(),
            false => heading((chat.updated_at + offset).div_euclid(DAY), today),
        };
        match out.last_mut() {
            Some((last, chats)) if *last == label => chats.push(chat),
            _ => out.push((label, vec![chat])),
        }
    }
    (out, more)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pilot::days_from_civil;

    fn chat(id: usize, pinned: bool, updated_at: i64) -> Chat {
        Chat {
            id: id.to_string(),
            title: String::new(),
            pinned,
            profile_id: None,
            summary: None,
            summary_upto: None,
            instructions: None,
            origin_chat_id: None,
            created_at: 0,
            updated_at,
        }
    }

    #[test]
    fn days_are_named_like_people_name_them() {
        let today = days_from_civil(2026, 3, 20);
        let at = |y, m, d| heading(days_from_civil(y, m, d), today);
        assert_eq!(at(2026, 3, 20), "Today");
        // A clock that was put back is no reason for a strange heading.
        assert_eq!(at(2026, 3, 22), "Today");
        assert_eq!(at(2026, 3, 19), "Yesterday");
        assert_eq!(at(2026, 3, 13), "Previous 7 days");
        assert_eq!(at(2026, 3, 12), "Previous 30 days");
        assert_eq!(at(2026, 2, 18), "Previous 30 days");
        assert_eq!(at(2026, 2, 17), "February");
        assert_eq!(at(2026, 1, 1), "January");
        assert_eq!(at(2025, 12, 31), "December 2025");
    }

    #[test]
    fn midnight_is_the_one_on_the_wall() {
        // 20:00 UTC is already the next day in India.
        let now = days_from_civil(2026, 3, 20) * DAY + 20 * 3600;
        let before = now - 3 * 3600;
        let label = |offset| {
            sections(vec![chat(1, false, before)], 9, now, offset).0[0]
                .0
                .clone()
        };
        assert_eq!(label(0), "Today");
        assert_eq!(label(19_800), "Yesterday");
    }

    #[test]
    fn pinned_come_first_and_the_rest_waits_for_scrolling() {
        let now = 1_000 * DAY;
        let all: Vec<Chat> = (0..40)
            .map(|i| chat(i, i == 35, now - i as i64 * 60))
            .collect();
        let (shown, more) = sections(all.clone(), 30, now, 0);
        assert!(more);
        assert_eq!(shown[0].0, "Pinned");
        assert_eq!(shown[0].1[0].id, "35");
        assert_eq!(shown.iter().map(|(_, c)| c.len()).sum::<usize>(), 30);
        assert!(!sections(all, 40, now, 0).1);
        assert!(sections(Vec::new(), 30, now, 0).0.is_empty());
    }
}
