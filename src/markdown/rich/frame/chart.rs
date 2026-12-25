//! The settings of a chart: read as JSON, also when a model wrote them a little wrong, and told
//! as a table for copying.

use serde_json::Value;

/// Reads the settings. Comments and commas at the end of a list are forgiven.
pub fn read(source: &str) -> Option<Value> {
    let value = serde_json::from_str::<Value>(source)
        .or_else(|_| serde_json::from_str(&tidy(source)))
        .ok()?;
    let data = value.get("data")?;
    data.get("datasets")?.as_array().filter(|d| !d.is_empty())?;
    Some(value)
}

/// JSON without comments and without commas before a closing bracket.
fn tidy(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        if quoted {
            out.push(c);
            match c {
                '\\' => out.extend(chars.next()),
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => {
                quoted = true;
                out.push(c);
            }
            '/' if chars.peek() == Some(&'/') => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                let mut last = ' ';
                for n in chars.by_ref().skip(1) {
                    if last == '*' && n == '/' {
                        break;
                    }
                    last = n;
                }
            }
            ']' | '}' => {
                let kept = out.trim_end();
                if let Some(short) = kept.strip_suffix(',') {
                    out.truncate(short.len());
                }
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn said(v: &Value) -> String {
    match v {
        Value::String(s) => s.replace('|', "/"),
        Value::Array(a) => a.iter().map(said).collect::<Vec<_>>().join(" "),
        Value::Object(o) => ["x", "y"]
            .iter()
            .filter_map(|k| o.get(*k))
            .map(said)
            .collect::<Vec<_>>()
            .join(", "),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// The numbers of a chart as a Markdown table.
pub fn table(source: &str) -> Option<String> {
    let chart = read(source)?;
    let data = &chart["data"];
    let sets = data["datasets"].as_array()?;
    let labels = data["labels"].as_array().cloned().unwrap_or_default();
    let points = |s: &Value| s["data"].as_array().map_or(0, Vec::len);
    let long = sets.iter().map(points).max()?.max(labels.len()).min(200);
    let mut out = String::from("| |");
    for s in sets {
        out.push_str(&format!(" {} |", said(&s["label"])));
    }
    out.push_str("\n|---|");
    out.push_str(&"---|".repeat(sets.len()));
    for i in 0..long {
        out.push_str(&format!(
            "\n| {} |",
            labels.get(i).map(said).unwrap_or_default()
        ));
        for s in sets {
            out.push_str(&format!(" {} |", said(&s["data"][i])));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slightly_wrong_settings_are_read() {
        let ok = "{\"type\":\"bar\", // kind\n\"data\":{\"labels\":[\"a // b\",\"c\",],\"datasets\":[{\"label\":\"n\",\"data\":[1,2.5,]},]}, /* end */}";
        assert_eq!(read(ok).expect("chart")["data"]["labels"][0], "a // b");
        assert!(read("{\"type\":\"bar\"}").is_none());
        assert!(read("not json").is_none());
    }

    #[test]
    fn numbers_become_a_table() {
        let t = table("{\"data\":{\"labels\":[\"Mon\",\"Tue\"],\"datasets\":[{\"label\":\"Sales\",\"data\":[3,4]}]}}");
        assert_eq!(
            t.expect("table"),
            "| | Sales |\n|---|---|\n| Mon | 3 |\n| Tue | 4 |"
        );
    }
}
