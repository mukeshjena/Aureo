//! Services whose form is filled in already, as their documentation describes them.

use super::{Own, Send};

pub struct Ready {
    pub name: &'static str,
    url: &'static str,
    send: Send,
    header: &'static str,
    /// Empty for a service that is asked with GET.
    body: &'static str,
    /// Where its key is got.
    pub key: Option<&'static str>,
    pub note: &'static str,
}

pub const READY: [Ready; 5] = [
    Ready {
        name: "Serper",
        url: "https://google.serper.dev/search",
        send: Send::Header,
        header: "X-API-KEY",
        body: r#"{"q": "{query}", "num": 10}"#,
        key: Some("https://serper.dev/"),
        note: "",
    },
    Ready {
        name: "SearXNG",
        url: "https://searx.example.org/search?q={query}&format=json",
        send: Send::None,
        header: "",
        body: "",
        key: None,
        note: "Put in the address of your server. It must allow the json format: search, formats in its settings.yml.",
    },
    Ready {
        name: "Exa",
        url: "https://api.exa.ai/search",
        send: Send::Header,
        header: "x-api-key",
        body: r#"{"query": "{query}", "numResults": 10, "contents": {"highlights": true}}"#,
        key: Some("https://dashboard.exa.ai/api-keys"),
        note: "",
    },
    Ready {
        name: "Linkup",
        url: "https://api.linkup.so/v1/search",
        send: Send::Bearer,
        header: "",
        body: r#"{"q": "{query}", "depth": "standard", "outputType": "searchResults"}"#,
        key: Some("https://app.linkup.so/api-keys"),
        note: "",
    },
    Ready {
        name: "Like Tavily",
        url: "https://api.example.com/search",
        send: Send::Bearer,
        header: "",
        body: r#"{"query": "{query}", "max_results": 10}"#,
        key: None,
        note: "Many services copy the way Tavily is asked. Put in the address of yours.",
    },
];

impl Ready {
    /// The form for it; `id` stays what it was.
    pub fn own(&self, id: &str) -> Own {
        Own {
            id: id.to_string(),
            name: self.name.into(),
            url: self.url.into(),
            post: !self.body.is_empty(),
            send: self.send,
            header: self.header.into(),
            body: self.body.into(),
            ..Own::default()
        }
    }

    /// The one a service was made from, by its address.
    pub fn of(own: &Own) -> Option<&'static Self> {
        let host = own.host();
        READY
            .iter()
            .find(|r| r.key.is_some() && r.own("").host() == host)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ready_form_is_whole() {
        for r in &READY {
            let own = r.own("i");
            assert_eq!(own.check(), Ok(()), "{}", r.name);
            assert_eq!(own.clone().tidy("").0, own);
            assert_eq!(Ready::of(&own).is_some(), r.key.is_some());
        }
    }
}
