//! Where commands run and how they are started.

pub mod kit;

use std::ffi::OsString;
use std::path::Path;

/// What to start.
#[derive(Debug, Clone, Copy)]
pub enum What<'a> {
    /// An interactive shell.
    Shell,
    /// One command line, for a person watching it.
    Line(&'a str),
    /// One command line without colours or questions, for the coding agent.
    Quiet(&'a str),
}

/// A program with everything it needs.
#[derive(Debug, Clone, Default)]
pub struct Launch {
    pub program: OsString,
    pub args: Vec<OsString>,
    /// Set for the program on top of the app's own surroundings.
    pub env: Vec<(OsString, OsString)>,
    /// Windows only: the rest of the command line, exactly as typed.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub raw: Option<String>,
    /// Folder to start in; `None` when the arguments say it.
    pub dir: Option<OsString>,
}

/// Settings that keep programs from asking, colouring or drawing progress bars.
const QUIET: [(&str, &str); 6] = [
    ("CI", "1"),
    ("NO_COLOR", "1"),
    ("PYTHONIOENCODING", "utf-8"),
    ("PYTHONUNBUFFERED", "1"),
    ("DEBIAN_FRONTEND", "noninteractive"),
    ("GIT_TERMINAL_PROMPT", "0"),
];

/// Whether commands can be run right now.
pub fn ready() -> bool {
    #[cfg(target_os = "android")]
    {
        super::setup::ready()
    }
    #[cfg(not(target_os = "android"))]
    {
        true
    }
}

/// Whether this device can have a terminal at all, set up or not.
pub fn possible() -> bool {
    #[cfg(target_os = "android")]
    {
        phone::place().is_some()
    }
    #[cfg(not(target_os = "android"))]
    {
        true
    }
}

/// Whether a folder lies in the storage that all apps of the phone share.
pub fn in_shared(root: &str) -> bool {
    ["/storage/emulated/", "/sdcard/"]
        .iter()
        .any(|s| root.starts_with(s))
}

/// Whether programs can reach the person's own files.
pub fn sees_files() -> bool {
    #[cfg(target_os = "android")]
    {
        phone::sees_files()
    }
    #[cfg(not(target_os = "android"))]
    {
        true
    }
}

/// Where commands put temporary files, when only they use that folder.
pub fn temp() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "android")]
    {
        phone::place().map(|p| p.root.join("tmp"))
    }
    #[cfg(not(target_os = "android"))]
    {
        None
    }
}

/// Folder new projects and shells start in when no other is chosen.
pub fn home() -> std::path::PathBuf {
    #[cfg(target_os = "android")]
    {
        phone::place()
            .map(|p| p.root.join("root"))
            .unwrap_or_default()
    }
    #[cfg(not(target_os = "android"))]
    {
        directories::UserDirs::new()
            .map(|d| d.home_dir().to_path_buf())
            .unwrap_or_default()
    }
}

/// How `what` is started in `dir`.
pub fn launch(dir: &Path, what: What) -> Result<Launch, String> {
    #[cfg(target_os = "android")]
    {
        phone::launch(dir, what)
    }
    #[cfg(not(target_os = "android"))]
    {
        Ok(computer(dir, what))
    }
}

/// The settings for a command nobody watches.
#[cfg(not(target_os = "android"))]
fn quiet(what: What) -> Vec<(OsString, OsString)> {
    match what {
        What::Quiet(_) => {
            let own = QUIET.iter().map(|(k, v)| (k.into(), v.into()));
            own.chain(modules()).collect()
        }
        _ => Vec::new(),
    }
}

/// Where Python finds the app's own modules besides those the person has set.
#[cfg(not(target_os = "android"))]
fn modules() -> Option<(OsString, OsString)> {
    static PLACE: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    let place = PLACE.get_or_init(|| {
        let dir = crate::platform::current().data_dir().ok()?.join("python");
        kit::write(&dir).ok()?;
        Some(dir)
    });
    let mut all = vec![place.clone()?];
    if let Some(set) = std::env::var_os("PYTHONPATH") {
        all.extend(std::env::split_paths(&set));
    }
    Some(("PYTHONPATH".into(), std::env::join_paths(all).ok()?))
}

#[cfg(all(windows, not(target_os = "android")))]
fn computer(dir: &Path, what: What) -> Launch {
    let (program, args, raw) = match what {
        What::Shell => ("powershell.exe", vec!["-NoLogo".into()], None),
        // As typed: cmd reads quotes its own way. UTF-8 output first.
        What::Line(l) | What::Quiet(l) => (
            "cmd.exe",
            Vec::new(),
            Some(format!("/D /S /C \"chcp 65001>nul & {l}\"")),
        ),
    };
    Launch {
        program: program.into(),
        args,
        raw,
        env: quiet(what),
        dir: Some(dir.into()),
    }
}

