//! A web page as a phone and a computer show it.

use serde_json::Value;

use super::review::compare;
use super::{Amount, Seen};

/// Goes through the page and tells what is on it.
const SCRIPT: &str = include_str!("../../../assets/eye.js");
/// Lines about the parts of a page: many of a site that is to be rebuilt, few of one's own.
const PARTS_FOREIGN: usize = 170;
const PARTS_OWN: usize = 45;

pub enum From<'a> {
    Address(&'a str),
    Html(&'a str),
}

struct Size {
    name: &'static str,
    wide: u32,
    high: u32,
    /// Pixels for each CSS pixel.
    sharp: u32,
    /// Screens looked at, and how many of them share a picture, one below the other or side by side.
    most: u32,
    together: u32,
    stack: bool,
}

const DESK: Size = Size {
    name: "Computer",
    wide: 1280,
    high: 800,
    sharp: 1,
    most: 10,
    together: 2,
    stack: true,
};
const PHONE: Size = Size {
    name: "Phone",
    wide: 390,
    high: 844,
    sharp: 2,
    most: 9,
    together: 3,
    stack: false,
};

struct Shot {
    pictures: Vec<String>,
    screens: u64,
    told: Value,
}

#[cfg(target_os = "android")]
fn shoot(from: &From, size: &Size) -> Result<Shot, String> {
    let (url, html) = match from {
        From::Address(url) => (*url, ""),
        From::Html(html) => ("", *html),
    };
    let order = serde_json::json!({
        "url": url, "html": html, "script": SCRIPT, "wide": size.wide, "high": size.high,
        "sharp": size.sharp, "most": size.most, "beside": size.together, "stack": size.stack,
    });
    let said = crate::platform::pilot("look", &order.to_string())?;
    let v: Value = serde_json::from_str(&said).map_err(|e| e.to_string())?;
    let pictures = v["images"].as_array().into_iter().flatten();
    let told = v["told"].as_str().unwrap_or_default();
    Ok(Shot {
        pictures: pictures
            .filter_map(|p| p.as_str().map(str::to_string))
            .collect(),
        screens: v["screens"].as_u64().unwrap_or(1),
        told: serde_json::from_str(told).unwrap_or_default(),
    })
}

/// On a computer a browser without a window takes one picture of the upper part.
#[cfg(not(target_os = "android"))]
fn shoot(from: &From, size: &Size) -> Result<Shot, String> {
    use base64::Engine;
    let dir = std::env::temp_dir().join(format!("aureo-eye-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let shot = dir.join("shot.png");
    let address = match from {
        From::Address(url) => (*url).to_string(),
        From::Html(html) => {
            let file = dir.join("page.html");
            std::fs::write(&file, html).map_err(|e| e.to_string())?;
            format!("file:///{}", file.to_string_lossy().replace('\\', "/"))
        }
    };
    let high = size.high * size.together * 2;
    let run = |program: &str| {
        let mut c = std::process::Command::new(program);
        c.args(["--headless=new", "--disable-gpu", "--hide-scrollbars"]);
        c.arg(format!("--user-data-dir={}", dir.join("own").display()));
        c.arg(format!("--window-size={},{high}", size.wide.max(500)));
        c.arg("--virtual-time-budget=6000");
        c.arg(format!("--screenshot={}", shot.display()));
        c.arg(&address);
        c.stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        c.status().is_ok()
    };
    const EDGE: &str = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
    let _ = [EDGE, "google-chrome", "chromium"].into_iter().any(run);
    let bytes = std::fs::read(&shot);
    let _ = std::fs::remove_dir_all(&dir);
    let bytes = bytes.map_err(|_| "no browser could take a picture of the page")?;
    let _ = (SCRIPT, size.sharp, size.most, size.stack);
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(Shot {
        pictures: vec![format!("data:image/png;base64,{data}")],
        screens: 0,
        told: Value::Null,
    })
}

fn amount(told: &Value) -> Option<Amount> {
    let n = |name: &str| told[name].as_u64();
    Some(Amount {
        words: n("words")?,
        photos: n("photos")?,
        pictures: n("pictures")?,
        parts: n("parts")?,
        wrong: told["wrong"].as_array().map_or(0, Vec::len),
    })
}

fn lines(told: &Value, name: &str, most: usize) -> String {
    let all = told[name].as_array().into_iter().flatten();
    let all: Vec<&str> = all.filter_map(Value::as_str).take(most).collect();
    all.join("\n- ")
}

/// What one width shows, in words.
fn words(size: &Size, shot: &Shot, parts: usize) -> String {
    let t = &shot.told;
    let mut out = format!("{} ({} px wide)", size.name, size.wide);
    if let Some(a) = amount(t) {
        out.push_str(&format!(
            ": {} screens, {} words, {} parts, {} photos, {} pictures in all. Fonts: {}. Colours of words: {}. Ground: {}.",
            shot.screens,
            a.words,
            a.parts,
            a.photos,
            a.pictures,
            t["fonts"].as_str().unwrap_or_default(),
            t["colours"].as_str().unwrap_or_default(),
            t["back"].as_str().unwrap_or_default(),
        ));
    }
    let wrong = lines(t, "wrong", 14);
    if !wrong.is_empty() {
        out.push_str(&format!("\nMeasured faults:\n- {wrong}"));
    }
    let over = lines(t, "over", 10);
    if !over.is_empty() {
        out.push_str(&format!(
            "\nWords that lie on a photo; look whether that is meant and easy to read:\n- {over}"
        ));
    }
    let outline = lines(t, "outline", parts);
    if parts > 0 && !outline.is_empty() {
        out.push_str(&format!(
            "\nFrom top to bottom (place, element, size/weight, colour, words):\n- {outline}"
        ));
    }
    out
}

/// The page at both widths. One that opens at only one of them counts as seen.
pub fn both(from: &From, foreign: bool) -> Result<Seen, String> {
    let (desk, phone) = (shoot(from, &DESK), shoot(from, &PHONE));
    let mut out = Seen::default();
    let mut facts = Vec::new();
    let parts = if foreign { PARTS_FOREIGN } else { PARTS_OWN };
    let mut failed = String::new();
    for (size, shot, parts) in [(&DESK, desk, parts), (&PHONE, phone, 0)] {
        match shot {
            Ok(shot) => {
                facts.push(words(size, &shot, parts));
                out.amount = out.amount.or(amount(&shot.told));
                if let (Some(all), Some(a)) = (&mut out.amount, amount(&shot.told)) {
                    all.wrong = all.wrong.max(a.wrong);
                }
                let wrong = shot.told["wrong"].as_array().into_iter().flatten();
                let wrong = wrong.filter_map(Value::as_str);
                out.faults
                    .extend(wrong.map(|w| format!("{}: {w}", size.name)));
                out.places.push(compare::read(&shot.told));
                out.pictures.extend(shot.pictures);
            }
            Err(why) => failed = why,
        }
    }
    if out.pictures.is_empty() {
        return Err(failed);
    }
    out.facts = facts.join("\n\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_is_told_in_words() {
        let told = serde_json::json!({"words": 40, "photos": 1, "pictures": 3, "parts": 2,
            "fonts": "Inter", "colours": "#111111", "back": "#ffffff",
            "wrong": ["a picture does not load: x.jpg"], "outline": ["y0 h1 56px/600 #111111 \"Hi\"", "y90 p"]});
        let shot = Shot {
            pictures: Vec::new(),
            screens: 4,
            told,
        };
        let said = words(&DESK, &shot, 1);
        assert!(said.contains("4 screens, 40 words, 2 parts") && said.contains("x.jpg"));
        assert!(said.contains("56px/600") && !said.contains("y90"));
        assert_eq!(
            amount(&shot.told).map(|a| (a.wrong, a.photos)),
            Some((1, 1))
        );
        assert!(amount(&Value::Null).is_none());
    }
}
