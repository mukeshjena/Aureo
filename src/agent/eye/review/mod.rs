//! The last look at finished work: the app shows the model what the person will see, and asks
//! for the judgement of somebody who is hard to please.

pub mod compare;
pub mod spec;
pub mod verdict;

use compare::Places;

use super::{is_seen, sight, Amount, Seen};
use crate::agent::pages::previewable;
use crate::agent::workspace::Workspace;
use crate::domain::Profile;
use crate::state::Ctx;

/// Begins the message, also for the screen.
pub const REVIEW: &str = "Look at the finished work:";
/// Things looked at in one review.
const MOST: usize = 4;
/// What a new page has at least; below it the work is only a start.
const WORDS: u64 = 260;
const PARTS: u64 = 6;
const PICTURES: u64 = 5;

/// A page that is to be rebuilt.
#[derive(Debug, Clone)]
pub struct Original {
    pub address: String,
    pub amount: Amount,
    /// The marks of its pictures.
    pub marks: String,
    pub places: Vec<Places>,
}

/// What was looked at in one review.
#[derive(Debug, Default)]
pub struct Reviewed {
    pub names: Vec<String>,
    pub seen: Seen,
}

/// Of the pages and files that came out of the work, those worth a look, pages first.
pub fn targets(pages: &[String], files: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let shown = files.iter().filter(|f| is_seen(f) || previewable(f));
    for name in pages.iter().chain(shown) {
        if !out.contains(name) {
            out.push(name.clone());
        }
    }
    // The document itself says more than a second kind of the same file.
    out.truncate(MOST);
    out
}

/// Looks at all of them.
pub async fn look(
    ws: &Workspace,
    project: &str,
    targets: &[String],
    tell: impl Fn(String),
) -> Reviewed {
    let mut out = Reviewed::default();
    for name in targets {
        tell(name.clone());
        let Ok(one) = super::see(ws, project, name, "", |_| {}).await else {
            continue;
        };
        out.names.push(name.clone());
        out.seen
            .facts
            .push_str(&format!("\n\n## {name}\n{}", one.facts));
        out.seen.amount = out.seen.amount.or(one.amount);
        out.seen.pictures.extend(one.pictures);
        out.seen.faults.extend(one.faults);
        if out.seen.places.is_empty() {
            out.seen.places = one.places;
        }
    }
    out
}

/// What a page lacks that was made from nothing or after an original.
pub fn thin(a: &Amount, original: Option<&Original>) -> Option<String> {
    let least = |of: u64, floor: u64| (of * 7 / 10).max(floor);
    let (words, parts, pictures) = match original.map(|o| o.amount) {
        Some(o) => (
            least(o.words, WORDS / 2),
            least(o.parts, PARTS / 2),
            least(o.pictures, PICTURES),
        ),
        None => (WORDS, PARTS, PICTURES),
    };
    let few = |n: u64, wanted: u64, what: &str| {
        (n < wanted).then(|| format!("{n} {what}, where at least {wanted} belong"))
    };
    let all: Vec<String> = [
        few(a.words, words, "words"),
        few(a.parts, parts, "parts"),
        few(a.pictures, pictures, "pictures and drawings"),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!all.is_empty()).then(|| all.join("; "))
}

/// What is not as in the original, measured at both widths.
pub fn unlike(r: &Reviewed, original: &Original) -> Vec<String> {
    let both = original.places.iter().zip(&r.seen.places);
    let lines = both.flat_map(|(o, m)| {
        let name = format!("At {} px", m.wide);
        let all = compare::differences(o, m).into_iter();
        all.map(move |line| format!("{name}, {line}"))
    });
    lines.collect()
}

/// Said when the model ends although measured faults are left.
pub fn insist(faults: &[String]) -> String {
    format!(
        "The work is not finished. You ended, but the app measured these faults and they are still \
there:\n- {}\nRepair every one of them now, completely, and do not call the work done, perfect or exact \
before that. Only where one is meant to be so, leave it. Then end with your message about the whole work, \
which says honestly what is not done.",
        faults.join("\n- ")
    )
}

const JUDGE: &str = "Go through the pictures from top to bottom, both widths and every page, and judge \
them like a demanding art director and like the person who asked: against the best work of this kind \
that exists, not against an ordinary draft.
- First sight: was this made by hand for exactly this subject, or does it look like a template?
- Complete: everything asked for is there, with real, specific and correct content. Nothing thin, \
repeated, vague or empty; no part that stops where it gets interesting.
- Composition: a clear order, generous and even spacing, exact edges, parts that differ in shape and \
rhythm, no stretched, lost or lonely elements, no large empty areas.
- Type and colour: strong contrast of sizes, good line lengths, everything easy to read, few colours \
used with purpose.
- Pictures: they fit, load, are sharp and well cropped; there are enough of them, and no emoji as icons.
- Faults: nothing overlaps, is cut off, breaks badly, leaves the screen or cannot be read.
Name the weaknesses you really see in a few short lines. Then fix all of them now, in full, not only the \
smallest: write a whole part anew where that gives the better result, and add what is missing. An improved \
file keeps its name and place: no second file beside it called fixed, new or v2.";

