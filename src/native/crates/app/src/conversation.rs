// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Per-task reading preferences and presentation of ordinary single-emoji replies.
pub mod links;
pub mod minimap;
pub mod plan;
pub(crate) mod usage;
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

#[cfg(test)]
thread_local! {
    pub(crate) static REPLY_CHECKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Board {
    pub(crate) fn replies(&self, key: &Key, handoff: bool) -> ReplyState {
        #[cfg(test)]
        REPLY_CHECKS.set(REPLY_CHECKS.get() + 1);
        if self.archived.contains(&key.space) {
            return ReplyState {
                offline: false,
                can_send: false,
                read_only: true,
            };
        }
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
    b.archived.insert(k.space.clone());
    for human in [true, false] {
        b.tasks[0].human = human;
        for handoff in [true, false] {
            let state = b.replies(&k, handoff);
            assert!(state.read_only && !state.can_send);
        }
    }
}

pub struct ReactionBadge {
    pub emoji: String,
    pub count: usize,
    senders: Vec<String>,
}

impl ReactionBadge {
    pub fn label(&self) -> String {
        format!("{} reacted {}", self.senders.join(" and "), self.emoji)
    }
}

#[derive(Default)]
pub struct Chat {
    pub held_machine: Option<(String, String)>,
    pub machine_read: Option<std::rc::Rc<()>>,
    pub(crate) usage: Option<usage::Usage>,
    // A folded request may be trusted for future calls only after a full reading.
    pub reviewed: HashMap<String, bool>,
    pub delayed_labels: HashSet<String>,
    /// Where the status steps are scrolled to, and the number of steps and
    /// the width the newest was last brought into view for.
    pub steps: (gpui::ScrollHandle, usize, gpui::Pixels),
    pub worked: HashMap<usize, i64>,
    pub toolbar_focus: HashMap<String, gpui::FocusHandle>,
    pub reaction_for: Option<String>,
    pub map: minimap::Minimap,
    pub links: Vec<links::Link>,
    pub links_open: bool,
    pub links_folded: Option<bool>,
    pub links_empty: bool,
    pub plan: Option<plan::Plan>,
    pub plan_open: bool,
    pub comment: Option<(String, gpui::Entity<ui::editor::Editor>)>,
    pub delayed: Option<Delayed>,
    pub queue: Queue,
    /// A Stop, or a fork of this task, is on its way.
    pub stopping: bool,
    pub forking: bool,
    /// The turn the server knows nothing of: the agent ended it without a word.
    pub idle: Option<Turn>,
    pub pinned: Option<String>,
    pub collapsed: HashSet<String>,
    pub badges: HashMap<usize, Vec<ReactionBadge>>,
    pub hidden: HashSet<usize>,
    pub latest: Option<usize>,
}

pub struct Seconds(pub u64);

pub struct Delayed {
    pub text: String,
    pub files: Vec<Upload>,
    pub seconds: gpui::Entity<Seconds>,
    // Taking the message out of its thread cancels this countdown.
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
        self.usage = usage::latest(messages);
        if let Some(plan) = &mut self.plan {
            plan.collect(messages);
        }
        self.map.rows.clear();
        self.worked.clear();
        let mut since = None;
        for (i, m) in messages.iter().enumerate().skip(1) {
            if m.mine {
                since = m.created;
            } else if !matches!(
                m.metadata["type"].as_str(),
                Some("agent_usage" | "agent_notice" | "agent_thought" | "agent_plan" | "draft")
            ) && let (Some(start), Some(end)) = (since, m.created)
                && (end - start).num_seconds() >= 1
            {
                self.worked.insert(i, (end - start).num_seconds());
            }
        }
        self.badges.clear();
        self.hidden.clear();
        let mut last = [None, None];
        for (i, m) in messages.iter().enumerate().skip(1) {
            if matches!(
                m.metadata["type"].as_str(),
                Some("agent_usage" | "agent_notice" | "agent_thought")
            ) || (m.metadata["type"] == "draft" && m.text.trim().is_empty())
            {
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
                let emoji = m.text.trim();
                let who = if m.mine {
                    m.metadata["personName"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("You")
                } else {
                    "Agent"
                };
                if let Some(badge) = group.iter_mut().find(|b| b.emoji == emoji) {
                    badge.count += 1;
                    if !badge.senders.iter().any(|name| name == who) {
                        badge.senders.push(who.to_owned());
                    }
                } else {
                    group.push(ReactionBadge {
                        emoji: emoji.into(),
                        count: 1,
                        senders: vec![who.to_owned()],
                    });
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
    assert_eq!(chat.badges[&1][0].label(), "You reacted 👩🏽‍💻");
    assert_eq!(chat.badges[&1][0].count, 2);
    assert_eq!(chat.badges[&1][1].label(), "You reacted 🇦🇺");
    assert_eq!(chat.latest, Some(1));
    assert_eq!(chat.map.rows, [2, 6, 8]);
    assert_eq!(chat.hidden, HashSet::from([3, 4, 5, 7]));
    messages[4].metadata = serde_json::json!({"personName":"Rae"});
    messages.push(reply("🎉", false));
    chat.fold(&messages);
    assert_eq!(chat.badges[&1][0].label(), "You and Rae reacted 👩🏽‍💻");
    assert_eq!(chat.badges[&8][0].label(), "Agent reacted 🎉");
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
    /// Accepted by POST, still awaiting the feed. Never persisted or retried.
    pub posted: Vec<Pending>,
    /// The feed already contains the in-flight head. Keep its slot until
    /// the POST returns so that its result cannot consume the next reply.
    pub echoed: bool,
    /// Wait for the destination history before retrying a carried message.
    pub relocating: bool,
    pub working: bool,
    pub sending: bool,
}
pub struct Pending {
    pub text: String,
    pub files: Vec<Upload>,
    pub editor: Option<gpui::Entity<ui::editor::Editor>>,
    /// Kept back by a Stop until it is sent with Send Now.
    pub held: bool,
    /// By the Stop on its way, which lets it go again if it is refused.
    pub stopping: bool,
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
            stopping: false,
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
    pub fn visible(&self) -> &[Pending] {
        &self.items[usize::from(self.echoed)..]
    }

    pub fn receive(&mut self, messages: &[Message]) -> bool {
        if self.items.is_empty() && self.posted.is_empty() {
            return false;
        }
        let keys: HashSet<_> = messages
            .iter()
            .map(|m| m.client_key.as_str())
            .filter(|k| !k.is_empty())
            .collect();
        self.posted.retain(|p| !keys.contains(p.key.as_str()));
        let before = self.visible().len();
        if self.sending && keys.contains(self.items[0].key.as_str()) {
            self.echoed = true;
        }
        let mut head = self.sending;
        self.items
            .retain(|p| std::mem::take(&mut head) || !keys.contains(p.key.as_str()));
        self.visible().len() != before
    }
    /// The head's text, files and key, now on its way.
    pub fn next(&mut self) -> Option<(String, Vec<Upload>, String)> {
        if self.relocating || self.working || self.sending {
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
            item.stopping = !item.held;
            item.held = true;
        }
    }
    /// The Stop was answered. One that was refused ended no turn, so what it
    /// held goes as before.
    pub fn stopped(&mut self, refused: bool) {
        for item in &mut self.items {
            if std::mem::take(&mut item.stopping) && refused {
                item.held = false;
            }
        }
    }
    /// Put back, ahead of anything written since, what was queued when the app
    /// last ran. One that was on its way keeps its name, so the server does not
    /// post it twice.
    pub fn restore(&mut self, saved: Vec<crate::drafts::Saved>) {
        let items = saved.into_iter().map(|s| {
            let mut item = Pending::new(s.text, s.files, false);
            if !s.key.is_empty() {
                item.key = s.key;
            }
            item.held = s.held;
            item
        });
        let at = usize::from(self.sending);
        self.items.splice(at..at, items);
    }
    /// Make this one the next to go.
    pub fn promote(&mut self, index: usize) {
        let mut item = self.items.remove(index);
        item.held = false;
        self.items.insert(usize::from(self.sending), item);
    }
    /// The server will not take the one on its way, so it waits for its own
    /// Send Now and lets the rest pass. True when there is one to send next.
    pub fn refuse(&mut self) -> bool {
        if self.echoed {
            return self.finish(true);
        }
        if self.sending
            && let Some(item) = self.items.first_mut()
        {
            item.held = true;
        }
        self.sending = false;
        self.items.iter().any(|p| !p.held)
    }
    /// The send ended. True when the one after it may go now: a turn's end is
    /// what sends one written mid-turn.
    pub fn finish(&mut self, success: bool) -> bool {
        let echoed = std::mem::take(&mut self.echoed);
        let sent = self.sending && (success || echoed);
        if sent {
            let item = self.items.remove(0);
            if !echoed && !item.key.is_empty() {
                self.posted.push(item);
            }
        }
        self.sending = false;
        sent && self
            .items
            .iter()
            .find(|p| !p.held)
            .is_some_and(|p| p.direct)
    }
}
/// What started a turn: the last thing a person said, and the agent's mark.
pub type Turn = (Option<String>, Option<i64>);
impl Thread {
    pub fn turn(&self) -> Turn {
        let messages = self.messages.get(1..).unwrap_or_default().iter().rev();
        let said = messages.clone().find(|m| m.mine).map(|m| m.id.clone());
        let mut marks = messages.filter(|m| m.metadata["type"] == "agent_usage");
        (said, marks.next().and_then(marked_start))
    }
    pub fn update_working(&mut self, board: &Board, key: &Key) {
        self.chat.queue.working = board
            .task(key)
            .is_some_and(|task| task.status == "ongoing" && !task.human)
            && board
                .space(&key.space)
                .is_some_and(|s| s.supports_stop && self.turn_active(s.connected, s.ends_turns));
    }

    pub fn turn_active(&self, connected: bool, ends_turns: bool) -> bool {
        if !connected
            || self
                .chat
                .idle
                .as_ref()
                .is_some_and(|idle| *idle == self.turn())
        {
            return false;
        }
        let messages = self.messages.get(1..).unwrap_or_default();
        let usage = messages
            .iter()
            .rev()
            .find(|m| m.metadata["type"] == "agent_usage");
        if let Some(m) = usage {
            if marked_start(m).is_some() {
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
fn a_refused_message_lets_the_next_one_pass() {
    let mut q = Queue::default();
    for text in ["too large", "after it"] {
        q.items.push(Pending::new(text.into(), vec![], false));
    }
    assert_eq!(q.next().unwrap().0, "too large");
    assert!(q.refuse());
    assert_eq!(q.next().unwrap().0, "after it");
    q.finish(true);
    assert!(q.next().is_none());
    assert!(q.items[0].held && q.items[0].text == "too large");
    q.promote(0);
    q.next().unwrap();
    assert!(!q.refuse());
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

pub(crate) fn agent_name(
    space: Option<&crate::model::Space>,
    registry: &[(String, String)],
    id: &str,
) -> String {
    if id.is_empty() {
        return "Agent".into();
    }
    space
        .and_then(|s| s.agents.iter().find(|a| a.id == id || a.alias == id))
        .filter(|a| !a.name.is_empty() && a.name != a.id)
        .map(|a| a.name.clone())
        .or_else(|| {
            registry
                .iter()
                .find(|a| a.0 == id && !a.1.is_empty())
                .map(|a| a.1.clone())
        })
        .unwrap_or_else(|| match id {
            "claude-code" => "Claude Code".into(),
            _ => id.to_owned(),
        })
}
pub(crate) fn writer(
    space: Option<&crate::model::Space>,
    registry: &[(String, String)],
    m: &Message,
) -> String {
    let Some(agent) = m.agent.as_deref().filter(|s| !s.is_empty()) else {
        return "Agent".into();
    };
    let mut name = agent_name(space, registry, agent);
    for s in ["agentModel", "agentEffort"]
        .iter()
        .filter_map(|k| m.metadata[k].as_str())
        .filter(|s| !s.is_empty())
    {
        name.push_str(" · ");
        name.push_str(s);
    }
    name
}
pub(crate) fn handoff(
    space: Option<&crate::model::Space>,
    registry: &[(String, String)],
    m: &Message,
) -> String {
    let name = |id: &str| agent_name(space, registry, id);
    let to = name(m.metadata["to"].as_str().unwrap_or_default());
    let mut line = match m.metadata["from"].as_str().filter(|s| !s.is_empty()) {
        Some(id) => format!("Handed off · {} → {to}", name(id)),
        None => format!("Handed off · to {to}"),
    };
    for s in ["model", "effort"]
        .iter()
        .filter_map(|k| m.metadata[k].as_str())
        .filter(|s| !s.is_empty())
    {
        line.push_str(" · ");
        line.push_str(s);
    }
    line
}
pub(crate) fn working(
    board: &Board,
    key: &Key,
    registry: &[(String, String)],
    messages: &[Message],
) -> String {
    let chosen = board
        .task(key)
        .map(|t| t.chosen.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            messages
                .iter()
                .rev()
                .filter(|m| !m.mine)
                .find_map(|m| m.agent.as_deref().filter(|a| !a.is_empty()))
        })
        .unwrap_or_default();
    agent_name(board.space(&key.space), registry, chosen)
}
fn timestamp(value: &serde_json::Value) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(value.as_str()?)
        .ok()
        .map(|d| d.timestamp_millis())
}

fn marked_start(m: &Message) -> Option<i64> {
    timestamp(&m.metadata["turnStartedAt"])
        .filter(|start| Some(*start) > timestamp(&m.metadata["reportedAt"]))
}

// A progress reply clears the glance. A later status change resets only the clock.
pub(crate) fn activity_since(messages: &[Message]) -> Option<i64> {
    let last = messages
        .iter()
        .skip(1)
        .rev()
        .find(|m| {
            m.created.is_some() && (m.mine || m.metadata["type"].as_str().unwrap_or("").is_empty())
        })
        .and_then(|m| m.created)
        .map(|t| t.timestamp_millis());
    let footer = messages
        .iter()
        .rev()
        .find(|m| m.metadata["type"] == "agent_usage")
        .and_then(marked_start);
    last.max(footer)
}

pub(crate) fn active_since(messages: &[Message]) -> Option<i64> {
    let started = messages
        .first()
        .and_then(|m| m.metadata["transitions"].as_array())
        .and_then(|v| v.iter().rev().find(|s| s["toState"] == "ongoing"))
        .and_then(|s| timestamp(&s["createdAt"]));
    started.max(activity_since(messages))
}
#[test]
fn replies_keep_their_own_writer_and_time() {
    use crate::model::{Agent, Space};
    let mut space = Space::default();
    space.agents.push(Agent {
        id: "a".into(),
        alias: "first".into(),
        name: "Attached".into(),
        ..Default::default()
    });
    let registry = vec![("b".to_string(), "Previous".to_string())];
    let mut messages = vec![Message::default()];
    for (at, agent, kind) in [
        (1, "", ""),
        (2, "first", ""),
        (3, "a", "agent_thought"),
        (5, "b", ""),
        (8, "", ""),
        (8, "a", ""),
    ] {
        let mut m = Message {
            mine: agent.is_empty(),
            agent: Some(agent.into()),
            created: chrono::DateTime::from_timestamp(at, 0).map(|t| t.fixed_offset()),
            metadata: serde_json::json!({"agentModel":"Large","agentEffort":"High"}),
            ..Default::default()
        };
        if !kind.is_empty() {
            m.metadata["type"] = kind.into()
        }
        messages.push(m);
    }
    let mut chat = Chat::default();
    chat.fold(&messages);
    assert_eq!(chat.worked, HashMap::from([(2, 1), (4, 4)]));
    assert_eq!(
        writer(Some(&space), &registry, &messages[2]),
        "Attached · Large · High"
    );
    assert_eq!(
        writer(Some(&space), &registry, &messages[4]),
        "Previous · Large · High"
    );
    assert_eq!(writer(None, &registry, &messages[1]), "Agent");
    assert_eq!(agent_name(None, &registry, "other"), "other");
    assert_eq!(active_since(&messages), Some(8000));
    messages[0].metadata = serde_json::json!({"to":"b","from":"a","effort":"High","transitions":[{"toState":"ongoing","createdAt":"1970-01-01T00:00:09Z"}]});
    assert_eq!(
        handoff(Some(&space), &registry, &messages[0]),
        "Handed off · Attached → Previous · High"
    );
    assert_eq!(active_since(&messages), Some(9000));
}
