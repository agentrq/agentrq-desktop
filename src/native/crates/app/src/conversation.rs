// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Per-task reading preferences and presentation of ordinary single-emoji replies.
pub mod links;
pub mod minimap;
pub mod plan;
use crate::model::{Board, Key, Message};
use icu_properties::{CodePointSetData, props::ExtendedPictographic};
use std::collections::{HashMap, HashSet};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReplyState {
    pub offline: bool,
    pub read_only: bool,
    pub can_send: bool,
}

impl Board {
    pub(crate) fn replies(&self, key: &Key, handoff: bool) -> ReplyState {
        let task = self.task(key);
        let status = task.map_or("", |t| t.status.as_str());
        let agent = !handoff && !task.is_some_and(|t| t.human);
        let offline = agent && self.space(&key.space).is_some_and(|s| !s.connected);
        let loading = agent && (task.is_none() || self.space(&key.space).is_none());
        ReplyState {
            offline,
            read_only: loading || (offline && status != "pending"),
            can_send: !agent
                || !(loading || offline || matches!(status, "notstarted" | "pending" | "paused")),
        }
    }
}

#[test]
fn offline_replies_respect_assignment_and_handoff() {
    let mut b = Board::demo();
    b.spaces[0].connected = false;
    let k = b.tasks[0].key.clone();
    let allowed = ReplyState {
        offline: false,
        read_only: false,
        can_send: true,
    };
    assert_eq!(
        b.replies(&k, false),
        ReplyState {
            offline: true,
            read_only: true,
            can_send: false
        }
    );
    assert_eq!(b.replies(&k, true), allowed);
    b.tasks[0].human = true;
    assert_eq!(b.replies(&k, false), allowed);
    b.tasks[0].human = false;
    b.tasks[0].status = "pending".into();
    assert_eq!(
        b.replies(&k, false),
        ReplyState {
            offline: true,
            read_only: false,
            can_send: false
        }
    );
    b.spaces[0].connected = true;
    for status in ["notstarted", "pending", "paused"] {
        b.tasks[0].status = status.into();
        assert!(!b.replies(&k, false).can_send);
    }
    b.tasks[0].status = "ongoing".into();
    assert_eq!(b.replies(&k, false), allowed);
    assert!(Board::default().replies(&k, false).read_only);
}

#[derive(Default)]
pub struct Chat {
    pub toolbar_focus: HashMap<String, gpui::FocusHandle>,
    pub reaction_for: Option<String>,
    pub map: minimap::Minimap,
    pub links: Vec<links::Link>,
    pub links_open: bool,
    pub links_folded: bool,
    pub plan: Option<plan::Plan>,
    pub plan_open: bool,
    pub comment: Option<(String, gpui::Entity<ui::editor::Editor>)>,
    pub delayed_comment: Option<DelayedComment>,
    pub queue: Queue,
    pub pinned: Option<String>,
    pub collapsed: HashSet<String>,
    pub badges: HashMap<usize, Vec<(String, usize)>>,
    pub hidden: HashSet<usize>,
    pub latest: Option<usize>,
}

