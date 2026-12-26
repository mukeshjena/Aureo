//! Languages and tools the terminal can add by name, from the Market page and with `aureo add`.

pub use super::list::ALL;
use How::{Apt, Npm, Own, Pip};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Language,
    Framework,
    Tool,
    Data,
    Deploy,
}

/// How something is installed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum How {
    /// Packages of the system.
    Apt(&'static str),
    /// Packages of npm; Node.js comes first when it is missing.
    Npm(&'static str),
    Pip(&'static str),
    /// Shell lines that add it, and that remove it.
    Own(&'static str, &'static str),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tool {
    /// What it is called in `aureo add`.
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub kind: Kind,
    /// The file that shows it is there.
    pub file: &'static str,
    pub how: How,
}

/// One entry of the list.
pub const fn tool(
    kind: Kind,
    id: &'static str,
    name: &'static str,
    about: &'static str,
    file: &'static str,
    how: How,
) -> Tool {
    Tool {
        id,
        name,
        about,
        kind,
        file,
        how,
    }
}

/// About how much room a tool takes with all it brings, in MB; `None` for small ones and those
/// that vary. Counted on a fresh system.
pub fn takes(id: &str) -> Option<u32> {
    Some(match id {
        "node" => 200,
        "python" => 15,
        "c" => 390,
        "go" => 230,
        "rust" => 800,
        "java" => 310,
        "kotlin" => 400,
        "dotnet" => 600,
        "php" => 65,
        "ruby" => 55,
        "elixir" => 35,
        "r" => 120,
        "android" => 2000,
        "flutter" => 3000,
        "git" => 75,
        "gh" => 45,
        "search" => 10,
        "archive" => 8,
        "net" => 75,
        "editors" => 50,
        "shellcheck" => 20,
        "media" => 460,
        "pandoc" => 200,
        "pdf" => 280,
        "viewer" => 450,
        "ocr" => 80,
        "postgres" => 270,
        "mariadb" => 250,
        "redis" => 8,
        "data" => 330,
        "ml" => 140,
        _ => return None,
    })
}

/// Used by every recipe.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub const LIB: &str = r#"fresh() { [ -n "$(find /var/lib/apt/lists -maxdepth 1 -name '*Packages*' -mmin -2880 2>/dev/null | head -1)" ] || apt-get update; }
pkg() { fresh; apt-get install -y "$@"; }
nopkg() { apt-get purge -y "$@"; apt-get autoremove -y --purge; }
js() { command -v npm >/dev/null || aureo add node; node -v >/dev/null 2>&1 || pkg libatomic1; npm install -g --no-audit --no-fund "$@"; }
py() { command -v pip >/dev/null || aureo add python; pip install "$@"; }
"#;

/// The `aureo` command.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub const COMMAND: &str = r#"#!/bin/bash
# Adds languages and tools by name. Everything else in this terminal is plain Linux.
D=/usr/local/share/aureo
do_it() { bash -ec '. /usr/local/lib/aureo/lib; . "$0"; "$1"' "$D/$2" "$1"; }
usage() {
  printf '%s\n' "aureo list            what can be added" "aureo add NAME        add it" \
    "aureo remove NAME     remove it" "aureo update          bring everything up to date" "aureo find WORDS      look for other packages" "aureo work COMMAND    run it for a project in shared storage" "aureo open ADDRESS    open a web page"
}
c=$1; [ $# -gt 0 ] && shift
case "$c" in
  ""|help|-h|--help) usage ;;
  list)
    for f in "$D"/*; do ( . "$f"; m=' '; [ -e "/$FILE" ] && m='+'; printf ' %s %-11s %s\n' "$m" "${f##*/}" "$ABOUT" ); done ;;
  add)
    [ $# -gt 0 ] || { echo "Which one? See: aureo list" >&2; exit 2; }
    for t in "$@"; do
      if [ -f "$D/$t" ]; then
        ( . "$D/$t"; [ -e "/$FILE" ] ) && { echo "$t is already there."; continue; }
        do_it add "$t" || { echo "$t could not be added." >&2; exit 1; }
      else
        bash -ec '. /usr/local/lib/aureo/lib; pkg "$@"' aureo "$t" || exit 1
      fi
      echo "$t is ready."
    done
    bash /usr/local/lib/aureo/shims ;;
  remove|rm)
    [ $# -gt 0 ] || { echo "Which one?" >&2; exit 2; }
    for t in "$@"; do
      if [ -f "$D/$t" ]; then
        do_it drop "$t" || exit 1
        f=$(. "$D/$t"; echo "/$FILE")
        # Its program can also have come with a package that was added on its own.
        p=$([ -e "$f" ] && dpkg -S "$f" 2>/dev/null | cut -d: -f1 | head -1)
        [ -z "$p" ] || bash -ec '. /usr/local/lib/aureo/lib; nopkg "$@"' aureo "$p" || exit 1
        [ ! -e "$f" ] || { echo "$t could not be removed; $f is still there." >&2; exit 1; }
      else bash -ec '. /usr/local/lib/aureo/lib; nopkg "$@"' aureo "$t" || exit 1; fi
    done
    bash /usr/local/lib/aureo/shims ;;
  update)
    apt-get update && apt-get upgrade -y || exit 1
    if command -v npm >/dev/null; then npm update -g --no-audit --no-fund; fi
    if command -v rustup >/dev/null; then rustup update; fi
    if command -v uv >/dev/null; then pip install -U uv; fi
    bash /usr/local/lib/aureo/shims
    echo "Everything is up to date." ;;
  work) exec /usr/local/lib/aureo/work "$@" ;;
  find) bash -c '. /usr/local/lib/aureo/lib; fresh >/dev/null 2>&1'; 
    # The very name first, then names that start with it, short ones before long ones.
    apt-cache search --names-only -- "$*" \
      | awk -v q="$1" '{ s = $1 == q ? 0 : index($1, q) == 1 ? 1 : 2; print s, length($1), $0 }' \
      | sort -s -n -k1,1 -k2,2 | cut -d' ' -f3- | head -60 ;;
  which)
    for f in "$D"/*; do ( . "$f"; [ "${FILE##*/}" = "$1" ] || [ "${f##*/}" = "$1" ] ) && { echo "${f##*/}"; exit; }; done
    apt-cache show --no-all-versions -- "$1" 2>/dev/null | grep -q '^Package:' && echo "$1" ;;
  open) xdg-open "$1" ;;
  *) echo "aureo does not know \"$c\"." >&2; usage >&2; exit 2 ;;
