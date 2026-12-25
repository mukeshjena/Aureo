//! Files written by a command: `cat > a.html <<'EOF'` and what follows. The app saves them
//! itself, which is quicker than a shell, works on every system, and knows no longest line.

/// What the files of a command are, and what is left for the shell.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Written {
    pub files: Vec<File>,
    /// Folders the command makes, besides those of the files.
    pub dirs: Vec<String>,
    /// The commands after the files; they start in the project folder.
    pub rest: String,
    /// The last file has no end yet.
    pub open: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct File {
    pub path: String,
    pub content: String,
    /// Add to the end of the file instead of replacing it.
    pub append: bool,
}

/// A path that means the same to the app as to the shell.
fn plain(path: &str) -> Option<String> {
    let path = path.trim_matches(['"', '\'']);
    let odd = |c: char| "$*?~`|&;<>(){}\\\"'".contains(c) || c.is_control();
    let inside = !path.starts_with('/') && !path.split('/').any(|p| p == "..");
    let good = !path.is_empty() && !path.starts_with('-') && inside && !path.contains(odd);
    good.then(|| path.trim_start_matches("./").to_string())
}

/// The words of a line; quotes hold them together.
fn words(line: &str) -> Vec<&str> {
    let (mut out, mut from, mut quote) = (Vec::new(), None, None);
    for (i, c) in line.char_indices() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (None, '"' | '\'') => {
                quote = Some(c);
                from.get_or_insert(i);
            }
            (None, c) if c.is_whitespace() => {
                out.extend(from.take().map(|f| &line[f..i]));
            }
            _ => {
                from.get_or_insert(i);
            }
        }
    }
    out.extend(from.map(|f| &line[f..]));
    out
}

/// `cat > path <<'EOF'` in its usual spellings: path, whether it appends, the word that ends the
/// file, and whether the shell would fill in variables.
fn opening(line: &str) -> Option<(String, bool, String, bool)> {
    let (before, after) = line.split_once("<<")?;
    if after.starts_with(['<', '-']) {
        return None;
    }
    let after = after.trim_start();
    let quoted = after.starts_with(['"', '\'']);
    let mut later = words(after).into_iter();
    let end = later.next()?.trim_matches(['"', '\'']).to_string();
    let good = !end.is_empty() && end.chars().all(|c| c.is_alphanumeric() || "_-".contains(c));
    // `>x` and `> x` are the same.
    let spaced = |s: &str| {
        s.replace(">>", " \u{1} ")
            .replace('>', " > ")
            .replace('\u{1}', ">>")
    };
    let (before, after) = (spaced(before), spaced(&later.collect::<Vec<_>>().join(" ")));
    let mut all = words(&before);
    all.extend(words(&after));
    let (path, append) = match all[..] {
        ["cat", way @ (">" | ">>"), path] => (path, way == ">>"),
        ["tee", path] | ["tee", path, ">", "/dev/null"] => (path, false),
        ["tee", "-a", path] | ["tee", "-a", path, ">", "/dev/null"] => (path, true),
        _ => return None,
    };
    good.then_some((plain(path)?, append, end, !quoted))
}

/// Kinds of files in which `$` is never meant for the shell.
fn is_code(path: &str) -> bool {
    const KINDS: [&str; 25] = [
        "html", "css", "js", "mjs", "cjs", "ts", "jsx", "tsx", "json", "py", "md", "svg", "vue",
        "svelte", "astro", "php", "rb", "go", "rs", "java", "kt", "sql", "scss", "xml", "txt",
    ];
    let ext = path.rsplit_once('.').map_or("", |(_, e)| e);
    KINDS.contains(&ext)
}

/// What the shell makes of a file whose end word has no quotes: a backslash before `$`, a
/// backtick or another backslash only protects it. Without one before `$` or a backtick the model did
/// not think of the shell, and every backslash is meant for the file.
fn unescaped(content: String) -> String {
    if !content.contains("\\`") && !content.contains("\\$") {
        return content;
    }
    let mut out = String::with_capacity(content.len());
    let mut all = content.chars().peekable();
    while let Some(c) = all.next() {
        match all.next_if(|n| c == '\\' && matches!(n, '$' | '`' | '\\')) {
            Some(kept) => out.push(kept),
            None => out.push(c),
        }
    }
    out
}

