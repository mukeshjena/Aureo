//! Response versions: the message tree, sibling groups and the selected path.
//!
//! Regenerating or editing adds a sibling that shares the same (notice-skipping) parent. The
//! selected path is stored as one leaf id; the path is that leaf's chain of parents.

use std::collections::HashMap;

use crate::domain::{Message, MessageKind};

/// Position of a message among its versions (1-based) and how many versions exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub index: usize,
    pub total: usize,
}

fn by_id(all: &[Message]) -> HashMap<&str, &Message> {
    all.iter().map(|m| (m.id.as_str(), m)).collect()
}

/// Parent id once inline notices are skipped, so a regenerated reply that followed a failover
/// notice still groups with a reply that did not.
fn effective_parent<'a>(index: &HashMap<&'a str, &'a Message>, m: &'a Message) -> Option<&'a str> {
    let mut parent = m.parent_id.as_deref();
    while let Some(p) = parent {
        match index.get(p) {
            Some(pm) if pm.kind == MessageKind::Notice => parent = pm.parent_id.as_deref(),
            _ => return Some(p),
        }
    }
    None
}

/// Messages from the root down to `leaf`, notices included. Empty when `leaf` is unknown.
pub fn path_to(all: &[Message], leaf: &str) -> Vec<Message> {
    let index = by_id(all);
    let mut out = Vec::new();
    let mut cursor = index.get(leaf).copied();
    while let Some(m) = cursor {
        out.push(m.clone());
        if out.len() > all.len() {
            break;
        }
        cursor = m.parent_id.as_deref().and_then(|p| index.get(p).copied());
    }
    out.reverse();
    out
}

/// The leaf used when none is stored: the newest message.
pub fn default_leaf(all: &[Message]) -> Option<&str> {
    all.last().map(|m| m.id.as_str())
}

/// Follows the newest child from `id` down to a leaf.
pub fn descend(all: &[Message], id: &str) -> String {
    let mut current = id.to_string();
    for _ in 0..all.len() {
        match all
            .iter()
            .rev()
            .find(|m| m.parent_id.as_deref() == Some(current.as_str()))
        {
            Some(child) => current = child.id.clone(),
            None => break,
        }
    }
    current
}

/// Messages of the same kind that share `id`'s parent, oldest first (including `id`).
pub fn siblings<'a>(all: &'a [Message], id: &str) -> Vec<&'a Message> {
    let index = by_id(all);
    let Some(me) = index.get(id).copied() else {
        return Vec::new();
    };
    if me.kind == MessageKind::Notice {
        return vec![me];
    }
    let parent = effective_parent(&index, me);
    all.iter()
        .filter(|m| m.kind == me.kind && effective_parent(&index, m) == parent)
        .collect()
}

/// True when `id` answers the last request of the chosen path, so one more reply can be written
/// beside it.
pub fn last_question(path: &[Message], all: &[Message], id: &str) -> bool {
    let last = path.iter().rfind(|m| m.kind == MessageKind::Assistant);
    let ends = path.iter().rfind(|m| m.kind != MessageKind::Notice);
    last.is_some_and(|l| ends.is_some_and(|e| e.id == l.id))
        && last.is_some_and(|l| siblings(all, id).iter().any(|s| s.id == l.id))
}

/// Length of the path to keep when the last reply is regenerated: everything before that reply
/// and before the failover notices that preceded it.
pub fn regen_keep_len(path: &[Message]) -> Option<usize> {
    let at = path
        .iter()
        .rposition(|m| m.kind == MessageKind::Assistant)?;
    let keep = path[..at]
        .iter()
        .rposition(|m| m.kind != MessageKind::Notice)
        .map_or(0, |i| i + 1);
    Some(keep)
}

/// Version position of every message on `path` that has at least one sibling.
pub fn positions(all: &[Message], path: &[Message]) -> HashMap<String, Position> {
    let mut out = HashMap::new();
    for m in path.iter().filter(|m| m.kind != MessageKind::Notice) {
        let group = siblings(all, &m.id);
        if group.len() > 1 {
            if let Some(i) = group.iter().position(|s| s.id == m.id) {
                out.insert(
                    m.id.clone(),
                    Position {
                        index: i + 1,
                        total: group.len(),
                    },
                );
            }
        }
    }
    out
}

/// New leaf after moving `delta` versions from `id`, or `None` when there is nowhere to go.
pub fn switched_leaf(all: &[Message], id: &str, delta: i32) -> Option<String> {
    let group = siblings(all, id);
    let at = group.iter().position(|m| m.id == id)?;
    let target = usize::try_from(i64::try_from(at).ok()? + i64::from(delta)).ok()?;
    let chosen = group.get(target)?;
    Some(descend(all, &chosen.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(id: &str, parent: Option<&str>, kind: MessageKind) -> Message {
        Message {
            id: id.into(),
            chat_id: "c".into(),
            parent_id: parent.map(str::to_string),
            kind,
            content: id.into(),
            reasoning: String::new(),
            profile_id: None,
            tokens_in: None,
            tokens_out: None,
            interrupted: false,
            truncated: false,
            created_at: 0,
            first_token_ms: None,
            total_ms: None,
        }
    }

    fn tree() -> Vec<Message> {
        use MessageKind::{Assistant as A, Notice as N, User as U};
        vec![
            msg("u1", None, U),
            msg("n1", Some("u1"), N),
            msg("a1", Some("n1"), A),
            msg("a2", Some("u1"), A),
            msg("u2", Some("a2"), U),
            msg("a3", Some("u2"), A),
            msg("u2b", Some("a2"), U),
        ]
    }

    #[test]
    fn path_follows_parents() {
        let ids: Vec<String> = path_to(&tree(), "a3").into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["u1", "a2", "u2", "a3"]);
        assert!(path_to(&tree(), "zzz").is_empty());
    }

    #[test]
    fn notice_skipping_groups_regenerated_replies() {
        let all = tree();
        let ids: Vec<&str> = siblings(&all, "a2").iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["a1", "a2"]);
        let edits: Vec<&str> = siblings(&all, "u2").iter().map(|m| m.id.as_str()).collect();
        assert_eq!(edits, ["u2", "u2b"]);
    }

    #[test]
    fn positions_only_for_messages_with_siblings() {
        let all = tree();
        let path = path_to(&all, "a3");
        let pos = positions(&all, &path);
        assert_eq!(pos.get("a2"), Some(&Position { index: 2, total: 2 }));
        assert_eq!(pos.get("u2"), Some(&Position { index: 1, total: 2 }));
        assert!(!pos.contains_key("u1"));
    }

    #[test]
    fn regen_drops_reply_and_its_notices() {
        let all = tree();
        let path = path_to(&all, "a1");
        assert_eq!(regen_keep_len(&path), Some(1));
        assert_eq!(regen_keep_len(&path_to(&all, "u1")), None);
    }

    #[test]
    fn switching_selects_the_other_branch() {
        let all = tree();
        assert_eq!(switched_leaf(&all, "u2", 1).as_deref(), Some("u2b"));
        assert_eq!(switched_leaf(&all, "a2", -1).as_deref(), Some("a1"));
        assert_eq!(switched_leaf(&all, "a2", 1), None);
        assert_eq!(switched_leaf(&all, "a1", 1).as_deref(), Some("u2b"));
    }

    #[test]
    fn descend_prefers_newest_child() {
        assert_eq!(descend(&tree(), "a2"), "u2b");
        assert_eq!(default_leaf(&tree()), Some("u2b"));
    }
}
