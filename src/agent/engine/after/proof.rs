//! Code that has to be compiled counts as finished only after its own build or tests ran.

/// Endings of code that does nothing until a tool has built it.
const COMPILED: [&str; 16] = [
    "ts", "tsx", "jsx", "vue", "svelte", "astro", "kt", "kts", "java", "swift", "rs", "go", "cs",
    "razor", "dart", "cpp",
];
/// Words of commands that build, check or start a program.
const PROOF: [&str; 19] = [
    "build", "test", "tsc", "check", "analyze", "assemble", "compile", "bundle", "run", "lint",
    "clippy", "vet", "javac", "kotlinc", "g++", "gcc", "make", "package", "vitest",
];

/// Said once to a model that ends without having built.
pub const BUILD_IT: &str = "You changed code that has to be built, and have neither built nor tested it since. \
Do it now with the project's own command, fix what it reports until it passes, and only then end. If it cannot \
be built on this device, check what can be (types, analysis, tests) and tell the person plainly what was not \
tried. End with your message about the whole work, not about this.";

pub fn is_compiled(path: &str) -> bool {
    let end = path.rsplit_once('.').map_or("", |(_, e)| e).to_lowercase();
    COMPILED.contains(&end.as_str()) && !path.ends_with(".d.ts")
}

/// Whether a command that worked shows that the code does. What only writes files does not.
pub fn proves(line: &str) -> bool {
    let mut end: Option<String> = None;
    let mut found = false;
    for l in line.lines() {
        if let Some(mark) = &end {
            if l.trim() == mark {
                end = None;
            }
            continue;
        }
        if let Some((_, mark)) = l.split_once("<<") {
            let mark = mark.trim_start_matches('-').trim();
            let word = mark.split_whitespace().next().unwrap_or_default();
            end = Some(word.trim_matches(['\'', '"']).to_string());
            continue;
        }
        let words = l.split(|c: char| c.is_whitespace() || ":;&|/".contains(c));
        let is = |w: &str| {
            let w = w.to_lowercase();
            PROOF.iter().any(|p| w == *p || w.starts_with("assemble"))
        };
        found |= words.into_iter().any(is);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_build_or_test_proves_code() {
        for c in [
            "npm run build",
            "npx tsc --noEmit",
            "gradle assembleRelease",
            "dotnet test",
            "cd app && cargo check",
            "cat > a.ts <<'AUREO'\nx\nAUREO\nnpm test",
            "flutter analyze",
        ] {
            assert!(proves(c), "{c}");
        }
        for c in [
            "ls src",
            "npm install",
            "cat > a.ts <<'AUREO'\nnpm run build\nAUREO",
            "git status",
        ] {
            assert!(!proves(c), "{c}");
        }
        assert!(is_compiled("src/App.tsx") && is_compiled("a/Main.kt"));
        assert!(!is_compiled("app.js") && !is_compiled("types.d.ts") && !is_compiled("README"));
    }
}
