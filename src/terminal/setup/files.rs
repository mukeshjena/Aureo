//! Files that make a fresh system work inside an app.

use std::io::Read;
use std::path::{Component, Path};

/// Which free font stands in for which font of Office.
const OFFICE_FONTS: &str = include_str!("../../../assets/kit/office-fonts.conf");
/// Lines for apt: no second user (there is none), no translations, no extras.
const APT: &str = "APT::Sandbox::User \"root\";\nAcquire::Languages \"none\";\n\
APT::Install-Recommends \"false\";\nAPT::Get::Assume-Yes \"true\";\nDpkg::Use-Pty \"0\";\n\
DPkg::Lock::Timeout \"900\";\n";
/// Phones write slowly when every file is forced to storage one by one.
const DPKG: &str = "force-unsafe-io\nforce-confold\n";
const PIP: &str = "[global]\nbreak-system-packages = true\nroot-user-action = ignore\n\
disable-pip-version-check = true\n";
/// Read by every new shell.
const PROFILE: &str = r#"export PS1='\[\e[1;36m\]aureo\[\e[0m\] \[\e[1;32m\]\w\[\e[0m\] \$ '
export PROMPT_DIRTRIM=1 EDITOR=nano PIP_ROOT_USER_ACTION=ignore npm_config_update_notifier=false npm_config_fund=false
alias ls='ls --color=auto' ll='ls -alF' la='ls -A' grep='grep --color=auto'
command_not_found_handle() {
  echo "$1: not found" >&2
  local n; n=$(aureo which "$1" 2>/dev/null)
  [ -n "$n" ] && echo "Add it with: aureo add $n" >&2
  return 127
}
"#;
/// Shown when a terminal opens.
const HELLO: &str =
    "\u{1b}[1mAureo Terminal\u{1b}[0m  \u{1b}[2mType aureo to add languages and tools\u{1b}[0m\n";
/// Sign-ins are kept until they are removed, and folders in shared storage count as one's own.
const GIT: &str =
    "[credential]\n\thelper = store\n[safe]\n\tdirectory = *\n[init]\n\tdefaultBranch = main\n";
/// There is one user here, who may do everything; install guides write `sudo` all the same.
const SUDO: &str = r#"#!/bin/bash
while [ $# -gt 0 ]; do
  case "$1" in
    -u|-g|-h|-p|-C|-T|-U) shift 2 ;;
    -*) shift ;;
    *=*) export "$1"; shift ;;
    *) break ;;
  esac
done
[ $# -eq 0 ] && exec bash
exec "$@"
"#;
/// The app is asked to open an address through the terminal it is printed to.
const OPEN: &str = r#"#!/bin/bash
case "$1" in
  http://*|https://*) ;;
  *) echo "Cannot open $1 here." >&2; exit 1 ;;
esac
{ printf '\033]777;open;%s\007' "$1" > /dev/tty; } 2>/dev/null || echo "Open this address: $1"
"#;

/// A page without any style of its own is written for the app's layouts; the plain program
/// would print it bare, with its pictures larger than the paper.
const PRINT: &str = r#"#!/bin/bash
if [ $# -eq 2 ] && [ -f "$1" ] && grep -qi '<body' "$1" && ! grep -qiE '<style|stylesheet|style=' "$1"; then
  echo "This page has no style of its own, so it is made with python3 -m aureodoc."
  exec python3 -m aureodoc "$1" "$2"
fi
[ -x /usr/bin/weasyprint ] && exec /usr/bin/weasyprint "$@"
python3 -c 'import weasyprint' 2>/dev/null && exec python3 -m weasyprint "$@"
echo "weasyprint: not found" >&2
echo "Add it with: aureo add pdf" >&2
exit 127
"#;

/// Unpacks a `.tar.gz` into `to`, telling how many bytes were written so far.
/// Links between files become copies, which phones do not allow otherwise.
pub fn unpack(from: impl Read, to: &Path, mut tell: impl FnMut(u64)) -> std::io::Result<()> {
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(from));
    tar.set_preserve_permissions(true);
    tar.set_overwrite(true);
    let mut written = 0;
    for entry in tar.entries()? {
        let mut e = entry?;
        let kind = e.header().entry_type();
        let path = e.path()?.into_owned();
        if path.components().any(|c| c == Component::ParentDir) {
            continue;
        }
        if kind.is_hard_link() {
            let Some(first) = e.link_name()? else {
                continue;
            };
            let (first, copy) = (to.join(&first), to.join(&path));
            if let Some(dir) = copy.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::copy(first, copy)?;
        } else if kind.is_file() || kind.is_dir() || kind.is_symlink() {
            e.unpack_in(to)?;
        }
        written += e.size();
        tell(written);
    }
    Ok(())
}

