//! Which skills fit a request. They are handed over together with it, so the know-how costs
//! nothing until it is needed and no model has to think of asking for it.

use super::calls::CALLS;

/// Most skills for one request, besides the ones about the look of pages and making files.
const MOST: usize = 4;
/// Skills for something that is seen in a browser: the one with the design kit goes with them.
const SEEN: [&str; 14] = [
    "landing-page",
    "web-app",
    "shop",
    "restaurant",
    "portfolio",
    "saas",
    "booking",
    "content-site",
    "large-app",
    "chat-social",
    "learning",
    "event",
    "full-stack",
    "mobile-ui",
];
/// Rebuilding a site that exists. It brings its own look, so the design kit stays away.
pub const CLONE: &str = "clone-site";
/// Words with which people ask for that, when a site is named with them.
const AFTER: [&str; 13] = [
    "clone",
    "cloned",
    "cloning",
    "clonse",
    "replica",
    "replicate",
    "recreate",
    "rebuild",
    "copy",
    "same as",
    "just like",
    "looks like",
    "look like",
];
/// What they name: a kind of page, or a company whose site everybody knows is meant.
const SITE: [&str; 6] = [
    "website",
    "site",
    "homepage",
    "home page",
    "web page",
    "landing page",
];
/// Code that is fetched, not a page that is rebuilt.
const CODE: [&str; 6] = ["repo", "repository", "git", "github", "branch", "gitlab"];

/// Whether an existing site is to be rebuilt.
fn is_clone(words: &str, text: &str) -> bool {
    let ends = [
        "com", "org", "net", "in", "io", "ai", "dev", "app", "co", "shop", "store", "tv", "me",
    ];
    let address = |w: &str| {
        let host = w.split("//").last().unwrap_or(w).split('/').next();
        let host = host
            .unwrap_or(w)
            .trim_end_matches(|c: char| !c.is_alphanumeric());
        host.rsplit_once('.')
            .is_some_and(|(name, end)| name.len() > 1 && ends.contains(&end))
    };
    let named = words.to_lowercase().split_whitespace().any(address) || holds(text, &SITE);
    let code = holds(text, &CODE);
    let kind = [
        " clone of ",
        " clone website ",
        " clone site ",
        " clone app ",
    ];
    // "netflix clone", unlike "clone the repo".
    let of_name = text
        .split_once(" clone ")
        .and_then(|(before, _)| before.split(' ').next_back())
        .is_some_and(|w| {
            w.len() > 3 && !MAKING.contains(&w) && !["please", "then", "want"].contains(&w)
        });
    !code && (holds(text, &AFTER) && named || kind.iter().any(|k| text.contains(k)) || of_name)
}

/// The one with the design kit.
const LOOK: &str = "web-design";

/// Making files in the terminal; it comes with the skill for the kind of file.
pub const FILES: &str = "files";

/// Skills whose result is a file for the person.
const MAKES: [&str; 7] = [
    "slides",
    "spreadsheet",
    "documents",
    "word",
    "resume",
    "poster",
    "brand",
];
/// Of them, those that rest on facts somebody has to look up, and the words for papers that do not.
const TELLS: [&str; 3] = ["slides", "documents", "word"];
const RESEARCH: &str = "research";
const FORMS: [&str; 10] = [
    "invoice",
    "certificate",
    "receipt",
    "letter",
    "form",
    "bill",
    "ticket",
    "menu",
    "contract",
    "convert",
];
/// The skill for shops that sell on their page.
const SHOP: &str = "shop";
/// Words that make a request one for a page, whatever the page is about.
const PAGE: [&str; 8] = [
    "website",
    "web site",
    "webpage",
    "web page",
    "web app",
    "webapp",
    "landing page",
    "homepage",
];
/// Words for making a file of no special kind.
const KEPT: [&str; 9] = [
    "zip",
    "export",
    "download",
    "text file",
    "as a file",
    "in a file",
    "a file",
    "chart",
    "graph",
];
/// Words with which people ask for something to be made or changed.
const MAKING: [&str; 26] = [
    "make", "create", "build", "design", "redesign", "generate", "write", "draw", "convert",
    "turn", "export", "improve", "restyle", "develop", "code", "give me", "need", "want",
    "prepare", "produce", "banao", "bana", "banado", "banaye", "chahiye", "can you",
];

