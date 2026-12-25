//! Small dependency-free syntax highlighter for fenced code blocks.
//!
//! It is a single-pass lexer (comments, strings, numbers, keywords, calls, types) that works
//! well enough across the common languages without shipping grammars.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tok {
    Plain,
    Keyword,
    Str,
    Num,
    Comment,
    Func,
    Type,
}

impl Tok {
    /// CSS class for the token, empty for plain text.
    pub fn class(self) -> &'static str {
        match self {
            Tok::Plain => "",
            Tok::Keyword => "tk-kw",
            Tok::Str => "tk-str",
            Tok::Num => "tk-num",
            Tok::Comment => "tk-com",
            Tok::Func => "tk-fn",
            Tok::Type => "tk-ty",
        }
    }
}

#[rustfmt::skip]
const C_LIKE: &[&str] = &[
    "if", "else", "for", "while", "do", "switch", "case", "default", "break", "continue",
    "return", "fn", "func", "function", "def", "class", "struct", "enum", "trait", "impl",
    "interface", "type", "typedef", "let", "var", "const", "static", "pub", "public", "private",
    "protected", "mut", "use", "import", "export", "from", "package", "module", "mod", "new",
    "this", "self", "super", "true", "false", "null", "nil", "None", "True", "False", "match",
    "async", "await", "try", "catch", "finally", "throw", "throws", "yield", "in", "of", "as",
    "is", "not", "and", "or", "with", "pass", "lambda", "where", "extends", "implements",
    "override", "final", "abstract", "void", "int", "float", "double", "char", "bool", "string",
    "long", "short", "unsigned", "signed", "usize", "isize", "u8", "u16", "u32", "u64", "i8",
    "i16", "i32", "i64", "f32", "f64", "str", "String", "Self", "fun", "val", "object", "when",
    "go", "defer", "chan", "range", "select", "namespace", "using", "typeof", "instanceof",
    "delete", "undefined", "elif", "except", "raise", "global", "nonlocal", "del", "assert",
    "unsafe", "dyn", "ref", "move", "loop", "crate", "extern", "volatile", "inline", "template",
];

#[rustfmt::skip]
const SHELL: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "while", "do", "done", "case", "esac", "in",
    "function", "return", "exit", "export", "local", "readonly", "echo", "cd", "source",
    "sudo", "true", "false", "set", "unset", "shift", "trap", "eval", "exec",
];

#[rustfmt::skip]
const SQL: &[&str] = &[
    "select", "from", "where", "insert", "into", "values", "update", "set", "delete", "create",
    "table", "drop", "alter", "add", "join", "left", "right", "inner", "outer", "on", "group",
    "by", "order", "having", "limit", "offset", "as", "and", "or", "not", "null", "is", "in",
    "like", "distinct", "union", "primary", "key", "foreign", "references", "index", "view",
    "SELECT", "FROM", "WHERE", "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "CREATE",
    "TABLE", "DROP", "ALTER", "ADD", "JOIN", "LEFT", "RIGHT", "INNER", "OUTER", "ON", "GROUP",
    "BY", "ORDER", "HAVING", "LIMIT", "OFFSET", "AS", "AND", "OR", "NOT", "NULL", "IS", "IN",
    "LIKE", "DISTINCT", "UNION", "PRIMARY", "KEY", "FOREIGN", "REFERENCES", "INDEX", "VIEW",
];

const JSON_WORDS: &[&str] = &["true", "false", "null"];

#[derive(Clone, Copy)]
struct Syntax {
    words: &'static [&'static str],
    line: &'static [&'static str],
    block: bool,
    single_quote: bool,
    backtick: bool,
    calls: bool,
    char_only: bool,
}

