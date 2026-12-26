//! Signing in to a server in the browser, the way the protocol describes it: the server names who
//! checks sign-ins, the app registers there, the person confirms in the browser, and the browser
//! brings the answer back to an address on this very device. No password passes through the app.

use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::{secret, Link, Server};
use crate::state::{now_secs, Ctx};

/// How long the person may take in the browser.
const CONFIRM: Duration = Duration::from_secs(600);
/// A sign-in is renewed this many seconds before it ends.
const EARLY: i64 = 60;

/// A sign-in, kept in the device's secure storage.
#[derive(Clone, Serialize, Deserialize)]
struct Kept {
    access: String,
    #[serde(default)]
    refresh: Option<String>,
    /// When it ends; 0 when nobody said.
    ends: i64,
    at: String,
    client: String,
    #[serde(default)]
    client_secret: Option<String>,
    resource: String,
}

fn name_of(id: &str) -> String {
    format!("{}-signin", secret(id))
}

fn kept(ctx: &Ctx, id: &str) -> Option<Kept> {
    let text = ctx.platform.secret_get(&name_of(id)).ok().flatten()?;
    serde_json::from_str(&text).ok()
}

pub fn has(ctx: &Ctx, id: &str) -> bool {
    kept(ctx, id).is_some()
}

pub fn forget(ctx: &Ctx, id: &str) {
    let _ = ctx.platform.secret_delete(&name_of(id));
}

fn keep(ctx: &Ctx, id: &str, k: &Kept) -> Result<(), String> {
    let text = serde_json::to_string(k).map_err(|e| e.to_string())?;
    let done = ctx.platform.secret_set(&name_of(id), &text);
    done.map_err(|e| e.to_string())
}

fn client() -> Result<reqwest::Client, String> {
    crate::online::tools::careful(Duration::from_secs(30))
}

/// Codes and tokens go only over a protected connection.
fn safe(url: &str) -> Result<String, String> {
    match url.starts_with("https://") {
        true => Ok(url.to_string()),
        false => Err("The server's sign-in is not protected, so it is not used.".into()),
    }
}

async fn read(http: &reqwest::Client, url: &str) -> Option<Value> {
    let answer = http
        .get(url)
        .header("Accept", "application/json")
        .send()
        .await
        .ok()?;
    let v: Value = answer.error_for_status().ok()?.json().await.ok()?;
    v.is_object().then_some(v)
}

/// Addresses where something about `url` is told: with its path, then without.
fn told_at(url: &str, what: &str) -> Vec<String> {
    let Ok(u) = reqwest::Url::parse(url) else {
        return Vec::new();
    };
    let host = u.origin().ascii_serialization();
    let path = u.path().trim_end_matches('/');
    let mut out = Vec::new();
    if !path.is_empty() {
        out.push(format!("{host}/.well-known/{what}{path}"));
        out.push(format!("{host}{path}/.well-known/{what}"));
    }
    out.push(format!("{host}/.well-known/{what}"));
    out
}

async fn first(http: &reqwest::Client, all: Vec<String>) -> Option<Value> {
    for url in all {
        if let Some(v) = read(http, &url).await {
            return Some(v);
        }
    }
    None
}

/// Who checks the sign-ins for this server, and what may be asked for.
async fn checker(http: &reqwest::Client, url: &str) -> Result<(Value, String), String> {
    let mut places = told_at(url, "oauth-protected-resource");
    // The refusal of a request without a sign-in names the place best.
    let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"});
    if let Ok(a) = http.post(url).json(&hello).send().await {
        let said = a.headers().get("www-authenticate");
        let said = said.and_then(|v| v.to_str().ok()).unwrap_or_default();
        if let Some((_, rest)) = said.split_once("resource_metadata=\"") {
            places.insert(0, rest.split('"').next().unwrap_or_default().to_string());
        }
    }
    let about = first(http, places).await.unwrap_or_default();
    let at = about["authorization_servers"][0].as_str().unwrap_or(url);
    let mut at = safe(at)?;
    if about["authorization_servers"][0].is_null() {
        // Older servers check sign-ins themselves, at their own top address.
        let own = reqwest::Url::parse(url).map_err(|e| e.to_string())?;
        at = own.origin().ascii_serialization();
    }
    let mut all = told_at(&at, "oauth-authorization-server");
    all.extend(told_at(&at, "openid-configuration"));
    let who = first(http, all).await;
    let who = who.ok_or("This server offers no sign-in in the browser. Give it a key instead.")?;
    let scopes = about["scopes_supported"].as_array().into_iter().flatten();
    let scopes: Vec<&str> = scopes.filter_map(Value::as_str).collect();
    Ok((who, scopes.join(" ")))
}