/// `words` as small letters with single spaces, and a space at both ends.
fn plain(words: &str) -> String {
    let low = words.to_lowercase();
    let parts = low.split(|c: char| !c.is_alphanumeric());
    let parts: Vec<&str> = parts.filter(|p| !p.is_empty()).collect();
    format!(" {} ", parts.join(" "))
}

/// Whether one of `calls` stands in `text`, also in the plural.
fn holds(text: &str, calls: &[&str]) -> bool {
    calls
        .iter()
        .any(|c| text.contains(&format!(" {c} ")) || text.contains(&format!(" {c}s ")))
}

/// `text` without the names of several words that call another skill than `id`: the "coffee
/// shop" of a cafe is no shop that sells online.
fn apart(text: &str, id: &str) -> String {
    let others = CALLS.iter().filter(|(other, _)| *other != id);
    let names = others.flat_map(|(_, calls)| calls.iter());
    let own = |name: &str| {
        let mut calls = CALLS.iter().filter(|(i, _)| *i == id);
        calls.any(|(_, c)| c.iter().any(|call| name.contains(&format!(" {call} "))))
    };
    names
        .map(|name| format!(" {name} "))
        .filter(|name| name.trim().contains(' ') && own(name))
        .filter(|name| !holds(name, &["online"]))
        .fold(text.to_string(), |text, name| text.replace(&name, " "))
}

/// Words that ask for better work as a whole, unlike a small change such as "fix the typo".
const BETTER: [&str; 42] = [
    "improve",
    "improvement",
    "redesign",
    "polish",
    "restyle",
    "ugly",
    "perfect",
    "perfectly",
    "responsive",
    "professional",
    "modern",
    "better",
    "beautiful",
    "premium",
    "every fault",
    "all fault",
    "all bug",
    "every bug",
    "all issue",
    "every issue",
    "all problem",
    "look again",
    "sab theek",
    "sahi karo",
    // What is wrong with how a page is laid out.
    "layout",
    "cut off",
    "overlap",
    "overlapping",
    "overflow",
    "empty place",
    "empty space",
    "blank space",
    "misaligned",
    "not aligned",
    "not fit",
    "too small",
    "too big",
    "not visible",
    "looks broken",
    "looks bad",
    "looks wrong",
    "not look good",
];

/// Whether finished work is to be made better as a whole.
pub fn is_repair(words: &str) -> bool {
    holds(&plain(words), &BETTER)
}

/// Skills for programs that are no web pages.
const NATIVE: [&str; 4] = ["android", "flutter", "react-native", "desktop"];
/// Skills that say what a page looks like, which helps none of them.
const PAGES: [&str; 5] = ["mobile-ui", "landing-page", "motion", "pwa", LOOK];
/// Words that say clearly that such a program is wanted, even when a site is named as well.
const CLEARLY: [&str; 12] = [
    "android app",
    "android application",
    "mobile app",
    "mobile application",
    "native app",
    "apk",
    "flutter",
    "react native",
    "jetpack compose",
    "desktop app",
    "desktop application",
    "tauri",
];
/// Words for something whose technology has to be chosen.
const PROGRAM: [&str; 6] = [
    "app",
    "application",
    "software",
    "mobile game",
    "program",
    "system",
];
/// Skills that already say what it is built with.
const CHOSEN: [&str; 9] = [
    "flutter",
    "react-native",
    "dotnet",
    "desktop",
    "frameworks",
    "react",
    "python",
    "data-analysis",
    CLONE,
];
/// The one for choosing.
const STACK: &str = "stack";

/// ".NET" and "C#" lose their signs in plain words, but an address such as example.net is none.
fn is_dotnet(words: &str) -> bool {
    let low = words.to_lowercase();
    let own = |w: &str| {
        let w = w.trim_matches(|c: char| "\"'(),:;!?".contains(c));
        w == "c#" || w == ".net" || w.starts_with(".net-") || w == "asp.net"
    };
    low.split(|c: char| c.is_whitespace() || c == '/').any(own)
}

