//! Keeps a small example from freezing the app. On a phone an example shares its thread with the
//! app, so a loop that never ends would stop everything. Every loop gets a check of the time it
//! has been running for, and ends with an error when that is too long.

/// The function the checks call; it lives in `assets/rich/frame.js`.
const CHECK: &str = "__aureoOk()";

/// Adds the checks to all scripts of a page.
pub fn guard_page(html: &str) -> String {
    let mut out = String::with_capacity(html.len() + 200);
    let mut rest = html;
    let low = |s: &str| s.to_ascii_lowercase();
    loop {
        let Some(at) = low(rest).find("<script") else {
            out.push_str(rest);
            return out;
        };
        let Some(open) = rest[at..].find('>').map(|e| at + e + 1) else {
            out.push_str(rest);
            return out;
        };
        let end = low(&rest[open..])
            .find("</script")
            .map_or(rest.len(), |e| open + e);
        out.push_str(&rest[..open]);
        out.push_str(&guard(&rest[open..end]));
        rest = &rest[end..];
        if rest.is_empty() {
            return out;
        }
        // Past the closing tag's name, so that the same one is not found again.
        out.push_str(&rest[..8]);
        rest = &rest[8..];
    }
}

/// What a piece of a script is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Piece {
    Word,
    /// A single sign.
    Sign(char),
    /// Text, comments and patterns, which are passed over.
    Other,
    Space,
}

