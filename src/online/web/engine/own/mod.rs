//! Search services the person adds: where they are, how they are asked, and what must be true of
//! them before they are.

pub mod call;
pub mod find;
pub mod ready;
pub mod strings;

use std::net::IpAddr;

use reqwest::header::HeaderName;
use reqwest::Url;
use serde::{Deserialize, Serialize};

use crate::online::tools::percent_decode;
use strings as text;

/// Stands for the search words and for the key.
pub const QUERY: &str = "{query}";
pub const KEY: &str = "{key}";
/// Names of values in an address that hold a key.
const KEYS: [&str; 7] = [
    "key",
    "api_key",
    "apikey",
    "api-key",
    "token",
    "access_token",
    "subscription-key",
];
/// Headers that belong to the connection itself.
const TAKEN: [&str; 5] = [
    "host",
    "content-length",
    "content-type",
    "transfer-encoding",
    "connection",
];

/// How a key is sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Send {
    /// The service needs none.
    #[default]
    None,
    /// `Authorization: Bearer ...`
    Bearer,
    /// In a header of its own name.
    Header,
    /// Where `{key}` stands in the address or the body.
    Address,
}

/// One such service. Its key is no part of it: that is in the secure storage.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub id: String,
    pub name: String,
    pub url: String,
    pub post: bool,
    pub send: Send,
    pub header: String,
    /// What is sent with POST, as JSON.
    pub body: String,
    /// Where the results are. Empty means that the app finds them.
    pub list: String,
    pub title: String,
    pub link: String,
    pub words: String,
}

/// A computer in the home or office network, where nothing travels over the internet.
fn is_near(host: &str) -> bool {
    let host = host.trim_matches(['[', ']']).to_lowercase();
    let four = |ip: std::net::Ipv4Addr| {
        let o = ip.octets();
        let shared = o[0] == 100 && (64..128).contains(&o[1]);
        ip.is_loopback() || ip.is_private() || ip.is_link_local() || shared
    };
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => four(ip),
        Ok(IpAddr::V6(ip)) => match ip.to_ipv4_mapped() {
            Some(ip) => four(ip),
            None => {
                let first = ip.segments()[0];
                ip.is_loopback() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
            }
        },
        Err(_) => {
            let end = host.rsplit('.').next().unwrap_or_default();
            !host.contains('.')
                || ["local", "lan", "home", "internal", "localhost"].contains(&end)
                || host.ends_with(".home.arpa")
        }
    }
}

/// The host of an address as it was written, with its port.
fn place(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '\\', '?', '#']).next().unwrap_or(rest)
}

impl Own {
    pub fn needs_key(&self) -> bool {
        self.send != Send::None
    }

    /// The host, which says enough about where the searches go.
    pub fn host(&self) -> String {
        place(&self.url).to_string()
    }

    /// Cleans what was typed. A key that was pasted into the address or the body moves out of it,
    /// so that it is kept with the other secrets.
    pub fn tidy(mut self, key: &str) -> (Self, String) {
        for field in [
            &mut self.name,
            &mut self.url,
            &mut self.header,
            &mut self.body,
            &mut self.list,
            &mut self.title,
            &mut self.link,
            &mut self.words,
        ] {
            *field = field.trim().to_string();
        }
        let mut key = key.trim().to_string();
        if self.send == Send::Bearer {
            key = key.trim_start_matches("Bearer ").trim().to_string();
        }
        if let Some((front, asked)) = self.url.clone().split_once('?') {
            let parts = asked.split('&').map(|part| {
                let (name, value) = part.split_once('=').unwrap_or((part, ""));
                let secret = KEYS.contains(&name.to_lowercase().as_str());
                if !secret || value.is_empty() || value.contains('{') {
                    return part.to_string();
                }
                if key.is_empty() {
                    key = percent_decode(value);
                }
                format!("{name}={KEY}")
            });
            let parts: Vec<String> = parts.collect();
            self.url = format!("{front}?{}", parts.join("&"));
        }
        if key.len() >= 8 {
            self.url = self.url.replace(&key, KEY);
            self.body = self.body.replace(&key, KEY);
        }
        if self.send == Send::None && self.places_key() {
            self.send = Send::Address;
        }
        (self, key)
    }

    fn places_key(&self) -> bool {
        self.url.contains(KEY) || (self.post && self.body.contains(KEY))
    }