/// Whether a program is wanted that is no web page. Know-how about pages then counts only for
/// what it says about the subject.
pub fn is_native(words: &str) -> bool {
    let found = fitting(words);
    found.iter().any(|id| NATIVE.contains(id)) && !found.contains(&LOOK)
}

/// The ids of the skills that fit a request, the most special first.
pub fn fitting(words: &str) -> Vec<&'static str> {
    let text = plain(words);
    let fit = CALLS
        .iter()
        .filter(|(id, calls)| {
            holds(&text, calls) && (*id != SHOP || holds(&apart(&text, id), calls))
        })
        .map(|(id, _)| *id);
    let clearly = holds(&text, &CLEARLY);
    if is_clone(words, &text) && !clearly {
        let large = holds(&text, &["app", "login", "backend", "database"]);
        let mut out = vec![CLONE];
        out.extend(large.then_some("large-app"));
        return out;
    }
    let page = holds(&text, &PAGE);
    let plain_page = holds(&text, &["html", "css"]);
    let native = |id: &str| NATIVE.contains(&id);
    let mut out: Vec<&str> = Vec::new();
    if is_dotnet(words) && !holds(&text, &["dotnet"]) {
        out.push("dotnet");
    }
    for id in fit.filter(|id| !(page && MAKES.contains(id))) {
        // "A website for my Android repair shop" is a page, "a mobile app in HTML" too.
        let other = native(id) && !clearly && page || id == "android" && plain_page;
        if out.len() < MOST && id != LOOK && !other && !out.contains(&id) {
            out.push(id);
        }
    }
    if out.contains(&"react-native") || out.contains(&"flutter") {
        out.retain(|o| *o != "react" && *o != "android");
    }
    if out.iter().any(|o| native(o)) && !page {
        out.retain(|o| !PAGES.contains(o));
    }
    let program = holds(&text, &PROGRAM) && holds(&text, &MAKING) && !page && !plain_page;
    let chosen = out.iter().any(|o| CHOSEN.contains(o) || MAKES.contains(o));
    if program && !chosen {
        out.insert(0, STACK);
    }
    // The look of a page says nothing about a slide, a sheet or a printed page.
    let look = CALLS.iter().find(|(id, _)| *id == LOOK);
    let shown = page || look.is_some_and(|(_, calls)| holds(&text, calls));
    let printed = out.iter().any(|o| MAKES.contains(o));
    let native = out.iter().any(|o| native(o)) && !page;
    if !printed && !native && (shown || out.iter().any(|o| SEEN.contains(o))) {
        out.push(LOOK);
    }
    // A resume has its own way to a PDF.
    if out.contains(&"resume") {
        out.retain(|o| *o != "documents");
    }
    // So has a poster, and two ways to a page only confuse.
    if out.contains(&"poster") {
        out.retain(|o| *o != "documents");
    }
    let tells = out.iter().any(|o| TELLS.contains(o)) && !out.contains(&"resume");
    if tells && !out.contains(&RESEARCH) && !holds(&text, &FORMS) {
        out.push(RESEARCH);
    }
    let kept = out.is_empty() && holds(&text, &KEPT);
    if kept || out.iter().any(|id| MAKES.contains(id)) {
        out.push(FILES);
    }
    out
}