/// Letters nobody can guess.
fn random() -> String {
    let mut raw = Vec::new();
    for _ in 0..3 {
        raw.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
    }
    B64.encode(raw)
}

fn challenge(verifier: &str) -> String {
    B64.encode(Sha256::digest(verifier.as_bytes()))
}

const DONE: &str =
    "<!doctype html><meta name=viewport content='width=device-width'><title>Aureo</title>\
<body style='font:18px sans-serif;display:grid;place-items:center;height:90vh;text-align:center'>\
<p>Signed in. You can go back to Aureo.";

/// The code in the line the browser asks with, when it answers our question.
fn code_in(line: &str, state: &str) -> Option<Result<String, String>> {
    let path = line.strip_prefix("GET ")?.split(' ').next()?;
    let u = reqwest::Url::parse(&format!("http://127.0.0.1{path}")).ok()?;
    if u.path() != "/callback" {
        return None;
    }
    let of = |key: &str| {
        let mut all = u.query_pairs();
        all.find(|(k, _)| k == key).map(|(_, v)| v.into_owned())
    };
    // An answer to somebody else's question is none.
    if of("state").as_deref() != Some(state) {
        return None;
    }
    match (of("code"), of("error_description").or(of("error"))) {
        (Some(c), _) => Some(Ok(c)),
        (None, why) => Some(Err(why.unwrap_or_else(|| "The sign-in was refused.".into()))),
    }
}

async fn wait(listener: TcpListener, state: &str) -> Result<String, String> {
    loop {
        let (mut from, _) = listener.accept().await.map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 8192];
        let read = tokio::time::timeout(Duration::from_secs(5), from.read(&mut buf)).await;
        let n = read.ok().and_then(Result::ok).unwrap_or(0);
        let text = String::from_utf8_lossy(&buf[..n]).into_owned();
        let found = code_in(text.lines().next().unwrap_or_default(), state);
        let page = if found.is_some() { DONE } else { "" };
        let head = format!(
            "HTTP/1.1 {}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
            if found.is_some() { "200 OK" } else { "404 Not Found" },
            page.len()
        );
        let _ = from.write_all(head.as_bytes()).await;
        let _ = from.shutdown().await;
        if let Some(end) = found {
            return end;
        }
    }
}

async fn token(at: &str, form: &[(&str, &str)]) -> Result<Value, String> {
    let answer = client()?
        .post(at)
        .header("Accept", "application/json")
        .form(form)
        .send();
    let answer = answer.await.map_err(|e| e.without_url().to_string())?;
    let v: Value = answer.json().await.unwrap_or_default();
    match v["access_token"].as_str() {
        Some(_) => Ok(v),
        None => {
            let why = v["error_description"].as_str().or(v["error"].as_str());
            Err(why.unwrap_or("The sign-in was refused.").to_string())
        }
    }
}

fn ends(v: &Value) -> i64 {
    v["expires_in"].as_i64().map_or(0, |s| now_secs() + s)
}

