//! One running copy for each data folder on the desktop: starting the app again brings the
//! open window to the front instead of opening a second one over the same data.

use std::fs::File;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use tokio::sync::Notify;

const LOCK_FILE: &str = "running.lock";
/// Port and password of the running copy.
const DOOR_FILE: &str = "running.door";
/// How often the second copy looks for the door of one that is just starting.
const TRIES: u32 = 20;
const PAUSE: Duration = Duration::from_millis(100);
const PATIENCE: Duration = Duration::from_secs(1);

/// Held until the process ends, which also releases it after a crash.
static LOCK: OnceLock<File> = OnceLock::new();
/// Rings when another start asks for the window.
static CALLED: Notify = Notify::const_new();

/// `true` when this is the only copy using `dir`. Otherwise the running one is asked to show
/// its window. A folder that cannot be locked never keeps the app from starting.
pub fn claim(dir: &Path) -> bool {
    let Ok(file) = File::create(dir.join(LOCK_FILE)) else {
        return true;
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = LOCK.set(file);
            let _ = open_door(dir);
            true
        }
        Err(std::fs::TryLockError::WouldBlock) => {
            for _ in 0..TRIES {
                if knock(dir).is_some() {
                    break;
                }
                std::thread::sleep(PAUSE);
            }
            false
        }
        Err(std::fs::TryLockError::Error(_)) => true,
    }
}

/// Waits until another start asks for the window.
pub async fn called() {
    CALLED.notified().await;
}

/// Listens on this computer only; a caller must know the password from the data folder.
fn open_door(dir: &Path) -> std::io::Result<()> {
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let word = uuid::Uuid::new_v4().to_string();
    let port = door.local_addr()?.port();
    std::fs::write(dir.join(DOOR_FILE), format!("{port} {word}"))?;
    std::thread::Builder::new()
        .name("one-window".into())
        .spawn(move || {
            for caller in door.incoming().flatten() {
                let _ = caller.set_read_timeout(Some(PATIENCE));
                let mut said = String::new();
                let _ = caller.take(word.len() as u64).read_to_string(&mut said);
                if said == word {
                    CALLED.notify_one();
                }
            }
        })
        .map(|_| ())
}

fn knock(dir: &Path) -> Option<()> {
    let door = std::fs::read_to_string(dir.join(DOOR_FILE)).ok()?;
    let (port, word) = door.split_once(' ')?;
    let at = (Ipv4Addr::LOCALHOST, port.parse().ok()?).into();
    let mut running = TcpStream::connect_timeout(&at, PATIENCE).ok()?;
    running.write_all(word.as_bytes()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_second_start_calls_the_first() {
        let dir = std::env::temp_dir().join(format!("aureo-one-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(claim(&dir));
        assert!(!claim(&dir));
        tokio::time::timeout(Duration::from_secs(5), called())
            .await
            .expect("the first copy is told");
        // The folder stays locked by this process, so only its other file can go.
        let _ = std::fs::remove_file(dir.join(DOOR_FILE));
    }
}