/// A line that only makes or enters folders: the folders made, and the one entered.
fn folders(line: &str) -> Option<(Vec<String>, Option<String>)> {
    let (mut made, mut into) = (Vec::new(), None::<String>);
    let under = |into: &Option<String>, p: String| match into {
        Some(d) => format!("{d}/{p}"),
        None => p,
    };
    for part in line.split("&&") {
        match words(part)[..] {
            ["mkdir", "-p", ref dirs @ ..] | ["mkdir", ref dirs @ ..] if !dirs.is_empty() => {
                for d in dirs {
                    made.push(under(&into, plain(d)?));
                }
            }
            ["cd", dir] => into = Some(under(&into, plain(dir)?)),
            _ => return None,
        }
    }
    Some((made, into))
}

/// Whether a line begins to write a file inside the folder: its name, and the word that ends it.
pub fn begins(line: &str) -> Option<(String, String)> {
    let line = line.trim();
    if !line.contains("<<") {
        return None;
    }
    let (lead, last) = line.rsplit_once("&&").unwrap_or(("", line));
    if !lead.is_empty() {
        folders(lead.trim())?;
    }
    let (path, _, end, _) = opening(last.trim())?;
    let inside = !path.starts_with(['/', '~']) && !path.contains("..") && is_code(&path);
    inside.then_some((path, end))
}

