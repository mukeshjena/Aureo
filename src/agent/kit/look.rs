//! The looks of the kit, and its files put together.

use std::sync::OnceLock;

const LOOKS: &str = include_str!("../../../assets/kit/looks.css");
const BASE: &str = include_str!("../../../assets/kit/base.css");
const PARTS: &str = include_str!("../../../assets/kit/parts.css");
const SCRIPT: &str = include_str!("../../../assets/kit/kit.js");
const ICONS: &str = include_str!("../../../assets/kit/icons.json");
/// Where the script takes its icons.
const HOLE: &str = "/*ICONS*/{}";
/// For a page that asks for none, or for one there is not.
pub const USUAL: &str = "signal";
/// Begins the style file, before the name of the look.
const HEAD: &str = "/* Design kit, look: ";

/// Ends each file of the kit, before the sum of what stands above it. With it a later version of
/// the app knows a file nobody changed, and brings it up to date.
const STAMP: &str = "\n/* Made by the app: ";
/// Stands between the parts all looks share and the tokens of one.
const OWN: &str = "\n/* The look;";
/// Sums of the shared parts and of the script from before there was a stamp.
const FIRST: (u64, u64) = (0x8056_f4d8_98c3_c58f, 0x8e85_8745_cff3_7158);

struct Look {
    name: &'static str,
    /// What it suits.
    suits: &'static str,
    fonts: &'static str,
    tokens: &'static str,
}

/// `/*@ name | suits | fonts */` with the tokens beneath.
fn all() -> &'static [Look] {
    static ALL: OnceLock<Vec<Look>> = OnceLock::new();
    ALL.get_or_init(|| {
        let read = |block: &'static str| {
            let (head, tokens) = block.split_once("*/")?;
            let mut head = head.split('|').map(str::trim);
            Some(Look {
                name: head.next()?,
                suits: head.next()?,
                fonts: head.next()?,
                tokens: tokens.trim(),
            })
        };
        LOOKS.split("/*@").skip(1).filter_map(read).collect()
    })
}

/// The looks with what they suit, one per line, for the model.
pub fn looks() -> String {
    let line = |l: &Look| format!("- {}: {}", l.name, l.suits);
    all().iter().map(line).collect::<Vec<_>>().join("\n")
}

/// The names of the icons, for the model.
pub fn icons() -> String {
    let found: serde_json::Value = serde_json::from_str(ICONS).unwrap_or_default();
    let names = found.as_object().into_iter().flat_map(|o| o.keys());
    names.map(String::as_str).collect::<Vec<_>>().join(" ")
}

/// The look a page asks for with `data-look`.
pub fn named(html: &str) -> Option<&'static str> {
    let at = html.find("data-look=")? + "data-look=".len();
    let rest = html[at..].trim_start_matches(['"', '\'']);
    let name = rest
        .split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .unwrap_or_default();
    all().iter().map(|l| l.name).find(|n| *n == name)
}