fn syntax_for(lang: &str) -> Syntax {
    let l = lang.to_ascii_lowercase();
    let mut s = Syntax {
        words: C_LIKE,
        line: &["//"],
        block: true,
        single_quote: true,
        backtick: true,
        calls: true,
        char_only: false,
    };
    match l.as_str() {
        "rust" | "rs" => s.char_only = true,
        "python" | "py" | "ruby" | "rb" | "yaml" | "yml" | "toml" | "r" | "perl" | "make" => {
            s.line = &["#"];
            s.block = false;
        }
        "bash" | "sh" | "shell" | "zsh" | "console" | "powershell" | "ps1" | "dockerfile" => {
            s.words = SHELL;
            s.line = &["#"];
            s.block = false;
        }
        "sql" | "mysql" | "postgresql" | "sqlite" => {
            s.words = SQL;
            s.line = &["--"];
        }
        "json" | "jsonc" => {
            s.words = JSON_WORDS;
            s.line = &[];
            s.block = false;
            s.single_quote = false;
            s.calls = false;
        }
        "html" | "xml" | "svg" => {
            s.line = &[];
            s.block = false;
            s.calls = false;
        }
        "css" | "scss" => {
            s.line = &[];
            s.calls = false;
        }
        _ => {}
    }
    s
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '$'
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn push(out: &mut Vec<(Tok, String)>, kind: Tok, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some((k, t)) = out.last_mut() {
        if *k == kind && kind == Tok::Plain {
            t.push_str(text);
            return;
        }
    }
    out.push((kind, text.to_string()));
}

/// Splits `src` into classified runs; concatenating them gives back `src` exactly.
pub fn highlight(lang: &str, src: &str) -> Vec<(Tok, String)> {
    if matches!(
        lang.to_ascii_lowercase().as_str(),
        "" | "text" | "txt" | "plain" | "plaintext" | "markdown" | "md" | "log" | "output"
    ) {
        return vec![(Tok::Plain, src.to_string())];
    }
    let syn = syntax_for(lang);
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let mut out: Vec<(Tok, String)> = Vec::new();
    let mut i = 0;
    let collect = |a: usize, b: usize| -> String { chars[a..b].iter().collect() };
    while i < n {
        let c = chars[i];
        let rest_starts = |p: &str| -> bool {
            let pc: Vec<char> = p.chars().collect();
            i + pc.len() <= n && chars[i..i + pc.len()] == pc[..]
        };
        if syn.line.iter().any(|p| rest_starts(p)) {
            let mut j = i;
            while j < n && chars[j] != '\n' {
                j += 1;
            }
            push(&mut out, Tok::Comment, &collect(i, j));
            i = j;
        } else if syn.block && rest_starts("/*") {
            let mut j = i + 2;
            while j < n && !(chars[j] == '*' && j + 1 < n && chars[j + 1] == '/') {
                j += 1;
            }
            let end = (j + 2).min(n);
            push(&mut out, Tok::Comment, &collect(i, end));
            i = end;
        } else if c == '"' || (c == '\'' && syn.single_quote) || (c == '`' && syn.backtick) {
            let q = c;
            let mut j = i + 1;
            while j < n && chars[j] != q && !(chars[j] == '\n' && q != '`') {
                if chars[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            let end = if j < n && chars[j] == q {
                j + 1
            } else {
                j.min(n)
            };
            // A lone apostrophe (lifetime, contraction) is not a string.
            let is_string = q != '\''
                || (end > i + 1
                    && end <= n
                    && chars[end - 1] == '\''
                    && (!syn.char_only || end - i <= 4));
            if is_string {
                push(&mut out, Tok::Str, &collect(i, end));
                i = end;
            } else {
                push(&mut out, Tok::Plain, &collect(i, i + 1));
                i += 1;
            }
        } else if c.is_ascii_digit() {
            let mut j = i;
            while j < n && (chars[j].is_alphanumeric() || chars[j] == '.' || chars[j] == '_') {
                j += 1;
            }
            push(&mut out, Tok::Num, &collect(i, j));
            i = j;
        } else if is_ident_start(c) {
            let mut j = i;
            while j < n && is_ident(chars[j]) {
                j += 1;
            }
            let word = collect(i, j);
            let mut k = j;
            while k < n && (chars[k] == ' ' || chars[k] == '\t') {
                k += 1;
            }
            let kind = if syn.words.contains(&word.as_str()) {
                Tok::Keyword
            } else if syn.calls && k < n && chars[k] == '(' {
                Tok::Func
            } else if word.chars().next().is_some_and(|f| f.is_uppercase()) && word.len() > 1 {
                Tok::Type
            } else {
                Tok::Plain
            };
            push(&mut out, kind, &word);
            i = j;
        } else {
            push(&mut out, Tok::Plain, &collect(i, i + 1));
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn join(v: &[(Tok, String)]) -> String {
        v.iter().map(|(_, t)| t.as_str()).collect()
    }

    #[test]
    fn round_trips_text() {
        let src = "fn main() {\n    let x = 42; // hi\n    println!(\"a\\\"b\");\n}\n";
        assert_eq!(join(&highlight("rust", src)), src);
    }

    #[test]
    fn classifies_basic_tokens() {
        let v = highlight("python", "def f(x): return 'a' # c\n");
        assert!(v.contains(&(Tok::Keyword, "def".to_string())));
        assert!(v.contains(&(Tok::Func, "f".to_string())));
        assert!(v.contains(&(Tok::Str, "'a'".to_string())));
        assert!(v
            .iter()
            .any(|(k, t)| *k == Tok::Comment && t.starts_with("# c")));
    }

    #[test]
    fn unterminated_input_never_panics() {
        for s in ["\"abc", "/* x", "'", "`", "0x", "\\", "a\u{1F600}b"] {
            assert_eq!(join(&highlight("js", s)), s);
        }
    }

    #[test]
    fn lifetime_is_not_a_string() {
        let v = highlight("rust", "fn f<'a>(x: &'a str) {}");
        assert!(!v.iter().any(|(k, _)| *k == Tok::Str));
    }
}