#[cfg(all(not(windows), not(target_os = "android")))]
fn computer(dir: &Path, what: What) -> Launch {
    let (program, args) = match what {
        What::Shell => (
            std::env::var_os("SHELL").unwrap_or_else(|| "sh".into()),
            vec!["-l".into()],
        ),
        What::Line(l) | What::Quiet(l) => ("sh".into(), vec!["-c".into(), l.into()]),
    };
    Launch {
        program,
        args,
        env: quiet(what),
        dir: Some(dir.into()),
        ..Launch::default()
    }
}

#[cfg(any(target_os = "android", test))]
pub mod phone {
    //! The Linux of a phone: programs of a normal distribution, started through `proot`,
    //! which makes a private folder look like the whole system.

    use std::path::PathBuf;

    #[cfg(target_os = "android")]
    use std::sync::OnceLock;

    use super::{Launch, OsString, Path, What, QUIET};

    /// System files Android hides, and what programs are told instead.
    pub const STAND_INS: [(&str, &str); 9] = [
        ("loadavg", "0.10 0.12 0.08 1/210 4242\n"),
        ("uptime", "5400.00 21000.00\n"),
        (
            "version",
            "Linux version 6.6.0-aureo (aureo@phone) #1 SMP PREEMPT\n",
        ),
        (
            "vmstat",
            "nr_free_pages 180000\nnr_inactive_anon 0\nnr_active_anon 0\n",
        ),
        ("stat", ""),
        ("sys/kernel/cap_last_cap", "40\n"),
        ("sys/fs/inotify/max_user_watches", "65536\n"),
        ("sys/vm/overcommit_memory", "1\n"),
        ("sys/net/core/somaxconn", "4096\n"),
    ];

    /// The phone's time zone. Its names are unknown to a small Linux, its distance is not.
    fn zone() -> Option<String> {
        let mut c = std::process::Command::new("/system/bin/date");
        zone_line(&String::from_utf8_lossy(
            &c.arg("+%z").output().ok()?.stdout,
        ))
    }

    /// `+0530` as programs read it, where the sign means the way back.
    fn zone_line(from: &str) -> Option<String> {
        let z = from.trim();
        let (sign, rest) = z.split_at_checked(1)?;
        let back = [("+", "-"), ("-", "+")].iter().find(|(s, _)| *s == sign)?.1;
        let whole = rest.len() == 4 && rest.bytes().all(|b| b.is_ascii_digit());
        whole.then(|| format!("TZ=<{z}>{back}{}:{}", &rest[..2], &rest[2..]))
    }

    /// Where the parts of the phone's Linux are.
    #[derive(Debug, Clone)]
    pub struct Place {
        /// The folder that looks like `/`.
        pub root: PathBuf,
        /// Where Android unpacked the starter.
        pub libs: PathBuf,
        /// For the starter's own short-lived files.
        pub cache: PathBuf,
        /// Root of the phone's shared storage.
        pub shared: PathBuf,
    }

    impl Place {
        pub fn stand_ins(&self) -> PathBuf {
            self.root.join(".aureo/proc")
        }
    }