/// The same for a chat, where many messages only ask about such things.
pub fn asked_for(words: &str) -> Vec<&'static str> {
    if holds(&plain(words), &MAKING) {
        fitting(words)
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn better_work_is_told_from_a_small_change() {
        for words in [
            "look at the page again and repair every fault on phone and desktop",
            "make it more professional",
            "The design is ugly, fix it",
            "improve the hero",
            "fix the page: on the phone the prices are cut off",
            "the text overlaps the picture",
        ] {
            assert!(super::is_repair(words), "{words}");
        }
        for words in [
            "fix the typo in the title",
            "change the phone number to 5550100",
        ] {
            assert!(!super::is_repair(words), "{words}");
        }
    }

    #[test]
    fn a_request_brings_its_skills() {
        assert_eq!(
            fitting("Make a website for my bakery"),
            ["restaurant", "landing-page", "web-design"]
        );
        for cafe in ["coffee shop called Ember Row", "sweet shop"] {
            let got = fitting(&format!("make a landing page for a {cafe}"));
            assert_eq!(got, ["restaurant", "landing-page", "web-design"], "{cafe}");
        }
        assert!(fitting("an online store for my coffee shop").contains(&SHOP));
        assert!(fitting("a shop for shoes").contains(&SHOP));
        assert_eq!(
            fitting("expense tracker with charts"),
            ["web-app", "data-analysis", "web-design"]
        );
        assert_eq!(
            fitting("a to-do app in a single index.html file"),
            ["web-app", "web-design"]
        );
        assert_eq!(
            fitting("a marketplace for used books with login"),
            ["large-app", "sign-in", "web-design"]
        );
        for clone in [
            "clone apple.com site",
            "i want you to clonse https://www.stripe.com/in",
            "Make a Netflix clone",
            "build a clone of airbnb",
            "a website that looks like linear.app",
        ] {
            assert_eq!(fitting(clone)[0], CLONE, "{clone}");
            assert!(!fitting(clone).contains(&LOOK));
        }
        assert_eq!(fitting("restyle the page"), ["web-design"]);
        assert_eq!(fitting("fix the login error"), ["sign-in", "debugging"]);
        assert_eq!(fitting("put these names in a text file"), [FILES]);
        assert_eq!(fitting("my CV as PDF"), ["resume", FILES]);
        assert_eq!(
            fitting("a presentation about black holes"),
            ["slides", RESEARCH, FILES]
        );
        assert_eq!(fitting("an invoice as PDF"), ["documents", FILES]);
        assert!(!fitting("a poster with cricket tips as PDF").contains(&"documents"));
        assert_eq!(fitting("a snake game"), ["game"]);
        assert_eq!(
            fitting("website that turns images into a PDF"),
            ["landing-page", "web-design"]
        );
        assert_eq!(
            fitting("Rename the variable foo to bar"),
            Vec::<&str>::new()
        );
        for plainly in [
            "The build is quick",
            "clone the repo and run it",
            "add an event listener for resize",
            "use snake_case names",
        ] {
            assert_eq!(fitting(plainly), Vec::<&str>::new(), "{plainly}");
        }
        for (id, _) in CALLS {
            assert!(super::super::ALL.iter().any(|s| s.id == id), "{id}");
        }
    }

    #[test]
    fn an_app_is_no_web_page() {
        for (words, first) in [
            ("create a mobile app for tracking habits", "stack"),
            ("build me an android app for notes", "stack"),
            ("make a flutter app for recipes", "flutter"),
            ("a react native app with expo for my gym", "react-native"),
            ("build a desktop app for invoices in electron", "desktop"),
            ("make a whatsapp clone as an android app", "stack"),
        ] {
            let got = fitting(words);
            assert_eq!(got[0], first, "{words}: {got:?}");
            assert!(is_native(words), "{words}");
            for page in PAGES {
                assert!(!got.contains(&page), "{words}: {got:?}");
            }
        }
        assert!(fitting("create a mobile app for tracking habits").contains(&"android"));
        for (words, id) in [
            ("create a React + Vite application for orders", "react"),
            ("build an ASP.NET Core API in C#", "dotnet"),
            ("make a .NET application for stock", "dotnet"),
            ("a sveltekit app for my band", "frameworks"),
            (
                "reverse engineer this apk and rebuild the timer",
                "reverse-engineering",
            ),
        ] {
            let got = fitting(words);
            assert!(got.contains(&id), "{words}: {got:?}");
            assert!(!got.contains(&STACK), "{words}: {got:?}");
        }
        // Pages stay pages.
        for words in [
            "a website for my android repair shop",
            "a mobile app in plain html and css",
            "make a responsive mobile website",
        ] {
            assert!(!is_native(words), "{words}");
            assert!(!fitting(words).contains(&"android"), "{words}");
        }
        assert!(!is_dotnet("look at example.net") && is_dotnet("use C#, please"));
    }

    #[test]
    fn a_question_in_a_chat_brings_none() {
        assert!(asked_for("What is a PDF?").is_empty());
        assert_eq!(asked_for("Ek PDF banao").last(), Some(&FILES));
    }
}
