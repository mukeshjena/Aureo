//! Programs without a screen, whose input and output the app holds.

use std::path::Path;
use std::process::Stdio;

use tokio::process::Command;

use super::machine::{launch, What};

/// The app's own settings and keys are no business of the programs run in it.
pub fn private(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy();
    name.starts_with("AUREO_")
}

/// `line` ready to be started in `dir`, its output held by the app. Input is up to the caller.
pub fn piped(dir: &Path, line: &str) -> Result<Command, String> {
    let plan = launch(dir, What::Quiet(line))?;
    let mut c = Command::new(&plan.program);
    c.args(&plan.args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        const NO_WINDOW: u32 = 0x0800_0000;
        if let Some(raw) = &plan.raw {
            c.raw_arg(raw);
        }
        c.creation_flags(NO_WINDOW);
    }
    #[cfg(not(windows))]
    c.process_group(0);
    if let Some(d) = &plan.dir {
        c.current_dir(d);
    }
    c.envs(plan.env.iter().map(|(k, v)| (k, v)));
    for (name, _) in std::env::vars_os().filter(|(n, _)| private(n)) {
        c.env_remove(name);
    }
    Ok(c)
}