    #[cfg(target_os = "android")]
    pub fn place() -> Option<&'static Place> {
        static PLACE: OnceLock<Option<Place>> = OnceLock::new();
        PLACE
            .get_or_init(|| {
                let (files, libs) = crate::platform::app_folders()?;
                // The real path: links to it confuse the starter's own bookkeeping.
                let files = files.canonicalize().ok()?;
                let home = files.parent()?.to_path_buf();
                let root = home.join("no_backup/linux");
                Some(Place {
                    root,
                    cache: home.join("cache"),
                    libs,
                    shared: "/storage/emulated/0".into(),
                })
            })
            .as_ref()
    }

    /// The path of `dir` as programs inside see it.
    pub fn inside(place: &Place, dir: &Path) -> PathBuf {
        match dir.strip_prefix(&place.root) {
            Ok(rest) => Path::new("/").join(rest),
            Err(_) => dir.to_path_buf(),
        }
    }

    /// Everything the starter is given. `hidden` lists the system files that need a stand-in.
    pub fn plan(place: &Place, dir: &Path, what: What, hidden: &[&str], shared: bool) -> Launch {
        let cwd = inside(place, dir);
        let mut args: Vec<OsString> = [
            "-v",
            "-1",
            "--kill-on-exit",
            "--link2symlink",
            "--sysvipc",
            "-L",
            "-0",
        ]
        .map(Into::into)
        .into();
        let mut two = |flag: &str, value: OsString| args.extend([flag.into(), value]);
        two("-r", place.root.clone().into());
        two("-w", cwd.clone().into());
        for shown in ["/dev", "/proc", "/sys"] {
            two("-b", shown.into());
        }
        let bind = |from: &Path, to: &str| -> OsString {
            let mut b = from.as_os_str().to_owned();
            b.push(":");
            b.push(to);
            b
        };
        two("-b", bind(&place.root.join("tmp"), "/dev/shm"));
        for name in hidden {
            let from = place.stand_ins().join(name.replace('/', "_"));
            two("-b", bind(&from, &format!("/proc/{name}")));
        }
        if shared {
            two("-b", place.shared.clone().into());
            two("-b", bind(&place.shared, "/sdcard"));
        }
        if !shared && cwd.starts_with(&place.shared) {
            // Only the project itself, by both of its names.
            two("-b", dir.into());
            if let Ok(rest) = dir.strip_prefix(&place.shared) {
                two("-b", bind(dir, &format!("/sdcard/{}", rest.display())));
            }
        } else if !cwd.starts_with(&place.shared) && cwd == dir {
            // A folder outside of Linux and of shared storage keeps its own path.
            two("-b", dir.into());
        }
        // The whole project, for programs that work in a copy of it.
        let project = format!("AUREO_PROJECT={}", cwd.display());
        let mut words = vec![
            "/usr/bin/env",
            "-i",
            project.as_str(),
            "HOME=/root",
            "USER=root",
            "LOGNAME=root",
            "SHELL=/bin/bash",
            "LANG=C.UTF-8",
            "TMPDIR=/tmp",
            "BROWSER=xdg-open",
            // The second holds the modules under their old names, for scripts of that time.
            "PYTHONPATH=/usr/local/lib/aureo/py",
            // Without a limit .NET asks for more address space than an app is given.
            "DOTNET_GCHeapHardLimit=1C0000000",
            "DOTNET_CLI_TELEMETRY_OPTOUT=1",
            "DOTNET_NOLOGO=1",
            "ANDROID_HOME=/opt/android",
            "PATH=/usr/local/lib/aureo/bin:/root/.local/bin:/root/.cargo/bin:/usr/local/go/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        ];
        args.extend(words.drain(..).map(OsString::from));
        args.extend(zone().map(OsString::from));
        match what {
            What::Shell => {
                args.extend(
                    [
                        "TERM=xterm-256color",
                        "COLORTERM=truecolor",
                        "/bin/bash",
                        "-l",
                    ]
                    .map(Into::into),
                );
            }
            What::Line(l) => {
                args.extend(
                    [
                        "TERM=xterm-256color",
                        "COLORTERM=truecolor",
                        "/bin/bash",
                        "-c",
                        l,
                    ]
                    .map(Into::into),
                );
            }
            What::Quiet(l) => {
                args.extend(QUIET.iter().map(|(k, v)| format!("{k}={v}").into()));
                args.extend(["TERM=dumb", "/bin/bash", "-c", l].map(Into::into));
            }
        }
        let lib = |name: &str| OsString::from(place.libs.join(name));
        Launch {
            program: lib("libproot.so"),
            args,
            env: vec![
                ("LD_LIBRARY_PATH".into(), place.libs.clone().into()),
                ("PROOT_LOADER".into(), lib("libproot-loader.so")),
                ("PROOT_LOADER_32".into(), lib("libproot-loader32.so")),
                ("PROOT_TMP_DIR".into(), place.cache.clone().into()),
                ("PROOT_L2S_DIR".into(), place.root.join(".l2s").into()),
            ],
            raw: None,
            dir: Some("/".into()),
        }
    }

    /// Whether the phone's shared storage can be used. Android shows its list also to apps that may
    /// not touch the files in it, so the permission itself is asked for.
    #[cfg(target_os = "android")]
    pub fn sees_files() -> bool {
        use crate::pilot::hands::{Hands as _, Phone};
        let told = Phone.call("may_files", serde_json::json!({}));
        if told.is_ok_and(|v| v["on"] == false) {
            return false;
        }
        place().is_some_and(|p| std::fs::read_dir(&p.shared).is_ok())
    }

    #[cfg(target_os = "android")]
    pub fn launch(dir: &Path, what: What) -> Result<Launch, String> {
        use std::io::Read;
        let place = place().ok_or("The terminal does not work on this phone.")?;
        if !super::ready() {
            return Err("The terminal is not set up yet. Open More, then Terminal.".into());
        }
        if !dir.is_dir() {
            return Err(format!("The folder {} is gone.", dir.display()));
        }
        crate::terminal::setup::refresh();
        // A readable file is left alone; which ones are hidden differs between phones.
        let hidden: Vec<&str> = STAND_INS
            .iter()
            .map(|(name, _)| *name)
            .filter(|name| {
                let mut byte = [0u8; 1];
                std::fs::File::open(format!("/proc/{name}"))
                    .and_then(|mut f| f.read(&mut byte))
                    .is_err()
            })
            .collect();
        // Ubuntu only knows `python3`; everybody, models included, types `python`.
        let python = place.root.join("usr/local/bin/python");
        if place.root.join("usr/bin/python3").exists() && python.symlink_metadata().is_err() {
            let _ = std::os::unix::fs::symlink("/usr/bin/python3", python);
        }
        // A command of a model sees the files of the phone only when it names them, and those are
        // asked about. The person's own terminal sees them always.
        let named = match what {
            What::Quiet(line) => {
                crate::agent::engine::wipe::leaves(line, &dir.to_string_lossy())
                    || !dir.starts_with(&place.shared) && !dir.starts_with(&place.root)
            }
            _ => true,
        };
        Ok(plan(place, dir, what, &hidden, sees_files() && named))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn place() -> Place {
            Place {
                root: "/data/data/a/linux".into(),
                libs: "/lib".into(),
                cache: "/cache".into(),
                shared: "/storage/emulated/0".into(),
            }
        }

        fn words(l: &Launch) -> Vec<String> {
            l.args
                .iter()
                .map(|a| a.to_string_lossy().replace('\\', "/"))
                .collect()
        }

        #[test]
        fn the_time_zone_is_told_the_other_way_round() {
            assert_eq!(zone_line("+0530\n").as_deref(), Some("TZ=<+0530>-05:30"));
            assert_eq!(zone_line("-0800").as_deref(), Some("TZ=<-0800>+08:00"));
            assert!(zone_line("").is_none() && zone_line("UTC").is_none());
        }

        #[test]
        fn a_folder_inside_linux_gets_its_inner_path() {
            let p = place();
            let dir = p.root.join("root/projects/site");
            let l = plan(&p, &dir, What::Quiet("npm test"), &["stat"], false);
            let w = words(&l);
            let at = w.iter().position(|a| a == "-w").expect("-w");
            assert_eq!(w[at + 1], "/root/projects/site");
            assert!(
                w.contains(&"CI=1".to_string()) && w.ends_with(&["-c".into(), "npm test".into()])
            );
            assert!(w.iter().any(|a| a.ends_with("stat:/proc/stat")));
            assert!(!w.iter().any(|a| a.contains("/sdcard")));
        }

        #[test]
        fn a_command_sees_only_its_project() {
            let p = place();
            let dir = Path::new("/storage/emulated/0/Code/app");
            let w = words(&plan(&p, dir, What::Quiet("ls"), &[], false));
            assert!(w.contains(&"/storage/emulated/0/Code/app".to_string()));
            assert!(w.contains(&"/storage/emulated/0/Code/app:/sdcard/Code/app".to_string()));
            assert!(!w.contains(&"/storage/emulated/0".to_string()));
        }

        #[test]
        fn shared_storage_keeps_its_path() {
            let p = place();
            let dir = Path::new("/storage/emulated/0/Code/app");
            let w = words(&plan(&p, dir, What::Shell, &[], true));
            let at = w.iter().position(|a| a == "-w").expect("-w");
            assert_eq!(w[at + 1], "/storage/emulated/0/Code/app");
            assert!(w.contains(&"/storage/emulated/0:/sdcard".to_string()));
            assert!(!w.contains(&"/storage/emulated/0/Code/app:".to_string()));
        }
    }
}

/// Lets Windows end the program, and all it starts, when the app is gone, however it
/// ended. Elsewhere the starter of the phone's Linux and the process group see to that.
#[cfg(windows)]
pub fn tie(child: &tokio::process::Child) {
    use std::sync::OnceLock;
    static JOB: OnceLock<Option<win32job::Job>> = OnceLock::new();
    let job = JOB.get_or_init(|| {
        let mut limits = win32job::ExtendedLimitInfo::new();
        limits.limit_kill_on_job_close();
        win32job::Job::create_with_limit_info(&limits).ok()
    });
    if let (Some(job), Some(handle)) = (job, child.raw_handle()) {
        let _ = job.assign_process(handle as isize);
    }
}
