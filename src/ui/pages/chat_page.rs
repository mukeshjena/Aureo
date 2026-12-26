//! Chat page: header, model panel, message list, composer, key entry.
use dioxus::prelude::*;
use uuid::Uuid;

use super::chat_support::{
    budget, compose, folded, fork, new_message, visible_path, TITLE_MAX_CHARS,
};
use crate::config::strings;

use crate::domain::chat::title_from_text;
use crate::domain::{Chat, Message, MessageKind};
/// Setting that remembers the model picked last, for new chats and restarts.
use crate::online::content;
use crate::services::context::{history_cost, usage_percent};
use crate::services::versions::{
    descend, last_question, path_to, positions, regen_keep_len, siblings, switched_leaf,
};
use crate::state::routes::KEY_LAST_PROFILE;
use crate::state::session::{drafts, errand, Nav, Sheet, Tool};
use crate::state::{now_secs, versions, Ctx};
use crate::storage::repos::{chats, messages, profiles, settings, stats};
use crate::ui::chat::banner::Banner;
use crate::ui::chat::composer::{Composer, EstimateInputs, Prefill};
use crate::ui::chat::key_box::KeyBox;
use crate::ui::chat::message_list::MessageList;
use crate::ui::chat_actions::runs::Runs;
use crate::ui::chat_actions::turn::Turn;
use crate::ui::chat_actions::{drop_temporary, Compaction, KEY_TEMP_CHAT};
use crate::ui::chat_head::context::{ChatContext, Rewound};
use crate::ui::chat_head::empty::EmptyChat;
use crate::ui::chat_head::find::FindBar;
use crate::ui::chat_head::ChatHead;
use crate::ui::chat_panels::compare::Compare;
use crate::ui::chat_panels::model_panel::model_choices;
use crate::ui::chat_panels::versions::VersionInfo;
use crate::ui::layout::shell::PhoneView;
use crate::ui::layout::tabs::Tabs;
use crate::ui::settings::behaviour::{KEY_SHOW_ESTIMATE, KEY_SHOW_STATS, KEY_SHOW_THINKING};
use crate::ui::sheets::prompts::PromptsSheet;
use crate::ui::sheets::{AttachSheet, MessageSheet, SourcesSheet, VoiceMode};

