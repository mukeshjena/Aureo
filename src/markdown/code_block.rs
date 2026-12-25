//! Fenced code block with language label and Copy button.

use dioxus::prelude::*;

use super::highlight::highlight;
use super::rich::{view::run_page, words};
use crate::config::strings;
use crate::ui::components::icon::{Glyph, Icon};

/// Copies text through the webview clipboard.
pub fn copy_to_clipboard(text: &str) {
    let json = serde_json::to_string(text).unwrap_or_default();
    let _ = document::eval(&format!("navigator.clipboard.writeText({json})"));
}

/// Hands a command to the terminal; screens that have one provide it.
#[derive(Clone, Copy)]
pub struct RunLine(pub Callback<String>);

/// The command in a block written for a shell, without its prompt signs. Longer scripts are
/// for a file, not for a prompt.
fn command_of(lang: &str, text: &str) -> Option<String> {
    let shell = [
        "sh",
        "bash",
        "shell",
        "zsh",
        "console",
        "terminal",
        "powershell",
        "ps1",
        "cmd",
        "bat",
    ];
    if !shell.contains(&lang.to_lowercase().as_str()) {
        return None;
    }
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let line = lines.next()?;
    let line = line.strip_prefix("$ ").unwrap_or(line);
    (lines.next().is_none() && !line.ends_with('\\')).then(|| line.to_string())
}

/// Code block (monospace, syntax coloured).
#[component]
pub fn CodeBlock(lang: String, text: String) -> Element {
    let copy_text = text.clone();
    let mut copied = use_signal(|| false);
    let runs = try_use_context::<RunLine>();
    let page = matches!(lang.as_str(), "html" | "htm").then(|| text.clone());
    rsx! {
        div { class: "code",
            div { class: "code-bar",
                span { class: "muted", "{lang}" }
                if let (Some(RunLine(run)), Some(line)) = (runs, command_of(&lang, &text)) {
                    button { class: "ghost", "aria-label": strings::RUN_LINE, onclick: move |_| run.call(line.clone()), Icon { glyph: Glyph::Terminal } "{strings::RUN_LINE}" }
                }
                if let Some(page) = page.clone() {
                    button { class: "ghost", "aria-label": words::PREVIEW, onclick: move |_| run_page(&page), Icon { glyph: Glyph::Eye } "{words::PREVIEW}" }
                }
                button { class: "ghost", "aria-label": strings::COPY,
                    onclick: move |_| {
                        copy_to_clipboard(&copy_text);
                        copied.set(true);
                        spawn(async move {
                            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                            copied.set(false);
                        });
                    },
                    Icon { glyph: if copied() { Glyph::Check } else { Glyph::Copy } }
                    if copied() { "{strings::COPIED}" } else { "{strings::COPY}" }
                }
            }
            pre { tabindex: "0",
                code {
                    for (i, (kind, part)) in highlight(&lang, &text).into_iter().enumerate() {
                        span { key: "{i}", class: kind.class(), "{part}" }
                    }
                }
            }
        }
    }
}

/// Shares through the system sheet, or copies where there is none.
pub fn share_or_copy(text: &str) {
    if !crate::platform::share(text) {
        copy_to_clipboard(text);
        crate::ui::copied();
    }
}

#[cfg(test)]
mod tests {
    use super::command_of;

    #[test]
    fn single_commands_can_be_run() {
        let of = |t: &str| command_of("bash", t);
        assert_eq!(of("# list\n$ ls -la\n").as_deref(), Some("ls -la"));
        assert!(
            of("a\nb").is_none() && of("a \\\nb").is_none() && command_of("rust", "ls").is_none()
        );
    }
}
