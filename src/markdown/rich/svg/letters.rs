//! The letters that markup writes as `&name;`.

/// Text with its `&...;` turned into the letters they stand for.
pub fn letters(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let end = rest.bytes().take(10).position(|b| b == b';');
        let letter = end.and_then(|e| letter(&rest[..e]));
        match (letter, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => out.push('&'),
        }
    }
    out.push_str(rest);
    // Letters no picture may hold.
    out.retain(|c| !c.is_control() || matches!(c, '\n' | '\t'));
    out
}

fn letter(name: &str) -> Option<char> {
    if let Some(n) = name.strip_prefix('#') {
        let code = match n.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16),
            None => n.parse(),
        };
        return code.ok().and_then(char::from_u32);
    }
    const NAMES: [(&str, char); 26] = [
        ("amp", '&'),
        ("lt", '<'),
        ("gt", '>'),
        ("quot", '"'),
        ("apos", '\''),
        ("nbsp", '\u{a0}'),
        ("rarr", '\u{2192}'),
        ("larr", '\u{2190}'),
        ("uarr", '\u{2191}'),
        ("darr", '\u{2193}'),
        ("harr", '\u{2194}'),
        ("mdash", '\u{2014}'),
        ("ndash", '\u{2013}'),
        ("hellip", '\u{2026}'),
        ("middot", '\u{b7}'),
        ("bull", '\u{2022}'),
        ("times", '\u{d7}'),
        ("deg", '\u{b0}'),
        ("copy", '\u{a9}'),
        ("le", '\u{2264}'),
        ("ge", '\u{2265}'),
        ("ne", '\u{2260}'),
        ("check", '\u{2713}'),
        ("euro", '\u{20ac}'),
        ("laquo", '\u{ab}'),
        ("raquo", '\u{bb}'),
    ];
    let found = NAMES.iter().find(|(n, _)| *n == name);
    found.map(|(_, c)| *c)
}

#[cfg(test)]
mod tests {
    use super::letters;

    #[test]
    fn names_and_numbers_become_letters() {
        assert_eq!(
            letters("a & b &amp; &#169; &#x41; &rarr; &nope;"),
            "a & b & \u{a9} A \u{2192} &nope;"
        );
    }
}
