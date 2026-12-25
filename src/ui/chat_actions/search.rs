//! What a chat looks at: web searches, which the person asks for or the model needs, and the
//! pages and files it makes, so that nothing is handed over that nobody has seen.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use super::commands::Going;
use super::turn::Turn;
use crate::agent::eye::review::{self, verdict};
use crate::agent::eye::{self, marks};
use crate::agent::workspace::Workspace;
use crate::domain::{Message, MessageKind, Profile};
use crate::failover::chain::Triggers;
use crate::made;
use crate::online::content;
use crate::online::ran::{self, Ran};
use crate::online::web::{self, Looking};
use crate::pilot::brain::prompt::clock;
use crate::state::stream::{run_with_failover, Partial};
use crate::state::{now_secs, Ctx};
use crate::storage::repos::settings;
use crate::ui::code::projects::create::workspace;
use crate::ui::pages::chat_support::new_message;

/// Setting: whether the model may search by itself.
pub const KEY_WEB: &str = "chat.web";
/// Planning must not hold up the search itself.
const PLAN_WAIT: Duration = Duration::from_secs(12);
/// Messages, and characters of each, that tell what a search is about.
const TALK: usize = 6;
const TALK_CHARS: usize = 700;
/// Times a reply is shown the files it made before it may end.
const REVIEWS: usize = 3;
/// Times a model is told that it ended with a file its own check calls unfinished.
const INSISTS: usize = 2;

/// How often the files of a reply were looked at, and how they were then.
#[derive(Default)]
pub struct Reviews {
    done: usize,
    state: Vec<(String, Option<SystemTime>)>,
    /// Times the model was told that it ended too early.
    insisted: usize,
}

impl Reviews {
    /// The steps of a reply without what was said on the way about its flaws.
    pub fn calmed(&self, before: String, end: &str) -> String {
        match self.done {
            0 => before,
            _ => ran::quiet(&before, Some(end)),
        }
    }

    /// The same as the person sees it while the work goes on.
    pub fn shown(&self, before: &str) -> String {
        match self.done {
            0 => before.to_string(),
            _ => ran::quiet(before, None),
        }
    }
}

fn today() -> String {
    let now = now_secs();
    clock(now, crate::platform::utc_offset_secs(now * 1000))
}

/// How the sources of an answer are named: seen, or heard.
const NUMBERS: &str = "Put the number of a result behind each statement that rests on it, like \
[1], and add no list of sources: the app shows them.";
const ALOUD: &str = "Before a search say that you are having a look, in a few words of your own. \
Name a source by its name, and only when it matters; no numbers and no addresses.";

/// What the model is told about searching; nothing when it may not.
pub fn told(ctx: &Ctx, spoken: bool) -> Option<String> {
    settings::get_bool(&ctx.db, &ctx.owner_id, KEY_WEB, true).then(|| {
        let sources = if spoken { ALOUD } else { NUMBERS };
        format!(
            "It is {}. You can search the web. End your message with <aureo:web query=\"...\"/> and stop; \
several such tags are several searches, and the address of a page instead of words opens that page. The \
results come back in the next message, with numbers. Search when the answer depends on something recent \
or on facts you are not sure of, such as news, prices, versions, weather or opening times; not for what \
you know well. Search first: with a search, write at most one short sentence, and the whole answer only \
after the results. Never write that you cannot look things up. {sources}",
            today()
        )
    })
}

impl Turn {
    fn eyes_on(&self, name: &str) {
        let going = Going {
            about: format!("{} {name}", crate::config::code_strings::LOOKING_AT),
            line: format!("{}{name}", ran::EYE),
            ..Going::default()
        };
        self.runs.update(&self.chat_id, |r| r.going = Some(going));
    }

    /// Looks at a page or a file: the step as it is kept, and as the model gets it.
    pub async fn see(&self, ctx: &Ctx, by: &Profile, (target, pages): (&str, &str)) -> [Ran; 2] {
        self.eyes_on(target);
        let root = made::chat_root(ctx).unwrap_or_default();
        let ws = Workspace::open(&root.to_string_lossy());
        let project = workspace(ctx).unwrap_or_default();
        let seen = eye::see(&ws, &project, target, pages, |_| {}).await;
        self.runs.update(&self.chat_id, |r| r.going = None);
        let ok = seen.is_ok();
        let told = match seen {
            Ok(seen) => review::told(ctx, by, &seen, &format!("This is {target}.")).await,
            Err(why) => why,
        };
        let ran = |out: String| Ran {
            about: format!("{} {target}", crate::config::code_strings::LOOKED_AT),
            line: format!("{}{target}", ran::EYE),
            ok,
            head: if ok {
                "exit code 0".into()
            } else {
                told.clone()
            },
            out,
            made: Vec::new(),
        };
        [ran(marks::without(&told)), ran(told.clone())]
    }