pub struct DelayedComment {
    pub text: String,
    pub seconds: u64,
    // Taking the comment out of its thread cancels this countdown.
    pub _timer: gpui::Task<()>,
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
        if let Some(plan) = &mut self.plan {
            plan.collect(messages);
        }
        self.map.rows.clear();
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
                if m.mine {
                    self.map.rows.push(i);
                }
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
    assert_eq!(chat.map.rows, [2, 6, 8]);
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
    /// Kept back by a Stop until it is sent with Send Now.
    pub held: bool,
    /// Names the message to the server, which takes a name once: sent again
    /// after a lost answer, it is not posted twice.
    pub key: String,
    /// Written while the agent was free, so it follows the one ahead at once.
    pub direct: bool,
}
impl Pending {
    pub fn new(text: String, files: Vec<Upload>, direct: bool) -> Self {
        Self {
            text,
            files,
            editor: None,
            held: false,
            key: message_key(),
            direct,
        }
    }
    /// Rewritten it is another message: under the old name the server would
    /// not take the change.
    pub fn rewrite(&mut self, text: String) {
        self.text = text;
        self.editor = None;
        self.key = message_key();
    }
}
/// Empty, which the server takes as no name, if the system has no randomness.
fn message_key() -> String {
    let mut bytes = [0; 16];
    if getrandom::fill(&mut bytes).is_err() {
        return String::new();
    }
    format!("{:032x}", u128::from_ne_bytes(bytes))
}
impl Queue {
    /// The head's text, files and key, now on its way.
    pub fn next(&mut self) -> Option<(String, Vec<Upload>, String)> {
        if self.working || self.sending {
            return None;
        }
        let at = self.items.iter().position(|p| !p.held)?;
        if self.items[at].editor.is_some() {
            return None;
        }
        // The one being sent is the head: `finish` and the view rely on it.
        let item = self.items.remove(at);
        self.items.insert(0, item);
        let first = &self.items[0];
        self.sending = true;
        Some((first.text.clone(), first.files.clone(), first.key.clone()))
    }
    /// Hold what is not on its way, as a Stop does. The turn it ends would
    /// otherwise send the next one and set the agent going again.
    pub fn hold(&mut self) {
        for item in self.items.iter_mut().skip(usize::from(self.sending)) {
            item.held = true;
        }
    }
    /// Make this one the next to go.
    pub fn promote(&mut self, index: usize) {
        let mut item = self.items.remove(index);
        item.held = false;
        self.items.insert(usize::from(self.sending), item);
    }
    /// The send ended. True when the one after it may go now: a turn's end is
    /// what sends one written mid-turn.
    pub fn finish(&mut self, success: bool) -> bool {
        let sent = self.sending && success;
        if sent {
            self.items.remove(0);
        }
        self.sending = false;
        sent && self
            .items
            .iter()
            .find(|p| !p.held)
            .is_some_and(|p| p.direct)
    }
}
impl Thread {
    pub fn turn_active(&self, connected: bool, ends_turns: bool) -> bool {
        if !connected {
            return false;
        }
        let messages = self.messages.get(1..).unwrap_or_default();
        let usage = messages
            .iter()
            .rev()
            .find(|m| m.metadata["type"] == "agent_usage");
        if let Some(m) = usage {
            if m.metadata["turnStartedAt"]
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
    assert!(!t.turn_active(false, true));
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
        q.items.push(Pending::new(text.into(), vec![], false));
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
#[test]
fn only_one_written_while_the_agent_was_free_follows_at_once() {
    let mut q = Queue::default();
    for (text, direct) in [("one", true), ("two", true), ("three", false)] {
        q.items.push(Pending::new(text.into(), vec![], direct));
    }
    let key = q.next().unwrap().2;
    assert_eq!((key.len(), &key), (32, &q.items[0].key));
    assert!(!q.finish(false));
    // Tried again, it goes under the same name.
    assert_eq!(q.next().unwrap().2, key);
    assert!(q.finish(true));
    q.next().unwrap();
    assert!(!q.finish(true), "the third waits for a turn's end");
    let old = q.items[0].key.clone();
    q.items[0].rewrite("changed".into());
    assert!(q.items[0].text == "changed" && q.items[0].key != old);
}
#[test]
fn a_stop_holds_the_queue_until_send_now() {
    let mut q = Queue {
        working: true,
        ..Default::default()
    };
    let push = |q: &mut Queue, text: &str| {
        q.items.push(Pending::new(text.into(), vec![], false));
    };
    push(&mut q, "one");
    push(&mut q, "two");
    q.hold();
    q.working = false;
    assert!(q.next().is_none());
    // Written after the Stop, it goes and the held ones stay.
    push(&mut q, "three");
    assert_eq!(q.next().unwrap().0, "three");
    q.hold();
    assert!(!q.items[0].held);
    q.finish(true);
    assert!(q.next().is_none());
    q.promote(1);
    assert_eq!(q.next().unwrap().0, "two");
    q.finish(true);
    assert_eq!(q.items.len(), 1);
    assert!(q.items[0].held);
}
