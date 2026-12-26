//! New pictures, made by a service the person already uses. Which of its models draws is read
//! from the service's own list, so nothing here goes out of date.

use std::time::Duration;

use base64::Engine as _;
use serde_json::{json, Value};

use super::tools::careful;
use crate::domain::Profile;
use crate::state::Ctx;

/// A large picture takes its time.
const PATIENCE: Duration = Duration::from_secs(240);
const LARGE: usize = 25 * 1024 * 1024;

/// Families of models that draw, the better ones first.
const FAMILIES: [&str; 11] = [
    "gpt-image",
    "nano-banana",
    "imagen",
    "image-preview",
    "flux",
    "seedream",
    "qwen-image",
    "-image",
    "image-",
    "dall-e-3",
    "stable-diffusion",
];
/// Models that need a picture to begin with, or do something else to one.
const OTHERS: [&str; 9] = [
    "edit", "inpaint", "upscale", "lora", "kontext", "fill", "redux", "video", "embed",
];

/// A model that draws, and whether it does so in a conversation.
#[derive(Debug, PartialEq)]
struct Painter {
    id: String,
    talks: bool,
}

fn painter(list: &Value) -> Option<Painter> {
    let all = list["data"].as_array().or_else(|| list.as_array())?;
    let of = |m: &Value| {
        let raw = m["id"].as_str()?;
        let id = raw.strip_prefix("models/").unwrap_or(raw).to_string();
        let low = id.to_lowercase();
        if OTHERS.iter().any(|w| low.contains(w)) {
            return None;
        }
        let gives = &m["architecture"]["output_modalities"];
        let talks = gives.as_array().map(|g| g.iter().any(|o| o == "image"));
        let kind = m["type"].as_str() == Some("image");
        let family = FAMILIES.iter().position(|f| low.contains(f));
        // A list that says what its models give is believed.
        let draws = talks.unwrap_or(kind || family.is_some());
        let talks = talks == Some(true);
        draws.then_some((family.unwrap_or(FAMILIES.len()), low, Painter { id, talks }))
    };
    let mut found: Vec<_> = all.iter().filter_map(of).collect();
    // Within a family the one with the highest number in its name is the newest.
    found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)));
    found.into_iter().next().map(|f| f.2)
}

fn body(p: &Painter, words: &str) -> Value {
    if p.talks {
        return json!({
            "model": p.id, "modalities": ["image", "text"],
            "messages": [{ "role": "user", "content": format!("Make a picture: {words}") }],
        });
    }
    let mut body = json!({ "model": p.id, "prompt": words, "n": 1 });
    // This family always answers with the picture itself, and refuses to be told so.
    if !p.id.contains("gpt-image") {
        body["response_format"] = "b64_json".into();
    }
    body
}

fn kind_of(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xff, 0xd8, ..] => Some("jpeg"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}

fn as_data(b64: &str) -> Option<String> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    Some(format!("data:image/{};base64,{b64}", kind_of(&bytes)?))
}

/// The picture in an answer: itself, or where it lies.
fn picture(answer: &Value) -> Option<(Option<String>, Option<String>)> {
    let one = &answer["data"][0];
    if let Some(b64) = one["b64_json"].as_str() {
        return Some((as_data(b64), None));
    }
    let said = &answer["choices"][0]["message"]["images"][0]["image_url"]["url"];
    let url = one["url"].as_str().or(said.as_str())?;
    match url
        .strip_prefix("data:")
        .and_then(|d| d.split_once(";base64,"))
    {
        Some((_, b64)) => Some((as_data(b64), None)),
        None => Some((None, Some(url.to_string()))),
    }
}

async fn fetch(url: &str) -> Option<String> {
    if !url.starts_with("https://") {
        return None;
    }
    let http = careful(Duration::from_secs(60)).ok()?;
    let answer = http.get(url).send().await.ok()?;
    let answer = answer.error_for_status().ok()?;
    if answer.content_length().is_some_and(|n| n > LARGE as u64) {
        return None;
    }
    let bytes = answer.bytes().await.ok()?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    (bytes.len() <= LARGE).then(|| as_data(&b64)).flatten()
}

