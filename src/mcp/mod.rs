//! MCP servers: outside programs and services that lend the coding agent their tools.

mod http;
mod process;
pub mod ready;
pub mod sign_in;

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::Mutex;

use crate::state::Ctx;
use crate::storage::repos::settings;
use crate::terminal::RUNTIME;

const KEY: &str = "mcp.servers";
/// The version of the protocol this app speaks.
const VERSION: &str = "2025-06-18";
/// How long a server may take to begin, and to answer a call.
const BEGIN: Duration = Duration::from_secs(120);
const ANSWER: Duration = Duration::from_secs(180);
/// Most tools of one server that are offered to the model.
const TOOLS: usize = 40;

/// How a server is reached.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Link {
    /// A service on the web.
    Url(String),
    /// A program started in the terminal.
    Command(String),
}

/// One tool, as far as the model needs to know it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tool {
    pub name: String,
    pub about: String,
    /// Its values, such as "path: string, limit?: number".
    pub values: String,
    /// The server says it changes nothing.
    pub reads_only: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub link: Link,
    pub on: bool,
    /// What it offered when it was last asked.
    #[serde(default)]
    pub tools: Vec<Tool>,
}

/// An open connection of either kind.
enum Line {
    Http(http::Http),
    Process(Box<process::Process>),
}

impl Line {
    async fn ask(&mut self, method: &str, params: Value) -> Result<Value, String> {
        match self {
            Self::Http(h) => h.ask(method, params).await,
            Self::Process(p) => p.ask(method, params).await,
        }
    }

    async fn tell(&mut self, method: &str) -> Result<(), String> {
        match self {
            Self::Http(h) => h.tell(method).await,
            Self::Process(p) => p.tell(method).await,
        }
    }
}

type Shared = Arc<Mutex<Option<Line>>>;
static OPEN: LazyLock<Mutex<HashMap<String, Shared>>> = LazyLock::new(Mutex::default);

