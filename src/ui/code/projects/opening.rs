//! Getting to a folder: the phone's permission, the system's picker, and the app's own list.

use std::path::PathBuf;

use dioxus::prelude::*;

use super::create::{create, home, PROJECTS_DIR};
use crate::config::code_strings as text;
use crate::platform::FilesAccess;
use crate::state::session::Nav;
use crate::state::Ctx;

/// Hands the folder chosen in the system picker to the app.
const FOLDER_JS: &str = "
window.aureoFolder = (uri, name) => dioxus.send([uri, name]);
window.aureoFilesAllowed = () => dioxus.send(['', '']);
await new Promise(() => {});";

/// What was asked for while the phone asks for permission.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Folder,
    Clone,
    /// Only the permission.
    Access,
}

/// The ways to open a folder, and what of them is on screen.
#[derive(Clone, Copy, PartialEq)]
pub struct Opening {
    pub error: Signal<Option<String>>,
    /// The folder list is shown while this is set.
    pub browse: Signal<Option<PathBuf>>,
    pub storage: Signal<PathBuf>,
    /// The popup for a repository is open while this is set: where its copy goes.
    pub cloning: Signal<Option<PathBuf>>,
    /// Raised when the permission was given.
    pub allowed: Signal<u32>,
    /// Opens the folder at an address, under a name.
    pub open: Callback<(String, String)>,
    pub choose: Callback<Wish>,
}

pub fn use_opening(ctx: &Ctx, page: Nav) -> Opening {
    let mut page = page;
    let mut error = use_signal(|| None::<String>);
    let mut browse = use_signal(|| None::<PathBuf>);
    let mut storage = use_signal(PathBuf::new);
    let mut cloning = use_signal(|| None::<PathBuf>);
    let mut allowed = use_signal(|| 0u32);
    let mut waiting = use_signal(|| None::<Wish>);
    let open = use_callback({
        let ctx = ctx.clone();
        move |(base, label): (String, String)| match create(&ctx, &base, &label, false) {
            Ok(id) => page.project.set(Some(id)),
            Err(_) => error.set(Some(text::FOLDER_FAILED.into())),
        }
    });
    let granted = use_callback({
        let ctx = ctx.clone();
        move |(root, wish): (String, Wish)| {
            allowed += 1;
            let root = PathBuf::from(root);
            let own = root.join(PROJECTS_DIR);
            match wish {
                Wish::Access => {}
                Wish::Clone => cloning.set(Some(home(&ctx))),
                Wish::Folder => {
                    let start = if own.is_dir() { own } else { root.clone() };
                    storage.set(root);
                    browse.set(Some(start));
                }
            }
        }
    });
    use_hook(|| {
        spawn(async move {
            let mut ev = document::eval(FOLDER_JS);
            while let Ok((uri, label)) = ev.recv::<(String, String)>().await {
                if !uri.is_empty() {
                    open.call((uri, label));
                } else if let Some(wish) = waiting.take() {
                    if let FilesAccess::Granted(root) = crate::platform::files_access() {
                        granted.call((root, wish));
                    }
                }
            }
        });
    });
    let ctx = ctx.clone();
    let choose = use_callback(move |wish: Wish| {
        error.set(None);
        match crate::platform::files_access() {
            FilesAccess::Granted(root) => return granted.call((root, wish)),
            FilesAccess::Asked => return waiting.set(Some(wish)),
            FilesAccess::Unavailable => {}
        }
        match wish {
            Wish::Clone => cloning.set(Some(home(&ctx))),
            Wish::Folder => {
                if !crate::platform::pick_folder() {
                    // Without a system picker the app's own list starts at the person's folder.
                    let own = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
                    let own = own.map(PathBuf::from).filter(|p| p.is_dir());
                    let start = own.unwrap_or_else(|| home(&ctx));
                    let top = start.ancestors().last().map(PathBuf::from);
                    storage.set(top.unwrap_or_default());
                    browse.set(Some(start));
                }
            }
            Wish::Access => {}
        }
    });
    Opening {
        error,
        browse,
        storage,
        cloning,
        allowed,
        open,
        choose,
    }
}