/// FNV-1a; line ends do not count.
fn sum(text: &str) -> u64 {
    let bytes = text.trim().bytes().filter(|b| *b != b'\r');
    bytes.fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn stamped(body: &str) -> String {
    let body = body.trim();
    format!("{body}{STAMP}{:016x} */\n", sum(body))
}

/// Whether a stamped file is as the app wrote it.
fn untouched(text: &str) -> bool {
    let parts = text.trim().rsplit_once(STAMP);
    parts.is_some_and(|(body, end)| end == format!("{:016x} */", sum(body)))
}

/// The parts of a style file that all looks share.
fn shared(css: &str) -> Option<&str> {
    let from = css.match_indices('\n').nth(1)?.0;
    css.get(from..css.rfind(OWN)?)
}

/// The same for a style file without a stamp: its shared parts have the sum `known`, and the
/// rest is what the look has.
fn unstamped(text: &str, look: &str, known: u64) -> bool {
    let text = text.replace('\r', "");
    let now = plain(look);
    let (Some(old), Some(new)) = (shared(&text), shared(&now)) else {
        return false;
    };
    sum(old) == known && text.replacen(old, new, 1).trim() == now.trim()
}

pub fn css(look: &str) -> String {
    stamped(&plain(look))
}

fn plain(look: &str) -> String {
    let all = all();
    let named = |n: &str| all.iter().find(|l| l.name == n);
    let Some(l) = named(look).or_else(|| named(USUAL)) else {
        return String::new();
    };
    format!(
        "{HEAD}{} */\n@import url(\"https://fonts.googleapis.com/css2?family={}&display=swap\");\n\
{BASE}\n{PARTS}\n/* The look; change these to change the page. */\n:root{{{}}}\n",
        l.name, l.fonts, l.tokens
    )
}

pub fn script() -> String {
    stamped(&SCRIPT.replacen(HOLE, ICONS.trim(), 1))
}

/// Whether the app made this script and nobody changed it.
pub fn is_script(text: &str) -> bool {
    untouched(text) || sum(text) == FIRST.1
}

/// The look of a style file the app made and nobody changed.
pub fn made_as(text: &str) -> Option<&'static str> {
    let name = text.strip_prefix(HEAD)?.split(' ').next()?;
    let look = all().iter().find(|l| l.name == name)?;
    (untouched(text) || unstamped(text, look.name, FIRST.0)).then_some(look.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_is_whole() {
        assert_eq!(all().len(), 12);
        for l in all() {
            for token in [
                "--display:",
                "--body:",
                "--bg:",
                "--surface:",
                "--raised:",
                "--text:",
                "--muted:",
                "--line:",
                "--accent:",
                "--on-accent:",
                "--second:",
                "--ink:",
                "--r:",
                "--r-btn:",
                "--h1:",
            ] {
                assert!(l.tokens.contains(token), "{} lacks {token}", l.name);
            }
            assert_eq!(made_as(&css(l.name)), Some(l.name));
        }
        assert_eq!(named("<html lang=en data-look='noir'>"), Some("noir"));
        assert_eq!(named("<html data-look=\"nothing\">"), None);
        assert_eq!(made_as(&css("nothing")), Some(USUAL));
    }

    #[test]
    fn a_file_of_an_older_app_is_known() {
        let now = plain("noir");
        let part = shared(&now).expect("shared parts");
        let old = now.replacen(part, "\n.old{}\n", 1);
        let known = sum(".old{}");
        assert!(unstamped(&old, "noir", known));
        assert!(unstamped(&old.replace('\n', "\r\n"), "noir", known));
        assert!(!unstamped(&old, "pop", known) && !unstamped(&old, "noir", 1));
        assert!(!unstamped(&old.replace("--r:", "--r: 1"), "noir", known));
        let stamped = stamped(&old);
        assert_eq!(made_as(&stamped), Some("noir"));
        assert_eq!(made_as(&stamped.replace(".old", ".mine")), None);
        assert!(is_script(&script()) && !is_script(&script().replace("wheat", "x")));
    }

    /// Relative brightness of `#rgb` or `#rrggbb`.
    fn light(hex: &str) -> f64 {
        let hex = hex.trim_start_matches('#');
        let long: String = match hex.len() {
            3 => hex.chars().flat_map(|c| [c, c]).collect(),
            _ => hex.to_string(),
        };
        let part = |i: usize| {
            let v = f64::from(u8::from_str_radix(&long[i..i + 2], 16).expect("colour")) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(0) + 0.7152 * part(2) + 0.0722 * part(4)
    }

    #[test]
    fn words_can_be_read_in_every_look() {
        for l in all() {
            let both = |token: &str| -> [f64; 2] {
                let rest = l
                    .tokens
                    .split(&format!("{token}:light-dark("))
                    .nth(1)
                    .expect(token);
                let mut pair = rest.split(')').next().expect("pair").split(',').map(light);
                [pair.next().expect("light"), pair.next().expect("dark")]
            };
            for (front, back) in [
                ("--text", "--bg"),
                ("--text", "--raised"),
                ("--muted", "--bg"),
                ("--muted", "--surface"),
                ("--muted", "--raised"),
                ("--on-accent", "--accent"),
                ("--accent", "--bg"),
                ("--accent", "--raised"),
            ] {
                for (i, theme) in ["light", "dark"].iter().enumerate() {
                    let (a, b) = (both(front)[i], both(back)[i]);
                    let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                    assert!(
                        contrast >= 4.5,
                        "{} {theme}: {front} on {back} is {contrast:.2}",
                        l.name
                    );
                }
            }
        }
    }

    #[test]
    fn the_script_brings_its_icons() {
        assert!(icons().contains("wheat") && !script().contains(HOLE));
        assert!(script().contains("\"wheat\""));
    }
}