pub fn all(ctx: &Ctx) -> Vec<Server> {
    settings::get(&ctx.db, &ctx.owner_id, KEY)
        .ok()
        .flatten()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn store(ctx: &Ctx, list: &[Server]) {
    let text = serde_json::to_string(list).unwrap_or_default();
    let _ = settings::set(&ctx.db, &ctx.owner_id, KEY, &text);
}

fn secret(id: &str) -> String {
    format!("aureo-mcp-{id}")
}

/// Adds a server, or replaces the one with its id.
pub fn save(ctx: &Ctx, server: Server) {
    let mut list = all(ctx);
    match list.iter_mut().find(|s| s.id == server.id) {
        Some(s) => *s = server,
        None => list.push(server),
    }
    store(ctx, &list);
}

/// Keeps the key of a server in the device's secure storage; an empty one is forgotten.
pub fn save_key(ctx: &Ctx, id: &str, key: &str) {
    let name = secret(id);
    let _ = match key.trim() {
        "" => ctx.platform.secret_delete(&name),
        k => ctx.platform.secret_set(&name, k),
    };
}

/// The key a server is given. GitHub's own server takes the app's GitHub sign-in.
fn key_of(ctx: &Ctx, server: &Server) -> Option<String> {
    let own = ctx.platform.secret_get(&secret(&server.id)).ok().flatten();
    own.or_else(|| {
        let theirs = matches!(&server.link, Link::Url(u) if u.starts_with(ready::GITHUB));
        theirs
            .then(|| crate::git::hub::account::token(ctx))
            .filter(|t| !t.is_empty())
    })
}

/// The same, or the access of a sign-in in the browser.
async fn way_in(ctx: &Ctx, server: &Server) -> Option<String> {
    match sign_in::access(ctx, &server.id).await {
        Some(k) => Some(k),
        None => key_of(ctx, server),
    }
}

pub fn has_key(ctx: &Ctx, server: &Server) -> bool {
    key_of(ctx, server).is_some() || sign_in::has(ctx, &server.id)
}

pub fn remove(ctx: &Ctx, id: &str) {
    let list: Vec<Server> = all(ctx).into_iter().filter(|s| s.id != id).collect();
    store(ctx, &list);
    save_key(ctx, id, "");
    sign_in::forget(ctx, id);
    close(id);
}

/// Ends the connection; the next call opens a new one.
pub fn close(id: &str) {
    let id = id.to_string();
    RUNTIME.spawn(async move { OPEN.lock().await.remove(&id) });
}

/// The server a model names, and its tool.
pub fn find(ctx: &Ctx, server: &str, tool: &str) -> Option<(Server, Tool)> {
    let server = server.trim().to_lowercase();
    let list = all(ctx).into_iter().filter(|s| s.on);
    list.filter(|s| s.name.to_lowercase() == server)
        .find_map(|s| {
            let t = s.tools.iter().find(|t| t.name == tool)?.clone();
            Some((s, t))
        })
}

async fn begin(link: &Link, key: Option<String>) -> Result<Line, String> {
    let mut line = match link {
        Link::Url(url) => Line::Http(http::Http::new(url, key)?),
        Link::Command(c) => Line::Process(Box::new(process::Process::start(c, key).await?)),
    };
    let hello = json!({"protocolVersion": VERSION, "capabilities": {},
        "clientInfo": {"name": "Aureo", "version": env!("CARGO_PKG_VERSION")}});
    line.ask("initialize", hello).await?;
    line.tell("notifications/initialized").await?;
    Ok(line)
}

/// Asks an open server, opening it first when needed. A connection that broke is opened again.
async fn ask(
    server: &Server,
    key: Option<String>,
    method: &'static str,
    params: Value,
) -> Result<Value, String> {
    let (id, link) = (server.id.clone(), server.link.clone());
    // Connections belong to the terminal's runtime, whichever thread asks.
    let work = RUNTIME.spawn(async move {
        let slot = OPEN.lock().await.entry(id).or_default().clone();
        let mut slot = slot.lock().await;
        let fresh = slot.is_none();
        if fresh {
            let line = tokio::time::timeout(BEGIN, begin(&link, key.clone())).await;
            *slot = Some(line.map_err(|_| "It took too long to start.".to_string())??);
        }
        let mut last = Err(String::new());
        for again in [false, true] {
            if again {
                *slot = Some(begin(&link, key.clone()).await?);
            }
            let Some(line) = slot.as_mut() else { break };
            last = match tokio::time::timeout(ANSWER, line.ask(method, params.clone())).await {
                Ok(r) => r,
                Err(_) => Err("It did not answer in time.".into()),
            };
            match &last {
                // Only a lost connection is worth a second try, and a call may not run twice.
                Err(e) if !fresh && !again && e.starts_with(LOST) => *slot = None,
                // The sign-in may have been renewed since the connection was opened.
                Err(e) if !fresh && !again && e == REFUSED => *slot = None,
                _ => break,
            }
        }
        last
    });
    work.await.map_err(|e| e.to_string())?
}

/// The message of a server that did not let the request in, so nothing was done.
pub const REFUSED: &str = "The server wants a sign-in or a key, or refused this one.";
/// Begins the message of a connection that was gone before the question got through.
const LOST: &str = "The connection to the server is gone";

/// The values a tool takes, in one line.
fn values(schema: &Value) -> String {
    let needed: Vec<&str> = schema["required"]
        .as_array()
        .map(|l| l.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let Some(list) = schema["properties"].as_object() else {
        return String::new();
    };
    let one = |(name, v): (&String, &Value)| {
        let kind = match (&v["enum"], v["type"].as_str()) {
            (Value::Array(l), _) => l.iter().map(Value::to_string).collect::<Vec<_>>().join("|"),
            (_, Some(t)) => t.to_string(),
            _ => "any".to_string(),
        };
        let mark = if needed.contains(&name.as_str()) {
            ""
        } else {
            "?"
        };
        format!("{name}{mark}: {kind}")
    };
    list.iter().map(one).collect::<Vec<_>>().join(", ")
}

fn tools_in(v: &Value) -> Vec<Tool> {
    let short = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let list = v["tools"].as_array().cloned().unwrap_or_default();
    list.iter()
        .filter_map(|t| {
            Some(Tool {
                name: t["name"].as_str()?.to_string(),
                about: short(t["description"].as_str().unwrap_or_default())
                    .chars()
                    .take(220)
                    .collect(),
                values: values(&t["inputSchema"]),
                reads_only: t["annotations"]["readOnlyHint"].as_bool().unwrap_or(false),
            })
        })
        .take(TOOLS)
        .collect()
}

/// Connects and learns which tools there are.
pub async fn learn(ctx: &Ctx, server: &Server) -> Result<Vec<Tool>, String> {
    let key = way_in(ctx, server).await;
    OPEN.lock().await.remove(&server.id);
    Ok(tools_in(&ask(server, key, "tools/list", json!({})).await?))
}

/// Calls a tool and returns the text it answers with.
pub async fn call(ctx: &Ctx, server: &Server, tool: &str, args: Value) -> Result<String, String> {
    let key = way_in(ctx, server).await;
    let v = ask(
        server,
        key,
        "tools/call",
        json!({"name": tool, "arguments": args}),
    )
    .await?;
    let parts = v["content"].as_array().cloned().unwrap_or_default();
    let text: Vec<String> = parts
        .iter()
        .map(|p| match p["type"].as_str() {
            Some("text") => p["text"].as_str().unwrap_or_default().to_string(),
            Some("resource") => p["resource"]["text"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            Some(other) => format!("[{other}, which cannot be shown here]"),
            None => String::new(),
        })
        .collect();
    let mut text = text.join("\n");
    if text.trim().is_empty() && !v["structuredContent"].is_null() {
        text = v["structuredContent"].to_string();
    }
    if v["isError"].as_bool() == Some(true) {
        return Err(text);
    }
    Ok(if text.is_empty() {
        "(no text)".into()
    } else {
        text
    })
}

/// What an answer to question `id` says; `None` when the message is something else.
fn answer_in(message: &Value, id: u64) -> Option<Result<Value, String>> {
    if message["id"].as_u64() != Some(id) || message.get("method").is_some() {
        return None;
    }
    Some(match message.get("error") {
        Some(e) => Err(e["message"].as_str().unwrap_or("It failed.").to_string()),
        None => Ok(message["result"].clone()),
    })
}

/// What the model is told about the connected tools; empty when there are none.
pub fn told(ctx: &Ctx) -> String {
    let mut out = String::new();
    for s in all(ctx).iter().filter(|s| s.on) {
        for t in &s.tools {
            out.push_str(&format!(
                "- {} / {}({}): {}\n",
                s.name, t.name, t.values, t.about
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_are_described_in_one_line() {
        let v = json!({"tools": [{"name": "ask", "description": "Asks\n  things.",
            "inputSchema": {"properties": {"q": {"type": "string"}, "n": {"enum": ["a", "b"]}}, "required": ["q"]},
            "annotations": {"readOnlyHint": true}}, {"description": "nameless"}]});
        let t = tools_in(&v);
        assert_eq!(t.len(), 1);
        assert!(t[0].reads_only && t[0].about == "Asks things.");
        assert!(t[0].values.contains("q: string") && t[0].values.contains("n?: \"a\"|\"b\""));
    }

    #[test]
    fn only_the_right_answer_counts() {
        assert_eq!(
            answer_in(&json!({"id": 1, "result": 5}), 1),
            Some(Ok(json!(5)))
        );
        assert!(answer_in(&json!({"id": 2, "result": 5}), 1).is_none());
        assert!(answer_in(&json!({"id": 1, "method": "ping"}), 1).is_none());
        let bad = json!({"id": 1, "error": {"message": "no"}});
        assert_eq!(answer_in(&bad, 1), Some(Err("no".into())));
    }
}
