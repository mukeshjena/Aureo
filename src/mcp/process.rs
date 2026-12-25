//! A server that is a program: started in the terminal, spoken to line by line.

use std::process::Stdio;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};

use super::{answer_in, LOST};
use crate::terminal::{machine, spawn};

pub struct Process {
    /// Ends the program when it is dropped.
    child: Child,
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
    next: u64,
}

impl Process {
    /// Starts `line`. A key is there for it as the variable TOKEN, never on the command line.
    pub async fn start(line: &str, key: Option<String>) -> Result<Self, String> {
        let key = key.unwrap_or_default();
        let whole = if cfg!(windows) {
            line.to_string()
        } else {
            format!("IFS= read -r TOKEN; export TOKEN; {line}")
        };
        let mut c = spawn::piped(&machine::home(), &whole)?;
        #[cfg(windows)]
        c.env("TOKEN", &key);
        c.stdin(Stdio::piped()).kill_on_drop(true);
        let mut child = c.spawn().map_err(|e| e.to_string())?;
        #[cfg(windows)]
        machine::tie(&child);
        let gone = || LOST.to_string();
        let mut input = child.stdin.take().ok_or_else(gone)?;
        let output = child.stdout.take().ok_or_else(gone)?;
        if !cfg!(windows) {
            let first = format!("{key}\n");
            input
                .write_all(first.as_bytes())
                .await
                .map_err(|_| gone())?;
        }
        Ok(Self {
            child,
            input,
            output: BufReader::new(output).lines(),
            next: 1,
        })
    }

    async fn send(&mut self, body: &Value) -> Result<(), String> {
        let line = format!("{body}\n");
        let sent = self.input.write_all(line.as_bytes()).await;
        let sent = match sent {
            Ok(()) => self.input.flush().await,
            e => e,
        };
        sent.map_err(|_| LOST.to_string())
    }

    pub async fn tell(&mut self, method: &str) -> Result<(), String> {
        self.send(&json!({"jsonrpc": "2.0", "method": method}))
            .await
    }

    pub async fn ask(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await?;
        // Lines that are not messages are what some programs print while they start.
        while let Ok(Some(line)) = self.output.next_line().await {
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if let Some(r) = answer_in(&v, id) {
                return r;
            }
            if let (Some(asked), Some(_)) = (v.get("id"), v.get("method")) {
                // Servers may ask whether anybody is there; nothing else is offered.
                let empty = json!({"jsonrpc": "2.0", "id": asked, "result": {}});
                self.send(&empty).await?;
            }
        }
        Err(self.why().await)
    }

    /// What the program said when it ended.
    async fn why(&mut self) -> String {
        let mut said = String::new();
        if let Some(e) = self.child.stderr.as_mut() {
            let read = e.read_to_string(&mut said);
            let _ = tokio::time::timeout(std::time::Duration::from_secs(1), read).await;
        }
        let line = said.lines().rev().find(|l| !l.trim().is_empty());
        let line: String = line.unwrap_or_default().trim().chars().take(200).collect();
        format!("The program ended. {line}").trim_end().to_string()
    }
}
