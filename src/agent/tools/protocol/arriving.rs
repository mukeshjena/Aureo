//! A reply that is still arriving, or that broke off.

use super::body::attr;
use super::body::heredoc::{self, Written};
use super::place::{close, next_tag};
use super::{dialect, Action, Parsed, BLOCK, OPEN};

/// A block without an end. Files a command wrote before that are kept, and the last of them is
/// carried on like any other.
pub fn broken_off(name: &str, rest: &str, out: &mut Parsed) {
    let found = match name {
        "run" => heredoc::split(rest.trim_start_matches(['\r', '\n'])),
        _ => Written::default(),
    };
    let mut files = found.files;
    let last = if found.open { files.pop() } else { None };
    if files.is_empty() && last.is_none() {
        let why = format!("the last {name} was cut off; send it again");
        out.errors.push(why);
        return;
    }
    let action = |f: heredoc::File| match f.append {
        true => Action::Append {
            path: f.path,
            content: f.content,
        },
        false => Action::Write {
            path: f.path,
            content: f.content,
        },
    };
    out.actions.extend(files.into_iter().map(action));
    out.cut = last.map(|mut f| {
        // Only whole lines; the model goes on after the last one.
        if !rest.ends_with('\n') {
            let end = f.content.trim_end_matches('\n').rfind('\n');
            f.content.truncate(end.map_or(0, |n| n + 1));
        }
        action(f)
    });
    if out.cut.is_none() {
        let why = "the commands after the files were cut off; send only those again";
        out.errors.push(why.into());
    }
}

/// The file the model is writing right now and what it holds so far.
pub fn arriving(partial: &str) -> Option<(String, String)> {
    let (op, path) = writing(partial)?;
    let partial = &*dialect::native(partial);
    let tag = partial.rfind(&format!("{OPEN}{op}"))?;
    let body = &partial[tag + close(&partial[tag..])? + 1..];
    let body = body.trim_start_matches(['\r', '\n']);
    match op {
        "run" => heredoc::split(body).files.pop().map(|f| (path, f.content)),
        _ => Some((path, body.to_string())),
    }
}

/// The file the model is writing right now, while the reply is still streaming.
pub fn writing(partial: &str) -> Option<(&'static str, String)> {
    let partial = &*dialect::native(partial);
    let mut at = 0;
    let mut open = None;
    while let Some(pos) = next_tag(partial, at) {
        let after = &partial[pos + OPEN.len()..];
        let close = close(after)?;
        for name in BLOCK {
            if after.starts_with(name) && !partial[pos..].contains(&format!("</aureo:{name}>")) {
                open = attr(&after[..close], "path").map(|p| (name, p));
            }
        }
        if after.starts_with("run") && !partial[pos..].contains("</aureo:run>") {
            let body = after[close + 1..].trim_start_matches(['\r', '\n']);
            let found = heredoc::split(body);
            let last = found.files.last().filter(|_| found.open);
            open = last.map(|f| ("run", f.path.clone()));
        }
        at = pos + OPEN.len();
    }
    open
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    #[test]
    fn files_of_a_command_that_broke_off_are_kept() {
        let reply = "I build it.\n<aureo:run about=\"Write the pages\">\nmkdir -p css\ncat > index.html <<'EOF'\n<h1>\nEOF\ncat > css/a.css <<'EOF'\na{}\nb{co";
        assert_eq!(writing(reply), Some(("run", "css/a.css".into())));
        assert_eq!(
            arriving(reply),
            Some(("css/a.css".into(), "a{}\nb{co\n".into()))
        );
        let p = parse(reply);
        assert!(p.errors.is_empty() && p.actions.len() == 1, "{p:?}");
        assert!(
            matches!(&p.cut, Some(Action::Write { path, content }) if path == "css/a.css" && content == "a{}\n")
        );
        let p = parse(&format!("{reply}lor:red}}\nEOF\nnpm te"));
        assert!(p.cut.is_none() && p.actions.len() == 2 && p.errors.len() == 1);
        assert_eq!(parse("<aureo:run>\nnpm te").errors.len(), 1);
    }
}
