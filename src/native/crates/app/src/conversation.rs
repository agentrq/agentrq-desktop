// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Per-task reading preferences and presentation of ordinary single-emoji replies.
use crate::model::{Key, Message};
use icu_properties::{CodePointSetData, props::ExtendedPictographic};
use std::collections::{HashMap, HashSet};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub struct Chat {
    pub queue: Queue,
    pub pinned: Option<String>,
    pub collapsed: HashSet<String>,
    pub badges: HashMap<usize, Vec<(String, usize)>>,
    pub hidden: HashSet<usize>,
    pub latest: Option<usize>,
}

fn reaction(m: &Message) -> bool {
    let text = m.text.trim();
    !m.waiting
        && m.files.is_empty()
        && m.metadata["type"].is_null()
        && !text.is_empty()
        && text.graphemes(true).nth(1).is_none()
        && text.chars().any(|c| {
            matches!(c, '\u{1f1e6}'..='\u{1f1ff}' | '\u{20e3}')
                || CodePointSetData::new::<ExtendedPictographic>().contains(c)
        })
}
impl Chat {
    pub fn storage(k: &Key) -> Key {
        Key {
            space: format!("cards:{}", k.space),
            id: k.id.clone(),
        }
    }
    pub fn restore(&mut self, value: &str) {
        if let Ok((pinned, collapsed)) = serde_json::from_str(value) {
            self.pinned = pinned;
            self.collapsed = collapsed;
        }
    }
    pub fn toggle(&mut self, id: &str, pin: bool) -> String {
        if pin {
            self.pinned = (self.pinned.as_deref() != Some(id)).then(|| id.to_owned());
        } else if !self.collapsed.remove(id) {
            self.collapsed.insert(id.to_owned());
        }
        serde_json::to_string(&(&self.pinned, &self.collapsed)).unwrap()
    }
    pub fn fold(&mut self, messages: &[Message]) {
        self.badges.clear();
        self.hidden.clear();
        let mut last = [None, None];
        for (i, m) in messages.iter().enumerate().skip(1) {
            if matches!(
                m.metadata["type"].as_str(),
                Some("agent_usage" | "agent_notice" | "agent_thought")
            ) {
                self.hidden.insert(i);
                continue;
            }
            if matches!(m.metadata["type"].as_str(), Some("agent_plan" | "draft")) {
                continue;
            }
            if let Some(target) = last[(!m.mine) as usize]
                && reaction(m)
            {
                self.hidden.insert(i);
                let group = self.badges.entry(target).or_default();
                if let Some((_, count)) = group.iter_mut().find(|(emoji, _)| emoji == m.text.trim())
                {
                    *count += 1;
                } else {
                    group.push((m.text.trim().into(), 1));
                }
            } else {
                last[m.mine as usize] = Some(i);
            }
        }
        self.latest = last[0];
    }
}

#[test]
fn folds_opposite_side_and_skips_telemetry() {
    let mut chat = Chat::default();
    let reply = |text: &str, mine| Message {
        text: text.into(),
        mine,
        ..Default::default()
    };
    let mut messages = vec![
        Message::default(),
        reply("👋", false),
        reply("ok", true),
        reply("👩🏽‍💻", true),
        reply(" 👩🏽‍💻 ", true),
        reply("🇦🇺", true),
        reply("👍👍", true),
        Message {
            metadata: serde_json::json!({"type":"agent_usage"}),
            ..Default::default()
        },
        Message {
            waiting: true,
            ..reply("👍", true)
        },
    ];
    chat.fold(&messages);
    assert_eq!(chat.badges[&1], [("👩🏽‍💻".into(), 2), ("🇦🇺".into(), 1)]);
    assert_eq!(chat.latest, Some(1));
    assert_eq!(chat.hidden, HashSet::from([3, 4, 5, 7]));
    messages.truncate(3);
    chat.fold(&messages);
    assert!(chat.hidden.is_empty() && chat.badges.is_empty());
}
#[test]
fn one_pin_and_independent_folds() {
    let mut chat = Chat::default();
    chat.toggle("a", true);
    chat.toggle("b", true);
    let value = chat.toggle("pinned:b", false);
    let mut saved = Chat::default();
    saved.restore(&value);
    assert_eq!(saved.pinned.as_deref(), Some("b"));
    assert!(!saved.collapsed.contains("b"));
    saved.toggle("pinned:b", false);
    saved.toggle("b", true);
    assert!(saved.collapsed.is_empty() && saved.pinned.is_none());
}