/// Folders that are made anew by themselves or belong to the running phone.
const LEFT_OUT: [&str; 6] = [
    "proc",
    "sys",
    "dev",
    "tmp",
    "var/cache/apt/archives",
    "root/.cache",
];

/// Packs the system in `root` into `into`, telling how many bytes were read so far. Links stay
/// links; what cannot be read is left out.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn pack(
    root: &Path,
    into: impl std::io::Write,
    mut tell: impl FnMut(u64),
) -> std::io::Result<()> {
    let pack = flate2::write::GzEncoder::new(into, flate2::Compression::fast());
    let mut tar = tar::Builder::new(pack);
    tar.follow_symlinks(false);
    let (mut waiting, mut read) = (vec![root.to_path_buf()], 0u64);
    while let Some(dir) = waiting.pop() {
        let Ok(list) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in list.flatten() {
            let path = e.path();
            let (Ok(name), Ok(meta)) = (path.strip_prefix(root), path.symlink_metadata()) else {
                continue;
            };
            let kind = meta.file_type();
            if kind.is_dir() {
                tar.append_dir(name, &path)?;
                if !LEFT_OUT.iter().any(|l| name == Path::new(l)) {
                    waiting.push(path);
                }
            } else if kind.is_symlink() || kind.is_file() {
                // A file nobody may read is no reason to stop, one that breaks off is.
                if kind.is_file() && std::fs::File::open(&path).is_err() {
                    continue;
                }
                tar.append_path_with_name(&path, name)?;
                read += meta.len();
                tell(read);
            }
        }
    }
    tar.into_inner()?.finish()?.flush()
}

/// Marks a file as a program.
fn runs(root: &Path, name: &str) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(root.join(name), std::fs::Permissions::from_mode(0o755))?;
    }
    let _ = (root, name);
    Ok(())
}

/// Everything of the app's own in the system. Written again whenever the app brings a new
/// version of it, so systems set up earlier get it too.
pub fn extras(root: &Path) -> std::io::Result<()> {
    use super::{scripts, tools};
    use crate::terminal::machine::kit::KIT;
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut all: Vec<(String, Vec<u8>, bool)> = vec![
        ("etc/profile.d/aureo.sh".into(), PROFILE.into(), false),
        ("etc/motd".into(), HELLO.into(), false),
        ("etc/hostname".into(), "aureo\n".into(), false),
        ("etc/gitconfig".into(), GIT.into(), false),
        ("usr/local/bin/aureo".into(), tools::COMMAND.into(), true),
        ("usr/local/bin/sudo".into(), SUDO.into(), true),
        ("usr/local/bin/xdg-open".into(), OPEN.into(), true),
        ("usr/local/bin/weasyprint".into(), PRINT.into(), true),
        ("usr/local/lib/aureo/lib".into(), tools::LIB.into(), false),
        (
            "usr/local/lib/aureo/work".into(),
            scripts::WORK.into(),
            true,
        ),
        (
            "usr/local/lib/aureo/shims".into(),
            scripts::SHIMS.into(),
            true,
        ),
        (
            "usr/local/bin/android-new".into(),
            scripts::ANDROID_NEW.into(),
            true,
        ),
        ("etc/apt/apt.conf.d/99aureo".into(), APT.into(), false),
        (
            "etc/fonts/conf.d/29-aureo-office.conf".into(),
            OFFICE_FONTS.into(),
            false,
        ),
    ];
    for (name, bytes) in KIT {
        all.push((
            format!("usr/local/lib/aureo/py/{name}"),
            bytes.to_vec(),
            false,
        ));
    }
    for t in &tools::ALL {
        let name = format!("usr/local/share/aureo/{}", t.id);
        all.push((name, tools::recipe(t).into(), false));
    }
    let mut h = DefaultHasher::new();
    all.hash(&mut h);
    let (mark, now) = (root.join(".aureo/extras"), h.finish().to_string());
    if std::fs::read_to_string(&mark).is_ok_and(|was| was == now) {
        return Ok(());
    }
    let _ = std::fs::remove_dir_all(root.join("usr/local/share/aureo"));
    for (name, bytes, program) in &all {
        put(root, name, bytes)?;
        if *program {
            runs(root, name)?;
        }
    }
    shims(root)?;
    // Only the name people see; programs go by the other lines.
    let about = root.join("usr/lib/os-release");
    if let Ok(text) = std::fs::read_to_string(&about) {
        let lines: Vec<&str> = text
            .lines()
            .map(|l| match l.starts_with("PRETTY_NAME=") {
                true => "PRETTY_NAME=\"Aureo Terminal\"",
                false => l,
            })
            .collect();
        std::fs::write(about, lines.join("\n") + "\n")?;
    }
    put(root, ".aureo/extras", &now)
}