/// Cuts a script into pieces. It knows just enough to not look for loops inside of texts.
fn pieces(js: &str) -> Vec<(Piece, &str)> {
    let mut out: Vec<(Piece, &str)> = Vec::new();
    let b = js.as_bytes();
    let mut i = 0;
    // Brackets that were opened inside a `${` of a template, for each template around.
    let mut templates: Vec<usize> = Vec::new();
    while i < b.len() {
        let from = i;
        let c = js[i..].chars().next().unwrap_or(' ');
        let two = js.get(i..i + 2).unwrap_or_default();
        let piece = if c.is_whitespace() {
            i += c.len_utf8();
            Piece::Space
        } else if c.is_alphanumeric() || c == '_' || c == '$' {
            while let Some(c) = js[i..].chars().next() {
                if !(c.is_alphanumeric() || c == '_' || c == '$') {
                    break;
                }
                i += c.len_utf8();
            }
            Piece::Word
        } else if two == "//" {
            i = js[i..].find('\n').map_or(b.len(), |e| i + e);
            Piece::Space
        } else if two == "/*" {
            i = js[i..].find("*/").map_or(b.len(), |e| i + e + 2);
            Piece::Space
        } else if c == '"' || c == '\'' {
            i += 1;
            while i < b.len() && b[i] != c as u8 && b[i] != b'\n' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
            Piece::Other
        } else if c == '`' || (c == '}' && templates.last() == Some(&0)) {
            if c == '}' {
                templates.pop();
            }
            i += 1;
            while i < b.len() && b[i] != b'`' {
                if b[i] == b'$' && b.get(i + 1) == Some(&b'{') {
                    templates.push(0);
                    i += 1;
                    break;
                }
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
            Piece::Other
        } else if c == '/' && pattern_here(&out) {
            i += 1;
            let mut set = false;
            while i < b.len() && b[i] != b'\n' && (set || b[i] != b'/') {
                match b[i] {
                    b'\\' => i += 1,
                    b'[' => set = true,
                    b']' => set = false,
                    _ => {}
                }
                i += 1;
            }
            i += 1;
            Piece::Other
        } else {
            i += c.len_utf8();
            if let Some(open) = templates.last_mut() {
                match c {
                    '{' => *open += 1,
                    '}' => *open = open.saturating_sub(1),
                    _ => {}
                }
            }
            Piece::Sign(c)
        };
        i = i.min(b.len());
        while !js.is_char_boundary(i) {
            i += 1;
        }
        out.push((piece, &js[from..i]));
    }
    out
}

/// Whether a `/` begins a pattern and is not a division, seen by what stands before it.
fn pattern_here(before: &[(Piece, &str)]) -> bool {
    match before.iter().rev().find(|(p, _)| *p != Piece::Space) {
        None => true,
        Some((Piece::Sign(c), _)) => !matches!(c, ')' | ']' | '}'),
        Some((Piece::Word, w)) => matches!(*w, "return" | "typeof" | "case" | "in" | "of"),
        Some(_) => false,
    }
}

/// Adds the check to the condition of every `while` and `for`.
pub fn guard(js: &str) -> String {
    let all = pieces(js);
    // What is put in front of a piece.
    let mut before = vec![String::new(); all.len() + 1];
    let next = |mut i: usize| {
        while all.get(i).is_some_and(|p| p.0 == Piece::Space) {
            i += 1;
        }
        i
    };
    for i in 0..all.len() {
        let (Piece::Word, word) = all[i] else {
            continue;
        };
        if !matches!(word, "while" | "for") {
            continue;
        }
        // `x.for` and `{ for: 1 }` are no loops; the second has no bracket behind it.
        let named = all[..i].iter().rev().find(|p| p.0 != Piece::Space);
        if named.is_some_and(|p| p.0 == Piece::Sign('.')) {
            continue;
        }
        let mut open = next(i + 1);
        if all.get(open).is_some_and(|p| p.1 == "await") {
            open = next(open + 1);
        }
        if all.get(open).map(|p| p.0) != Some(Piece::Sign('(')) {
            continue;
        }
        let (mut deep, mut parts, mut close) = (0, Vec::new(), None);
        for (k, (p, _)) in all.iter().enumerate().skip(open) {
            match p {
                Piece::Sign('(' | '[' | '{') => deep += 1,
                Piece::Sign(')' | ']' | '}') => {
                    deep -= 1;
                    if deep == 0 {
                        close = Some(k);
                        break;
                    }
                }
                Piece::Sign(';') if deep == 1 => parts.push(k),
                _ => {}
            }
        }
        let Some(close) = close else { continue };
        let (from, to) = match (word, &parts[..]) {
            ("while", _) => (open, close),
            ("for", [a, b]) => (*a, *b),
            // `for (x of list)` ends with its list.
            _ => continue,
        };
        if next(from + 1) == to {
            before[to].insert_str(0, CHECK);
        } else {
            before[from + 1].push_str(&format!("{CHECK}&&("));
            before[to].insert(0, ')');
        }
    }
    let mut out = String::with_capacity(js.len() + 64);
    for (i, (_, text)) in all.iter().enumerate() {
        out.push_str(&before[i]);
        out.push_str(text);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loops_are_checked() {
        assert_eq!(guard("while(true){}"), "while(__aureoOk()&&(true)){}");
        assert_eq!(
            guard("for (let i=0; i<n; i++) x();"),
            "for (let i=0;__aureoOk()&&( i<n); i++) x();"
        );
        assert_eq!(guard("for(;;){}"), "for(;__aureoOk();){}");
        assert_eq!(
            guard("do { a() } while (b || c)"),
            "do { a() } while (__aureoOk()&&(b || c))"
        );
        assert_eq!(guard("while(a){while(b){}}").matches(CHECK).count(), 2);
    }

    #[test]
    fn everything_else_stays_as_it_is() {
        for same in [
            "for (const x of list) f(x)",
            "for (k in o) {}",
            "var s = 'while(1)', t = \"for(;;)\";",
            "// while(1)\n/* for(;;) */ a / b / c",
            "x = /while(1)/.test(y); z.for(1)",
            "t = `a ${ {b: 1}.b } while(1) ${c}`",
            "o = { while: 1, \u{e9}t\u{e9}: 2 }",
        ] {
            assert_eq!(guard(same), same);
        }
        // Loops between the texts of a template are found.
        assert!(guard("t=`${f(()=>{while(1){}})}`").contains(CHECK));
    }

    #[test]
    fn only_the_scripts_of_a_page_change() {
        let page = "<p>while(1)</p><script>while(1);</script><b>for(;;)</b><SCRIPT>for(;;);";
        assert_eq!(
            guard_page(page),
            "<p>while(1)</p><script>while(__aureoOk()&&(1));</script><b>for(;;)</b><SCRIPT>for(;__aureoOk(););"
        );
        assert_eq!(guard_page("no script"), "no script");
        // Broken text does not stop it.
        guard("'\\");
        guard("`${");
        guard("/\\");
    }
}