use crate::model::{Thread, Upload};
#[derive(Default)]
pub struct Queue {
    pub items: Vec<Pending>,
    pub working: bool,
    pub sending: bool,
}
pub struct Pending {
    pub text: String,
    pub files: Vec<Upload>,
    pub editor: Option<gpui::Entity<ui::editor::Editor>>,
}
impl Queue {
    pub fn next(&mut self) -> Option<(String, Vec<Upload>)> {
        let first = self.items.first()?;
        if self.working || self.sending || first.editor.is_some() {
            return None;
        }
        self.sending = true;
        Some((first.text.clone(), first.files.clone()))
    }
    pub fn finish(&mut self, success: bool) {
        if self.sending && success {
            self.items.remove(0);
        }
        self.sending = false;
    }
}
impl Thread {
    pub fn turn_active(&self, connected: bool, ends_turns: bool) -> bool {
        let messages = self.messages.get(1..).unwrap_or_default();
        let usage = messages
            .iter()
            .rev()
            .find(|m| m.metadata["type"] == "agent_usage");
        if let Some(m) = usage {
            if connected
                && m.metadata["turnStartedAt"]
                    .as_str()
                    .is_some_and(|s| !s.is_empty())
            {
                return true;
            }
            if let Some(at) = messages
                .iter()
                .rev()
                .find(|m| m.mine)
                .and_then(|m| m.created)
                && let Some(reported) = m.metadata["reportedAt"]
                    .as_str()
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                && reported > at
            {
                return false;
            }
        }
        for m in messages.iter().rev() {
            if m.mine {
                return true;
            }
            if m.metadata["type"] == "agent_usage"
                || (m.metadata["type"].is_null()
                    && ((!ends_turns && usage.is_none())
                        || [
                            "⚠️ The agent stopped",
                            "⚠️ The turn was cancelled",
                            "⚠️ The agent refused",
                            "⚠️ The agent declined",
                            "⚠️ The agent hit an error",
                            "⚠️ The agent logged out",
                            "⚠️ The agent ended its turn",
                        ]
                        .iter()
                        .any(|s| m.text.starts_with(s))))
            {
                return false;
            }
        }
        true
    }
}
#[test]
fn turns_are_not_progress_replies() {
    let mut t = Thread::default();
    t.append(Message {
        mine: true,
        ..Default::default()
    });
    t.append(Message {
        text: "still working".into(),
        ..Default::default()
    });
    assert!(t.turn_active(true, true));
    assert!(!t.turn_active(true, false));
    t.append(Message {
        metadata: serde_json::json!({"type":"agent_usage","turnStartedAt":"2026-02-01T00:00:00Z"}),
        ..Default::default()
    });
    assert!(t.turn_active(true, true));
    assert!(!t.turn_active(false, true));
    t.messages.last_mut().unwrap().metadata["turnStartedAt"] = serde_json::Value::Null;
    assert!(!t.turn_active(true, true));
}
#[test]
fn queue_preserves_failures_and_dispatches_only_once() {
    let mut q = Queue {
        working: true,
        ..Default::default()
    };
    for text in ["one", "two"] {
        q.items.push(Pending {
            text: text.into(),
            files: vec![],
            editor: None,
        });
    }
    assert!(q.next().is_none());
    q.working = false;
    assert_eq!(q.next().unwrap().0, "one");
    assert!(q.next().is_none());
    q.finish(false);
    assert_eq!(q.next().unwrap().0, "one");
    q.finish(true);
    assert_eq!(q.next().unwrap().0, "two");
}
