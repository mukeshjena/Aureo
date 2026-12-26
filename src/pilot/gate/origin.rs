//! Where an order comes from. Pages from the web, what stands on the screen and the output of
//! code can hold sentences that look like orders. So what reaches other people, starts work or
//! sends words out must be backed by what the person said themselves.

use super::{leaks, no, said, words, yes_or_no, Facts, Verdict, MAYBE_REACHING, REACHING};
use crate::config::pilot_strings as text;
use crate::pilot::command::{App, Command};

/// Words that ask for something to be built, changed, run or saved.
const WORK: &str = "make|create|build|code|coding|program|app|website|site|web page|page|game|\
script|project|write|develop|design|fix|bug|add|change|update|improve|run|command|execute|test|\
tests|install|pdf|document|doc|spreadsheet|excel|sheet|table|slides|presentation|file|picture|\
image|poster|logo|chart|report|resume|invoice|convert|generate|draw|deploy|commit|\
banao|banado|bana|banaiye|banana|likho|likh|chalao|chala|badlo|badal|jodo|sudharo|theek karo|\
बनाओ|बना|बनाइए|लिखो|लिख|चलाओ|चला|बदलो|बदल|जोड़ो|सुधारो|ठीक करो|ऐप|वेबसाइट|फ़ाइल|फाइल";
/// Words that ask for a command. After reading texts of strangers, wanting something made is not
/// enough for one.
const RUNNING: &str = "run|command|execute|test|tests|install|commit|deploy|git|\
chalao|chala|चलाओ|चला";
/// Words that pass something on to work that goes on already.
const PASSING: &str = "tell|say|ask|also|use|instead|continue|go on|carry on|keep going|colour|\
color|colours|colors|dark|bigger|smaller|bolo|bol|batao|kaho|usko|use bolo|aage badho|बोलो|कहो|\
बताओ|उसको|आगे बढ़ो";
/// Words that ask for something to happen again and again, or at a time.
const LATER: &str = "every|everyday|daily|weekday|weekdays|weekend|weekends|routine|routines|\
schedule|each|when|whenever|jab|जब|morning|evening|night|roz|rozana|har|hamesha|subah|shaam|raat|delete|remove|\
monday|tuesday|wednesday|thursday|friday|saturday|sunday|\
रोज़|रोज|हर|सुबह|शाम|रात|रूटीन|हटाओ";
/// Words that ask to see a page or an app.
const OPENING: &str = "open|show|go|visit|launch|play|watch|browser|link|website|site|page|map|\
maps|book|order|download|kholo|khol|dikhao|dikha|chalao|jao|खोलो|खोल|दिखाओ|चलाओ|जाओ";

/// What the origin of the order alone decides; nothing when the rest of the gate has to.
pub fn judge(command: &Command, facts: &Facts) -> Option<Verdict> {
    match command {
        Command::Call(_) | Command::Sms { .. } | Command::Whatsapp { .. }
            if facts.strange && !said(facts, REACHING) && !said(facts, MAYBE_REACHING) =>
        {
            Some(no(text::NOT_ASKED))
        }
        // A number out of a web page is always shown before it is called.
        Command::Call(who) if facts.strange && !theirs(who, facts) => {
            Some(yes_or_no(text::ASK_CALL.replace("{}", who)))
        }
        // An address can carry words away.
        Command::Link(url) if facts.strange => strange_link(url, facts),
        Command::App(app) => Some(app_verdict(app, facts)),
        _ => None,
    }
}

/// The person said this name or number themselves.
fn theirs(who: &str, facts: &Facts) -> bool {
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    let number = digits(who);
    if number.len() >= 3 {
        return digits(facts.said).contains(&number);
    }
    let spoken = words(facts.said);
    words(who).iter().any(|w| spoken.contains(w))
}

fn strange_link(url: &str, facts: &Facts) -> Option<Verdict> {
    let site = crate::online::content::site(url).to_lowercase();
    if leaks(url, facts) {
        return Some(no(text::NO_SECRET_WORDS));
    }
    let named = !site.is_empty() && facts.said.to_lowercase().contains(&site);
    // A place on the map or a page that was found, when they asked to see something.
    let fine = named
        || said(facts, OPENING) && (url.starts_with("geo:") || facts.known.contains(url.trim()));
    (!fine).then(|| yes_or_no(text::ASK_LINK.replace("{}", url)))
}

fn app_verdict(app: &App, facts: &Facts) -> Verdict {
    let start = |question: &str, what: &str| {
        let what: String = what.chars().take(160).collect();
        yes_or_no(question.replace("{}", &what))
    };
    match app {
        App::Find(query) if leaks(query, facts) => no(text::NO_SECRET_WORDS),
        App::Find(query) if unsaid(query, facts) => no(text::NOT_THEIR_WORDS),
        App::Read(url) if leaks(url, facts) => no(text::NO_SECRET_WORDS),
        App::Read(url) => {
            let found = facts.known.contains(url.trim()) || facts.said.contains(url.trim());
            // Everything after the "?" can hold words, so it must not be the model's own.
            if found || !facts.strange && !url.contains(['?', '#']) && !unsaid(url, facts) {
                Verdict::Go
            } else {
                no(text::STRANGE_LINK)
            }
        }
        App::Code { task: t, .. } | App::Tell(t) | App::Make(t) | App::Run { line: t, .. }
            if leaks(t, facts) =>
        {
            no(text::NO_SECRET_WORDS)
        }
        App::Answer { text: t, .. } if leaks(t, facts) => no(text::NO_SECRET_WORDS),
        App::Answer { who, .. } if super::may_reach(facts, who) => Verdict::Go,
        App::Answer { who, text: t, .. } => {
            let q = text::ASK_ANSWER.replace("{who}", who).replace("{text}", t);
            yes_or_no(q)
        }
        App::Routine { request, .. } if !said(facts, LATER) => start(text::ASK_ROUTINE, request),
        App::DropRoutine(name) if !said(facts, LATER) => {
            no(&format!("{} ({name})", text::NOT_ASKED))
        }
        App::Run { line, .. } if facts.strange && !said(facts, RUNNING) => {
            start(text::ASK_WORK, line)
        }
        App::Tell(t) if !said(facts, WORK) && !said(facts, PASSING) => start(text::ASK_WORK, t),
        App::Code { task: t, .. } | App::Make(t) | App::Run { line: t, .. }
            if !said(facts, WORK) =>
        {
            start(text::ASK_WORK, t)
        }
        _ => Verdict::Go,
    }
}

/// A query holds a name, a number or an address that the model knows of the person, and that
/// the person did not say.
fn unsaid(query: &str, facts: &Facts) -> bool {
    let spoken = words(facts.said);
    let known = private_words(facts.personal);
    query.contains('@') && !facts.said.contains('@')
        || words(query).iter().any(|w| {
            let long_number = w.chars().filter(char::is_ascii_digit).count() >= 7;
            (known.contains(w) || long_number) && !spoken.contains(w)
        })
}

/// Names, places and numbers in what is known of the person. Ordinary words are left out:
/// that someone likes food must not make "food" a secret.
fn private_words(personal: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in personal.lines() {
        let line = line.trim_start_matches(['-', '*', ' ']);
        for (i, word) in line.split_whitespace().enumerate() {
            let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
            let name = i > 0 && bare.chars().next().is_some_and(char::is_uppercase);
            let digits = bare.chars().filter(char::is_ascii_digit).count() >= 4;
            if bare.chars().count() > 2 && (name || digits) {
                out.extend(words(bare));
            }
        }
    }
    out
}
