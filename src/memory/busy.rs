//! Which model servers are writing a reply now. The quiet look for facts waits for them and
//! gives way at once: many people run their model on a machine that does one thing at a time.

use std::collections::HashMap;
use std::sync::LazyLock;

use tokio::sync::watch;

static BUSY: LazyLock<watch::Sender<HashMap<String, usize>>> =
    LazyLock::new(|| watch::channel(HashMap::new()).0);

/// Stands for one request; dropping it says that the request is over.
pub struct Mark(String);

pub fn mark(server: &str) -> Mark {
    BUSY.send_modify(|all| *all.entry(server.to_string()).or_default() += 1);
    Mark(server.to_string())
}

impl Drop for Mark {
    fn drop(&mut self) {
        BUSY.send_modify(|all| {
            if let Some(n) = all.get_mut(&self.0) {
                *n -= 1;
                if *n == 0 {
                    all.remove(&self.0);
                }
            }
        });
    }
}

/// Returns once the server has nothing to do.
pub async fn idle(server: &str) {
    let _ = BUSY
        .subscribe()
        .wait_for(|all| !all.contains_key(server))
        .await;
}

/// Returns once the server is asked for a reply.
pub async fn taken(server: &str) {
    let _ = BUSY
        .subscribe()
        .wait_for(|all| all.contains_key(server))
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::time::Duration;

    async fn now(what: impl Future<Output = ()>) -> bool {
        tokio::time::timeout(Duration::from_millis(20), what)
            .await
            .is_ok()
    }

    #[tokio::test]
    async fn a_server_is_busy_until_its_last_reply_ends() {
        let at = "http://busy.test";
        assert!(now(idle(at)).await && !now(taken(at)).await);
        let (one, two) = (mark(at), mark(at));
        drop(one);
        assert!(!now(idle(at)).await && now(taken(at)).await);
        assert!(now(idle("http://other.test")).await);
        drop(two);
        assert!(now(idle(at)).await);
    }
}
