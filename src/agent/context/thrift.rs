//! What keeps requests within the window, and cheap where that costs nothing. A service bills the beginning of a request that it has
//! seen before at a fraction, or not at all, so what was sent once is sent again letter by
//! letter for as long as possible, and shortened rarely and then in one go.

use std::borrow::Cow;

use super::{condensed, Entry};
use crate::agent::protocol::lean;
use crate::learn::next::without;
use crate::services::metrics::estimate_tokens;
use crate::storage::repos::code::Kind;

/// Share of the window, and tokens in any window, at which old results are shortened.
const TRIM_AT_PCT: u64 = 55;
const TRIM_AT: u64 = 160_000;
/// Recent results and replies that are always sent in full.
const KEEP_FULL: usize = 8;
/// History that is worth sending; a larger window is not filled for its own sake.
const USEFUL: u32 = 400_000;
/// Longest result of one step, in characters. More is read in parts.
const RESULT: usize = 120_000;

/// The part of a window that is used.
pub fn useful(window: u32) -> u32 {
    window.min(USEFUL)
}

/// Longest tool output handed back, in characters, so one file cannot fill the window.
pub fn result_cap(window: u32) -> usize {
    ((window as usize).saturating_mul(4) * 3 / 10).min(RESULT)
}

/// The entries as they are sent. A reply keeps the files it wrote until the person asks for
/// something else; from then on they are only in the folder.
pub fn as_sent<'a>(list: &[&'a Entry]) -> Vec<Cow<'a, str>> {
    let settled = list.iter().rposition(|e| e.kind == Kind::User).unwrap_or(0);
    let sent = list
        .iter()
        .enumerate()
        .map(|(i, e)| match (e.kind, without(&e.content)) {
            (Kind::Assistant, Cow::Borrowed(words)) if i < settled => lean(words),
            (Kind::Assistant, Cow::Owned(words)) if i < settled => {
                Cow::Owned(lean(&words).into_owned())
            }
            (Kind::Assistant, words) => words,
            _ => Cow::Borrowed(e.content.as_str()),
        });
    sent.collect()
}

/// Where the newest `KEEP_FULL` replies and results of `list` begin.
fn recent(list: &[&Entry]) -> usize {
    let mut seen = [0usize; 2];
    for (i, e) in list.iter().enumerate().rev() {
        let slot = match e.kind {
            Kind::Assistant => 0,
            Kind::Result => 1,
            _ => continue,
        };
        seen[slot] += 1;
        if seen[slot] > KEEP_FULL {
            return i + 1;
        }
    }
    0
}

/// How many entries from the start are sent in short form. The number is worked out by going
/// through the history as it grew: it stays the same for many steps and then jumps, so the
/// requests in between begin alike.
pub fn short_until(list: &[&Entry], sent: &[Cow<str>], window: u32, chars_per_token: f64) -> usize {
    let limit = (u64::from(window) * TRIM_AT_PCT / 100).min(TRIM_AT);
    let cost = |s: &str| u64::from(estimate_tokens(s, chars_per_token));
    let full: Vec<u64> = sent.iter().map(|s| cost(s)).collect();
    if full.iter().sum::<u64>() <= limit {
        return 0;
    }
    let brief: Vec<u64> = list.iter().map(|e| cost(&condensed(e))).collect();
    let (mut until, mut total, mut at) = (0, 0, limit);
    for i in 0..list.len() {
        total += full[i];
        if total <= at {
            continue;
        }
        until = recent(&list[..=i]).max(until);
        total = brief[..until].iter().sum::<u64>() + full[until..=i].iter().sum::<u64>();
        // Room to grow, or the next step would shorten again.
        at = limit.max(total + limit / 2);
    }
    until
}

#[cfg(test)]
mod tests {
    use super::super::messages;
    use super::*;

    fn e(id: i64, kind: Kind, content: String) -> Entry {
        Entry {
            id,
            kind,
            content,
            meta: r#"[{"note":"read a"}]"#.into(),
            compacted: false,
            at: 0,
        }
    }

    /// A long piece of work: every step reads or writes about 7,500 tokens.
    fn work(steps: i64) -> Vec<Entry> {
        let mut out = vec![e(0, Kind::User, "Build the shop".into())];
        for i in 1..=steps {
            let file = format!("<aureo:read path=\"f{i}.js\"/>");
            out.push(e(i * 2, Kind::Assistant, file));
            out.push(e(
                i * 2 + 1,
                Kind::Result,
                format!("{i} {}", "x".repeat(30_000)),
            ));
        }
        out
    }

    fn sent(list: &[Entry]) -> String {
        let all = messages(list, 200_000, 4.0);
        all.into_iter().map(|m| m.content + "\u{1}").collect()
    }

    #[test]
    fn requests_begin_like_the_ones_before() {
        let (mut all, mut fresh, mut before) = (0, 0, String::new());
        for steps in 1..=60 {
            let now = sent(&work(steps));
            let same = now.bytes().zip(before.bytes()).take_while(|(a, b)| a == b);
            all += now.len();
            fresh += now.len() - same.count();
            before = now;
        }
        println!("{all} characters sent, {fresh} of them new");
        // Four fifths and more can come from the memory of the service.
        assert!(fresh * 5 < all, "{fresh} of {all}");
        assert!(before.len() < 160_000 * 4 * 2, "{}", before.len());
    }

    #[test]
    fn written_files_go_along_while_the_request_lasts() {
        let file = format!(
            "<aureo:write path=\"a\">\n{}\n</aureo:write>",
            "body ".repeat(900)
        );
        let mut list = vec![
            e(1, Kind::User, "Make a page".into()),
            e(2, Kind::Assistant, file),
            e(3, Kind::Result, "Tool results:\n\n## wrote a".into()),
        ];
        assert!(sent(&list).contains("body"));
        list.push(e(4, Kind::Assistant, "It is done.".into()));
        assert!(sent(&list).contains("body"));
        list.push(e(5, Kind::Result, "Look at the finished work".into()));
        assert!(sent(&list).contains("body"));
        list.push(e(6, Kind::User, "Now something else".into()));
        assert!(!sent(&list).contains("body") && sent(&list).contains("## wrote a"));
    }

    #[test]
    fn short_work_is_sent_as_it_is() {
        let list = work(10);
        let refs: Vec<&Entry> = list.iter().collect();
        let sent = as_sent(&refs);
        assert_eq!(short_until(&refs, &sent, 200_000, 4.0), 0);
        assert!(short_until(&refs, &sent, 32_000, 4.0) > 0);
        assert_eq!((result_cap(1_000_000), result_cap(8_192)), (120_000, 9_830));
        assert_eq!((useful(1_000_000), useful(8_192)), (400_000, 8_192));
    }
}
