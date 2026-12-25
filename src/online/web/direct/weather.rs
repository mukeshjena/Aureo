//! The weather of a place, from Open-Meteo.

use serde_json::Value;

use super::{json, without};
use crate::online::tools::Hit;

const PLACES: &str = "https://geocoding-api.open-meteo.com/v1/search";
const SKY: &str = "https://api.open-meteo.com/v1/forecast";
const ABOUT: [&str; 4] = ["weather", "forecast", "temperature", "mausam"];
const ASKING: [&str; 56] = [
    "weather",
    "forecast",
    "temperature",
    "mausam",
    "today",
    "todays",
    "tomorrow",
    "tonight",
    "now",
    "right",
    "current",
    "currently",
    "live",
    "in",
    "at",
    "for",
    "of",
    "near",
    "the",
    "a",
    "this",
    "next",
    "week",
    "weekend",
    "days",
    "day",
    "hourly",
    "daily",
    "what",
    "whats",
    "s",
    "is",
    "will",
    "it",
    "be",
    "like",
    "how",
    "hows",
    "and",
    "rain",
    "humidity",
    "wind",
    "city",
    "report",
    "update",
    "show",
    "me",
    "tell",
    "check",
    "aaj",
    "kal",
    "ka",
    "ki",
    "ke",
    "kaisa",
    "hai",
];
/// Longer names are no places but questions such as "best temperature for baking bread".
const LONGEST: usize = 4;

/// The place a question about the weather names.
fn place(words: &[String]) -> Option<String> {
    if !words.iter().any(|w| ABOUT.contains(&w.as_str())) {
        return None;
    }
    let left = without(words, &ASKING);
    (1..=LONGEST).contains(&left.len()).then(|| left.join(" "))
}

/// What a weather code of the World Meteorological Organization means.
fn sky(code: u64) -> &'static str {
    match code {
        0 => "clear sky",
        1 => "mostly clear",
        2 => "partly cloudy",
        3 => "overcast",
        45 | 48 => "fog",
        51..=57 => "drizzle",
        61 | 80 => "light rain",
        63 | 81 => "rain",
        65 | 82 => "heavy rain",
        66 | 67 => "freezing rain",
        71..=77 | 85 | 86 => "snow",
        95..=99 => "thunderstorm",
        _ => "mixed weather",
    }
}

fn told(v: &Value) -> Option<String> {
    let now = v.get("current")?;
    let at = |name: &str| now.get(name).and_then(Value::as_f64).unwrap_or_default();
    let code = now.get("weather_code")?.as_u64()?;
    let mut out = format!(
        "Now ({} local time): {:.0} \u{b0}C, feels like {:.0} \u{b0}C, {}, humidity {:.0} %, wind {:.0} km/h.",
        now.get("time")?.as_str()?.replace('T', " "),
        at("temperature_2m"),
        at("apparent_temperature"),
        sky(code),
        at("relative_humidity_2m"),
        at("wind_speed_10m"),
    );
    let days = v.pointer("/daily/time")?.as_array()?;
    for (i, day) in days.iter().enumerate() {
        let of = |name: &str| v.pointer(&format!("/daily/{name}/{i}"));
        let number = |name: &str| of(name).and_then(Value::as_f64).unwrap_or_default();
        let code = of("weather_code").and_then(Value::as_u64).unwrap_or(100);
        out.push_str(&format!(
            "\n{}: {:.0} to {:.0} \u{b0}C, {}, chance of rain {:.0} %.",
            day.as_str()?,
            number("temperature_2m_min"),
            number("temperature_2m_max"),
            sky(code),
            number("precipitation_probability_max"),
        ));
    }
    Some(out)
}

pub async fn ask(http: &reqwest::Client, words: &[String]) -> Option<Hit> {
    let name = place(words)?;
    // "pune maharashtra" is only known as "pune".
    let first = name.split(' ').next().unwrap_or_default();
    let mut found = None;
    for name in [name.as_str(), first] {
        let v = json(http, PLACES, &[("name", name), ("count", "1")]).await?;
        found = v.pointer("/results/0").cloned();
        if found.is_some() || first == name {
            break;
        }
    }
    let spot = found?;
    let text = |n: &str| spot.get(n).and_then(Value::as_str).unwrap_or_default();
    // A place that only sounds alike is not the one that was asked for.
    if !text("name").to_lowercase().starts_with(first)
        && !text("country").to_lowercase().starts_with(first)
    {
        return None;
    }
    let (lat, lon) = (
        spot.get("latitude")?.to_string(),
        spot.get("longitude")?.to_string(),
    );
    let v = json(
        http,
        SKY,
        &[
            ("latitude", &lat),
            ("longitude", &lon),
            ("current", "temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m"),
            ("daily", "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max"),
            ("forecast_days", "7"),
            ("timezone", "auto"),
        ],
    )
    .await?;
    let parts = [text("name"), text("admin1"), text("country")];
    let parts: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    let url = format!("https://open-meteo.com/en/docs?latitude={lat}&longitude={lon}");
    Some((format!("Weather in {}", parts.join(", ")), url, told(&v)?))
}

#[cfg(test)]
mod tests {
    use super::super::words;
    use super::*;
    use serde_json::json;

    #[test]
    fn the_place_is_found_in_the_question() {
        let of = |q: &str| place(&words(q));
        assert_eq!(
            of("What's the weather in New York today?").as_deref(),
            Some("new york")
        );
        assert_eq!(of("aaj Pune ka mausam kaisa hai").as_deref(), Some("pune"));
        assert_eq!(of("weather today"), None);
        assert_eq!(of("news of Pune"), None);
    }

    #[test]
    fn the_forecast_is_told_in_words() {
        let v = json!({
            "current": { "time": "2026-12-24T05:45", "temperature_2m": 18.6, "apparent_temperature": 19.0, "relative_humidity_2m": 80, "weather_code": 0, "wind_speed_10m": 4.2 },
            "daily": { "time": ["2026-12-24"], "weather_code": [63], "temperature_2m_max": [29.4], "temperature_2m_min": [15.6], "precipitation_probability_max": [40] }
        });
        let said = told(&v).unwrap();
        assert!(
            said.starts_with("Now (2026-12-24 05:45 local time): 19 \u{b0}C"),
            "{said}"
        );
        assert!(
            said.ends_with("2026-12-24: 16 to 29 \u{b0}C, rain, chance of rain 40 %."),
            "{said}"
        );
    }
}
