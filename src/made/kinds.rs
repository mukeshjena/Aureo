//! The kinds of files that get a card in a reply, and how large a file is in words.

use std::path::Path;

/// What a file is, for its card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    pub ending: &'static str,
    pub mime: &'static str,
    /// Nobody makes these by the way: a new one is what was asked for.
    pub wanted: bool,
    /// The card can show the picture itself.
    pub picture: bool,
    /// Plain words, which the card shows the beginning of.
    pub text: bool,
}

const fn kind(ending: &'static str, mime: &'static str) -> Kind {
    Kind {
        ending,
        mime,
        wanted: true,
        picture: false,
        text: false,
    }
}

const fn picture(ending: &'static str, mime: &'static str) -> Kind {
    Kind {
        picture: true,
        ..kind(ending, mime)
    }
}

/// Often only a step on the way to something else.
const fn text(ending: &'static str, mime: &'static str) -> Kind {
    Kind {
        wanted: false,
        text: true,
        ..kind(ending, mime)
    }
}

const KINDS: [Kind; 39] = [
    kind("pdf", "application/pdf"),
    picture("png", "image/png"),
    picture("jpg", "image/jpeg"),
    picture("jpeg", "image/jpeg"),
    picture("webp", "image/webp"),
    picture("gif", "image/gif"),
    Kind {
        wanted: false,
        ..picture("svg", "image/svg+xml")
    },
    kind(
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    kind(
        "xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    kind(
        "pptx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    ),
    kind("doc", "application/msword"),
    kind("xls", "application/vnd.ms-excel"),
    kind("ppt", "application/vnd.ms-powerpoint"),
    kind("odt", "application/vnd.oasis.opendocument.text"),
    kind("ods", "application/vnd.oasis.opendocument.spreadsheet"),
    kind("odp", "application/vnd.oasis.opendocument.presentation"),
    kind("rtf", "application/rtf"),
    kind("epub", "application/epub+zip"),
    kind("csv", "text/csv"),
    kind("tsv", "text/tab-separated-values"),
    kind("ics", "text/calendar"),
    kind("vcf", "text/x-vcard"),
    kind("mp3", "audio/mpeg"),
    kind("wav", "audio/x-wav"),
    kind("m4a", "audio/mp4"),
    kind("ogg", "audio/ogg"),
    kind("mp4", "video/mp4"),
    kind("webm", "video/webm"),
    kind("mov", "video/quicktime"),
    kind("zip", "application/zip"),
    kind("7z", "application/x-7z-compressed"),
    kind("apk", "application/vnd.android.package-archive"),
    kind("aab", "application/octet-stream"),
    text("html", "text/html"),
    text("md", "text/markdown"),
    text("txt", "text/plain"),
    text("tex", "text/x-tex"),
    text("json", "application/json"),
    text("xml", "text/xml"),
];

/// The kind of a file by its name; nothing for files that get no card.
pub fn of(name: &str) -> Option<&'static Kind> {
    let ending = Path::new(name).extension()?.to_str()?.to_lowercase();
    KINDS.iter().find(|k| k.ending == ending)
}

/// "820 B", "12 KB", "3.4 MB".
pub fn size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * KB;
    match bytes {
        0..KB => format!("{bytes} B"),
        KB..MB => format!("{} KB", bytes / KB),
        _ => {
            let tenths = bytes * 10 / MB;
            format!("{}.{} MB", tenths / 10, tenths % 10)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_files_have_a_kind_and_a_size() {
        assert_eq!(of("a/Report.PDF").map(|k| k.mime), Some("application/pdf"));
        assert!(of("out/app-release.apk").is_some_and(|k| k.wanted));
        assert!(of("photo.jpeg").is_some_and(|k| k.picture));
        assert!(of("page.html").is_some_and(|k| !k.wanted));
        assert!(of("table.xlsx").is_some_and(|k| k.wanted && !k.text));
        assert!(of("run.sh").is_none() && of("Makefile").is_none() && of(".pdf").is_none());
        let sizes = [820, 12_400, 3_600_000].map(size);
        assert_eq!(sizes, ["820 B", "12 KB", "3.4 MB"]);
    }
}
