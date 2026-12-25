//! Icons for files and folders, by what they hold.

use dioxus::prelude::*;

use super::icon::{Glyph, Icon};

/// What stands on the icon of a file, and its colour.
fn look(name: &str) -> (&'static str, &'static str) {
    let name = name.to_lowercase();
    match name.as_str() {
        "dockerfile" | "compose.yml" | "docker-compose.yml" => return ("D", "#2496ed"),
        "cargo.toml" | "cargo.lock" => return ("RS", "#e2734a"),
        "makefile" => return ("M", "#a3a3a3"),
        "license" => return ("\u{a7}", "#d9a514"),
        "package.json" | "package-lock.json" => return ("N", "#5fa04e"),
        _ if name.starts_with(".git") => return ("G", "#f1502f"),
        _ if name.starts_with(".env") => return ("$", "#d9a514"),
        _ if name.starts_with("readme") => return ("i", "#4aa3df"),
        _ => {}
    }
    match name.rsplit_once('.').map_or("", |(_, e)| e) {
        "js" | "mjs" | "cjs" => ("JS", "#d9b310"),
        "ts" | "mts" => ("TS", "#3b86d8"),
        "jsx" | "tsx" => ("\u{269b}", "#2aa9d2"),
        "html" | "htm" => ("<>", "#e8642f"),
        "css" => ("#", "#4a7bea"),
        "scss" | "sass" | "less" => ("#", "#d0588f"),
        "json" | "jsonc" => ("{}", "#c99a16"),
        "md" | "mdx" => ("M\u{2193}", "#5a9bd8"),
        "py" | "ipynb" => ("PY", "#4b8bbe"),
        "rs" => ("RS", "#e2734a"),
        "go" => ("GO", "#1fa9cf"),
        "java" | "jar" => ("J", "#e0691c"),
        "kt" | "kts" => ("K", "#a26ef0"),
        "swift" => ("S", "#f0633a"),
        "c" | "h" => ("C", "#6f94c9"),
        "cpp" | "cc" | "hpp" => ("C+", "#4f7fc4"),
        "cs" | "csproj" | "sln" | "slnx" => ("C#", "#8a63d2"),
        "php" => ("P", "#7a86b8"),
        "rb" => ("RB", "#cc4438"),
        "vue" => ("V", "#41b883"),
        "svelte" => ("S", "#f0502a"),
        "sh" | "bash" | "ps1" | "bat" | "cmd" => (">_", "#5aa75a"),
        "sql" | "db" | "sqlite" => ("DB", "#5b8fb9"),
        "yml" | "yaml" | "toml" | "ini" | "conf" | "lock" => ("\u{2261}", "#9b7ede"),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "ico" | "bmp" => ("\u{25e9}", "#45a884"),
        "svg" => ("\u{25c7}", "#e09a2b"),
        "pdf" => ("PDF", "#d9443c"),
        "docx" | "doc" | "odt" => ("W", "#2f6fd0"),
        "pptx" | "ppt" => ("P", "#d9632f"),
        "csv" | "tsv" | "xlsx" | "xls" => ("\u{25a6}", "#3f9f63"),
        "zip" | "gz" | "tar" | "7z" | "rar" => ("Z", "#a08a5c"),
        "mp3" | "wav" | "ogg" | "m4a" => ("\u{266a}", "#c763b8"),
        "mp4" | "webm" | "mov" => ("\u{25b6}", "#c763b8"),
        "txt" | "log" => ("T", "#8d95a3"),
        _ => ("", "#8d95a3"),
    }
}

/// The mark and colour of a file, for a large sign of it.
pub fn tone(name: &str) -> (&'static str, &'static str) {
    look(name)
}

/// The colour of a folder with a well-known name.
fn tint(name: &str) -> &'static str {
    match name.to_lowercase().as_str() {
        "src" | "lib" | "app" | "crates" => "#53b07c",
        "test" | "tests" | "spec" | "__tests__" => "#e0a33a",
        "docs" | "doc" => "#4c9ae0",
        "assets" | "public" | "static" | "images" | "img" => "#d9a92f",
        "config" | ".github" | ".vscode" | "settings" => "#8f86e0",
        "components" | "pages" | "views" => "#3fb2a5",
        "node_modules" | "target" | "dist" | "build" | ".git" => "#7d8593",
        _ => "#8ba0c0",
    }
}

/// The icon in front of a file or folder name.
#[component]
pub fn FileIcon(
    name: String,
    #[props(default)] dir: bool,
    #[props(default)] open: bool,
) -> Element {
    let name = name.rsplit('/').next().unwrap_or_default();
    if dir {
        let color = tint(name);
        return rsx! {
            svg { class: "file-ic", view_box: "0 0 24 24", "aria-hidden": "true",
                path { d: "M3 6.8A1.8 1.8 0 0 1 4.8 5h4.4l2 2.2h8A1.8 1.8 0 0 1 21 9v8.200A1.800 1.800 0 0 1 19.200 19H4.800A1.800 1.800 0 0 1 3 17.200Z", fill: "{color}", opacity: if open { ".45" } else { "1" } }
                if open { path { d: "M5.600 10.500h16L19.400 19H3.400Z", fill: "{color}" } }
            }
        };
    }
    let (mark, color) = look(name);
    if mark.is_empty() {
        return rsx! { span { class: "file-ic plain", Icon { glyph: Glyph::File } } };
    }
    rsx! { span { class: if mark.chars().count() > 2 { "file-ic mark small" } else { "file-ic mark" }, style: "--c: {color}", "aria-hidden": "true", "{mark}" } }
}

#[cfg(test)]
mod tests {
    use super::{look, tint};

    #[test]
    fn files_are_known_by_name_then_by_ending() {
        assert_eq!(look("Cargo.toml").0, "RS");
        assert_eq!(look("a.TSX").0, "\u{269b}");
        assert_eq!(look("README.md").0, "i");
        assert_eq!(look("notes.md").0, "M\u{2193}");
        assert_eq!(look("unknown.xyz").0, "");
        assert_ne!(tint("src"), tint("docs"));
    }
}