    /// Shows the model the files its reply hands over, unless they are as it saw them last.
    pub async fn review(
        &self,
        ctx: &Ctx,
        by: &Profile,
        (end, before): (&str, &str),
        so_far: &mut Reviews,
    ) -> Option<[Message; 2]> {
        let root: PathBuf = made::chat_root(ctx).filter(|_| so_far.done < REVIEWS)?;
        let (_, named) = made::take(end);
        let files = made::choose(&root, &named, &ran::made_in(before));
        let targets = review::targets(&[], &files);
        let changed = |f: &String| {
            let time = std::fs::metadata(root.join(f)).and_then(|m| m.modified());
            (f.clone(), time.ok())
        };
        let state: Vec<_> = targets.iter().map(changed).collect();
        if state.is_empty() {
            return None;
        }
        let new = |kind, words| new_message(&self.chat_id, None, kind, words);
        let steps = ran::pieces(before);
        let printed = steps.iter().filter_map(|p| match p {
            ran::Piece::Ran(ran) => Some(ran.out.as_str()),
            _ => None,
        });
        let lacks = verdict::latest(printed);
        if state == so_far.state {
            // Handed over again although its own check calls it unfinished.
            if lacks.is_empty() || so_far.insisted == INSISTS {
                return None;
            }
            so_far.insisted += 1;
            return Some([
                new(MessageKind::Assistant, end.to_string()),
                new(MessageKind::User, review::insist(&lacks)),
            ]);
        }
        let ws = Workspace::open(&root.to_string_lossy());
        let project = workspace(ctx).ok()?;
        let r = review::look(&ws, &project, &targets, |name| self.eyes_on(&name)).await;
        self.runs.update(&self.chat_id, |r| r.going = None);
        (so_far.done, so_far.state) = (so_far.done + 1, state);
        if r.names.is_empty() {
            return None;
        }
        let about = "This is work somebody just finished for a person.";
        let told = review::told(ctx, by, &r.seen, about).await;
        let mut words = review::ask(&r, true, review::Nth(so_far.done, REVIEWS), None, &told);
        words.push_str(&verdict::told(&lacks));
        Some([
            new(MessageKind::Assistant, end.to_string()),
            new(MessageKind::User, words),
        ])
    }

    /// The searches that answer the newest message, planned by the model.
    async fn planned(&self, ctx: &Ctx, words: &str) -> Vec<String> {
        let from = self.path.len().saturating_sub(TALK);
        let talk: Vec<String> = self.path[from..]
            .iter()
            .filter(|m| m.kind != MessageKind::Notice)
            .map(|m| {
                let who = match m.kind {
                    MessageKind::User => "Person",
                    _ => "Assistant",
                };
                let said: String = content::plain(&m.content)
                    .chars()
                    .take(TALK_CHARS)
                    .collect();
                format!("{who}: {said}")
            })
            .collect();
        let mut routes = ctx.routes(self.model.as_deref());
        for r in &mut routes {
            ctx.quick(&mut r.profile);
        }
        if routes.is_empty() {
            return web::planned("", words);
        }
        let asked = web::plan(&talk.join("\n\n"), &today());
        let ask = crate::agent::context::message(MessageKind::User, asked);
        let answer = [ask];
        let answer = run_with_failover(ctx, routes, &answer, None, Triggers::default(), |_| {});
        match tokio::time::timeout(PLAN_WAIT, answer).await {
            Ok(Ok(out)) => web::planned(&out.result.text, words),
            _ => web::planned("", words),
        }
    }

    /// One search, shown while it goes on. `so_far` is the reply up to here.
    pub async fn look(&self, query: &str, so_far: &str) -> String {
        let show = |urls: Vec<String>| {
            let now = Looking {
                query: query.to_string(),
                urls,
            };
            self.runs.update(&self.chat_id, |r| {
                r.status = None;
                r.looking = Some(now);
            });
        };
        show(Vec::new());
        let look = web::look(query, ran::sources(so_far).len(), show).await;
        self.runs.update(&self.chat_id, |r| r.looking = None);
        ran::look_block(&look)
    }

    /// Everything a message sent with the search button asks for, as the start of the reply.
    pub async fn research(&self, ctx: &Ctx, words: &str) -> Result<String, String> {
        self.runs.update(&self.chat_id, |r| {
            r.looking = Some(Looking::default());
            r.partial = Some(Partial::default());
        });
        let mut found = String::new();
        for query in self.planned(ctx, words).await {
            let block = self.look(&query, &found).await;
            found.push_str(&block);
            let so_far = Partial {
                text: found.clone(),
                ..Partial::default()
            };
            self.runs
                .update(&self.chat_id, |r| r.partial = Some(so_far));
        }
        if ran::sources(&found).is_empty() {
            return Err(crate::config::strings::SEARCH_EMPTY.to_string());
        }
        Ok(found)
    }
}
