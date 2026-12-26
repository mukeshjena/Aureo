//! A chat as a page for printing, or for saving as PDF.

use pulldown_cmark::{html, Event, Options, Parser};

use crate::agent::protocol::ask;
use crate::domain::{Chat, Message, MessageKind};
use crate::markdown::rich::said::readable;

const STYLE: &str = "@page{margin:18mm 16mm}body{font:11pt/1.55 Georgia,'Noto Serif',serif;color:#1a1a1a;margin:0}\
h1.title{font-size:20pt;line-height:1.2;margin:0 0 4mm}.who{font:600 8.5pt/1 sans-serif;letter-spacing:.06em;\
text-transform:uppercase;color:#777;margin:7mm 0 2mm;break-after:avoid}.you{background:#f4f3ef;border-radius:3mm;\
padding:3mm 4mm}.you p:first-child,.it p:first-child{margin-top:0}.you p:last-child{margin-bottom:0}\
pre{font:9pt/1.45 monospace;background:#f6f6f6;padding:3mm;white-space:pre-wrap;overflow-wrap:anywhere}\
code{font:9.5pt monospace}table{border-collapse:collapse;width:100%;font-size:10pt}td,th{border-bottom:.3mm solid #ddd;\
padding:1.5mm 2mm;text-align:left;vertical-align:top}h1,h2,h3{font-family:sans-serif;line-height:1.25;break-after:avoid}\
h1{font-size:15pt}h2{font-size:13pt}h3{font-size:11.5pt}blockquote{margin:0;padding-left:4mm;border-left:.8mm solid #ccc;\
color:#444}a{color:inherit}tr,pre,blockquote{break-inside:avoid}";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Markdown as HTML. Tags that stand in the text are shown and never carried out.
fn body(text: &str) -> String {
    let what = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let events = Parser::new_ext(text, what).map(|e| match e {
        Event::Html(t) | Event::InlineHtml(t) => Event::Text(t),
        e => e,
    });
    let mut out = String::new();
    html::push_html(&mut out, events);
    out
}

pub fn page(chat: &Chat, messages: &[Message]) -> String {
    let mut out = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{0}</title><style>{STYLE}</style></head>\
<body><h1 class=\"title\">{0}</h1>",
        escape(&chat.title)
    );
    for m in messages {
        let said = ask::plain(&crate::online::content::plain(&m.content));
        let (who, class, said) = match m.kind {
            MessageKind::User => ("You", "you", said),
            MessageKind::Assistant => ("Aureo", "it", readable(&said)),
            MessageKind::Notice => continue,
        };
        out.push_str(&format!(
            "<div class=\"who\">{who}</div><div class=\"{class}\">{}</div>",
            body(&said)
        ));
    }
    out + "</body></html>"
}

#[cfg(test)]
mod tests {
    use super::body;

    #[test]
    fn tags_in_a_chat_are_only_shown() {
        let html = body("# Hi\n\n<script>x()</script>\n\n| a | b |\n|-|-|\n| 1 | 2 |\n\n`<b>`");
        assert!(html.contains("<h1>Hi</h1>") && html.contains("<table>"));
        assert!(!html.contains("<script>") && html.contains("&lt;script&gt;"));
    }
}