/// Takes the files out of a command, as far as they stand at its beginning: what a file is made
/// from may depend on the commands before it.
pub fn split(command: &str) -> Written {
    let mut out = Written::default();
    let mut dir = String::new();
    let mut lines = command.lines();
    let mut left = command;
    let within = |dir: &str, path: String| match dir {
        "" => path,
        d => format!("{d}/{path}"),
    };
    loop {
        let here = left;
        let Some(line) = lines.next() else { break };
        left = left.get(line.len()..).unwrap_or_default();
        left = left
            .trim_start_matches('\r')
            .strip_prefix('\n')
            .unwrap_or(left);
        let bare = line.trim();
        if bare.is_empty()
            || bare.starts_with('#')
            || matches!(bare, "set -e" | "```bash" | "```sh" | "```")
        {
            continue;
        }
        // `mkdir -p css && cat > css/a.css <<'EOF'`
        let (lead, last) = match bare
            .contains("<<")
            .then(|| bare.rsplit_once("&&"))
            .flatten()
        {
            Some((lead, last)) => (lead.trim(), last.trim()),
            None if bare.contains("<<") => ("", bare),
            None => (bare, ""),
        };
        let made = match lead {
            "" => Some((Vec::new(), None)),
            lead => folders(lead),
        };
        let open = opening(last);
        let known = made.filter(|_| last.is_empty() || open.is_some());
        let Some((made, into)) = known else {
            left = here;
            break;
        };
        let mut content = String::new();
        let mut closed = true;
        if let Some((path, _, end, filled)) = &open {
            closed = false;
            for line in lines.by_ref() {
                let whole = line.len();
                left = left.get(whole..).unwrap_or_default();
                left = left
                    .trim_start_matches('\r')
                    .strip_prefix('\n')
                    .unwrap_or(left);
                if line.trim_end() == end {
                    closed = true;
                    break;
                }
                content.push_str(line);
                content.push('\n');
            }
            // The shell would put values in here, so it has to write this one.
            if *filled && !is_code(path) && content.contains(['$', '`']) {
                left = here;
                break;
            }
        }
        out.dirs.extend(made.into_iter().map(|d| within(&dir, d)));
        if let Some(into) = into {
            dir = within(&dir, into);
        }
        if let Some((path, append, _, filled)) = open {
            let path = within(&dir, path);
            let content = if filled { unescaped(content) } else { content };
            out.files.push(File {
                path,
                content,
                append,
            });
        }
        if !closed {
            out.open = true;
            break;
        }
    }
    if out.files.is_empty() {
        return Written {
            rest: command.to_string(),
            ..Written::default()
        };
    }
    let rest = left.trim().trim_end_matches("```").trim_end();
    out.rest = match (rest, dir.as_str()) {
        ("", _) => String::new(),
        (rest, "") => rest.to_string(),
        (rest, dir) => format!("cd \"{dir}\"\n{rest}"),
    };
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, content: &str) -> File {
        File {
            path: path.into(),
            content: content.into(),
            append: false,
        }
    }

    #[test]
    fn files_are_taken_out_and_the_rest_is_left() {
        let w = split("mkdir -p shop/css && cd shop\ncat > index.html <<'EOF'\n<a>$5 `x`</a>\n\n  <b>\nEOF\n\n# styles\ncat <<\"END\" > css/a.css\na{}\nEND\ncat >> notes.txt <<EOF\nmore\nEOF\nnode --check js/app.js\nls\n");
        assert_eq!(w.dirs, ["shop/css"]);
        assert_eq!(
            w.files[..2],
            [
                file("shop/index.html", "<a>$5 `x`</a>\n\n  <b>\n"),
                file("shop/css/a.css", "a{}\n"),
            ]
        );
        assert!(w.files[2].append && w.files[2].path == "shop/notes.txt");
        assert_eq!(w.rest, "cd \"shop\"\nnode --check js/app.js\nls");
        assert!(!w.open);
    }

    #[test]
    fn what_the_shell_must_do_stays_with_it() {
        for command in [
            "npm test",
            "npm create vite\ncat > a.js <<'EOF'\nx\nEOF",
            "cat > $HOME/a.txt <<'EOF'\nx\nEOF",
            "cat > run.sh <<EOF\necho $PATH\nEOF",
            "cat > ../a.txt <<'EOF'\nx\nEOF",
            "python - <<'EOF'\nprint(1)\nEOF",
            "cat > a.txt <<'EOF' && ls\nx\nEOF",
            "cat a.txt | sort <<'EOF'\nx\nEOF",
        ] {
            let w = split(command);
            assert!(w.files.is_empty() && w.rest == command, "{command}");
        }
        let w = split("cat > a.js <<EOF\nlet a = `${b}`\nEOF\ncat > b.env <<EOF\nHOME=$HOME\nEOF");
        assert_eq!(w.files, [file("a.js", "let a = `${b}`\n")]);
        assert_eq!(w.rest, "cat > b.env <<EOF\nHOME=$HOME\nEOF");
    }

    #[test]
    fn backslashes_for_the_shell_do_not_reach_the_file() {
        let of = |command: &str| split(command).files.remove(0).content;
        let page = r"x = \`${a} \${b}\`; y = /\\d/;";
        assert_eq!(
            of(&format!("cat > a.js <<EOF\n{page}\nEOF")),
            "x = `${a} ${b}`; y = /\\d/;\n"
        );
        // Quoted, or written without a thought of the shell: everything stays.
        assert_eq!(
            of(&format!("cat > a.js <<'EOF'\n{page}\nEOF")),
            format!("{page}\n")
        );
        let plain = r"a = '\\n' + `${b}`";
        assert_eq!(
            of(&format!("cat > a.js <<EOF\n{plain}\nEOF")),
            format!("{plain}\n")
        );
    }

    #[test]
    fn a_file_still_arriving_is_open() {
        let w = split("cat > a.html <<'EOF'\none\nEOF\ntee b.css <<'EOF' >/dev/null\na{");
        assert_eq!(w.files, [file("a.html", "one\n"), file("b.css", "a{\n")]);
        assert!(w.open && w.rest.is_empty());
        assert_eq!(split("cat >a.txt <<'E'\r\nx\r\nE\r\nls").rest, "ls");
    }
}
