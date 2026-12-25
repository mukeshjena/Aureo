//! Opening, sharing and keeping a file the app made. The caller has checked that it is one of
//! its own and of a harmless kind.

use std::path::Path;

/// True where files are shared through the system's sheet; elsewhere the folder is shown.
pub fn has_share_sheet() -> bool {
    cfg!(target_os = "android")
}

/// Opens the file in the app the person uses for such files.
pub fn open_file(file: &Path, mime: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        phone("open", file, mime)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = mime;
        desk::open(file)
    }
}

/// Opens the share sheet, or shows the file in its folder.
pub fn share_file(file: &Path, mime: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        phone("share", file, mime)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = mime;
        desk::show(file)
    }
}

/// Puts a copy into the person's Downloads. Nothing there is ever replaced.
pub fn keep_file(file: &Path, mime: &str) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        phone("keep", file, mime)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = mime;
        desk::keep(file)
    }
}

/// One page of a PDF as a picture of this width, and how many pages there are. Only Android can
/// draw them by itself.
pub fn pdf_page(file: &Path, number: usize, wide: u32) -> Option<(String, usize)> {
    #[cfg(target_os = "android")]
    {
        let what = format!("{number}:{wide}");
        let answer = super::android::aureo_file("page", &file.to_string_lossy(), &what).ok()?;
        let (pages, data) = answer.strip_prefix('+')?.split_once('\n')?;
        Some((
            format!("data:image/jpeg;base64,{data}"),
            pages.parse().ok()?,
        ))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (file, number, wide);
        None
    }
}

/// The Kotlin side copies the file first, so this is not for the UI thread.
#[cfg(target_os = "android")]
fn phone(op: &str, file: &Path, mime: &str) -> Result<(), String> {
    let answer = super::android::aureo_file(op, &file.to_string_lossy(), mime);
    let answer = answer.map_err(|e| e.to_string())?;
    match answer.strip_prefix('-') {
        Some(why) => Err(why.to_string()),
        None => Ok(()),
    }
}

#[cfg(not(target_os = "android"))]
mod desk {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use crate::config::work_strings as text;

    /// The path as other programs know it: Windows puts `\\?\` in front of checked paths.
    pub fn plain(file: &Path) -> PathBuf {
        let path = file.to_string_lossy();
        match path.strip_prefix(r"\\?\UNC\") {
            Some(rest) => PathBuf::from(format!(r"\\{rest}")),
            None => PathBuf::from(path.strip_prefix(r"\\?\").unwrap_or(&path)),
        }
    }

    /// Starts a program with the file as its one argument; no shell reads the name.
    fn start(program: &str, with: &[OsString]) -> Result<(), String> {
        let mut child = Command::new(program)
            .args(with)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| text::FILE_FAILED.to_string())?;
        // Collected when it ends, so that it does not stay behind as a dead process.
        std::thread::spawn(move || child.wait());
        Ok(())
    }

    const OPENER: &str = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };

    pub fn open(file: &Path) -> Result<(), String> {
        start(OPENER, &[plain(file).into_os_string()])
    }

    #[cfg(windows)]
    pub fn show(file: &Path) -> Result<(), String> {
        use std::os::windows::process::CommandExt;
        // Explorer reads its own command line: the quotes belong around the path alone. A name
        // on Windows cannot hold a quote.
        Command::new(OPENER)
            .raw_arg(format!("/select,\"{}\"", plain(file).display()))
            .spawn()
            .map(|_| ())
            .map_err(|_| text::FILE_FAILED.to_string())
    }

    #[cfg(not(windows))]
    pub fn show(file: &Path) -> Result<(), String> {
        if cfg!(target_os = "macos") {
            return start(OPENER, &["-R".into(), file.as_os_str().to_os_string()]);
        }
        let dir = file.parent().unwrap_or(file);
        start(OPENER, &[dir.as_os_str().to_os_string()])
    }

    /// A name that is still free in `dir`: "cv.pdf", then "cv (1).pdf".
    pub fn free(dir: &Path, file: &Path) -> Option<PathBuf> {
        let stem = file.file_stem()?.to_string_lossy().into_owned();
        let ending = file.extension()?.to_string_lossy().into_owned();
        let first = dir.join(file.file_name()?);
        std::iter::once(first)
            .chain((1..1000).map(|n| dir.join(format!("{stem} ({n}).{ending}"))))
            .find(|p| !p.exists())
    }

    pub fn keep(file: &Path) -> Result<(), String> {
        let fail = || text::FILE_FAILED.to_string();
        let dirs = directories::UserDirs::new().ok_or_else(fail)?;
        let dir = dirs.download_dir().ok_or_else(fail)?;
        std::fs::create_dir_all(dir).map_err(|_| fail())?;
        let to = free(dir, file).ok_or_else(fail)?;
        std::fs::copy(file, to).map(|_| ()).map_err(|_| fail())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_copy_never_replaces_a_file() {
            let dir = std::env::temp_dir().join(format!("aureo-keep-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).expect("dir");
            let file = Path::new("/x/my cv.pdf");
            assert_eq!(free(&dir, file), Some(dir.join("my cv.pdf")));
            std::fs::write(dir.join("my cv.pdf"), "a").expect("file");
            assert_eq!(free(&dir, file), Some(dir.join("my cv (1).pdf")));
            let _ = std::fs::remove_dir_all(dir);
        }

        #[test]
        fn windows_paths_lose_their_mark() {
            let p = |s: &str| plain(Path::new(s)).to_string_lossy().into_owned();
            assert_eq!(p(r"\\?\C:\a\b.pdf"), r"C:\a\b.pdf");
            assert_eq!(p(r"\\?\UNC\srv\a.pdf"), r"\\srv\a.pdf");
            assert_eq!(p("/home/a.pdf"), "/home/a.pdf");
        }
    }
}
