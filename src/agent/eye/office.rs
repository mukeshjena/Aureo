//! Word, Excel and PowerPoint files become a PDF first, with LibreOffice in the terminal.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tokio::sync::Mutex;

use super::{papers, Seen};
use crate::agent::shell::{self, Order};
use crate::terminal::{machine, setup};

/// The program is large, so the first time takes a while.
const PATIENCE: Duration = Duration::from_secs(900);
const NO_VIEWER: &str = "LibreOffice is needed to see this file and could not be used";

/// The program keeps its settings here, so that only its first start is slow.
const SETTINGS: &str = "aureo-office";

/// The file that was turned into a PDF last. Its pages are often looked at in several portions.
struct Kept {
    file: PathBuf,
    state: Option<(SystemTime, u64)>,
    folder: PathBuf,
    pdf: PathBuf,
}

/// Also lets one file at a time through, since the settings serve one start of the program.
static KEPT: Mutex<Option<Kept>> = Mutex::const_new(None);

fn state(file: &Path) -> Option<(SystemTime, u64)> {
    let about = std::fs::metadata(file).ok()?;
    Some((about.modified().ok()?, about.len()))
}

/// A word for the shell, whatever is in it.
fn word(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The line that makes `to/NAME.pdf` out of `path`.
fn line(path: &str, to: &str, settings: &str) -> String {
    let convert = format!(
        "soffice -env:UserInstallation=file://{settings} --headless --convert-to pdf --outdir {to} {}",
        word(path)
    );
    if cfg!(target_os = "android") {
        format!("command -v soffice >/dev/null || aureo add viewer; {convert}")
    } else {
        convert
    }
}

/// Shows the pages of `path`, a file in the folder `dir`.
pub async fn look(
    dir: &Path,
    project: &str,
    path: &str,
    pages: &str,
    tell: impl Fn(String),
) -> Result<Seen, String> {
    let file = dir.join(path);
    let mut kept = KEPT.lock().await;
    let same = |k: &&Kept| k.file == file && k.state.is_some() && k.state == state(&file);
    if let Some(k) = kept.as_ref().filter(same).filter(|k| k.pdf.is_file()) {
        return shown(k.pdf.clone(), pages).await;
    }
    setup::wait(&tell).await?;
    // It may change while it is turned into pages.
    let now = state(&file);
    let mut said = String::new();
    // Settings that broke must not keep every later file from being seen.
    for fresh in [false, true] {
        match convert(dir, project, path, fresh, &tell).await {
            Ok((folder, pdf)) => {
                let new = Kept {
                    file,
                    state: now,
                    folder,
                    pdf: pdf.clone(),
                };
                if let Some(old) = kept.replace(new) {
                    let _ = std::fs::remove_dir_all(old.folder);
                }
                return shown(pdf, pages).await;
            }
            Err(why) => said = why,
        }
    }
    Err(format!("{NO_VIEWER}: {said}"))
}

async fn shown(pdf: PathBuf, pages: &str) -> Result<Seen, String> {
    let pages = pages.to_string();
    let seen = tokio::task::spawn_blocking(move || papers(&pdf, &pages));
    let failed = |_| Err("it could not be looked at".to_string());
    seen.await.unwrap_or_else(failed)
}

/// Makes the PDF: its folder and itself, or what the program said last.
async fn convert(
    dir: &Path,
    project: &str,
    path: &str,
    fresh: bool,
    tell: &impl Fn(String),
) -> Result<(PathBuf, PathBuf), String> {
    let name = format!("aureo-eye-{}", uuid::Uuid::new_v4());
    // On a phone the terminal has a folder of its own for such files.
    let (all, here) = match machine::temp() {
        Some(temp) => ("/tmp".to_string(), temp.join(&name)),
        None => {
            let temp = std::env::temp_dir();
            let all = temp.to_string_lossy().replace('\\', "/");
            (all.trim_end_matches('/').to_string(), temp.join(&name))
        }
    };
    let to = format!("{all}/{name}");
    let settings = match fresh {
        true => format!("{to}/own"),
        false => format!("{all}/{SETTINGS}"),
    };
    let order = Order {
        dir,
        line: &line(path, &to, &settings),
        project,
        background: false,
        job: None,
        patience: PATIENCE,
    };
    let ran = shell::run(order, tell, std::future::pending()).await;
    let stem = Path::new(path).file_stem().unwrap_or_default();
    // A name with several dots loses more than its ending with `with_extension`.
    let mut own = here.join(stem).into_os_string();
    own.push(".pdf");
    let pdf = [here.join(stem).with_extension("pdf"), own.into()];
    if let Some(pdf) = pdf.into_iter().find(|p| p.is_file()) {
        return Ok((here, pdf));
    }
    let _ = std::fs::remove_dir_all(&here);
    let said: Vec<&str> = ran.output.trim().lines().rev().take(3).collect();
    Err(said.join(" / "))
}

#[cfg(test)]
mod tests {
    use super::line;

    #[test]
    fn a_file_name_stays_one_word() {
        let line = line("my cv's.docx", "/tmp/a", "/tmp/own");
        assert!(line.ends_with(r"--outdir /tmp/a 'my cv'\''s.docx'"));
    }
}
