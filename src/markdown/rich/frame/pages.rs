//! The documents that run inside frames. Each is alone in a sandbox: it has no address of its
//! own, cannot reach the app, the network or other frames, and only sends its height and, after a
//! tap, a proposal for the next message.

use super::super::palette::{variables, Theme};
use super::guard::guard_page;
use super::mend::mend;

/// What a frame may do: run what is written in it, and nothing from anywhere else.
const RULES: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; \
img-src data: blob:; font-src data:; media-src data:; form-action 'none'; base-uri 'none'";

/// A string as a script literal that cannot close its own tag.
pub fn literal(s: &str) -> String {
    serde_json::to_string(s)
        .unwrap_or_default()
        .replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// The colours of both themes and the plain look of buttons, choices, cards and numbers.
fn style() -> String {
    format!(
        ":root{{{}}}:root[data-theme=dark]{{{}}}{}",
        variables(Theme::Light),
        variables(Theme::Dark),
        include_str!("../../../../assets/rich/frame.css")
    )
}

fn head(rules: &str) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<meta http-equiv=\"Content-Security-Policy\" content=\"{rules}\"><style>{}</style><script>{}</script>",
        style(),
        include_str!("../../../../assets/rich/frame.js")
    )
}

/// The document that draws a Mermaid diagram or a chart from its source. The library is part of
/// the app: the frame asks for it and the app's page hands it over, so nothing is downloaded.
pub fn library(chart: bool, source: &str) -> String {
    let (lib, draw) = if chart {
        ("chart", include_str!("../../../../assets/rich/chart.js"))
    } else {
        (
            "mermaid",
            include_str!("../../../../assets/rich/mermaid.js"),
        )
    };
    format!(
        "{}</head><body><div id=\"box\"></div><script>var aureoWait=1,SRC={},MEND={};</script>\
<script>{draw}</script><script>aureoSend({{aureoNeed:'{lib}'}});</script></body></html>",
        head(RULES),
        literal(source),
        // The second try, when the first cannot be read.
        literal(&mend(source).filter(|_| !chart).unwrap_or_default())
    )
}

/// A small example. It sits in a second frame inside the first: the outer one forbids every
/// other page in it, so the example cannot lead anywhere, not even inside its own place.
pub fn widget(source: &str) -> String {
    let inner = format!(
        "{}</head><body>{}</body></html>",
        head(RULES),
        guard_page(&fixed_heights(source))
    );
    let inner = inner.replace('&', "&amp;").replace('"', "&quot;");
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
<meta http-equiv=\"Content-Security-Policy\" content=\"{RULES}; frame-src 'none'\">\
<style>html,body{{margin:0;height:100%;overflow:hidden;background:transparent}}iframe{{display:block;width:100%;height:100%;border:0}}</style></head>\
<body><iframe sandbox=\"allow-scripts allow-forms\" srcdoc=\"{inner}\"></iframe><script>{}</script></body></html>",
        include_str!("../../../../assets/rich/outer.js")
    )
}

/// Heights in parts of the screen would grow with the frame, which grows with its content.
/// They are counted as parts of a phone's screen instead.
fn fixed_heights(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(at) = rest.find("vh") {
        let (before, after) = rest.split_at(at);
        let number = before.trim_end_matches(['d', 's', 'l']);
        let digits = number
            .bytes()
            .rev()
            .take_while(|b| b.is_ascii_digit() || *b == b'.')
            .count();
        let (kept, value) = number.split_at(number.len() - digits);
        let ends = !after[2..].starts_with(|c: char| c.is_alphanumeric());
        match value.parse::<f64>() {
            Ok(v) if ends => out.push_str(&format!("{kept}{}px", (v * 3.6).round())),
            _ => {
                out.push_str(before);
                out.push_str("vh");
            }
        }
        rest = &after[2..];
    }
    out.push_str(rest);
    out
}

/// A whole page that was made for the person. It runs, but no loop in it can hold up the app.
pub fn full(source: &str) -> String {
    format!(
        "<script>(function(){{var since=0,calls=0;window.__aureoOk=function(){{if(++calls&127)return true;\
var now=performance.now();if(!since){{since=now;setTimeout(function(){{since=0}},0)}}\
if(now-since>2500){{since=0;throw new Error('This loop ran too long and was stopped.')}}return true}}}})()</script>{}",
        guard_page(source)
    )
}

/// Scripts that only make the styles of a page, and where they are allowed to come from.
const STYLERS: [&str; 2] = [
    "https://cdn.tailwindcss.com",
    "https://cdn.jsdelivr.net/npm/@tailwindcss/browser",
];

/// Its scripts draw everything: without them there is nothing to see.
pub fn drawn_by_scripts(source: &str) -> bool {
    let (mut shown, mut scripts, mut rest) = (0, false, source);
    rest = rest.find("<body").map_or(rest, |at| &rest[at..]);
    while let Some(at) = rest.find('<') {
        shown += rest[..at].trim().len();
        rest = &rest[at..];
        let ends = match rest {
            r if r.starts_with("<script") => {
                scripts = true;
                "</script>"
            }
            r if r.starts_with("<style") => "</style>",
            r if r.starts_with("<title") => "</title>",
            r if r.starts_with("<noscript") => "</noscript>",
            r if r.starts_with("<!--") => "-->",
            r if ["<img", "<svg", "<video", "<h1"]
                .iter()
                .any(|p| r.starts_with(p)) =>
            {
                return false
            }
            _ => ">",
        };
        rest = rest.find(ends).map_or("", |e| &rest[e + ends.len()..]);
    }
    scripts && shown + rest.trim().len() < 20
}