async fn ask(path: &str, p: &Profile, key: &str, words: &str) -> Result<Option<String>, String> {
    let http = careful(PATIENCE)?;
    let base = p.base_url.trim_end_matches('/');
    let clean = |e: reqwest::Error| e.without_url().to_string();
    let list = http.get(format!("{base}{path}")).bearer_auth(key);
    let list = list.timeout(Duration::from_secs(25)).send().await;
    let Ok(list) = list.map_err(clean)?.json::<Value>().await else {
        return Ok(None);
    };
    let Some(by) = painter(&list) else {
        return Ok(None);
    };
    let place = match by.talks {
        true => "chat/completions",
        false => "images/generations",
    };
    let sent = http.post(format!("{base}/{place}")).bearer_auth(key);
    let answer = sent.json(&body(&by, words)).send().await.map_err(clean)?;
    let status = answer.status();
    let text = answer.text().await.map_err(clean)?;
    if !status.is_success() {
        let said = crate::providers::errors::server_message(&text);
        return Err(format!("{} ({}): {said}", by.id, status.as_u16()));
    }
    let answer: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let made = match picture(&answer) {
        Some((Some(data), _)) => Some(data),
        Some((_, Some(url))) => fetch(&url).await,
        _ => None,
    };
    made.map(Some)
        .ok_or_else(|| format!("{} answered without a picture.", by.id))
}

/// Draws `words` with the first of the person's services that can. Gives the picture as a
/// `data:` address and whose it is.
pub async fn make(
    ctx: &Ctx,
    model: Option<&str>,
    words: &str,
) -> Result<(String, Profile), String> {
    let mut asked: Vec<(String, String)> = Vec::new();
    let mut why = None;
    for r in ctx.routes(model) {
        let place = (r.profile.base_url.clone(), r.api_key.clone());
        let preset = ctx.presets.get(&r.profile.preset_id);
        let Some(preset) = preset.filter(|p| p.id != "anthropic") else {
            continue;
        };
        if asked.contains(&place) {
            continue;
        }
        asked.push(place);
        match ask(&preset.models_path, &r.profile, &r.api_key, words).await {
            Ok(Some(data)) => return Ok((data, r.profile)),
            Ok(None) => {}
            Err(e) => why = why.or(Some(e)),
        }
    }
    Err(why.unwrap_or_else(|| crate::config::care_strings::NO_PAINTER.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(list: Value) -> Option<(String, bool)> {
        painter(&list).map(|p| (p.id, p.talks))
    }

    #[test]
    fn the_newest_of_the_best_family_draws() {
        let openai = json!({"data":[{"id":"gpt-4o"},{"id":"dall-e-3"},{"id":"gpt-image-1"},{"id":"gpt-image-2"}]});
        assert_eq!(of(openai), Some(("gpt-image-2".into(), false)));
        let google = json!({"data":[{"id":"models/gemini-3-flash"},{"id":"models/imagen-4"}]});
        assert_eq!(of(google), Some(("imagen-4".into(), false)));
        let router = json!({"data":[
            {"id":"x/sees-image-1","architecture":{"output_modalities":["text"]}},
            {"id":"g/flash-image","architecture":{"output_modalities":["image","text"]}}]});
        assert_eq!(of(router), Some(("g/flash-image".into(), true)));
        assert_eq!(
            of(json!({"data":[{"id":"llama"},{"id":"flux-kontext"}]})),
            None
        );
    }

    #[test]
    fn a_picture_is_found_in_either_answer() {
        let png = base64::engine::general_purpose::STANDARD.encode(b"\x89PNG....");
        let own = picture(&json!({"data":[{"b64_json": png}]}))
            .expect("own")
            .0;
        assert!(own.expect("data").starts_with("data:image/png;base64,"));
        let talk = json!({"choices":[{"message":{"images":[{"image_url":{"url":format!("data:image/png;base64,{png}")}}]}}]});
        assert!(picture(&talk).expect("talk").0.is_some());
        let far = picture(&json!({"data":[{"url":"https://x/y.png"}]}));
        assert_eq!(far, Some((None, Some("https://x/y.png".into()))));
        assert!(as_data("PGh0bWw+").is_none() && picture(&json!({})).is_none());
        let p = |id: &str| Painter {
            id: id.into(),
            talks: false,
        };
        assert!(body(&p("gpt-image-1"), "a")
            .get("response_format")
            .is_none());
        assert_eq!(body(&p("imagen-4"), "a")["response_format"], "b64_json");
    }
}