esac
"#;

/// The file that tells the `aureo` command about a tool.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub fn recipe(t: &Tool) -> String {
    let (add, drop) = match t.how {
        Apt(p) => (format!("pkg {p}"), format!("nopkg {p}")),
        Npm(p) => (format!("js {p}"), format!("npm rm -g {p}")),
        Pip(p) => (format!("py {p}"), format!("pip uninstall -y {p}")),
        Own(a, d) => (a.to_string(), d.to_string()),
    };
    format!(
        "FILE={}\nABOUT=\"{}\"\nadd() {{\n{add}\n}}\ndrop() {{\n{drop}\n}}\n",
        t.file, t.about
    )
}

/// Whether a file of the phone's system is there. Links in it lead to places only it knows.
fn there(file: &str) -> bool {
    let home = super::super::machine::home();
    let root = home.parent();
    root.is_some_and(|r| std::fs::symlink_metadata(r.join(file)).is_ok())
}

pub fn has(t: &Tool) -> bool {
    there(t.file)
}

/// A package of the system.
pub fn has_package(name: &str) -> bool {
    let of = |end: &str| there(&format!("var/lib/dpkg/info/{name}{end}.list"));
    of("") || of(":arm64") || of(":amd64")
}

/// A name that can be put into a command as it is.
pub fn is_name(word: &str) -> bool {
    !word.is_empty()
        && !word.starts_with('-')
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
}

/// Packages in the answer of `aureo find`: name and what it is.
pub fn found(printed: &str) -> Vec<(String, String)> {
    printed
        .lines()
        .filter_map(|l| l.split_once(" - "))
        .map(|(n, a)| (n.trim().to_string(), a.trim().to_string()))
        .filter(|(n, _)| is_name(n) && !ALL.iter().any(|t| t.id == n))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_a_name_of_its_own_and_a_whole_recipe() {
        for (i, t) in ALL.iter().enumerate() {
            assert!(is_name(t.id), "{}", t.id);
            assert!(!ALL[..i].iter().any(|o| o.id == t.id), "{}", t.id);
            assert!(!t.file.starts_with('/') && !t.about.contains(['"', '$', '`']));
            let r = recipe(t);
            assert!(r.contains("add() {\n") && r.contains("drop() {\n"), "{r}");
        }
        let of = |id| {
            ALL.iter()
                .find(|t| t.id == id)
                .map(recipe)
                .unwrap_or_default()
        };
        // PowerPoint is not among the system's packages, and what it needs comes from there.
        let office = of("office");
        assert!(office.contains("py python-pptx") && office.contains("python3-docx"));
        assert!(of("pdf").contains("pkg weasyprint"));
        assert!(of("typescript").contains("js typescript tsx") && of("flask").contains("py flask"));
    }

    #[test]
    fn packages_are_read_from_the_search() {
        let l = found("cowsay - configurable talking cow\nbad;name - x\nnothing here\n");
        assert_eq!(
            l,
            [("cowsay".to_string(), "configurable talking cow".to_string())]
        );
        assert!(!is_name("a b") && !is_name("-x") && is_name("g++") && is_name("lib-x.1"));
    }
}
