//! Finding the address of a server in what it prints.

use std::time::Duration;

/// Names that mean this device.
const HERE: [&str; 5] = ["localhost", "127.0.0.1", "0.0.0.0", "[::]", "[::1]"];
/// Words that make a bare "port 3000" an announcement.
const SAYS_SO: [&str; 5] = ["listen", "serv", "running", "started", "ready"];

/// A server on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub port: u16,
    pub url: String,
}

fn port_at(text: &str) -> Option<(u16, usize)> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let port = text[..digits].parse().ok().filter(|p| *p > 0)?;
    Some((port, digits))
}

fn links(line: &str, found: &mut Vec<Address>) {
    for scheme in ["http://", "https://"] {
        for (at, _) in line.match_indices(scheme) {
            let rest = &line[at + scheme.len()..];
            let Some(host) = HERE.iter().find(|h| rest.starts_with(**h)) else {
                continue;
            };
            let after = &rest[host.len()..];
            let Some((port, used)) = after.strip_prefix(':').and_then(port_at) else {
                continue;
            };
            let path: String = after[1 + used..]
                .chars()
                .take_while(|c| !c.is_whitespace() && !"\"'`<>)],;".contains(*c))
                .collect();
            let path = path.trim_end_matches('.');
            let path = if path.starts_with('/') { path } else { "/" };
            let url = format!("{scheme}localhost:{port}{path}");
            if !found.iter().any(|a| a.port == port) {
                found.push(Address { port, url });
            }
        }
    }
}

fn ports(line: &str, found: &mut Vec<Address>) {
    let low = line.to_lowercase();
    if !SAYS_SO.iter().any(|w| low.contains(w)) {
        return;
    }
    for mark in [
        "port ",
        "port: ",
        "0.0.0.0:",
        "127.0.0.1:",
        "localhost:",
        " :",
    ] {
        for (at, _) in low.match_indices(mark) {
            if let Some((port, _)) = port_at(&low[at + mark.len()..]).filter(|(p, _)| *p >= 80) {
                if !found.iter().any(|a| a.port == port) {
                    let url = format!("http://localhost:{port}/");
                    found.push(Address { port, url });
                }
            }
        }
    }
}

/// Addresses a program says it serves at, in the order it named them.
pub fn find(printed: &str) -> Vec<Address> {
    let mut found = Vec::new();
    printed.lines().for_each(|l| links(l, &mut found));
    printed.lines().for_each(|l| ports(l, &mut found));
    found
}

/// Whether something accepts connections there.
pub async fn answers(port: u16) -> bool {
    let tries = async {
        tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_ok()
            || tokio::net::TcpStream::connect(("::1", port)).await.is_ok()
    };
    tokio::time::timeout(Duration::from_millis(900), tries)
        .await
        .unwrap_or(false)
}

/// The first named address that accepts connections.
pub async fn serving(printed: &str) -> Option<Address> {
    for a in find(printed) {
        if answers(a.port).await {
            return Some(a);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(text: &str) -> String {
        find(text)
            .first()
            .map(|a| a.url.clone())
            .unwrap_or_default()
    }

    #[test]
    fn common_servers_are_recognised() {
        assert_eq!(
            first("  \u{279c}  Local:   http://localhost:5173/\n  \u{279c}  Network: use --host"),
            "http://localhost:5173/"
        );
        assert_eq!(
            first(" * Running on http://127.0.0.1:5000"),
            "http://localhost:5000/"
        );
        assert_eq!(
            first("Serving HTTP on 0.0.0.0 port 8000 (http://0.0.0.0:8000/) ..."),
            "http://localhost:8000/"
        );
        assert_eq!(
            first("Example app listening on port 3000"),
            "http://localhost:3000/"
        );
        assert_eq!(
            first("or http://127.0.0.1:8888/tree?token=ab12."),
            "http://localhost:8888/tree?token=ab12"
        );
        assert_eq!(first("Listening on :8080"), "http://localhost:8080/");
    }

    #[test]
    fn other_text_is_left_alone() {
        assert!(find("see http://example.com:80/ for help").is_empty());
        assert!(find("export 3000 rows, port 3000").is_empty());
        assert!(find("http://localhost is not a port").is_empty());
    }

    #[test]
    fn only_an_open_port_counts() {
        let rt = tokio::runtime::Runtime::new().expect("runtime");
        rt.block_on(async {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("bind");
            let port = l.local_addr().expect("address").port();
            let text = format!("Local: http://localhost:1/ or http://localhost:{port}/");
            assert_eq!(serving(&text).await.map(|a| a.port), Some(port));
        });
    }
}
