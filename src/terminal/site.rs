//! Hands out the files of a project on this device, so its pages open in the real browser.
//!
//! Any app on the device can knock, so an address only works with the key the app made for it.
//! The browser keeps the key as a cookie after the first page.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use super::RUNTIME;
use crate::agent::files::links::{mime, resolve};
use crate::agent::workspace::Workspace;

/// Folder to its port and key.
static OPEN: LazyLock<Mutex<HashMap<String, (u16, String)>>> = LazyLock::new(Mutex::default);
/// Longest request head that is read.
const HEAD: usize = 16 * 1024;
const PATIENCE: Duration = Duration::from_secs(10);

/// What a request gets.
#[derive(Debug, PartialEq)]
enum Reply {
    File(String),
    /// The key is right: keep it, and go on to the page itself.
    Welcome(String),
    Nothing,
}

/// The type a browser is told for a file.
fn kind(path: &str) -> &'static str {
    let ext = path.rsplit_once('.').map_or("", |(_, e)| e);
    match ext.to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "wasm" => "application/wasm",
        "txt" | "md" | "xml" | "csv" => "text/plain; charset=utf-8",
        _ => mime(path).unwrap_or("application/octet-stream"),
    }
}

/// `%20` and the like as the letters they stand for.
fn plain(path: &str) -> String {
    let (raw, mut out, mut i) = (path.as_bytes(), Vec::new(), 0);
    while i < raw.len() {
        let pair = raw.get(i + 1..i + 3).filter(|_| raw[i] == b'%');
        let byte = pair
            .and_then(|p| std::str::from_utf8(p).ok())
            .and_then(|p| u8::from_str_radix(p, 16).ok());
        out.push(byte.unwrap_or(raw[i]));
        i += if byte.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn answer(head: &str, port: u16, key: &str) -> Reply {
    let mut lines = head.lines();
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (method, target) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    if method != "GET" && method != "HEAD" {
        return Reply::Nothing;
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if query
        .split('&')
        .any(|q| q.strip_prefix("aureo=") == Some(key))
    {
        return Reply::Welcome(path.to_string());
    }
    let cookie = format!("aureo{port}={key}");
    let knows = lines
        .filter_map(|l| l.split_once(':'))
        .filter(|(n, _)| n.eq_ignore_ascii_case("cookie"))
        .any(|(_, v)| v.split(';').any(|c| c.trim() == cookie));
    if !knows {
        return Reply::Nothing;
    }
    let path = plain(path);
    let file = resolve("", path.trim_start_matches('/')).unwrap_or_default();
    // Files that begin with a dot hold settings and keys, never parts of a page.
    if file.split('/').any(|p| p.starts_with('.')) {
        return Reply::Nothing;
    }
    Reply::File(file)
}

async fn serve(mut s: TcpStream, root: &str, port: u16, key: &str) -> std::io::Result<()> {
    let mut head = Vec::new();
    while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < HEAD {
        if s.read_buf(&mut head).await? == 0 {
            return Ok(());
        }
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let (start, body) = match answer(&head, port, key) {
        Reply::Welcome(path) => {
            let to = if path.starts_with("//") { "/" } else { &path };
            let line = format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\nSet-Cookie: aureo{port}={key}; Path=/; HttpOnly; SameSite=Lax\r\n");
            (line, Vec::new())
        }
        Reply::File(path) => {
            let ws = Workspace::open(root);
            let read = move || {
                let index = format!("{path}/index.html");
                let index = index.trim_start_matches('/').to_string();
                [path, index]
                    .into_iter()
                    .filter(|p| !p.is_empty())
                    .find_map(|p| Some((kind(&p), ws.read_bytes(&p).ok()?)))
            };
            match tokio::task::spawn_blocking(read).await.ok().flatten() {
                Some((kind, body)) => (
                    format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n"),
                    body,
                ),
                None => (
                    "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\n".into(),
                    b"There is no such file.".to_vec(),
                ),
            }
        }
        Reply::Nothing => (
            "HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain\r\n".into(),
            b"Open this page from the app.".to_vec(),
        ),
    };
    let head_only = head.starts_with("HEAD");
    let start = format!(
        "{start}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(start.as_bytes()).await?;
    if !head_only {
        s.write_all(&body).await?;
    }
    s.shutdown().await
}

/// The address of a page of the project in `root`, for a browser on this device.
pub fn address(root: &str, page: &str) -> Result<String, String> {
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    let (port, key) = match open.get(root) {
        Some(known) => known.clone(),
        None => {
            let _in = RUNTIME.enter();
            let door = std::net::TcpListener::bind(("127.0.0.1", 0))
                .and_then(|l| l.set_nonblocking(true).map(|()| l))
                .and_then(TcpListener::from_std)
                .map_err(|e| e.to_string())?;
            let port = door.local_addr().map_err(|e| e.to_string())?.port();
            let key = uuid::Uuid::new_v4().simple().to_string();
            let (dir, secret) = (root.to_string(), key.clone());
            RUNTIME.spawn(async move {
                while let Ok((s, _)) = door.accept().await {
                    let (dir, secret) = (dir.clone(), secret.clone());
                    tokio::spawn(async move {
                        let _ = tokio::time::timeout(PATIENCE, serve(s, &dir, port, &secret)).await;
                    });
                }
            });
            open.insert(root.to_string(), (port, key.clone()));
            (port, key)
        }
    };
    let page = page
        .replace('%', "%25")
        .replace(' ', "%20")
        .replace('#', "%23")
        .replace('?', "%3F");
    Ok(format!("http://localhost:{port}/{page}?aureo={key}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_request_with_the_key_gets_a_file() {
        let ask = |line: &str, cookie: &str| {
            answer(
                &format!("GET {line} HTTP/1.1\r\nHost: x\r\nCookie: a=b; {cookie}\r\n\r\n"),
                80,
                "k",
            )
        };
        assert_eq!(ask("/a.html?aureo=k", ""), Reply::Welcome("/a.html".into()));
        assert_eq!(ask("/a.html?aureo=no", ""), Reply::Nothing);
        assert_eq!(ask("/a.html", ""), Reply::Nothing);
        assert_eq!(
            ask("/my%20a.html?v=2", "aureo80=k"),
            Reply::File("my a.html".into())
        );
        assert_eq!(ask("/", "aureo80=k"), Reply::File(String::new()));
        assert_eq!(ask("/.env", "aureo80=k"), Reply::Nothing);
        assert_eq!(
            ask("/%2e%2e/secret", "aureo80=k"),
            Reply::File(String::new())
        );
        assert_eq!(
            answer("POST / HTTP/1.1\r\nCookie: aureo80=k", 80, "k"),
            Reply::Nothing
        );
    }

    #[test]
    fn a_page_is_handed_out() {
        use std::io::{Read, Write};
        let dir = std::env::temp_dir().join(format!("aureo-site-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join("index.html"), "<h1>Hi</h1>").expect("file");
        let url = address(&dir.to_string_lossy(), "index.html").expect("address");
        let (port, key) = OPEN.lock().expect("open")[&*dir.to_string_lossy()].clone();
        assert!(
            url.ends_with(&format!(":{port}/index.html?aureo={key}")),
            "{url}"
        );
        let get = |path: &str, cookie: &str| {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).expect("connect");
            write!(s, "GET {path} HTTP/1.1\r\nCookie: {cookie}\r\n\r\n").expect("ask");
            let mut all = String::new();
            s.read_to_string(&mut all).expect("answer");
            all
        };
        let cookie = format!("aureo{port}={key}");
        assert!(get(&format!("/?aureo={key}"), "").contains(&format!("Set-Cookie: {cookie}")));
        let page = get("/", &cookie);
        assert!(
            page.starts_with("HTTP/1.1 200") && page.ends_with("<h1>Hi</h1>"),
            "{page}"
        );
        assert!(get("/none.js", &cookie).starts_with("HTTP/1.1 404"));
        assert!(get("/", "").starts_with("HTTP/1.1 403"));
        std::fs::remove_dir_all(dir).ok();
    }
}
