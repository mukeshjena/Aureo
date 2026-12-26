//! An Android app that was just built, on this very phone: installed, opened and looked at.

use std::path::Path;
use std::time::Duration;

use serde_json::{json, Value};

use super::Seen;
use crate::config::care_strings as text;

/// How long the person may take to confirm it.
const CONFIRM: Duration = Duration::from_secs(180);

fn ask(op: &str, d: &Value) -> Result<Value, String> {
    let said = crate::platform::pilot(op, &d.to_string()).map_err(|e| e.to_string())?;
    Ok(serde_json::from_str(&said).unwrap_or_default())
}

/// What the first screen says about how it went.
fn facts(pkg: &str, v: &Value) -> (String, Vec<String>) {
    let shown = v["shown"].as_str().unwrap_or_default();
    let words = v["words"].as_str().unwrap_or_default().trim();
    let mut out = format!("The app {pkg} was installed on this phone and opened.");
    let mut faults = Vec::new();
    let low = words.to_lowercase();
    let stopped = ["keeps stopping", "has stopped", "isn't responding"];
    if stopped.iter().any(|w| low.contains(w)) || (!shown.is_empty() && shown != pkg) {
        faults.push(format!(
            "{pkg} does not stay open: it closed or crashed right after its start"
        ));
        out.push_str(" It did not stay open; what the picture shows is another screen.");
    }
    if !words.is_empty() {
        out.push_str(&format!("\nWords on the screen:\n{words}"));
    }
    (out, faults)
}

pub async fn look(file: &Path, tell: impl Fn(String)) -> Result<Seen, String> {
    if !cfg!(target_os = "android") {
        return Err("an app can be tried only on a phone".into());
    }
    let path = file.to_string_lossy().into_owned();
    let on = |op: &'static str, d: Value| async move {
        let done = tokio::task::spawn_blocking(move || ask(op, &d)).await;
        done.map_err(|e| e.to_string())?
    };
    tell(text::CONFIRM_INSTALL.to_string());
    let v = on("try_install", json!({ "path": path })).await?;
    let pkg = v["package"].as_str().unwrap_or_default().to_string();
    let before = v["before"].as_i64().unwrap_or_default();
    let begun = tokio::time::Instant::now();
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let now = on("try_state", json!({ "package": pkg })).await?;
        if now["at"].as_i64().unwrap_or_default() > before {
            break;
        }
        if begun.elapsed() > CONFIRM {
            return Err("the person did not confirm the installation, or Android refused it (an app with the \
same name but another signature has to be removed first). Go on without this look and say so".into());
        }
    }
    tell(text::OPENING_APP.to_string());
    let v = on("try_open", json!({ "package": pkg })).await;
    let _ = on("app", json!({ "go": "" })).await;
    let v = v.map_err(|e| {
        format!("the app is installed, but its screen could not be looked at: {e}. That needs Flora's screen access")
    })?;
    let (facts, faults) = facts(&pkg, &v);
    let picture = v["image"].as_str().ok_or("there is no picture")?;
    Ok(Seen {
        pictures: vec![picture.to_string()],
        facts,
        faults,
        ..Seen::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_a_fault() {
        let good = json!({"shown": "a.b", "words": "Hello"});
        assert!(facts("a.b", &good).1.is_empty() && facts("a.b", &good).0.ends_with("Hello"));
        let gone = json!({"shown": "com.launcher", "words": ""});
        assert_eq!(facts("a.b", &gone).1.len(), 1);
        let said = json!({"shown": "a.b", "words": "My App keeps stopping"});
        assert_eq!(facts("a.b", &said).1.len(), 1);
    }
}