/// Signs in; `open` shows the page to confirm on.
pub async fn sign_in(ctx: &Ctx, server: &Server, open: impl Fn(&str)) -> Result<(), String> {
    let Link::Url(url) = &server.link else {
        return Err("Only servers on the web have a sign-in.".into());
    };
    let resource = safe(url)?;
    let http = client()?;
    let (who, scopes) = checker(&http, &resource).await?;
    let of = |key: &str| who[key].as_str().map(safe).transpose();
    let ask = of("authorization_endpoint")?.ok_or("The server names no page to sign in on.")?;
    let at = of("token_endpoint")?.ok_or("The server names no page to sign in on.")?;
    let enter = of("registration_endpoint")?
        .ok_or("This server knows only apps registered with it. Give it a key instead.")?;

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let back = format!("http://127.0.0.1:{port}/callback");
    let me = json!({"client_name": "Aureo", "redirect_uris": [back], "response_types": ["code"],
        "grant_types": ["authorization_code", "refresh_token"], "token_endpoint_auth_method": "none"});
    let known = http.post(&enter).json(&me).send().await;
    let known = known.map_err(|e| e.without_url().to_string())?;
    let known: Value = known.json().await.unwrap_or_default();
    let id = known["client_id"]
        .as_str()
        .ok_or("The server did not accept this app.")?;

    let (state, verifier) = (random(), random());
    let proof = challenge(&verifier);
    let mut page = reqwest::Url::parse(&ask).map_err(|e| e.to_string())?;
    page.query_pairs_mut().extend_pairs([
        ("response_type", "code"),
        ("client_id", id),
        ("redirect_uri", &back),
        ("state", &state),
        ("code_challenge", &proof),
        ("code_challenge_method", "S256"),
        ("resource", &resource),
    ]);
    if !scopes.is_empty() {
        page.query_pairs_mut().append_pair("scope", &scopes);
    }
    open(page.as_str());
    let code = tokio::time::timeout(CONFIRM, wait(listener, &state)).await;
    let code = code.map_err(|_| "Nobody confirmed the sign-in in the browser.".to_string())??;
    let own = known["client_secret"].as_str().map(str::to_string);
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", back.as_str()),
        ("client_id", id),
        ("code_verifier", verifier.as_str()),
        ("resource", resource.as_str()),
    ];
    if let Some(s) = &own {
        form.push(("client_secret", s));
    }
    let v = token(&at, &form).await?;
    let k = Kept {
        access: v["access_token"].as_str().unwrap_or_default().into(),
        refresh: v["refresh_token"].as_str().map(str::to_string),
        ends: ends(&v),
        at: at.clone(),
        client: id.into(),
        client_secret: own.clone(),
        resource,
    };
    keep(ctx, &server.id, &k)
}

/// The access of a sign-in, renewed when it is about to end.
pub async fn access(ctx: &Ctx, id: &str) -> Option<String> {
    let mut k = kept(ctx, id)?;
    let old = k.ends > 0 && k.ends - EARLY < now_secs();
    let Some(refresh) = k.refresh.clone().filter(|_| old) else {
        return Some(k.access);
    };
    let mut form = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh.as_str()),
        ("client_id", k.client.as_str()),
        ("resource", k.resource.as_str()),
    ];
    if let Some(s) = &k.client_secret {
        form.push(("client_secret", s));
    }
    let v = token(&k.at, &form).await.ok()?;
    k.access = v["access_token"].as_str()?.into();
    k.ends = ends(&v);
    if let Some(r) = v["refresh_token"].as_str() {
        k.refresh = Some(r.into());
    }
    let _ = keep(ctx, id, &k);
    Some(k.access)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_proof_is_the_one_of_the_standard() {
        let v = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(challenge(v), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert!(random().len() >= 43 && random() != random());
    }

    #[test]
    fn only_the_answer_to_our_question_counts() {
        let of = |p: &str| code_in(&format!("GET {p} HTTP/1.1"), "s1");
        assert_eq!(of("/callback?code=a%2Fb&state=s1"), Some(Ok("a/b".into())));
        assert_eq!(of("/callback?code=a&state=other"), None);
        assert_eq!(
            of("/callback?error=denied&state=s1"),
            Some(Err("denied".into()))
        );
        assert!(of("/favicon.ico").is_none() && code_in("POST /callback", "s1").is_none());
        assert!(safe("http://a.b").is_err() && safe("https://a.b").is_ok());
        assert_eq!(
            told_at("https://a.b/mcp", "x")[0],
            "https://a.b/.well-known/x/mcp"
        );
        assert_eq!(told_at("https://a.b", "x"), ["https://a.b/.well-known/x"]);
    }
}