    /// What still has to be put right before it can be asked.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.name.trim().is_empty() {
            return Err(text::NEED_NAME);
        }
        let place = place(&self.url);
        // A host that changes with the search would take the key anywhere.
        if place.contains(['{', '@']) {
            return Err(text::BAD_ADDRESS);
        }
        let url = Url::parse(&self.url).map_err(|_| text::BAD_ADDRESS)?;
        let host = url.host_str().ok_or(text::BAD_ADDRESS)?;
        match url.scheme() {
            "https" => {}
            "http" if is_near(host) => {}
            "http" => return Err(text::NEED_HTTPS),
            _ => return Err(text::BAD_ADDRESS),
        }
        if self.post && !self.body.trim().is_empty() {
            serde_json::from_str::<serde_json::Value>(&self.body).map_err(|_| text::BAD_BODY)?;
        }
        if !self.url.contains(QUERY) && !(self.post && self.body.contains(QUERY)) {
            return Err(text::NEED_QUERY);
        }
        let name = self.header.to_lowercase();
        let named = HeaderName::from_bytes(name.as_bytes()).is_ok();
        match self.send {
            Send::Header if !named || TAKEN.contains(&name.as_str()) => Err(text::BAD_HEADER),
            Send::Address if !self.places_key() => Err(text::NEED_KEY_PLACE),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(url: &str) -> Own {
        Own {
            name: "Mine".into(),
            url: url.into(),
            ..Own::default()
        }
    }

    #[test]
    fn only_safe_addresses_are_taken() {
        let said = |url: &str| own(url).check();
        for good in [
            "https://a.example.com/s?q={query}",
            "http://localhost:8080/search?q={query}&format=json",
            "http://192.168.1.4/search?q={query}",
            "http://[fd00::1]:80/?q={query}",
            "http://nas.local/?q={query}",
        ] {
            assert_eq!(said(good), Ok(()), "{good}");
        }
        assert_eq!(
            said("http://a.example.com/?q={query}"),
            Err(text::NEED_HTTPS)
        );
        assert_eq!(said("http://8.8.8.8/?q={query}"), Err(text::NEED_HTTPS));
        assert_eq!(said("https://a.example.com/s"), Err(text::NEED_QUERY));
        for bad in [
            "",
            "ftp://a.com/{query}",
            "file:///etc/{query}",
            "https://{query}.a.com/",
            "https://{key}@b.com/{query}",
            "https://me:pw@a.com/?q={query}",
        ] {
            assert_eq!(said(bad), Err(text::BAD_ADDRESS), "{bad}");
        }
    }

    #[test]
    fn what_is_missing_is_said() {
        let mut o = own("https://a.example.com/s");
        o.post = true;
        o.body = "{\"q\": {query}}".into();
        assert_eq!(o.check(), Err(text::BAD_BODY));
        o.body = "{\"q\": \"{query}\"}".into();
        assert_eq!(o.check(), Ok(()));
        o.send = Send::Address;
        assert_eq!(o.check(), Err(text::NEED_KEY_PLACE));
        o.send = Send::Header;
        for bad in ["", "two words", "Host"] {
            o.header = bad.into();
            assert_eq!(o.check(), Err(text::BAD_HEADER), "{bad}");
        }
        o.header = "X-API-KEY".into();
        assert_eq!(o.check(), Ok(()));
        o.name = " ".into();
        assert_eq!(o.check(), Err(text::NEED_NAME));
    }

    #[test]
    fn a_pasted_key_does_not_stay_in_the_address() {
        let (o, key) = own(" https://a.com/s?q={query}&api_key=abc%2B123456 ").tidy("");
        assert_eq!(o.url, "https://a.com/s?q={query}&api_key={key}");
        assert_eq!((key.as_str(), o.send), ("abc+123456", Send::Address));
        let (o, key) = own("https://a.com/abc123456/s?q={query}").tidy("abc123456");
        assert_eq!(o.url, "https://a.com/{key}/s?q={query}");
        assert_eq!((key.as_str(), o.send), ("abc123456", Send::Address));
        let kept = serde_json::to_string(&o).unwrap();
        assert!(!kept.contains("abc123456"));
        let bearer = Own {
            send: Send::Bearer,
            ..own("https://a.com/?q={query}")
        };
        assert_eq!(bearer.tidy("Bearer abc123456").1, "abc123456");
    }
}
