//! Making a project: its folder and its record.

use std::path::{Path, PathBuf};

use crate::agent::workspace::Workspace;
use crate::config::code_strings as text;
use crate::state::{now_secs, Ctx};
use crate::storage::repos::code::{self, Project, KEY_WORKSPACE};
use crate::storage::repos::settings;

/// A folder name from a project name: no separators or characters file systems refuse.
pub fn folder_name(name: &str) -> String {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    clean.trim_matches(['.', ' ']).chars().take(60).collect()
}

/// Where new projects go once the app may use the phone's storage.
pub const PROJECTS_DIR: &str = "Documents/Aureo-Projects";

/// The folder new projects go into: the phone's own documents, or the app's storage as long as
/// the app may not use them.
pub fn home(ctx: &Ctx) -> PathBuf {
    if cfg!(target_os = "android") && crate::terminal::machine::sees_files() {
        return Path::new("/storage/emulated/0").join(PROJECTS_DIR);
    }
    let data = ctx.platform.data_dir().unwrap_or_default();
    data.join("projects")
}

/// The project for work without a project of its own. It is made when it is first needed.
pub fn workspace(ctx: &Ctx) -> Result<String, String> {
    let (db, me) = (&ctx.db, &ctx.owner_id);
    let kept = settings::get(db, me, KEY_WORKSPACE).ok().flatten();
    if let Some(p) = kept.and_then(|id| code::get(db, me, &id)) {
        if Workspace::open(&p.root).list("").is_ok() {
            return Ok(p.id);
        }
    }
    let id = create(ctx, &home(ctx).to_string_lossy(), text::WORKSPACE, true)?;
    let _ = settings::set(db, me, KEY_WORKSPACE, &id);
    Ok(id)
}

/// Whether this is the project behind `workspace`.
pub fn is_workspace(ctx: &Ctx, id: &str) -> bool {
    let kept = settings::get(&ctx.db, &ctx.owner_id, KEY_WORKSPACE);
    kept.ok().flatten().as_deref() == Some(id)
}

/// Makes the folder (when `new` is set) and records the project.
pub fn create(ctx: &Ctx, base: &str, name: &str, new: bool) -> Result<String, String> {
    let root = if !new {
        base.to_string()
    } else if base.starts_with("content://") {
        Workspace::open(base).mkdir(name)?;
        format!("{base}#{name}")
    } else {
        let full = Path::new(base).join(name);
        std::fs::create_dir_all(&full).map_err(|e| e.to_string())?;
        full.to_string_lossy().into_owned()
    };
    // Proves the folder can be read before it is kept.
    Workspace::open(&root).list("")?;
    // A folder that is already a project opens as that project.
    let known = code::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    if let Some(p) = known.into_iter().find(|p| place(&p.root) == place(&root)) {
        return Ok(p.id);
    }
    let project = Project {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.to_string(),
        root,
        // Works by itself; Undo takes changes back.
        auto: true,
        plan: false,
        session: 0,
        profile_id: None,
        updated_at: now_secs(),
    };
    code::create(&ctx.db, &ctx.owner_id, &project).map_err(|e| e.to_string())?;
    Ok(project.id)
}

/// The folder of a project in words: storage prefixes and link encoding left out.
pub fn place(root: &str) -> String {
    let path = match root.strip_prefix("content://") {
        Some(link) => {
            let (tree, below) = link.split_once('#').unwrap_or((link, ""));
            let tree = tree.rsplit('/').next().unwrap_or_default();
            let tree = tree
                .replace("%3A", ":")
                .replace("%2F", "/")
                .replace("%20", " ");
            let tree = tree.split_once(':').map_or(tree.clone(), |(_, t)| t.into());
            format!("{tree}/{below}")
        }
        None => root.replace('\\', "/"),
    };
    path.trim_start_matches("/storage/emulated/0/")
        .trim_end_matches('/')
        .to_string()
}

/// The same in two parts: what may be cut when there is little room, and the folder itself.
pub fn split_place(root: &str) -> (String, String) {
    let path = place(root);
    match path.rsplit_once('/') {
        Some((before, last)) => (format!("{before}/"), last.to_string()),
        None => (String::new(), path),
    }
}

/// The projects to list. A folder recorded more than once shows once, unless the other
/// record holds a conversation.
pub fn listed(all: Vec<Project>, used: impl Fn(&str) -> bool) -> Vec<Project> {
    let mut out: Vec<Project> = Vec::new();
    let (used, blank): (Vec<_>, Vec<_>) = all.into_iter().partition(|p| used(&p.id));
    out.extend(used);
    for p in blank {
        if !out.iter().any(|o| place(&o.root) == place(&p.root)) {
            out.push(p);
        }
    }
    out.sort_by_key(|p| std::cmp::Reverse(p.updated_at));
    out
}

/// A name no project has yet, for people who do not want to think of one.
pub fn free_name(taken: &[String]) -> String {
    (1..)
        .map(|n| format!("Project {n}"))
        .find(|n| !taken.contains(n))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{folder_name, free_name, listed, place, split_place, Project};

    #[test]
    fn a_folder_is_listed_once_unless_it_holds_work() {
        let link =
            "content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FAureo";
        assert_eq!(place(link), "Documents/Aureo");
        assert_eq!(place(&format!("{link}#Shop")), "Documents/Aureo/Shop");
        assert_eq!(
            place("/storage/emulated/0/Documents/Aureo"),
            "Documents/Aureo"
        );
        let p = |id: &str, root: &str, updated_at| Project {
            id: id.into(),
            name: "Aureo".into(),
            root: root.into(),
            auto: false,
            plan: false,
            session: 0,
            profile_id: None,
            updated_at,
        };
        let all = || {
            vec![
                p("a", link, 3),
                p("b", "/storage/emulated/0/Documents/Aureo", 2),
                p("c", "/x", 1),
            ]
        };
        let ids = |l: Vec<Project>| l.into_iter().map(|p| p.id).collect::<String>();
        assert_eq!(ids(listed(all(), |_| false)), "ac");
        assert_eq!(ids(listed(all(), |id| id == "b")), "bc");
        assert_eq!(ids(listed(all(), |id| id != "c")), "abc");
    }

    #[test]
    fn a_long_path_keeps_its_folder() {
        let parts = |root: &str| split_place(root);
        let two = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            parts("/storage/emulated/0/Documents/Aureo/Shop/"),
            two("Documents/Aureo/", "Shop")
        );
        assert_eq!(parts("C:\\work\\shop"), two("C:/work/", "shop"));
        assert_eq!(parts("/storage/emulated/0/Shop"), two("", "Shop"));
    }

    #[test]
    fn project_names_become_safe_folders() {
        assert_eq!(folder_name("  My Site  "), "My Site");
        assert_eq!(folder_name("a/b\\c:d#e"), "a-b-c-d-e");
        assert_eq!(folder_name(".."), "");
        assert_eq!(free_name(&["Project 1".into()]), "Project 2");
    }
}