/// What `shims.sh` does, for programs that were there before the app brought it.
fn shims(root: &Path) -> std::io::Result<()> {
    let line = super::scripts::SHIMS.lines();
    let names = line.filter_map(|l| l.strip_prefix("NAMES=")).next();
    for name in names
        .unwrap_or_default()
        .trim_matches('"')
        .split_whitespace()
    {
        let there = ["root/.cargo/bin", "usr/local/bin", "usr/bin"]
            .iter()
            .any(|d| root.join(d).join(name).symlink_metadata().is_ok());
        if there {
            let file = format!("usr/local/lib/aureo/bin/{name}");
            let text = format!("#!/bin/bash\nexec /usr/local/lib/aureo/work {name} \"$@\"\n");
            put(root, &file, text)?;
            runs(root, &file)?;
        }
    }
    Ok(())
}

fn put(root: &Path, name: &str, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    let file = root.join(name);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Replaced, not written through: some of these are links to places that do not exist.
    let _ = std::fs::remove_file(&file);
    std::fs::write(file, bytes)
}

/// What `/proc/stat` says with `cores` processors.
pub fn cpu_lines(cores: usize) -> String {
    let one = "4000 0 2000 90000 100 0 0 0 0 0";
    let mut s = format!("cpu  {one}\n");
    (0..cores).for_each(|n| s.push_str(&format!("cpu{n} {one}\n")));
    s.push_str(
        "intr 0\nctxt 0\nbtime 1700000000\nprocesses 4242\nprocs_running 1\nprocs_blocked 0\n",
    );
    s
}

/// Settings a fresh system needs to work inside an app. `groups` are the app's own group
/// numbers, which get names so that shells do not complain.
pub fn configure(root: &Path, groups: &[u32], cores: usize) -> std::io::Result<()> {
    use crate::terminal::machine::phone::STAND_INS;
    for dir in [".l2s", "tmp", "root/projects"] {
        std::fs::create_dir_all(root.join(dir))?;
    }
    put(
        root,
        "etc/resolv.conf",
        "nameserver 1.1.1.1\nnameserver 8.8.8.8\n",
    )?;
    put(root, "etc/hosts", "127.0.0.1 localhost\n::1 localhost\n")?;
    put(root, "etc/dpkg/dpkg.cfg.d/aureo", DPKG)?;
    put(root, "etc/pip.conf", PIP)?;
    extras(root)?;
    for (name, text) in STAND_INS {
        let text = match name {
            "stat" => cpu_lines(cores),
            _ => text.to_string(),
        };
        put(
            root,
            &format!(".aureo/proc/{}", name.replace('/', "_")),
            &text,
        )?;
    }
    let list = root.join("etc/group");
    let mut known = std::fs::read_to_string(&list).unwrap_or_default();
    for g in groups {
        if !known
            .lines()
            .any(|l| l.split(':').nth(2) == Some(&g.to_string()))
        {
            known.push_str(&format!("android{g}:x:{g}:\n"));
        }
    }
    std::fs::write(list, known)?;
    // The shell reads this for every new terminal; the profile only for the first.
    let rc = root.join("root/.bashrc");
    let mut own = std::fs::read_to_string(&rc).unwrap_or_default();
    if !own.contains("aureo.sh") {
        own.push_str("\n. /etc/profile.d/aureo.sh\n");
        std::fs::write(rc, own)?;
    }
    greet(root)
}

