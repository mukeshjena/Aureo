//! What was asked from outside the app: opens the right page, and offers quick choices over the
//! message box for text that another app gave.

use std::time::Duration;

use dioxus::prelude::*;

use crate::state::session::outside::{strings, Outside};
use crate::state::session::{drafts, Nav, Page, Sheet};
use crate::ui::components::icon::{Glyph, Icon};
use crate::ui::sheets::attach::pick_photo;

/// Time for the page to draw the message box before the cursor goes there.
const DRAWN: Duration = Duration::from_millis(200);

const FOCUS_JS: &str = "
const t = document.querySelector('.composer textarea');
if (t) { t.focus(); t.selectionStart = t.selectionEnd = t.value.length; t.scrollTop = t.scrollHeight; }";

/// The phone's language by its English name.
const LANGUAGE_JS: &str = "
let name = '';
try { name = new Intl.DisplayNames(['en'], { type: 'language' }).of(navigator.language.split('-')[0]); } catch (e) {}
dioxus.send(String(name || ''));";

/// Does what was asked. It only ever opens a page or fills the message box; sending is left to
/// the person.
pub fn arrive(ask: Outside, mut nav: Nav, mut current: Signal<Option<String>>) {
    let free = nav.clear();
    let mut said = None;
    if let Outside::Bring(b) = &ask {
        said = b.trouble;
        if !b.is_empty() {
            let last = *nav.brought.peek();
            nav.brought
                .set(drafts::bring(last, &b.words, b.things.clone()));
            if !free {
                said = Some(strings::FILE_OPEN);
            }
        }
    }
    if let Some(said) = said {
        crate::ui::toast(said);
    }
    if !free {
        return;
    }
    match ask {
        Outside::Pilot => nav.set(Page::Pilot),
        Outside::Code => nav.set(Page::Code),
        Outside::New | Outside::Voice | Outside::Photo | Outside::Bring(_) => {
            current.set(None);
            nav.set(Page::Chat);
        }
    }
    match ask {
        Outside::Voice => nav.sheet.set(Some(Sheet::Voice)),
        Outside::Photo => pick_photo(false),
        Outside::New | Outside::Bring(_) => type_here(),
        Outside::Pilot | Outside::Code => {}
    }
}

/// Puts the cursor behind the words in the message box, with the keyboard open.
fn type_here() {
    spawn(async {
        tokio::time::sleep(DRAWN).await;
        if !crate::platform::show_keyboard() {
            let _ = document::eval(FOCUS_JS);
        }
    });
}

/// The choices. `on_pick` gets what to ask about the words in the box and sends it.
#[component]
pub fn QuickAsk(on_pick: EventHandler<String>, on_drop: EventHandler<()>) -> Element {
    let mut language = use_signal(|| strings::ENGLISH.to_string());
    use_hook(|| {
        spawn(async move {
            let mut told = document::eval(LANGUAGE_JS);
            if let Ok(name) = told.recv::<String>().await {
                if !name.is_empty() {
                    language.set(name);
                }
            }
        });
    });
    rsx! {
        div { class: "brought",
            div { class: "brought-row", role: "group", "aria-label": strings::QUICK,
                button { onclick: move |_| on_pick.call(strings::ASK_EXPLAIN.to_string()), "{strings::EXPLAIN}" }
                button { onclick: move |_| on_pick.call(strings::ASK_SUMMARISE.to_string()), "{strings::SUMMARISE}" }
                button { onclick: move |_| on_pick.call(strings::ask_translate(&language.peek())), "{strings::TRANSLATE}" }
                button { onclick: move |_| on_pick.call(strings::ASK_REWRITE.to_string()), "{strings::REWRITE}" }
            }
            button { class: "icon", "aria-label": strings::DISCARD, title: strings::DISCARD, onclick: move |_| on_drop.call(()), Icon { glyph: Glyph::Close } }
        }
    }
}