/// From the second look on: a good design is finished, not replaced.
const STANDS: &str = "You looked at this work before, so its design stands now. Do not begin again, do not \
change its look, and do not redo by hand what a module of the app makes: that throws good work away and \
usually ends worse. Repair only what you can point at in one place of one picture, and what is measured \
above. A matter of taste is not a fault. If nothing of that kind is left, the work is ready.";

const SMALL: &str = "Look closely at what you changed and at what stands around it. Is it exactly what \
was asked for, does it fit the rest, and is nothing cut off, overlapping, misaligned or hard to read at \
either width? Fix what is wrong. Leave the rest of the work as it is.";

const PROUD: &str = "Only when nothing is left to improve, change nothing and end with your message \
about the whole work, handing over the finished files again. The person sees neither these pictures nor \
this review, so do not mention them.";

/// Which look this is, and how many there are at most.
#[derive(Debug, Clone, Copy)]
pub struct Nth(pub usize, pub usize);

/// The words that go with the pictures.
pub fn ask(r: &Reviewed, new: bool, nth: Nth, original: Option<&Original>, told: &str) -> String {
    let mut out = format!("{REVIEW} {}\n{}", r.names.join(", "), told.trim());
    let lacks = r.seen.amount.filter(|_| new);
    if let Some(few) = lacks.and_then(|a| thin(&a, original)) {
        out.push_str(&format!(
            "\n\nMeasured: {few}. This is a sketch, not the finished work. Build it out to its full size \
with real content before anything else."
        ));
    }
    if let Some(o) = original.filter(|_| new) {
        let a = o.amount;
        out.push_str(&format!(
            "\n\nThe original, {}, has {} words, {} parts and {} pictures. Its pictures follow{}. Compare \
part by part: order, sizes, spacing, type, colours, pictures, where words stand beside their picture, the bar \
at the top and the foot. Every difference is a fault to fix.{}",
            o.address,
            a.words,
            a.parts,
            a.pictures,
            if o.marks.is_empty() { " not again" } else { "" },
            o.marks
        ));
        let unlike = unlike(r, o);
        if !unlike.is_empty() {
            out.push_str(&format!(
                "\n\nMeasured differences, from top to bottom:\n- {}",
                unlike.join("\n- ")
            ));
        }
    }
    let then = if nth.0 >= nth.1 {
        "This was the last look, so check your changes well."
    } else {
        "The app then shows you the new pictures by itself."
    };
    let judge = if new { JUDGE } else { SMALL };
    // After an original every difference counts until the end.
    let stands = if new && nth.0 > 1 && original.is_none() {
        format!("{STANDS} ")
    } else {
        String::new()
    };
    format!("{out}\n\n{judge} {stands}{then} {PROUD}")
}

/// What was seen, in the way this model can take it: the pictures themselves, or the words of
/// another model about them.
pub async fn told(ctx: &Ctx, by: &Profile, seen: &Seen, about: &str) -> String {
    let facts = seen.facts.trim();
    if seen.pictures.is_empty() {
        return facts.to_string();
    }
    if ctx.sees(by) {
        let kept = ctx.platform.data_dir().ok();
        let marks = kept.map(|dir| super::marks::keep(&dir, &seen.pictures));
        return format!("{facts}{}", marks.unwrap_or_default());
    }
    match sight::describe(ctx, &seen.pictures, about).await {
        Some(said) => format!("{facts}\n\n{said}"),
        None => format!("{facts}\n\n(You cannot see pictures, so go by these measurements.)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amount(words: u64, parts: u64, pictures: u64) -> Amount {
        Amount {
            words,
            parts,
            pictures,
            ..Amount::default()
        }
    }

    #[test]
    fn a_sketch_is_told_from_finished_work() {
        assert!(thin(&amount(900, 9, 20), None).is_none());
        let few = thin(&amount(60, 2, 0), None).expect("thin");
        assert!(few.contains("60 words") && few.contains("2 parts"));
        let o = Original {
            address: "https://a.b".into(),
            amount: amount(1000, 12, 30),
            marks: String::new(),
            places: Vec::new(),
        };
        assert!(thin(&amount(650, 12, 30), Some(&o)).is_some());
        assert!(thin(&amount(800, 9, 25), Some(&o)).is_none());
    }

    #[test]
    fn only_what_can_be_seen_is_reviewed() {
        let of = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let all = targets(
            &of(&["index.html"]),
            &of(&["data.csv", "cv.pdf", "cv.tex", "index.html", "deck.pptx"]),
        );
        assert_eq!(all, ["index.html", "cv.pdf", "deck.pptx"]);
    }

    #[test]
    fn small_changes_are_judged_as_such() {
        let r = Reviewed {
            names: vec!["index.html".into()],
            seen: Seen {
                amount: Some(amount(10, 1, 0)),
                ..Seen::default()
            },
        };
        let small = ask(&r, false, Nth(1, 1), None, "facts");
        assert!(small.contains(SMALL) && !small.contains("sketch") && small.contains("last look"));
        let later = ask(&r, true, Nth(2, 4), None, "facts");
        assert!(later.contains(STANDS) && !later.contains("last look"));
        let new = ask(&r, true, Nth(1, 4), None, "facts");
        assert!(!new.contains(STANDS));
        assert!(new.starts_with(REVIEW) && new.contains("a sketch") && new.contains(JUDGE));
    }
}
