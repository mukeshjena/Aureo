//! Exchange rates of money and the price of coins.

use serde_json::Value;

use super::json;
use crate::online::tools::Hit;

const RATES: &str = "https://open.er-api.com/v6/latest/";
const COINS: &str = "https://api.coingecko.com/api/v3/simple/price";
/// Codes, and the names people use for them.
const MONEY: [(&str, &[&str]); 24] = [
    ("USD", &["usd", "dollar", "dollars"]),
    ("INR", &["inr", "rupee", "rupees", "rupaye", "rs"]),
    ("EUR", &["eur", "euro", "euros"]),
    ("GBP", &["gbp", "pound", "pounds", "sterling"]),
    ("JPY", &["jpy", "yen"]),
    ("AED", &["aed", "dirham", "dirhams"]),
    ("SAR", &["sar", "riyal", "riyals"]),
    ("CNY", &["cny", "yuan", "rmb"]),
    ("AUD", &["aud"]),
    ("CAD", &["cad"]),
    ("SGD", &["sgd"]),
    ("HKD", &["hkd"]),
    ("NZD", &["nzd"]),
    ("CHF", &["chf", "franc", "francs"]),
    ("KRW", &["krw"]),
    ("RUB", &["rub", "ruble", "rubles"]),
    ("TRY", &["lira"]),
    ("BRL", &["brl"]),
    ("ZAR", &["zar", "rand"]),
    ("THB", &["thb", "baht"]),
    ("IDR", &["idr", "rupiah"]),
    ("BDT", &["bdt", "taka"]),
    ("PKR", &["pkr"]),
    ("NPR", &["npr"]),
];
const COIN: [(&str, &[&str]); 6] = [
    ("bitcoin", &["bitcoin", "btc"]),
    ("ethereum", &["ethereum", "eth", "ether"]),
    ("solana", &["solana"]),
    ("dogecoin", &["dogecoin", "doge"]),
    ("ripple", &["xrp", "ripple"]),
    ("binancecoin", &["bnb"]),
];
const PRICE: [&str; 7] = ["price", "rate", "value", "worth", "cost", "usd", "inr"];

fn named<'a>(list: &[(&'a str, &[&str])], word: &str) -> Option<&'a str> {
    let hit = list.iter().find(|(_, names)| names.contains(&word));
    hit.map(|(id, _)| *id)
}

/// How much of which money, in which other.
fn exchange(words: &[String]) -> Option<(f64, &'static str, &'static str)> {
    let mut kinds: Vec<&'static str> = Vec::new();
    for word in words {
        // "usdinr" is two of them.
        let pair = (word.len() == 6 && word.is_ascii()).then(|| word.split_at(3));
        let two = pair.and_then(|(a, b)| Some([named(&MONEY, a)?, named(&MONEY, b)?]));
        let one = named(&MONEY, word);
        for id in two.into_iter().flatten().chain(one) {
            if !kinds.contains(&id) {
                kinds.push(id);
            }
        }
    }
    let [from, to] = kinds[..] else {
        return None;
    };
    let amount = words.iter().find_map(|w| w.parse::<f64>().ok());
    // A year is not an amount.
    let amount = amount.filter(|a| *a > 0.0 && !(2000.0..2100.0).contains(a));
    Some((amount.unwrap_or(1.0), from, to))
}

/// Digits that make sense for the size of a number.
fn number(n: f64) -> String {
    match n {
        n if n >= 100.0 => format!("{n:.2}"),
        n if n >= 1.0 => format!("{n:.4}"),
        n => format!("{n:.6}"),
    }
}

async fn rate(http: &reqwest::Client, words: &[String]) -> Option<Hit> {
    let (amount, from, to) = exchange(words)?;
    let v = json(http, &format!("{RATES}{from}"), &[]).await?;
    let rate = v.pointer(&format!("/rates/{to}"))?.as_f64()?;
    let day = v.get("time_last_update_utc")?.as_str()?;
    let day = day.get(..16).unwrap_or(day);
    let text = format!(
        "{amount} {from} = {} {to}. 1 {from} = {} {to}, 1 {to} = {} {from}. Middle rate of {day}, updated once a day; banks and cards add a fee.",
        number(amount * rate),
        number(rate),
        number(1.0 / rate),
    );
    let url = "https://www.exchangerate-api.com".to_string();
    Some((format!("{from} to {to} exchange rate"), url, text))
}

fn coin(words: &[String]) -> Option<&'static str> {
    let price = words.iter().any(|w| PRICE.contains(&w.as_str()));
    let coin = words.iter().find_map(|w| named(&COIN, w));
    coin.filter(|_| price)
}

async fn price(http: &reqwest::Client, words: &[String]) -> Option<Hit> {
    let id = coin(words)?;
    let asked = [
        ("ids", id),
        ("vs_currencies", "usd,inr,eur"),
        ("include_24hr_change", "true"),
    ];
    let v = json(http, COINS, &asked).await?;
    let of = |name: &str| v.pointer(&format!("/{id}/{name}")).and_then(Value::as_f64);
    let text = format!(
        "Price now: {} USD, {} INR, {} EUR. Change in the last 24 hours: {:+.2} %.",
        number(of("usd")?),
        number(of("inr")?),
        number(of("eur")?),
        of("usd_24h_change").unwrap_or_default(),
    );
    let url = format!("https://www.coingecko.com/en/coins/{id}");
    Some((format!("Price of {id}"), url, text))
}

pub async fn ask(http: &reqwest::Client, words: &[String]) -> Option<Hit> {
    match rate(http, words).await {
        Some(hit) => Some(hit),
        None => price(http, words).await,
    }
}

#[cfg(test)]
mod tests {
    use super::super::words;
    use super::*;

    #[test]
    fn two_kinds_of_money_are_an_exchange() {
        let of = |q: &str| exchange(&words(q));
        assert_eq!(of("100 USD to INR"), Some((100.0, "USD", "INR")));
        assert_eq!(of("euro to rupees rate 2026"), Some((1.0, "EUR", "INR")));
        assert_eq!(of("usdinr today"), Some((1.0, "USD", "INR")));
        assert_eq!(of("best phone under 200 dollars"), None);
        assert_eq!(of("usd eur gbp history"), None);
    }

    #[test]
    fn a_coin_needs_a_question_about_its_price() {
        assert_eq!(coin(&words("btc price today")), Some("bitcoin"));
        assert_eq!(coin(&words("how does bitcoin work")), None);
        assert_eq!(
            (number(4365317.0), number(0.0113)),
            ("4365317.00".into(), "0.011300".into())
        );
    }
}
