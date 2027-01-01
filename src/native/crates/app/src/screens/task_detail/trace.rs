// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use client::routes::ToolCall;
use gpui::{ScrollStrategy, UniformListScrollHandle};
use serde_json::{Value, json};
use std::sync::Arc;

pub const LANES: [&str; 5] = ["INPUT", "AGENT", "THINKING", "TOOLS", "NOTICES"];
pub const ALL: usize = 5;
pub const FAILED: usize = 6;
pub const PAGE: usize = 200;
#[derive(Default, Clone)]
pub struct Entry {
    pub id: String,
    pub time: i64,
    pub lane: usize,
    pub badge: String,
    pub label: String,
    pub agent: Option<String>,
    pub preview: String,
    pub status: String,
    pub description: String,
    pub input: String,
    pub output: String,
    pub person: String,
    pub model: String,
    pub effort: String,
    pub elapsed: Option<u64>,
    pub parent: String,
    pub tool: bool,
}
impl Entry {
    pub fn tabs(&self, diff: bool) -> Vec<(&'static str, &'static str)> {
        let mut tabs = vec![("Summary", "S")];
        if self.lane != 3 {
            tabs.push(("Content", "P"))
        } else {
            if !self.tool || !self.input.is_empty() {
                tabs.push(("Payload", "P"))
            }
            if self.tool {
                tabs.push(("Output", "O"))
            }
            if diff {
                tabs.push(("Diff", "D"))
            }
        }
        tabs
    }
    pub fn verdict(&self) -> &str {
        match self.status.as_str() {
            "allow" | "allowed" => "Allowed",
            "allow_always" | "auto_allowed" => "Auto-allowed",
            "deny" | "denied" => "Denied",
            "pending" => "Pending",
            "accept" => "Answered",
            "decline" => "Declined",
            "cancel" | "cancelled" => "Cancelled",
            "running" => "Running",
            "completed" => "Completed",
            "failed" => "Failed",
            s => s,
        }
    }
    pub fn matches(&self, lane: usize, q: &str) -> bool {
        (lane == ALL
            || self.lane == lane
            || (lane == FAILED && self.lane == 3 && self.status == "failed"))
            && (q.is_empty()
                || [
                    &self.label,
                    &self.preview,
                    &self.description,
                    &self.input,
                    &self.output,
                ]
                .iter()
                .any(|s| s.to_lowercase().contains(q)))
    }
}
fn short(s: &str) -> String {
    let mut value = String::new();
    let mut space = false;
    let mut n = 0;
    for c in s.trim().chars() {
        if c.is_whitespace() {
            space = true;
            continue;
        }
        if space {
            value.push(' ');
            n += 1;
            space = false
        }
        if n >= 140 {
            value.push('…');
            break;
        }
        value.push(c);
        n += 1;
    }
    value
}
fn identity(name: &str, s: &str) -> (String, String) {
    (name.into(), s.chars().take(200).collect())
}
fn string(meta: &Value, k: &str) -> String {
    meta[k].as_str().unwrap_or_default().into()
}
pub fn build(messages: &[Message], calls: &[Arc<ToolCall>], earlier: bool) -> Vec<Entry> {
    let mut entries = Vec::with_capacity(messages.len() + calls.len());
    let mut matched = HashMap::new();
    let mut by_id = HashMap::new();
    for c in calls {
        let label = c.tool_name.clone().unwrap_or_default();
        let input = c.input_preview.clone().unwrap_or_default();
        *matched.entry(identity(&label, &input)).or_insert(0usize) += 1;
        let description = c.description.clone().unwrap_or_default();
        let time = c
            .created_at
            .as_deref()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map_or(0, |v| v.timestamp_millis());
        let preview = short(&format!(
            "{} {}",
            label,
            if input.is_empty() {
                &description
            } else {
                &input
            }
            .chars()
            .take(160)
            .collect::<String>()
        ));
        let id = c.id.clone().unwrap_or_default();
        by_id.insert(id.clone(), entries.len());
        entries.push(Entry {
            id: format!("t-{id}"),
            time,
            label,
            preview,
            input,
            description,
            lane: 3,
            badge: "TOOL".into(),
            tool: true,
            output: c.output.clone().unwrap_or_default(),
            status: c.status.clone().unwrap_or_default(),
            elapsed: c
                .additional
                .get("durationMs")
                .or_else(|| c.additional.get("elapsedMs"))
                .and_then(Value::as_u64),
            parent: c
                .additional
                .get("parentToolCallId")
                .or_else(|| c.additional.get("subAgentId"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            ..Default::default()
        });
    }
    let since = if earlier {
        entries.iter().map(|e| e.time).min().unwrap_or_default()
    } else {
        i64::MIN
    };
    for m in messages.iter().skip(usize::from(
        messages.first().is_some_and(|m| m.id.is_empty()),
    )) {
        let meta = &m.metadata;
        let kind = meta["type"].as_str().unwrap_or_default();
        let time = m.created.map_or(0, |d| d.timestamp_millis());
        if time < since || matches!(kind, "agent_usage" | "draft") {
            continue;
        }
        let mut e = Entry {
            id: format!("m-{}", m.id),
            time,
            person: string(meta, "personName"),
            agent: m.agent.clone(),
            model: string(meta, "agentModel"),
            effort: string(meta, "agentEffort"),
            input: m.text.clone(),
            ..Default::default()
        };
        if matches!(kind, "agent_thought" | "agent_plan" | "agent_notice")
            && let Some(t) = meta["text"].as_str().filter(|s| !s.is_empty())
        {
            e.input = t.into()
        }
        match kind {
            "agent_thought" | "agent_plan" => {
                e.lane = 2;
                e.label = if kind == "agent_plan" {
                    "Plan"
                } else {
                    "Thinking"
                }
                .into();
                e.badge = e.label.to_uppercase();
                if kind == "agent_thought" {
                    e.preview = short(
                        e.input
                            .lines()
                            .find(|l| !l.trim().is_empty())
                            .unwrap_or_default(),
                    );
                } else if meta["planType"] == "markdown" {
                    e.preview = short(&string(meta, "content"));
                }
                if kind == "agent_plan"
                    && let Some(items) = meta["entries"].as_array().filter(|i| !i.is_empty())
                {
                    let done = items.iter().filter(|i| i["status"] == "completed").count();
                    let current = items
                        .iter()
                        .find(|i| i["status"] == "in_progress")
                        .or_else(|| items.iter().find(|i| i["status"] != "completed"))
                        .unwrap_or(items.last().unwrap());
                    e.preview = short(&format!(
                        "{done}/{} · {}",
                        items.len(),
                        string(current, "content")
                    ));
                }
            }
            "agent_notice" => {
                e.lane = 4;
                e.label = meta["title"].as_str().unwrap_or("Notice").into();
                e.badge = match meta["severity"].as_str() {
                    Some("warning") => "WARNING",
                    Some("error") => "ERROR",
                    _ => "INFO",
                }
                .into();
                if meta["title"].is_string() {
                    e.preview = if let Some(description) =
                        meta["description"].as_str().filter(|s| !s.is_empty())
                    {
                        short(&format!("{} — {description}", e.label))
                    } else {
                        short(&e.label)
                    }
                }
            }
            "permission_request" => {
                e.label = meta["toolName"]
                    .as_str()
                    .or(meta["tool_name"].as_str())
                    .unwrap_or("Permission Request")
                    .into();
                e.input = meta["inputPreview"]
                    .as_str()
                    .or(meta["input_preview"].as_str())
                    .unwrap_or_default()
                    .into();
                if let Some(n) = matched.get_mut(&identity(&e.label, &e.input))
                    && *n > 0
                {
                    *n -= 1;
                    if let Some(ix) = by_id.get(&string(meta, "toolCallId")) {
                        entries[*ix].person = e.person;
                    }
                    continue;
                }
                e.lane = 3;
                e.badge = "TOOL".into();
                e.status = meta["status"].as_str().unwrap_or("pending").into();
                e.description = string(meta, "description");
                e.preview = short(&format!(
                    "{} {}",
                    e.label,
                    if e.input.is_empty() {
                        &e.description
                    } else {
                        &e.input
                    }
                ));
            }
            "elicitation_request" => {
                let form = meta["mode"] == "form";
                e.lane = 3;
                e.badge = "ASK".into();
                e.label = meta["message"]
                    .as_str()
                    .unwrap_or(if form { "Answer question" } else { "Open link" })
                    .into();
                e.preview = short(&e.label);
                e.status = meta["status"].as_str().unwrap_or("pending").into();
                let mut payload = if form {
                    json!({"mode":"form","requestedSchema":meta["requestedSchema"]})
                } else {
                    json!({"mode":"url","url":meta["url"]})
                };
                if !meta["content"].is_null() {
                    payload["answer"] = meta["content"].clone()
                }
                e.input = payload.to_string();
            }
            _ => {
                e.lane = usize::from(!m.mine);
                e.badge = LANES[e.lane].into();
                e.label = if !m.mine {
                    m.agent.clone().unwrap_or_else(|| "Agent".into())
                } else if meta["sender"] == "slack" {
                    e.badge = "SLACK".into();
                    "Slack".into()
                } else if e.person.is_empty() {
                    "You".into()
                } else {
                    e.person.clone()
                };
            }
        }
        if e.preview.is_empty() {
            e.preview = short(&e.input);
            if e.preview.is_empty() {
                e.preview = if e.lane == 2 || e.lane == 4 {
                    "(empty)"
                } else {
                    "(no text)"
                }
                .into()
            }
        }
        entries.push(e);
    }
    entries.sort_by_key(|e| (e.time, e.tool));
    entries
}

#[derive(Default)]
pub struct Trace {
    pub working: super::task_detail::tools::Working,
    pub groups: HashMap<usize, super::task_detail::tools::Group>,
    pub folds: HashMap<String, bool>,
    pub inspected: HashMap<String, String>,
    pub split: HashSet<String>,
    pub received: bool,
    pub calls: Vec<Arc<ToolCall>>,
    pub older: Vec<Arc<ToolCall>>,
    pub rows: Vec<Entry>,
    pub shown: Vec<usize>,
    pub counts: [usize; 7],
    pub live: super::task_detail::tools::Activities,
    pub filter: Option<usize>,
    pub query: String,
    pub selected: Option<usize>,
    pub tab: &'static str,
    pub follow: bool,
    pub timer: Option<gpui::Task<()>>,
    pub expanded: bool,
    pub raw: HashSet<String>,
    pub list: UniformListScrollHandle,
    pub map: ScrollHandle,
    pub details: ScrollHandle,
    pub earlier: usize,
    pub loading: bool,
    pub exhausted: bool,
    pub dirty: bool,
    pub reveal: bool,
    pub measuring: bool,
    pub view: Option<content::View>,
    pub doc: Option<content::Document>,
    pub map_origin: std::rc::Rc<std::cell::Cell<gpui::Pixels>>,
    pub message_len: usize,
}
impl Trace {
    pub fn receive(&mut self, calls: Vec<Arc<ToolCall>>) {
        self.received = true;
        self.working.messages_changed();
        self.calls = calls;
        self.dirty = true;
    }
    pub fn demo(&mut self) {
        let now = chrono::Utc::now();
        self.receive([("Read",r#"{"file_path":"observations.csv"}"#,"completed"),("Search",r#"{"pattern":"timestamp","path":"src"}"#,"completed"),("Shell",r#"{"command":"cargo test --test clock"}"#,"failed")].into_iter().enumerate().map(|(i,(name,input,status))|Arc::new(ToolCall{
    id:Some(format!("call-{i}")),created_at:Some((now-chrono::Duration::seconds(35-i as i64*6)).to_rfc3339()),tool_name:Some(name.into()),input_preview:Some(input.into()),status:Some(status.into()),description:(i==2).then(||"Check the receiver clock against UTC".into()),output:(i==2).then(||"test clock_offset ... FAILED\n\nExpected 0 ms, found 1250 ms.\n3 observations exceed the 1 s tolerance.".into()),..Default::default()})).collect());
    }
    pub fn select(&mut self, ix: usize, manual: bool) {
        if manual {
            self.follow = false;
            self.timer = None;
        }
        if self.selected != Some(ix) {
            self.tab = if self.rows[ix].lane == 3 {
                "Summary"
            } else {
                "Content"
            };
            self.expanded = false;
            self.view = None;
            self.doc = None;
            self.details.set_offset(Default::default());
        }
        self.selected = Some(ix);
        self.reveal = true;
    }
    pub fn step(&mut self, key: &str) {
        let Some(last) = self.shown.len().checked_sub(1) else {
            return;
        };
        let ix = match key {
            "home" => 0,
            "end" => last,
            _ => self
                .shown
                .binary_search(&self.selected.unwrap_or(usize::MAX))
                .ok()
                .map_or(last, |i| {
                    if key == "up" {
                        i.saturating_sub(1)
                    } else {
                        (i + 1).min(last)
                    }
                }),
        };
        self.select(self.shown[ix], true);
    }
    pub fn refresh(&mut self, messages: &[Message], query: &str) {
        let changed = self.dirty || self.message_len != messages.len();
        let q = query.trim().to_lowercase();
        if !changed && q == self.query {
            return;
        }
        if changed {
            self.dirty = false;
            self.message_len = messages.len();
            let mut calls = self.calls.clone();
            if !self.older.is_empty() {
                let mut seen: HashSet<_> = calls.iter().map(|c| c.id.clone()).collect();
                calls.extend(
                    self.older
                        .iter()
                        .filter(|c| seen.insert(c.id.clone()))
                        .cloned(),
                );
                calls.sort_by(|a, b| a.created_at.cmp(&b.created_at));
            }
            let count = messages
                .first()
                .and_then(|m| m.metadata["toolCallCount"].as_u64())
                .unwrap_or(0) as usize;
            self.earlier = if self.exhausted {
                0
            } else {
                count.saturating_sub(calls.len())
            };
            let id = self
                .selected
                .and_then(|i| self.rows.get(i))
                .map(|e| e.id.clone());
            self.working.messages_changed();
            self.rows = build(messages, &calls, self.earlier > 0);
            self.groups = super::task_detail::tools::groups(messages, &self.rows);
            self.counts = [0; 7];
            self.counts[ALL] = self.rows.len();
            for e in &self.rows {
                self.counts[e.lane] += 1;
                if e.status == "failed" && e.lane == 3 {
                    self.counts[FAILED] += 1;
                }
            }
            self.selected = id.and_then(|s| self.rows.iter().position(|e| e.id == s));
            self.doc = None;
            if self.selected.is_none()
                && let Some(ix) = self.rows.len().checked_sub(1)
            {
                self.select(ix, false);
            }
        }
        self.query = q;
        self.filter_rows();
    }
    pub fn filter_rows(&mut self) {
        let lane = self.filter.unwrap_or(ALL);
        self.shown = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.matches(lane, &self.query).then_some(i))
            .collect();
        if self.follow
            && !self.shown.iter().any(|i| Some(*i) == self.selected)
            && let Some(&ix) = self.shown.last()
        {
            self.select(ix, false);
        }
    }
    pub fn first_visible(&self) -> usize {
        (ui::scale::units(-self.list.0.borrow().base_handle.offset().y) / 33.5) as usize
    }
    pub fn scroll(&mut self) {
        if !self.reveal {
            return;
        }
        let Some(ix) = self.selected else {
            self.reveal = false;
            return;
        };
        if let Ok(index) = self.shown.binary_search(&ix) {
            self.list.scroll_to_item(
                index + usize::from(self.earlier > 0),
                ScrollStrategy::Nearest,
            )
        }
        let w = self.map.bounds().size.width;
        if w > px(0.) {
            let mut offset = self.map.offset();
            let x = px(ix as f32 * 9.);
            if x + offset.x < px(2.) || x + offset.x + px(9.) > w {
                offset.x = (w * 0.5 - x).min(px(0.));
                self.map.set_offset(offset)
            }
            self.reveal = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn call(i: usize) -> Arc<ToolCall> {
        Arc::new(ToolCall {
            id: Some(i.to_string()),
            tool_name: Some("Shell".into()),
            input_preview: Some(format!("check {i}")),
            status: Some(if i % 100 == 0 { "failed" } else { "completed" }.into()),
            created_at: Some(
                chrono::DateTime::from_timestamp(i as i64 + 1, 0)
                    .unwrap()
                    .to_rfc3339(),
            ),
            ..Default::default()
        })
    }
    #[test]
    fn categories_permissions_and_live_data() {
        let mut messages = vec![Message::default()];
        for (i,metadata) in [
 json!({"type":"agent_usage"}),json!({"type":"agent_notice","severity":"error","title":"Disconnected","text":"Retrying"}),
 json!({"type":"agent_thought","text":"Compare times"}),json!({"type":"agent_plan","entries":[{"content":"Read","status":"completed"},{"content":"Report"}]}),
 json!({"type":"permission_request","toolName":"Shell","inputPreview":"check 0","toolCallId":"0","personName":"Alex"}),
 json!({"type":"permission_request","tool_name":"Shell","input_preview":"check 0","status":"deny"}),
 json!({"type":"elicitation_request","mode":"form","requestedSchema":{},"content":{"ok":true}}),
 json!({"type":"elicitation_request","mode":"url","url":"https://example.org"}),
 json!({"agentModel":"model","agentEffort":"medium"}),json!({"sender":"slack"})].into_iter().enumerate(){
   messages.push(Message{id:i.to_string(),metadata,mine:i==9,..Default::default()})
 }
        let mut tr = Trace::default();
        tr.receive(vec![call(0)]);
        tr.refresh(&messages, "");
        assert_eq!(tr.counts, [1, 1, 2, 4, 1, 9, 1]);
        assert_eq!(tr.rows[0].badge, "ERROR");
        assert_eq!(tr.rows[1].input, "Compare times");
        assert_eq!(tr.rows[2].preview, "1/2 · Report");
        assert_eq!(tr.rows[3].verdict(), "Denied");
        assert!(tr.rows[4].input.contains("answer"));
        assert_eq!(tr.rows[5].label, "Open link");
        assert_eq!(tr.rows[6].model, "model");
        assert_eq!(tr.rows[7].badge, "SLACK");
        assert_eq!(tr.rows[8].person, "Alex");
        assert_eq!(tr.rows[8].tabs(true).len(), 4);
        assert_eq!(tr.tab, "Summary");
        tr.filter = Some(2);
        tr.filter_rows();
        tr.step("up");
        assert_eq!(tr.selected, Some(2));
        assert_eq!(tr.tab, "Content");
        tr.step("home");
        assert_eq!(tr.selected, Some(1));
        tr.step("up");
        assert_eq!(tr.selected, Some(1));
        tr.step("down");
        assert_eq!(tr.selected, Some(2));
        tr.refresh(&messages, " cOMpare  ");
        assert_eq!(tr.shown, [1]);
        tr.refresh(&messages, "none");
        tr.step("down");
        assert!(tr.shown.is_empty());
    }
    #[test]
    fn earlier_pages_deduplicate_and_keep_selection() {
        let mut t = Trace::default();
        t.receive(vec![call(2)]);
        let messages = [
            Message {
                metadata: json!({"toolCallCount":3}),
                ..Default::default()
            },
            Message {
                id: "a".into(),
                ..Default::default()
            },
        ];
        t.refresh(&messages, "");
        assert_eq!((t.earlier, t.rows.len()), (2, 1));
        t.older = vec![call(0), call(1), call(2)];
        t.dirty = true;
        t.refresh(&messages, "");
        assert_eq!(t.earlier, 0);
        assert_eq!(t.rows.len(), 4);
        assert_eq!(t.selected, Some(3));
        assert_eq!(t.rows[3].id, "t-2");
        t.follow = true;
        t.filter = Some(FAILED);
        t.filter_rows();
        assert_eq!(t.selected, Some(1));
        t.step("end");
        assert!(!t.follow);
    }
    #[gpui::test]
    fn five_thousand_calls_keep_selection_and_use_a_window_of_rows(cx: &mut gpui::TestAppContext) {
        let path = "/workspaces/w3/tasks/t3";
        let key = Key::from_path(path).unwrap();
        let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            app.update(cx, |d, _| {
                let thread = d.threads.get_mut(&key).unwrap();
                *thread = Thread::default();
                thread.trace.receive((0..5000).map(call).collect());
                d.trajectory = true;
            });
            w.draw(cx).clear(cx);
            w.draw(cx).clear(cx);
            app.update(cx, |d, cx| {
                let tr = &d.threads[&key].trace;
                assert_eq!(tr.counts, [0, 0, 0, 5000, 0, 5000, 50]);
                assert_eq!(tr.selected, Some(4999));
                assert!(tr.list.is_scrollable());
                assert!(d.trace_key("home", cx));
                assert!(d.trace_key("down", cx));
                assert!(d.trace_key("p", cx));
                assert!(!d.trace_key("d", cx));
                let tr = &d.threads[&key].trace;
                assert_eq!(tr.tab, "Payload");
                assert_eq!(tr.selected, Some(1));
                d.trajectory = false;
            });
            w.draw(cx).clear(cx);
            app.update(cx, |d, _| d.trajectory = true);
            w.draw(cx).clear(cx);
            assert_eq!(app.read(cx).threads[&key].trace.selected, Some(1));
            app.update(cx, |d, cx| {
                d.trace_key("end", cx);
                d.trace_key("o", cx);
            });
            w.draw(cx).clear(cx);
            assert!(app.read(cx).threads[&key].trace.first_visible() > 4900);
        });
    }
}
