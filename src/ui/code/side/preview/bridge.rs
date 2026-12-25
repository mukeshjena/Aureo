//! What the app and the previewed page say to each other.

use dioxus::prelude::*;

use crate::config::code_strings as text;
use crate::state::Ctx;
use crate::storage::repos::settings;
use crate::ui::code::desk::Line;

/// Passes on what the previewed page says. Only the preview's own frame is listened to.
pub const HEAR_JS: &str = "
const hear = (e) => {
  const f = document.querySelector('iframe.preview-frame');
  if (!f || e.source !== f.contentWindow || !e.data || typeof e.data.aureoPage !== 'string') return;
  dioxus.send([e.data.aureoPage, String(e.data.data).slice(0, 300000)]);
};
if (window.__aureoHear) window.removeEventListener('message', window.__aureoHear);
window.__aureoHear = hear;
window.addEventListener('message', hear);
await new Promise(() => {});";

/// Printed lines and requests kept.
const KEPT: usize = 80;

/// Asks something of the page in the preview.
pub fn order(what: &str, data: &str) {
    let said = serde_json::json!({ "aureoDo": what, "data": data });
    document::eval(&format!(
        "const f=document.querySelector('iframe.preview-frame');if(f)f.contentWindow.postMessage({said},'*');"
    ));
}

/// One request the page made.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Asked(pub String, pub String, pub u16, pub u32);

/// A part of the page that was pointed at: where it is, its words, and its source.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Picked(pub String, pub String, pub String);

impl Picked {
    /// Its opening tag, which is enough to find it in the source.
    fn tag(&self) -> &str {
        self.2.find('>').map_or(&self.2, |e| &self.2[..=e])
    }

    /// The message that asks for a change of this part.
    pub fn request(&self, page: &str, wish: &str) -> String {
        format!(
            "{}\n\n{} {page}: {}\n{}",
            wish.trim(),
            text::THIS_PART,
            self.0,
            self.tag()
        )
    }
}

fn store_key(project: &str) -> String {
    format!("code.pagestore.{project}")
}

/// What the previewed pages of a project stored, as JSON.
pub fn stored(ctx: &Ctx, project: &str) -> String {
    settings::get(&ctx.db, &ctx.owner_id, &store_key(project))
        .ok()
        .flatten()
        .unwrap_or_else(|| "{}".into())
}

pub fn keep_store(ctx: &Ctx, project: &str, store: &str) {
    let _ = settings::set(&ctx.db, &ctx.owner_id, &store_key(project), store);
}

/// Forgets what the previewed pages of a project stored.
pub fn forget_store(ctx: &Ctx, project: &str) {
    keep_store(ctx, project, "{}");
}

/// Adds a printed line, counting repeats instead of listing them.
pub fn note(lines: &mut Vec<Line>, level: String, text: String) {
    match lines.last_mut() {
        Some(l) if l.level == level && l.text == text => l.times += 1,
        _ => lines.push(Line {
            level,
            text,
            times: 1,
        }),
    }
    if lines.len() > KEPT {
        lines.remove(0);
    }
}

pub fn note_request(all: &mut Vec<Asked>, data: &str) {
    if let Ok(asked) = serde_json::from_str(data) {
        all.push(asked);
        if all.len() > KEPT {
            all.remove(0);
        }
    }
}

/// Asks the agent to repair what the page reported.
pub fn fix_request(page: &str, lines: &[Line]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for l in lines.iter().filter(|l| l.level == "error") {
        if !seen.contains(&l.text.as_str()) {
            seen.push(&l.text);
        }
    }
    let list: String = seen.iter().take(8).map(|t| format!("- {t}\n")).collect();
    format!("{} {page}:\n{}", text::FIX_REQUEST, list.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_lines_are_counted_and_errors_asked_about_once() {
        let mut lines = Vec::new();
        for t in ["a", "a", "b", "a"] {
            note(&mut lines, "error".into(), t.into());
        }
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].times, 2);
        note(&mut lines, "log".into(), "hidden".into());
        let ask = fix_request("index.html", &lines);
        assert!(ask.ends_with("index.html:\n- a\n- b"), "{ask}");
        for i in 0..200 {
            note(&mut lines, "log".into(), i.to_string());
        }
        assert_eq!(lines.len(), KEPT);
    }

    #[test]
    fn requests_and_picked_parts_are_read() {
        let mut all = Vec::new();
        note_request(&mut all, r#"["GET","a.json",200,12]"#);
        note_request(&mut all, "nonsense");
        assert_eq!(all, [Asked("GET".into(), "a.json".into(), 200, 12)]);
        let p: Picked =
            serde_json::from_str(r#"["h1#t","Cafe","<h1 id=t>Cafe</h1>"]"#).expect("picked");
        let ask = p.request("index.html", " Make it red ");
        assert!(
            ask.starts_with("Make it red\n") && ask.ends_with("h1#t\n<h1 id=t>"),
            "{ask}"
        );
    }
}