/// A page as a small picture of itself: nothing in it may run or tell anybody about it. Only what
/// makes its styles still works, and a page that is empty without its scripts may run them, shut
/// off from everything. Gives the page and the rights of its frame.
pub fn still(source: &str) -> (String, &'static str) {
    if drawn_by_scripts(source) {
        let doc = format!(
            "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'unsafe-inline' data:; style-src 'unsafe-inline'; img-src data:; font-src data:\">\
<style>*{{scrollbar-width:none}}</style>{}",
            full(source)
        );
        return (doc, "allow-scripts");
    }
    let styled = STYLERS.iter().find(|s| source.contains(**s));
    // Only the scripts that carry this word run.
    let word = "aureo-style";
    let (rule, rights) = match styled {
        Some(from) => {
            let host = from.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
            (
                format!(" script-src 'nonce-{word}' {host};"),
                "allow-scripts",
            )
        }
        None => (String::new(), ""),
    };
    let page = match styled {
        Some(from) => only_stylers(source, from, word),
        None => source.to_string(),
    };
    let doc = format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:;{rule}\">\
<style>*{{scrollbar-width:none}}html{{color:#111;font-family:system-ui,sans-serif}}img:not([src^='data:']){{visibility:hidden}}</style>{page}"
    );
    (doc, rights)
}

/// The page with no other scripts than the one that makes its styles, and its settings.
fn only_stylers(source: &str, from: &str, word: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(at) = rest.find("<script") {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let end = tail.find("</script>").map_or(tail.len(), |e| e + 9);
        let (script, next) = tail.split_at(end);
        let body = script.split_once('>').map_or("", |(_, b)| b.trim_start());
        let head = script.split('>').next().unwrap_or_default();
        if head.contains(from) || body.starts_with("tailwind.config") {
            out.push_str(&script.replacen("<script", &format!("<script nonce=\"{word}\""), 1));
        }
        rest = next;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagram_source_cannot_leave_its_string() {
        let doc = library(false, "</script><script>steal()</script>");
        assert!(!doc.contains("steal()</script>"));
        assert!(doc.contains("\\u003c/script>\\u003cscript>steal()"));
        assert!(doc.contains("aureoNeed:'mermaid'") && !doc.contains("src=\"http"));
        assert!(library(true, "{}").contains("aureoNeed:'chart'"));
        assert!(doc.contains("script-src 'unsafe-inline';"));
    }

    #[test]
    fn an_example_stays_inside_its_frames() {
        let doc = widget("<p title=\"a\">x</p></iframe><script>while(1){}</script>");
        // The frame's end in the source is only text inside the attribute.
        let attr = doc.split_once("srcdoc=\"").expect("inner").1;
        let inner = attr.split_once('"').expect("end").0;
        assert!(inner.contains("</iframe><script>while(__aureoOk()&amp;&amp;(1))"));
        assert!(doc.contains("frame-src 'none'") && inner.contains("default-src 'none'"));
        assert!(!doc.contains("allow-same-origin") && !doc.contains("https:"));
    }

    #[test]
    fn only_what_makes_the_styles_runs_in_a_small_picture() {
        let (doc, rights) = still("<h1>x</h1><script>steal()</script>");
        assert!(rights.is_empty() && !doc.contains("script-src"));
        let page = "<script src=\"https://cdn.tailwindcss.com\"></script><script>tailwind.config={}</script>\
<script>steal()</script><h1>x</h1>";
        let (doc, rights) = still(page);
        assert_eq!(rights, "allow-scripts");
        assert!(doc.contains("script-src 'nonce-aureo-style' https://cdn.tailwindcss.com;"));
        assert!(doc.contains("<script nonce=\"aureo-style\">tailwind.config={}</script><h1>x</h1>"));
        assert!(!doc.contains("steal()"));
    }

    #[test]
    fn a_page_drawn_by_scripts_is_not_shown_empty() {
        let app =
            "<html><head><title>Habits</title></head><body><!-- app --><div id=\"app\"></div>\
<script type=\"module\">import \"aureo/app.js\"</script></body></html>";
        let (doc, rights) = still(app);
        assert_eq!(rights, "allow-scripts");
        assert!(doc.contains("default-src 'none'") && doc.contains("aureo/app.js"));
        assert!(!drawn_by_scripts(
            "<body><p>Fresh bread every morning</p><script>x()</script>"
        ));
        assert!(!drawn_by_scripts(
            "<body><img src=\"a.png\"><script>x()</script></body>"
        ));
        assert!(!drawn_by_scripts("<body></body>"));
    }

    #[test]
    fn heights_do_not_follow_the_frame() {
        assert_eq!(
            fixed_heights("height:100vh;top:1.5dvh"),
            "height:360px;top:5px"
        );
        assert_eq!(fixed_heights("var vh = 5; 10vhs"), "var vh = 5; 10vhs");
    }
}