#[component]
pub fn ChatPage(
    ctx: Ctx,
    view: Signal<PhoneView>,
    current: Signal<Option<String>>,
    reload: Signal<u32>,
    mut page: Nav,
) -> Element {
    let mut msgs = use_signal(Vec::<Message>::new);
    let runs = use_context::<Runs>();
    let reply = use_memo(move || current().and_then(|id| runs.reply(&id)));
    // Trouble with the chat itself; failed replies are kept with the replies.
    let mut error = use_signal(|| None::<String>);
    let mut has_key = use_signal({
        let ctx = ctx.clone();
        move || ctx.has_any_key()
    });
    let mut selected = use_signal(|| None::<String>);
    let mut panel_open = page.popover;
    let mut prefill = use_context_provider(|| Prefill::new(page.place)).words;
    let version = use_signal(|| 0u32);
    let mut chat_meta = use_signal(|| None::<Chat>);
    let compacting = use_signal(|| false);
    let mut tree = use_signal(Vec::<Message>::new);
    let show_thinking = settings::get_bool(
        &ctx.db,
        &ctx.owner_id,
        KEY_SHOW_THINKING,
        ctx.cfg.ui.show_thinking,
    );
    let show_estimate = settings::get_bool(&ctx.db, &ctx.owner_id, KEY_SHOW_ESTIMATE, false);
    let show_stats = settings::get_bool(
        &ctx.db,
        &ctx.owner_id,
        KEY_SHOW_STATS,
        ctx.cfg.ui.show_message_stats,
    );

    crate::ui::learn::use_kept(&ctx, current, msgs, page.finding);
    use_effect({
        let ctx = ctx.clone();
        move || {
            let id = current();
            let (all, loaded) = id
                .as_deref()
                .map(|id| versions::load(&ctx, id))
                .unwrap_or_default();
            tree.set(all);
            let meta = id.as_deref().and_then(|id| {
                chats::list(&ctx.db, &ctx.owner_id)
                    .ok()?
                    .into_iter()
                    .find(|c| c.id == id)
            });
            let dangling = !runs.is_running(id.as_deref().unwrap_or_default())
                && super::chat_support::dangling_user(&loaded);
            msgs.set(loaded);
            let remembered = || {
                settings::get(&ctx.db, &ctx.owner_id, KEY_LAST_PROFILE)
                    .ok()
                    .flatten()
            };
            selected.set(match &meta {
                Some(c) => c.profile_id.clone(),
                None => remembered(),
            });
            chat_meta.set(meta);
            error.set(dangling.then(|| strings::REPLY_INTERRUPTED.to_string()));
        }
    });

    // The open chat's reply was stored, so read the messages again.
    use_effect({
        let ctx = ctx.clone();
        move || {
            let (id, _) = runs.saved();
            if current.peek().as_deref() == Some(id.as_str()) {
                let (all, path) = versions::load(&ctx, &id);
                tree.set(all);
                msgs.set(path);
            }
        }
    });

    use_effect({
        let ctx = ctx.clone();
        move || {
            let _ = reload();
            if !*has_key.peek() && ctx.has_any_key() {
                has_key.set(true);
            }
            let Some(id) = current.peek().clone() else {
                return;
            };
            let found = chats::list(&ctx.db, &ctx.owner_id)
                .unwrap_or_default()
                .into_iter()
                .find(|c| c.id == id);
            if found.is_some() && found != *chat_meta.peek() {
                chat_meta.set(found);
            }
        }
    });

    let spoken = use_signal(|| false);
    // `model` overrides the chat's model for this one reply.
    let generate = {
        let ctx = ctx.clone();
        move |chat_id: String, model: Option<String>| {
            error.set(None);
            let turn = Turn {
                runs,
                chat_id,
                path: msgs.peek().clone(),
                model: model.or(selected.peek().clone()),
                spoken: *spoken.peek(),
                reload,
                since: std::time::Instant::now(),
            };
            turn.start(&ctx);
        }
    };

    // A chat that was begun by voice in Pilot gets its first answer now.
    use_effect({
        let mut generate = generate.clone();
        move || {
            let Some(id) = current() else { return };
            let ready = msgs.read().last().is_some_and(|m| m.chat_id == id);
            if ready && errand::take(&id) {
                generate(id, None);
            }
        }
    });

    // A temporary chat disappears as soon as another chat, or a new one, is opened.
    use_effect({
        let ctx = ctx.clone();
        let mut page = page;
        move || {
            let open = current();
            if drop_temporary(&ctx, runs, open.as_deref()) {
                page.temporary.set(false);
                let next = *reload.peek() + 1;
                reload.set(next);
            } else if open.is_some() && *page.temporary.peek() {
                let kept = settings::get(&ctx.db, &ctx.owner_id, KEY_TEMP_CHAT);
                if kept.ok().flatten() != open {
                    page.temporary.set(false);
                }
            }
        }
    });

    let on_send = {
        let ctx = ctx.clone();
        let mut generate = generate.clone();
        move |text: String| {
            crate::platform::ask_notify_permission();
            let (tool, photos) = (*page.tool.peek(), page.photos.take());
            page.tool.set(Tool::None);
            // Asked by voice too: what was attached is on its way now.
            drafts::set_things(&page.place.peek(), Default::default());
            let body = compose(&ctx, &text, tool, photos);
            let text = content::plain(&body);
            let chat_id = match current() {
                Some(id) => id,
                None => {
                    crate::ui::chat_head::empty::next_session();
                    let now = now_secs();
                    let chat = Chat {
                        id: Uuid::new_v4().to_string(),
                        title: if *page.temporary.peek() {
                            strings::TEMPORARY_CHAT.to_string()
                        } else {
                            title_from_text(&text, TITLE_MAX_CHARS)
                        },
                        pinned: false,
                        profile_id: selected(),
                        summary: None,
                        summary_upto: None,
                        instructions: None,
                        origin_chat_id: None,
                        created_at: now,
                        updated_at: now,
                    };
                    let _ = chats::insert(&ctx.db, &ctx.owner_id, &chat);
                    if *page.temporary.peek() {
                        let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_TEMP_CHAT, &chat.id);
                    }
                    current.set(Some(chat.id.clone()));
                    reload.set(reload() + 1);
                    chat.id
                }
            };
            let parent = msgs.read().last().map(|m| m.id.clone());
            let m = new_message(&chat_id, parent, MessageKind::User, body);
            let _ = messages::insert(&ctx.db, &ctx.owner_id, &m);
            msgs.write().push(m);
            generate(chat_id, None);
        }
    };

    let on_say = on_send.clone();

    let on_stop = {
        let ctx = ctx.clone();
        move |()| {
            if let Some(id) = current.peek().clone() {
                runs.stop(&ctx, &id);
            }
        }
    };

    let on_retry = {
        let mut generate = generate.clone();
        move |()| {
            if let Some(id) = current() {
                generate(id, None);
            }
        }
    };

    let regenerate = {
        let mut generate = generate.clone();
        move |with: Option<String>| {
            let Some(chat_id) = current() else { return };
            let keep = regen_keep_len(&msgs.read());
            if let Some(keep) = keep {
                msgs.write().truncate(keep);
                generate(chat_id, with);
            }
        }
    };
    let on_regen = {
        let mut regenerate = regenerate.clone();
        move |()| regenerate(None)
    };
    let on_regen_with = {
        let mut regenerate = regenerate.clone();
        move |id: String| regenerate(Some(id))
    };

    // Editing keeps the old turn as a version: the path is cut before it and the next send
    // adds a sibling under the same parent.
    let data_dir = ctx.platform.data_dir().ok();
    let edit_dir = data_dir.clone();
    let on_edit = move |id: String| {
        let pos = msgs.read().iter().position(|m| m.id == id);
        if let Some(pos) = pos {
            let v = content::view(&msgs.read()[pos].content);
            page.tool.set(match (v.find, v.draw) {
                (true, _) => Tool::Search,
                (_, true) => Tool::Draw,
                _ => Tool::None,
            });
            page.photos.set(
                v.images
                    .iter()
                    .filter_map(|id| content::load_picture(edit_dir.as_deref()?, id))
                    .collect(),
            );
            prefill.set(Some(v.text));
            msgs.write().truncate(pos);
            error.set(None);
        }
    };

    let on_switch = {
        let ctx = ctx.clone();
        move |(id, delta): (String, i32)| {
            let Some(chat_id) = current() else { return };
            if let Some(leaf) = switched_leaf(&tree.read(), &id, delta) {
                let path = path_to(&tree.read(), &leaf);
                versions::remember_leaf(&ctx, &chat_id, &leaf);
                msgs.set(path);
            }
        }
    };

    // Going back to a message: the ones after it stay in the tree, so nothing is lost.
    let leaf_to = {
        let ctx = ctx.clone();
        move |leaf: String| {
            let Some(chat_id) = current() else { return };
            versions::remember_leaf(&ctx, &chat_id, &leaf);
            msgs.set(path_to(&tree.peek(), &leaf));
            error.set(None);
        }
    };
    let bring_back = {
        let mut leaf_to = leaf_to.clone();
        move |()| {
            let last = msgs.peek().last().map(|m| m.id.clone());
            match last {
                Some(id) => leaf_to(descend(&tree.peek(), &id)),
                None => leaf_to(tree.peek().last().map(|m| m.id.clone()).unwrap_or_default()),
            }
        }
    };
    let on_fork = {
        let ctx = ctx.clone();
        move |id: String| {
            let new = current().and_then(|chat| fork(&ctx, &chat, &id));
            if new.is_some() {
                reload += 1;
                current.set(new);
            }
        }
    };

    let compaction = Compaction {
        msgs,
        chat_meta,
        selected,
        compacting,
        error,
        reload,
        current,
    };
    let on_compact = {
        let ctx = ctx.clone();
        move |()| compaction.compact(&ctx)
    };
    let on_new_from_summary = {
        let ctx = ctx.clone();
        move |()| compaction.new_chat(&ctx)
    };

    let on_pick = {
        let ctx = ctx.clone();
        move |id: String| {
            panel_open.set(false);
            super::chat_support::picked_anew(current().as_deref());
            selected.set(Some(id.clone()));
            let _ = settings::set(&ctx.db, &ctx.owner_id, KEY_LAST_PROFILE, &id);
            if let Some(chat) = current() {
                let _ = chats::set_profile(&ctx.db, &ctx.owner_id, &chat, Some(&id));
            }
        }
    };

    let all_profiles = profiles::list(&ctx.db, &ctx.owner_id).unwrap_or_default();
    let choices = use_memo({
        let ctx = ctx.clone();
        use_reactive(&all_profiles, move |_| model_choices(&ctx))
    });
    let in_use = super::chat_support::in_use(current(), selected());
    let active = all_profiles
        .iter()
        .find(|p| Some(&p.id) == in_use.as_ref())
        .or(all_profiles.first())
        .cloned();
    let known = active
        .as_ref()
        .and_then(|p| stats::get(&ctx.db, &ctx.owner_id, &p.id).ok())
        .unwrap_or_default();
    let b = budget(&ctx, active.as_ref());
    let visible = visible_path(&msgs.read(), chat_meta().as_ref());
    let percent = usage_percent(&visible, &b);
    let full = percent >= 100;
    let near = percent >= ctx.cfg.limits.compact_threshold_pct;
    let history_tokens = history_cost(&visible, b.chars_per_token);
    let estimate = EstimateInputs {
        history_tokens,
        chars_per_token: b.chars_per_token,
        prompt_tps: known.prompt_tps,
        gen_tps: known.gen_tps,
        expected_out: known
            .expected_out
            .map_or(ctx.cfg.estimator.default_expected_output_tokens, |e| {
                e as u32
            }),
    };
    let busy = reply.read().is_some();
    let last_id = msgs.read().last().map(|m| m.id.clone());
    let rewound = !busy
        && current().is_some()
        && tree
            .read()
            .iter()
            .any(|m| m.parent_id == last_id && m.kind != MessageKind::Notice);
    let failure = current().and_then(|id| runs.error(&id)).or(error());
    let answer = reply().unwrap_or_default();
    let waiting = busy && answer.partial.is_none();
    let version_info = VersionInfo {
        positions: positions(&tree.read(), &msgs.read()),
        choices: choices(),
    };
    let message_sheet = match (page.sheet)() {
        Some(Sheet::Message(id)) => msgs.read().iter().find(|m| m.id == id).cloned(),
        _ => None,
    };
    let can_regen_sheet = message_sheet.as_ref().is_some_and(|m| {
        !busy
            && msgs
                .read()
                .iter()
                .rev()
                .find(|x| x.kind != MessageKind::Notice)
                .is_some_and(|x| x.id == m.id && x.kind == MessageKind::Assistant)
    });
    let beside = match (page.sheet)() {
        Some(Sheet::Compare(id)) => {
            let all = tree.read();
            let list = siblings(&all, &id).into_iter().cloned().collect::<Vec<_>>();
            (!list.is_empty()).then_some((id, list))
        }
        _ => None,
    };
    let model_name = active
        .as_ref()
        .map(super::chat_support::chip_label)
        .unwrap_or_default();
    rsx! {
        main { class: "main",
            if let Some((m, m_id)) = message_sheet.map(|m| (m.clone(), m.id)) {
                MessageSheet { ctx: ctx.clone(), page, current, reload, message: m, busy, can_rewind: !busy && last_id.as_ref() != Some(&m_id), on_rewind: { let mut leaf_to = leaf_to.clone(); move |()| leaf_to(m_id.clone()) }, can_regen: can_regen_sheet, on_edit, on_regen: on_regen.clone() }
            }
            if let Some((id, replies)) = beside {
                Compare { page, replies, shown: msgs.read().iter().rfind(|m| m.kind == MessageKind::Assistant).map(|m| m.id.clone()).unwrap_or_default(), choices: choices(), writing: answer.partial.as_ref().map(|p| p.text.clone()), busy,
                    can_ask: last_question(&msgs.read(), &tree.read(), &id),
                    on_ask: on_regen_with.clone(), on_keep: { let mut leaf_to = leaf_to.clone(); move |id: String| leaf_to(descend(&tree.peek(), &id)) } }
            }
            if let Some(Sheet::Sources(sources)) = (page.sheet)() {
                SourcesSheet { page, sources }
            }
            if (page.sheet)() == Some(Sheet::ChatContext) {
                ChatContext { page, path: visible, budget: b, busy: busy || compacting(), on_compact: on_compact.clone(), on_new: on_new_from_summary.clone() }
            }
            if (page.sheet)() == Some(Sheet::Prompts) {
                PromptsSheet { ctx: ctx.clone(), page }
            }
            if (page.sheet)() == Some(Sheet::Attach) {
                AttachSheet { ctx: ctx.clone(), page, profile: active.clone(), chat_id: current(), version }
            }
            ChatHead { ctx: ctx.clone(), view, current, page, has_key: has_key(), model_name, percent, selected: in_use, on_pick, version }
            if (page.finding)() { FindBar { page } }
            if !has_key() {
                KeyBox { page }
            } else {
                if msgs.read().is_empty() && !busy && failure.is_none() {
                    EmptyChat { key: "{current():?}-{(page.temporary)()}-{selected():?}", ctx: ctx.clone(), selected: selected(), page, prefill }
                } else {
                    MessageList { whole: (page.finding)(), on_sources: move |list| page.sheet.set(Some(Sheet::Sources(list))), dir: data_dir.clone().unwrap_or_default(), status: answer.status, messages: msgs(), partial: answer.partial.clone(), waiting, error: failure.clone(), show_stats, prices: if show_stats { crate::ui::pages::chat_support::reply_prices(&ctx) } else { Default::default() }, show_thinking, live: if show_stats { answer.live } else { None }, folded: folded(&ctx, chat_meta().as_ref(), &msgs.read(), b.chars_per_token), selected: selected(), on_retry, busy, on_regen, on_say, versions: version_info, on_switch, on_regen_with, on_compare: move |id: String| page.sheet.set(Some(Sheet::Compare(id))), on_menu: move |id: String| page.sheet.set(Some(Sheet::Message(id))), on_fork, going: answer.going.clone(), looking: answer.looking.clone(), since: answer.since, on_answer: move |said| if let Some(id) = current.peek().clone() { runs.answer(&id, said) } }
                }
                if (near || compacting()) && current().is_some() { Banner { full, busy: compacting(), on_compact, on_new: on_new_from_summary } }
                if (page.sheet)() == Some(Sheet::Voice) {
                    VoiceMode { ctx: ctx.clone(), page, view, spoken_turn: spoken, runs, current, on_send: on_send.clone(), on_stop: on_stop.clone() }
                }
                if rewound { Rewound { on_back: bring_back } }
                Composer { chat: current, page, busy, estimate, show_estimate, on_send, on_stop, prefill, on_plus: move |()| page.sheet.set(Some(Sheet::Attach)) }
                Tabs { page, on_home: move |()| current.set(None) }
            }
        }
    }
}