/// The line a login shell prints is the app's own, not the system's long greeting.
pub fn greet(root: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_dir_all(root.join("etc/update-motd.d"));
    let login = root.join("root/.bash_login");
    // Written by the app before: it also greeted scripts, whose output nobody wants a line in.
    let was = std::fs::read_to_string(&login);
    if was.is_err() || was.is_ok_and(|w| w == "cat /etc/motd\n. ~/.bashrc\n") {
        std::fs::write(login, "[[ $- != *i* ]] || cat /etc/motd\n. ~/.bashrc\n")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packed() -> Vec<u8> {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut b = tar::Builder::new(gz);
        let mut h = tar::Header::new_gnu();
        h.set_size(5);
        h.set_mode(0o755);
        b.append_data(&mut h, "usr/bin/perl", &b"hello"[..])
            .expect("file");
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(tar::EntryType::Link);
        h.set_size(0);
        b.append_link(&mut h, "usr/bin/perl5", "usr/bin/perl")
            .expect("link");
        b.into_inner().expect("tar").finish().expect("gz")
    }

    #[test]
    fn linked_files_are_copied_and_settings_written() {
        let dir = std::env::temp_dir().join(format!("aureo-linux-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        let mut told = 0;
        unpack(&packed()[..], &dir, |n| told = n).expect("unpack");
        assert_eq!(told, 5);
        let copy = std::fs::read_to_string(dir.join("usr/bin/perl5")).expect("copy");
        assert_eq!(copy, "hello");
        std::fs::create_dir_all(dir.join("etc")).expect("etc");
        std::fs::write(dir.join("etc/group"), "root:x:0:\n").expect("group");
        // A copy of a system can be unpacked again, with its links and without what is only running.
        std::fs::create_dir_all(dir.join("proc")).expect("proc");
        std::fs::write(dir.join("proc/x"), "1").expect("proc");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("perl", dir.join("usr/bin/p")).expect("link");
            let mut whole = Vec::new();
            pack(&dir, &mut whole, |_| {}).expect("pack");
            let again = dir.with_extension("again");
            std::fs::create_dir_all(&again).expect("dir");
            unpack(&whole[..], &again, |_| {}).expect("again");
            let to = std::fs::read_link(again.join("usr/bin/p")).expect("link");
            assert_eq!(to, Path::new("perl"));
            assert!(again.join("proc").is_dir() && !again.join("proc/x").exists());
            assert!(again.join("usr/bin/perl").is_file());
            std::fs::remove_dir_all(again).ok();
        }
        configure(&dir, &[0, 3003], 2).expect("configure");
        configure(&dir, &[0, 3003], 2).expect("twice");
        let groups = std::fs::read_to_string(dir.join("etc/group")).expect("group");
        assert_eq!(groups, "root:x:0:\nandroid3003:x:3003:\n");
        let rc = std::fs::read_to_string(dir.join("root/.bashrc")).expect("rc");
        assert_eq!(rc.matches("aureo.sh").count(), 1);
        let node = std::fs::read_to_string(dir.join("usr/local/share/aureo/node")).expect("node");
        assert!(node.contains("add()") && dir.join("usr/local/bin/aureo").is_file());
        for name in ["aureosheet.py", "aureodoc.py", "fonts/AureoSans-600.ttf"] {
            assert!(dir.join("usr/local/lib/aureo/py").join(name).is_file());
        }
        let print = std::fs::read_to_string(dir.join("usr/local/bin/weasyprint")).expect("print");
        assert!(print.contains("-m aureodoc") && print.contains("/usr/bin/weasyprint"));
        assert!(cpu_lines(2).contains("cpu1 ") && !cpu_lines(2).contains("cpu2"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn damaged_downloads_are_refused() {
        let dir = std::env::temp_dir().join(format!("aureo-linux-{}", uuid::Uuid::new_v4()));
        let half = packed();
        assert!(unpack(&half[..half.len() / 2], &dir, |_| {}).is_err());
        std::fs::remove_dir_all(dir).ok();
    }
}
