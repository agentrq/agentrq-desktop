// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Index tool calls once when the trace changes, independently of viewport layout.
use super::*;
use crate::shell::trace::{Entry, Trace};
use content::diff::{Patch, short_path};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

// Live output can change without rebuilding the persisted trace. Keep a
// revision alongside it so a replacement for the same ID also refreshes a turn.
#[derive(Default)]
pub struct Activities {
    revision: u64,
    entries: HashMap<String, Value>,
}
impl Activities {
    pub fn insert(&mut self, id: String, activity: Value) {
        self.entries.insert(id, activity);
        self.revision += 1;
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.revision += 1;
    }
    pub fn get(&self, id: &str) -> Option<&Value> {
        self.entries.get(id)
    }
}

#[derive(Default)]
pub struct Working {
    busy: bool,
    redraw: Option<Entity<()>>,
    focus: Option<FocusHandle>,
    resuming: bool,
    asking: bool,
    start: Option<i64>,
    since: Option<i64>,
    message_count: Option<usize>,
    folded: bool,
    labels: std::cell::OnceCell<Vec<(usize, usize, String)>>,
    summary: std::cell::OnceCell<String>,
    inspected: Option<String>,
}

// The two ends of the handoff can be far apart. Invalidate the old anchor
// and the new one without resetting the reader's list or its tail following.
pub(super) fn prepare(thread: &mut Thread, busy: bool, resuming: bool, asking: bool) {
    let trace = &mut thread.trace;
    let changed = trace.working.message_count != Some(thread.messages.len())
        || (trace.dirty && (!trace.calls.is_empty() || !trace.groups.is_empty()));
    let last = |trace: &Trace| trace.groups.iter().find_map(|(&i, g)| g.last.then_some(i));
    if !changed
        && (busy, resuming, asking)
            == (
                trace.working.busy,
                trace.working.resuming,
                trace.working.asking,
            )
    {
        return;
    }
    let previous = last(trace);
    if changed && (!trace.calls.is_empty() || !trace.groups.is_empty()) {
        trace.refresh(&thread.messages, &trace.query.clone());
    }
    let state = &mut trace.working;
    state.message_count = Some(thread.messages.len());
    state.labels.take();
    state.summary.take();
    if busy || resuming {
        state.since = crate::conversation::activity_since(&thread.messages);
        state.start = crate::conversation::active_since(&thread.messages)
            .or(state.start)
            .or_else(|| Some(chrono::Utc::now().timestamp_millis()));
    } else {
        state.start = None;
        state.inspected = None;
    }
    state.busy = busy;
    state.resuming = resuming;
    state.asking = asking;
    let end = thread.list.item_count() - 1;
    for i in [previous, last(trace), Some(end)]
        .into_iter()
        .flatten()
        .filter(|i| *i <= end)
    {
        thread.list.remeasure_items(i..i + 1);
    }
}

fn verb(name: &str) -> Option<(usize, &'static str, &'static str)> {
    let name = name.trim().to_ascii_lowercase();
    let starts = |prefixes: &[&str]| prefixes.iter().any(|s| name.starts_with(s));
    Some(match name.as_str() {
        _ if starts(&["websearch"]) => (SEARCH, "Searched the web for", "search the web for"),
        _ if starts(&["bash", "shell", "exec", "run"]) => (RUN, "Ran", "run"),
        _ if starts(&["read"]) => (READ, "Read", "read"),
        _ if starts(&["edit", "multiedit"]) => (EDIT, "Edited", "edit"),
        _ if starts(&["write", "create"]) => (EDIT, "Wrote", "write"),
        "delete" | "deletefile" | "deletefiles" | "delete_file" | "delete_files" => {
            (EDIT, "Deleted", "delete")
        }
        "move" | "movefile" | "movefiles" | "move_file" | "move_files" => (EDIT, "Moved", "move"),
        _ if starts(&["grep", "glob", "search", "find"]) => (SEARCH, "Searched for", "search for"),
        _ if starts(&["fetch", "webfetch"]) => (READ, "Fetched", "fetch"),
        "task" | "agent" => (TOOL, "Delegated", "delegate"),
        _ => return None,
    })
}

fn first_line(s: &str) -> String {
    let mut lines = s.trim().lines();
    let first = lines
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut short = String::new();
    let mut len = 0;
    for c in first.chars() {
        len += c.len_utf16();
        if len > 80 {
            short.push('…');
            break;
        }
        short.push(c);
    }
    let more = lines.count();
    if more > 0 {
        short.push_str(&format!(
            " (and {more} more line{})",
            if more == 1 { "" } else { "s" }
        ));
    }
    short
}

fn humanize(name: &str) -> String {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([a-z0-9])([A-Z])").unwrap());
    static SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[_-]+").unwrap());
    let mut label = SEP
        .replace_all(&WORD.replace_all(name, "$1 $2"), " ")
        .trim()
        .to_lowercase();
    if let Some(first) = label.get_mut(..1) {
        first.make_ascii_uppercase()
    }
    label
}

fn describe(e: &Entry) -> (usize, String) {
    let raw = e.label.trim();
    let say = |did: String, todo: String| match e.status.as_str() {
        "pending" => format!("Wants to {todo}"),
        "deny" | "denied" => format!("Not allowed to {todo}"),
        "cancel" | "cancelled" => format!("Cancelled: {todo}"),
        _ => did,
    };
    let named = |label: String| (TOOL, say(label.clone(), format!("use {label}")));
    if raw.is_empty() {
        return (TOOL, say("Used a tool".into(), "use a tool".into()));
    }
    if raw == "Unknown Tool" && !e.description.is_empty() && e.description != raw {
        return named(first_line(&e.description));
    }
    if let Some((server, tool)) = raw.strip_prefix("mcp__").and_then(|s| s.split_once("__")) {
        static ACTION: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r#""action"\s*:\s*"([a-zA-Z]+)""#).unwrap());
        let action = ACTION
            .captures(&e.input)
            .map(|c| format!(" {}", &c[1]))
            .unwrap_or_default();
        let server = server.trim_start_matches("claude_ai_").replace('_', " ");
        return named(format!(
            "{} ({server})",
            humanize(&format!("{tool}{action}"))
        ));
    }
    if raw.eq_ignore_ascii_case("todowrite") {
        return (
            TOOL,
            say(
                "Updated the to-do list".into(),
                "update the to-do list".into(),
            ),
        );
    }
    let input = serde_json::from_str::<Value>(&e.input).unwrap_or_default();
    let mut gist = if let Some(map) = input.as_object() {
        [
            "command",
            "file_path",
            "filePath",
            "path",
            "url",
            "query",
            "pattern",
            "description",
            "prompt",
        ]
        .iter()
        .filter_map(|k| map.get(*k))
        .chain(map.values())
        .filter_map(Value::as_str)
        .find(|s| !s.is_empty())
        .map(first_line)
        .unwrap_or_default()
    } else {
        first_line(&e.input)
    };
    if gist.is_empty() && e.description != raw {
        gist = first_line(&e.description);
    }
    if let Some((kind, did, todo)) = verb(raw) {
        let with = |s: &str| {
            if gist.is_empty() {
                s.to_owned()
            } else {
                format!("{s} {gist}")
            }
        };
        return (kind, say(with(did), with(todo)));
    }
    let name = humanize(raw);
    named(if gist.is_empty() {
        name
    } else {
        format!("{name}: {gist}")
    })
}

impl Working {
    pub(in crate::shell) fn messages_changed(&mut self) {
        self.message_count = None;
    }

    pub(super) fn listen(&mut self, cx: &mut Context<Desktop>) {
        if self.busy {
            self.redraw.get_or_insert_with(|| cx.new(|_| ())).read(cx);
            self.focus.get_or_insert_with(|| cx.focus_handle());
        } else {
            self.redraw = None;
            self.focus = None;
        }
    }
    fn recent<'a>(&self, trace: &'a Trace) -> impl DoubleEndedIterator<Item = usize> + 'a {
        let start = self
            .since
            .map_or(0, |at| trace.rows.partition_point(|e| e.time < at));
        (start..trace.rows.len()).filter(|&i| trace.rows[i].tool)
    }
}

// Avoid rebuilding the transcript and the trajectory for an in-order
// extension of the same live group. Replacements and backfill use refresh.
impl Trace {
    pub(in crate::shell) fn update_live(
        &mut self,
        activity: &mut Value,
        cx: &mut Context<Desktop>,
    ) -> bool {
        let Some(redraw) = &self.working.redraw else {
            return false;
        };
        let Some(id) = activity["toolCallId"].as_str() else {
            return false;
        };
        if !self.groups.values().any(|g| {
            g.last
                && g.calls
                    .iter()
                    .rev()
                    .any(|&i| self.rows[i].id.strip_prefix("t-") == Some(id))
        }) {
            return false;
        }
        self.live.insert(id.to_owned(), activity.take());
        self.working.summary.take();
        redraw.update(cx, |_, cx| cx.notify());
        true
    }

    pub(in crate::shell) fn append_live(
        &mut self,
        calls: &[std::sync::Arc<client::routes::ToolCall>],
        cx: &mut Context<Desktop>,
    ) -> bool {
        let Some(redraw) = &self.working.redraw else {
            return false;
        };
        if self.dirty
            || self.earlier > 0
            || !self.older.is_empty()
            || self.calls.is_empty()
            || calls.len() <= self.calls.len()
            || !self
                .calls
                .iter()
                .zip(calls)
                .all(|(a, b)| std::sync::Arc::ptr_eq(a, b))
            || self.rows.last().is_none_or(|e| !e.tool)
        {
            return false;
        }
        let Some(group) = self.groups.values_mut().find(|g| g.last && !g.answered) else {
            return false;
        };
        let extra = &calls[self.calls.len()..];
        let entries = crate::shell::trace::build(&[], extra, false);
        if entries[0].time < self.rows.last().unwrap().time {
            return false;
        }
        group
            .calls
            .extend(self.rows.len()..self.rows.len() + entries.len());
        group.end = group.end.max(entries.last().unwrap().time);
        group.overview.take();
        self.counts[crate::shell::trace::ALL] += entries.len();
        self.counts[3] += entries.len();
        self.counts[crate::shell::trace::FAILED] +=
            entries.iter().filter(|e| e.status == "failed").count();
        let first = self.rows.len();
        self.rows.extend(entries);
        let lane = self.filter.unwrap_or(crate::shell::trace::ALL);
        self.shown
            .extend((first..self.rows.len()).filter(|&i| self.rows[i].matches(lane, &self.query)));
        self.calls.extend_from_slice(extra);
        self.working.labels.take();
        self.working.summary.take();
        self.received = true;
        redraw.update(cx, |_, cx| cx.notify());
        true
    }
}

fn glyph(kind: usize) -> &'static str {
    match kind {
        READ => {
            r#"<g stroke-width="2"><path d="M14 3H7a2 2 0 00-2 2v14a2 2 0 002 2h10a2 2 0 002-2V8z"/><path d="M14 3v5h5"/></g>"#
        }
        EDIT => r#"<path stroke-width="2" d="M12 20h9M16.5 3.5a2.1 2.1 0 013 3L7 19l-4 1 1-4z"/>"#,
        RUN => r#"<path stroke-width="2" d="M4 17l6-6-6-6M12 19h8"/>"#,
        SEARCH => {
            r#"<g stroke-width="2"><circle cx="11" cy="11" r="7"/><path d="M21 21l-4.3-4.3"/></g>"#
        }
        _ => {
            r#"<path stroke-width="2" d="M14.7 6.3a4 4 0 00-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 005.4-5.4l-2.5 2.5-2.4-.6-.6-2.4z"/>"#
        }
    }
}

impl Desktop {
    pub(super) fn working_block(
        &self,
        key: &Key,
        layout: TaskLayout,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let thread = &self.threads[key];
        let trace = &thread.trace;
        let state = &trace.working;
        let Some(start) = state.start else {
            return div();
        };
        let agent =
            crate::conversation::working(&self.board, key, &self.registry, &thread.messages);
        let body = column().min_w_0().pb(px(24.));
        if state.asking {
            let ink = if self.dark { 0xfdc700 } else { 0xd08700 };
            let timer = w.use_keyed_state(format!("waiting-{start}-{ink}"), cx, |_, _| BusyClock {
                start,
                ink,
                header: None,
            });
            let size = gpui::StyleRefinement::default().w(px(56.)).h(px(16.5));
            let clock = ui::cache::leaf(timer, (!w.is_a11y_active()).then_some(size));
            return body.child(self.question_row(&agent, Some(clock), layout.inner < 448., p, cx));
        }

        // A clock tick must never parse the tool inputs again. Descriptions
        // depend on stored calls, the folded count also uses streamed kinds.
        let recent = state.labels.get_or_init(|| {
            state
                .recent(trace)
                .rev()
                .take(3)
                .map(|i| {
                    let (kind, label) = describe(&trace.rows[i]);
                    (i, kind, label)
                })
                .collect()
        });
        let can_fold = state.busy && !state.resuming && !recent.is_empty();
        let folded = state.folded;
        let summary = if can_fold && folded {
            state
                .summary
                .get_or_init(|| {
                    summary(
                        &state
                            .recent(trace)
                            .map(|i| call_at(trace, i))
                            .collect::<Vec<_>>(),
                    )
                })
                .clone()
        } else {
            String::new()
        };
        let thought = thread
            .messages
            .last()
            .filter(|m| m.metadata["type"] == "draft")
            .and_then(|m| m.metadata["thought"].as_str())
            .unwrap_or_default()
            .to_owned();
        let label = if state.resuming {
            "Resuming session…".into()
        } else {
            format!("{agent} is working")
        };
        let header = WorkingHeader {
            key: key.clone(),
            desktop: cx.weak_entity(),
            p,
            label: label.clone(),
            thought,
            summary,
            folded: can_fold.then_some(folded),
            focus: state.focus.clone(),
            resuming: state.resuming,
        };
        let id = format!(
            "busy-{}-{start}-{}-{}-{:?}-{}-{}",
            key.id, p.stage, header.label, header.folded, header.summary, header.thought
        );
        let timer = w.use_keyed_state(id, cx, |_, _| BusyClock {
            start,
            ink: p.quiet,
            header: Some(header),
        });
        let dots = w.use_keyed_state(("typing-dots", p.muted as usize), cx, |_, _| {
            Typing(p.muted)
        });
        let body = body.child(
            row()
                .gap(px(8.))
                .w_full()
                .min_w_0()
                .id("working")
                .role(Role::Status)
                .debug_selector(|| "working".into())
                .aria_label(label)
                .child(ui::cache::leaf(
                    dots,
                    Some(
                        gpui::StyleRefinement::default()
                            .w(px(16.))
                            .h(px(6.))
                            .flex_none(),
                    ),
                ))
                .child(if w.is_a11y_active() {
                    div().flex_1().min_w_0().child(timer).into_any_element()
                } else {
                    ui::cache::leaf(
                        timer,
                        Some(
                            gpui::StyleRefinement::default()
                                .flex_1()
                                .min_w_0()
                                .h(px(16.5)),
                        ),
                    )
                }),
        );
        if !state.busy || folded || recent.is_empty() {
            return body;
        }
        let host = ContextRow {
            key,
            index: thread.messages.len(),
            p,
            dark: self.dark,
            cx,
        };
        let mut list = column()
            .debug_selector(|| "glance".into())
            .mt(px(4.))
            .ml(px(4.))
            .pl(px(12.))
            .gap(px(6.))
            .min_w_0()
            .border_l(px(2.))
            .border_color(rgb(if self.dark { 0x3f3f46 } else { p.line }));
        for (age, &(i, kind, ref label)) in recent.iter().enumerate().rev() {
            let e = &trace.rows[i];
            let id = e.id.clone();
            let inspected = !self.hide_tools && state.inspected.as_ref() == Some(&id);
            let content = row()
                .debug_selector(|| format!("glance-{id}"))
                .min_w_0()
                .w_full()
                .gap(px(8.))
                .text_color(rgb(p.quiet))
                .when(age > 0, |d| d.opacity(0.7))
                .when(!self.hide_tools, |d| {
                    d.hover(move |s| s.text_color(rgb(p.button)))
                })
                .child(icon(glyph(kind), 12., p.quiet))
                .child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(16.5))
                        .min_w_0()
                        .truncate()
                        .child(label.clone()),
                );
            if self.hide_tools {
                list = list.child(content);
            } else {
                let k = key.clone();
                list = list.child(
                    button(
                        format!("working-{id}"),
                        label.clone(),
                        p,
                        cx,
                        move |d, _, cx| {
                            if let Some(t) = d.threads.get_mut(&k) {
                                t.trace.working.inspected = (!inspected).then(|| id.clone());
                                let end = t.list.item_count() - 1;
                                t.list.remeasure_items(end..end + 1);
                                if !inspected {
                                    d.finder_event("ui_tool_activity_inspect", cx);
                                }
                            }
                        },
                    )
                    .w_full()
                    .min_w_0()
                    .aria_expanded(inspected)
                    .child(content),
                );
            }
            if inspected
                && let Some(group) = trace
                    .groups
                    .values()
                    .find(|g| g.calls.binary_search(&i).is_ok())
            {
                list = list.child(host.inspector(
                    &call_at(trace, i),
                    trace.split.contains(&e.id),
                    group,
                ));
            }
        }
        body.child(list)
    }
}

pub(super) struct WorkingHeader {
    key: Key,
    desktop: gpui::WeakEntity<Desktop>,
    p: Palette,
    label: String,
    thought: String,
    summary: String,
    folded: Option<bool>,
    focus: Option<FocusHandle>,
    resuming: bool,
}

impl WorkingHeader {
    pub(super) fn line(&self, elapsed: String) -> Div {
        let p = self.p;
        let label = if self.resuming {
            self.label.clone()
        } else {
            format!("{} · {elapsed}", self.label)
        };
        let mut line = row().w_full().min_w_0().gap(px(8.));
        if let Some(folded) = self.folded {
            let desktop = self.desktop.clone();
            let key = self.key.clone();
            let name = if folded {
                format!("{label} · {}", self.summary)
            } else {
                label.clone()
            };
            line = line.child(
                ui::rows::button("working-fold", name, p, move |_, _, cx| {
                    let _ = desktop.update(cx, |d, cx| {
                        if let Some(t) = d.threads.get_mut(&key) {
                            t.trace.working.folded = !folded;
                            let end = t.list.item_count() - 1;
                            t.list.remeasure_items(end..end + 1);
                            cx.notify();
                        }
                    });
                })
                .when_some(self.focus.as_ref(), |d, focus| d.track_focus(focus))
                .debug_selector(|| "working-fold".into())
                .aria_expanded(!folded)
                .gap(px(4.))
                .min_w_0()
                .text_size(px(11.))
                .line_height(px(16.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(p.quiet))
                .group("working-toggle")
                .child(
                    div()
                        .flex_none()
                        .group_hover("working-toggle", move |s| s.text_color(rgb(p.button)))
                        .child(label),
                )
                .when(folded, |d| {
                    d.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .debug_selector(|| self.summary.clone())
                            .child(format!("· {}", self.summary)),
                    )
                })
                .child(icon(
                    if folded {
                        r#"<path stroke-width="2.5" d="M9 5l7 7-7 7"/>"#
                    } else {
                        r#"<path stroke-width="2.5" d="M5 9l7 7 7-7"/>"#
                    },
                    12.,
                    p.quiet,
                )),
            );
        } else {
            line = line.child(
                text(label, 11., 16.5, p.quiet)
                    .debug_selector(|| self.label.clone())
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM),
            );
        }
        line.when(!self.thought.is_empty(), |d| {
            d.child(
                text(self.thought.clone(), 11., 16.5, p.muted)
                    .italic()
                    .min_w_0()
                    .truncate()
                    .debug_selector(|| self.thought.clone()),
            )
        })
    }
}

struct Overview {
    revision: u64,
    label: String,
    expanded: bool,
}

#[derive(Default)]
pub struct Group {
    calls: Vec<usize>,
    overview: std::cell::RefCell<Option<Overview>>,
    patch: std::cell::RefCell<Option<(String, Patch)>>,
    start: i64,
    end: i64,
    answered: bool,
    last: bool,
}
pub fn groups(messages: &[Message], rows: &[Entry]) -> HashMap<usize, Group> {
    let mut anchors = vec![(i64::MIN, 0)];
    let mut replies = vec![];
    let mut events = vec![];
    for (i, m) in messages.iter().enumerate().skip(1) {
        let Some(at) = m.created.map(|v| v.timestamp_millis()) else {
            continue;
        };
        if !m.mine
            && !matches!(
                m.metadata["type"].as_str(),
                Some("agent_usage" | "agent_thought" | "agent_notice")
            )
        {
            events.push(at);
        }
        if m.mine || m.metadata["type"].as_str().unwrap_or("").is_empty() {
            anchors.push((at, i));
            if !m.mine {
                replies.push(at);
            }
        }
    }
    let mut result = HashMap::new();
    for (ix, e) in rows.iter().enumerate().filter(|(_, e)| e.tool) {
        let n = anchors.partition_point(|(at, _)| *at <= e.time);
        let (at, key) = anchors[n - 1];
        let g = result.entry(key).or_insert_with(|| {
            let until = anchors.get(n).map_or(i64::MAX, |a| a.0);
            let end = events.partition_point(|t| *t <= until);
            Group {
                start: if key == 0 { e.time } else { at },
                end: events[..end].last().copied().unwrap_or(e.time),
                ..Default::default()
            }
        });
        g.calls.push(ix);
        g.end = g.end.max(e.time);
        g.answered = replies.last().is_some_and(|t| *t >= e.time);
    }
    if let Some(last) = result.values_mut().max_by_key(|g| g.calls.last().copied()) {
        last.last = true;
    }
    result
}
fn unwrap_command(mut cmd: &str) -> &str {
    static PREFIX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:(?:\S*/)?(?:ba|z|da|k)?sh\s+(?:-\w+\s+)*-\w*c\w*\s+|(?:sudo|env|nohup|time|exec|command|nice)(?:\s+-\S+)*\s+|timeout\s+\S+\s+|\w+=\S*\s+|cd\s+\S+\s*&&\s*)").unwrap()
    });
    cmd = cmd.trim();
    while let Some(m) = PREFIX.find(cmd) {
        let next = cmd[m.end()..].trim();
        if next.is_empty() {
            break;
        }
        cmd = if m.as_str().contains("sh ")
            && next.len() >= 2
            && next.starts_with(['\'', '"'])
            && next.as_bytes().first() == next.as_bytes().last()
        {
            next[1..next.len() - 1].trim()
        } else {
            next
        };
    }
    cmd
}
const READ: usize = 0;
const EDIT: usize = 1;
const RUN: usize = 2;
const SEARCH: usize = 3;
const TOOL: usize = 4;
struct Call<'a> {
    e: &'a Entry,
    live: &'a Value,
    kind: usize,
    files: Vec<String>,
    command: String,
    status: &'static str,
    change: &'static str,
    gist: String,
}
impl<'a> Call<'a> {
    fn new(e: &'a Entry, live: &'a Value) -> Self {
        let input: Value = serde_json::from_str(&e.input).unwrap_or_default();
        let name = e.label.to_lowercase();
        let given = ["command", "cmd", "CommandLine", "commandLine"]
            .iter()
            .find_map(|k| match &input[*k] {
                Value::String(s) => Some(s.clone()),
                Value::Array(a) => Some(
                    a.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(" "),
                ),
                _ => None,
            });
        static EDIT_FILE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\b(?:edit|write|replace|create|delete|move)_?files?\b").unwrap()
        });
        static READ_FILE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\b(?:view|read|open)_?files?\b").unwrap());
        let live_kind = live["kind"].as_str().filter(|s| !s.is_empty());
        let kind = match live_kind {
            Some("execute") => RUN,
            Some("read" | "fetch") => READ,
            Some("edit" | "delete" | "move") => EDIT,
            Some("search") => SEARCH,
            Some(_) => TOOL,
            None if EDIT_FILE.is_match(&name) => EDIT,
            None if READ_FILE.is_match(&name) => READ,
            None if given.is_some() => RUN,
            _ => verb(&name).map_or(TOOL, |v| v.0),
        };
        let change = match live_kind.unwrap_or(name.rsplit("__").next().unwrap_or_default()) {
            v if v.starts_with("delete") => "Delete",
            v if v.starts_with("move") => "Move",
            _ => "Edit",
        };
        let mut files = locations(live)
            .filter_map(|l| {
                l["path"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            })
            .collect::<Vec<_>>();
        if files.is_empty()
            && let Some(path) = [
                "file_path",
                "filePath",
                "path",
                "notebook_path",
                "TargetFile",
                "AbsolutePath",
            ]
            .iter()
            .find_map(|k| input[*k].as_str().filter(|s| !s.is_empty()))
        {
            files.push(path.into())
        }
        let status = match e.status.as_str() {
            "failed" => "Failed",
            "deny" | "denied" => "Denied",
            "cancel" | "cancelled" => "Stopped",
            "pending" => "Waiting for you",
            "completed" => "",
            s if live["status"].as_str().unwrap_or(s) == "running" => "Running",
            _ => "",
        };
        let mut command = given.unwrap_or_default();
        if kind != RUN {
            command.clear()
        } else if !matches!(status, "Denied" | "Stopped" | "Waiting for you") {
            command = unwrap_command(&command).to_owned()
        }
        let gist = [
            "command",
            "file_path",
            "filePath",
            "path",
            "url",
            "query",
            "pattern",
            "description",
            "prompt",
            "action",
        ]
        .iter()
        .find_map(|k| input[*k].as_str())
        .unwrap_or(&e.description)
        .to_string();
        Self {
            e,
            live,
            kind,
            files,
            command,
            status,
            change,
            gist,
        }
    }
    fn label(&self) -> String {
        let file = self
            .files
            .first()
            .map(|s| short_path(s))
            .unwrap_or_default();
        let (did, todo) = match self.kind {
            RUN if !self.command.is_empty() => {
                let cmd = [&self.command, &self.e.description, &self.e.label]
                    .into_iter()
                    .find(|s| !s.is_empty())
                    .and_then(|s| s.lines().next())
                    .unwrap_or("");
                (cmd.into(), format!("run {cmd}"))
            }
            READ | EDIT if !file.is_empty() => {
                let verb = if self.kind == READ {
                    "Read"
                } else {
                    self.change
                };
                (
                    format!("{verb} {file}"),
                    format!("{} {file}", verb.to_lowercase()),
                )
            }
            SEARCH if !self.gist.is_empty() => (
                format!("Searched for {}", self.gist),
                format!("search for {}", self.gist),
            ),
            _ => {
                let label = if self.e.label.is_empty() {
                    "a tool".to_owned()
                } else if self.gist.is_empty() || self.gist == self.e.label {
                    self.e.label.clone()
                } else {
                    format!("{}: {}", self.e.label, self.gist)
                };
                (label.clone(), format!("use {label}"))
            }
        };
        match self.status {
            "Denied" => format!("Not allowed to {todo}"),
            "Stopped" => format!("Cancelled: {todo}"),
            "Waiting for you" => format!("Wants to {todo}"),
            _ => did,
        }
    }
    fn diff(&self) -> Option<&str> {
        self.live["diff"].as_str().filter(|s| !s.is_empty())
    }
}
fn locations(live: &Value) -> impl Iterator<Item = &Value> {
    live["locations"].as_array().into_iter().flatten()
}
fn summary(calls: &[Call]) -> String {
    let mut counts = [0; 8];
    let mut files = [HashSet::new(), HashSet::new()];
    for c in calls {
        let index = match c.status {
            "Waiting for you" => 5,
            "Denied" => 6,
            "Stopped" => 7,
            _ => c.kind,
        };
        counts[index] += 1;
        if index < 2 {
            files[index].extend(&c.files);
        }
    }
    let mut parts = vec![];
    for (i, (verb, noun)) in [
        ("read", "file"),
        ("changed", "file"),
        ("ran", "command"),
        ("searched", "time"),
        ("used", "tool"),
    ]
    .iter()
    .enumerate()
    {
        let n = if i < 2 && !files[i].is_empty() {
            files[i].len()
        } else {
            counts[i]
        };
        if n > 0 {
            parts.push(format!(
                "{verb} {n} {noun}{}",
                if n == 1 { "" } else { "s" }
            ))
        }
    }
    for (n, label) in counts[5..]
        .iter()
        .zip(["waiting for you", "not allowed", "cancelled"])
    {
        if *n > 0 {
            parts.push(format!("{n} {label}"))
        }
    }
    let mut result = parts.join(", ");
    if let Some(first) = result.get_mut(..1) {
        first.make_ascii_uppercase()
    }
    result
}
fn counts(c: &Call, dark: bool) -> Div {
    let n = |key: &str| c.live[key].as_u64().unwrap_or(0);
    row()
        .gap(px(4.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text(
            format!("+{}", n("added")),
            10.,
            15.,
            if dark { 0x34d399 } else { 0x047857 },
        ))
        .child(text(
            format!("−{}", n("removed")),
            10.,
            15.,
            if dark { 0xf87171 } else { 0xb91c1c },
        ))
}

#[derive(Clone, Copy)]
struct ContextRow<'a, 'b> {
    key: &'a Key,
    index: usize,
    dark: bool,
    p: Palette,
    cx: &'a Context<'b, Desktop>,
}
impl ContextRow<'_, '_> {
    fn action(
        &self,
        id: String,
        label: String,
        act: impl Fn(&mut Trace) + 'static,
    ) -> Stateful<Div> {
        let k = self.key.clone();
        let i = self.index;
        button(id, label, self.p, self.cx, move |d, _, _| {
            if let Some(t) = d.threads.get_mut(&k) {
                act(&mut t.trace);
                t.list.remeasure_items(i..i + 1);
            }
        })
    }
    fn inspector(&self, c: &Call, split: bool, group: &Group) -> Div {
        let p = self.p;
        let id = &c.e.id;
        let mut d = column()
            .gap(px(10.))
            .min_w_0()
            .px(px(8.))
            .pt(px(4.))
            .pb(px(8.));
        let label = |s: &'static str| {
            text(s, 9., 24., if self.dark { p.muted } else { p.quiet })
                .font_weight(FontWeight::SEMIBOLD)
        };
        let block = |key: &'static str, s: String| {
            column().gap(px(2.)).child(label(key)).child(
                text(s, 10., 15., if self.dark { 0xd4d4d8 } else { p.button })
                    .font_family(ui::fonts::system_mono())
                    .bg(rgb(if self.dark { 0x09090b } else { 0xf9fafb }))
                    .rounded(px(4.))
                    .p(px(8.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .id(format!("{id}-{key}"))
                    .max_h(px(288.))
                    .overflow_scroll(),
            )
        };
        let note = |s: &'static str| text(s, 10., 15., p.muted);
        if locations(c.live).next().is_some() {
            d = d.child(row().flex_wrap().gap(px(4.)).children(
                locations(c.live).enumerate().filter_map(|(i, l)| {
                    let path = l["path"].as_str()?;
                    let at = l["line"]
                        .as_u64()
                        .filter(|n| *n > 0)
                        .map(|n| format!(":{n}"))
                        .unwrap_or_default();
                    Some(
                        text(format!("{}{at}", short_path(path)), 10., 15., p.button)
                            .truncate()
                            .font_family(ui::fonts::system_mono())
                            .px(px(6.))
                            .py(px(2.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(p.line))
                            .id(format!("{id}-loc-{i}"))
                            .tooltip(ui::tooltip::title(format!("{path}{at}"))),
                    )
                }),
            ));
        }
        let finished = !matches!(c.status, "Running" | "Waiting for you");
        let streamed =
            !c.live.is_null() || matches!(c.e.status.as_str(), "running" | "completed" | "failed");
        if !c.command.is_empty() {
            d = d.child(block("Command", format!("$ {}", c.command)))
        } else if c.diff().is_none() && !c.e.input.is_empty() {
            let s = serde_json::from_str::<Value>(&c.e.input)
                .map(|v| format!("{v:#}"))
                .unwrap_or_else(|_| c.e.input.clone());
            d = d.child(block("Input", s))
        }
        if let Some(source) = c.diff() {
            let mut modes = row()
                .gap(px(8.))
                .child(counts(c, self.dark))
                .child(div().flex_1());
            let desktop = self.cx.weak_entity();
            let k = self.key.clone();
            let i = self.index;
            let key = id.clone();
            modes = modes.child(ui::forms::segmented(
                format!("diff-{id}"),
                "Diff layout",
                vec!["Unified".into(), "Split".into()],
                usize::from(split),
                ui::forms::SegmentStyle::Chat,
                p,
                move |index, _, cx| {
                    let _ = desktop.update(cx, |d, cx| {
                        if let Some(thread) = d.threads.get_mut(&k) {
                            if index == 1 {
                                thread.trace.split.insert(key.clone());
                            } else {
                                thread.trace.split.remove(&key);
                            }
                            thread.list.remeasure_items(i..i + 1);
                            cx.notify();
                        }
                    });
                },
            ));
            // Only one inspector per turn can be open. Retain the parsed rows and scroll position.
            let mut cached = group.patch.borrow_mut();
            if cached.as_ref().is_some_and(|(old, _)| old != source) {
                *cached = None;
            }
            let (_, patch) =
                cached.get_or_insert_with(|| (source.to_owned(), Patch::parse(source)));
            d = d
                .child(column().gap(px(2.)).child(label("Changes")).child(modes))
                .child(patch.view(id, split, p, self.dark));
        } else if finished && streamed && c.kind == EDIT && c.change == "Edit" {
            d = d.child(note(
                "The diff is shown only while the page is open, and is not kept.",
            ))
        }
        static ANSI: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\x1b\[[0-9;?]*[A-Za-z]").unwrap());
        let out = ANSI.replace_all(
            c.live["output"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(&c.e.output),
            "",
        );
        if !out.is_empty() {
            d = d.child(block("Output", out.into_owned()))
        } else if finished && streamed {
            d = d.child(note(if c.live.is_null() {
                "Output is shown only while the page is open, and is not kept."
            } else {
                "No output."
            }))
        }
        d
    }
}
fn call_at(trace: &Trace, ix: usize) -> Call<'_> {
    let e = &trace.rows[ix];
    Call::new(
        e,
        trace
            .live
            .get(e.id.strip_prefix("t-").unwrap_or(&e.id))
            .unwrap_or(&Value::Null),
    )
}

impl Group {
    fn overview(&self, trace: &Trace) -> std::cell::Ref<'_, Overview> {
        let revision = trace.live.revision;
        if self
            .overview
            .borrow()
            .as_ref()
            .is_none_or(|o| o.revision != revision)
        {
            let calls = self
                .calls
                .iter()
                .map(|&ix| call_at(trace, ix))
                .collect::<Vec<_>>();
            let expanded = calls.iter().any(|c| {
                c.status == "Waiting for you"
                    || (!self.answered && matches!(c.status, "Denied" | "Stopped" | "Failed"))
            });
            self.overview.replace(Some(Overview {
                revision,
                expanded,
                label: summary(&calls),
            }));
        }
        std::cell::Ref::map(self.overview.borrow(), |v| v.as_ref().unwrap())
    }
}

impl ContextRow<'_, '_> {
    fn call_row(&self, c: &Call, trace: &Trace, mid: &str) -> Stateful<Div> {
        let p = self.p;
        let dark = self.dark;

        let id = c.e.id.clone();
        let inspected = trace.inspected.get(mid) == Some(&id);
        let k = mid.to_owned();
        let label = c.label();
        let svg = glyph(c.kind);
        self.action(format!("inspect-{id}"), label.clone(), move |t| {
            if inspected {
                t.inspected.remove(&k);
            } else {
                t.inspected.insert(k.clone(), id.clone());
            }
        })
        .aria_expanded(inspected)
        .gap(px(8.))
        .px(px(4.))
        .py(px(2.))
        .w_full()
        .child(icon(svg, 12., p.muted))
        .when_some(c.files.first(), |d, f| {
            d.tooltip(ui::tooltip::title(f.clone()))
        })
        .child(
            text(label, 11., 16.5, if dark { 0xd4d4d8 } else { 0x4a5565 })
                .truncate()
                .min_w_0()
                .flex_1()
                .when(
                    c.kind == RUN && !matches!(c.status, "Denied" | "Stopped" | "Waiting for you"),
                    |d| d.font_family(ui::fonts::system_mono()).text_size(px(10.)),
                ),
        )
        .when(c.diff().is_some(), |d| d.child(counts(c, dark)))
        .when(!c.status.is_empty(), |d| {
            d.child(
                text(
                    c.status,
                    9.,
                    13.5,
                    match c.status {
                        "Failed" | "Denied" => {
                            if dark {
                                0xef4444
                            } else {
                                0xdc2626
                            }
                        }
                        "Waiting for you" => p.pending,
                        _ => p.quiet,
                    },
                )
                .font_weight(FontWeight::SEMIBOLD),
            )
        })
    }
}

pub fn view(
    t: &Thread,
    key: &Key,
    i: usize,
    p: Palette,
    dark: bool,
    cx: &Context<Desktop>,
) -> Option<Div> {
    let trace = &t.trace;
    let g = trace.groups.get(&i)?;
    if g.last && trace.working.busy {
        return None;
    }
    let host = ContextRow {
        key,
        index: i,
        p,
        dark,
        cx,
    };
    let overview = g.overview(trace);
    let mid = t.messages[i].id.clone();
    let open = trace.folds.get(&mid).copied().unwrap_or(overview.expanded);
    let elapsed = busy_time(g.end.saturating_sub(g.start) / 1000);
    let title = format!("Worked for {elapsed} · {}", overview.label);
    let k = mid.clone();
    let d = column()
        .debug_selector(|| "worked-group".into())
        .ml(px(4.))
        .pl(px(12.))
        // The message action row already includes the gap before this group.
        .mb(px(16.))
        .min_w_0()
        .border_l(px(2.))
        .border_color(rgb(if dark { 0x3f3f46 } else { p.line }))
        .child(
            host.action(format!("group-{i}"), title.clone(), move |t| {
                t.folds.insert(k.clone(), !open);
            })
            .aria_expanded(open)
            .gap(px(6.))
            .child(icon(
                if open {
                    r#"<path stroke-width="2.5" d="M5 9l7 7 7-7"/>"#
                } else {
                    r#"<path stroke-width="2.5" d="M9 5l7 7-7 7"/>"#
                },
                12.,
                p.quiet,
            ))
            .child(
                text(title, 11., 16.5, p.quiet)
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .min_w_0(),
            ),
        );
    if !open {
        return Some(d);
    }
    let mut list = column().mt(px(6.)).gap(px(2.));
    if g.calls.len() > 100 {
        let key = key.clone();
        // Keep the variable-height inspector outside the fixed-height rows.
        // Scrolling either list cannot move the selection to another call.
        let items = gpui::uniform_list(
            ("turn-calls", i),
            g.calls.len(),
            cx.processor(move |d, range: std::ops::Range<usize>, _, cx| {
                let Some(thread) = d.threads.get(&key) else {
                    return vec![];
                };
                let trace = &thread.trace;
                let Some(group) = trace.groups.get(&i) else {
                    return vec![];
                };
                let Some(message) = thread.messages.get(i) else {
                    return vec![];
                };
                let host = ContextRow {
                    key: &key,
                    index: i,
                    p,
                    dark,
                    cx,
                };
                range
                    .filter_map(|n| {
                        let c = call_at(trace, *group.calls.get(n)?);
                        Some(
                            div()
                                .h(px(22.5))
                                .child(host.call_row(&c, trace, &message.id)),
                        )
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .h(px(360.))
        .w_full();
        list = list.child(items);
        if let Some(id) = trace.inspected.get(&mid)
            && let Some(&ix) = g.calls.iter().find(|&&ix| trace.rows[ix].id == *id)
        {
            list = list.child(host.inspector(&call_at(trace, ix), trace.split.contains(id), g));
        }
        return Some(d.child(list));
    }
    for &ix in &g.calls {
        let c = call_at(trace, ix);
        let inspected = trace.inspected.get(&mid) == Some(&c.e.id);
        list = list.child(host.call_row(&c, trace, &mid));
        if inspected {
            list = list.child(host.inspector(&c, trace.split.contains(&c.e.id), g))
        }
    }
    Some(d.child(list))
}
#[gpui::test]
fn live_turn_replaces_the_glance_once(cx: &mut gpui::TestAppContext) {
    use crate::worker::Update;
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    for (width, start) in [(1280., false), (420., true)] {
        let (app, view) = cx.add_window_view(|_, _| {
            let mut desktop = Desktop::new(path.into(), true, false);
            desktop.board.spaces[0].supports_stop = true;
            desktop.board.spaces[0].ends_turns = true;
            desktop.threads.insert(key.clone(), Thread::default());
            desktop
        });
        view.simulate_resize(gpui::size(px(width), px(860.)));
        view.update(|w, cx| {
            cx.set_reduce_motion(true);
            w.activate_window();
        });
        let message = |i, mine| Message {
            id: format!("m{i}"),
            text: if mine { "Check the export" } else { "Done" }.into(),
            mine,
            created: chrono::DateTime::from_timestamp(i, 0).map(|t| t.fixed_offset()),
            ..Default::default()
        };
        let mut calls = vec![];
        for n in 0..=20 {
            REPLY_DRAWS.set(0);
            if n > 0 {
                calls.push(std::sync::Arc::new(client::routes::ToolCall {
                    id: Some(format!("{n}")),
                    tool_name: Some("Shell".into()),
                    input_preview: Some(format!(r#"{{"command":"check {n}"}}"#)),
                    created_at: Some(chrono::DateTime::from_timestamp(n, 0).unwrap().to_rfc3339()),
                    status: Some(if n == 3 { "failed" } else { "completed" }.into()),
                    ..Default::default()
                }));
            }
            app.update(view, |d, cx| {
                let changes = if n == 0 && !start {
                    vec![message(0, true)]
                } else {
                    vec![]
                };
                d.stream_update(
                    Update::Feed(
                        key.clone(),
                        d.threads[&key].messages.len(),
                        changes,
                        calls.clone(),
                    ),
                    cx,
                );
            });
            view.run_until_parked();
            assert!(view.debug_bounds("working").is_some());
            if n >= 5 {
                assert_eq!(REPLY_DRAWS.get(), 0, "unchanged transcript at call {n}");
            }
            assert_eq!(view.debug_bounds("working-fold").is_some(), n > 0);
            for (i, name) in [
                "Ran check 1",
                "Ran check 2",
                "Ran check 3",
                "Ran check 4",
                "Ran check 5",
                "Ran check 6",
                "Ran check 7",
                "Ran check 8",
                "Ran check 9",
                "Ran check 10",
                "Ran check 11",
                "Ran check 12",
                "Ran check 13",
                "Ran check 14",
                "Ran check 15",
                "Ran check 16",
                "Ran check 17",
                "Ran check 18",
                "Ran check 19",
                "Ran check 20",
            ]
            .into_iter()
            .enumerate()
            {
                assert_eq!(
                    view.debug_bounds(name).is_some(),
                    (n - 3..n).contains(&(i as i64)),
                    "step {n}, {name}"
                );
            }
            assert!(view.debug_bounds("worked-group").is_none());
        }
        let click = |view: &mut gpui::VisualTestContext, label: &'static str| {
            let pos = view.debug_bounds(label).unwrap().center();
            view.simulate_click(pos, Default::default());
            view.update(|w, cx| w.draw(cx).clear(cx));
        };
        view.update(|w, cx| {
            let focus = app.read(cx).threads[&key]
                .trace
                .working
                .focus
                .clone()
                .unwrap();
            w.focus(&focus, cx);
        });
        view.simulate_keystrokes("space");
        view.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("space").unwrap(),
        });
        view.update(|w, cx| w.draw(cx).clear(cx));
        assert!(view.debug_bounds("Ran 20 commands").is_some());
        assert!(view.debug_bounds("Ran check 20").is_none());
        view.simulate_keystrokes("enter");
        view.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("enter").unwrap(),
        });
        view.update(|w, cx| w.draw(cx).clear(cx));
        click(view, "working-fold");
        assert!(view.debug_bounds("Ran 20 commands").is_some());
        click(view, "working-fold");
        click(view, "Ran check 20");
        app.read_with(view, |d, _| {
            assert_eq!(
                d.threads[&key].trace.working.inspected.as_deref(),
                Some("t-20")
            )
        });
        app.update(view, |d, cx| {
            let mut footer = message(22, false);
            footer.metadata = serde_json::json!({"type":"agent_usage"});
            d.stream_update(
                Update::Feed(
                    key.clone(),
                    d.threads[&key].messages.len(),
                    vec![message(21, false), footer],
                    calls.clone(),
                ),
                cx,
            );
            cx.notify();
        });
        view.update(|w, cx| w.draw(cx).clear(cx));
        assert!(view.debug_bounds("working").is_none());
        assert!(view.debug_bounds("Ran check 20").is_none());
        let title = if start {
            "Worked for 20s · Ran 20 commands"
        } else {
            "Worked for 21s · Ran 20 commands"
        };
        assert!(view.debug_bounds(title).is_some(), "{title}");
        app.read_with(view, |d, _| {
            assert_eq!(d.threads[&key].trace.groups.len(), 1)
        });
    }
}

#[gpui::test]
fn finishing_below_a_reader_keeps_their_scroll_anchor(cx: &mut gpui::TestAppContext) {
    use crate::worker::Update;
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let (app, view) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new(path.into(), true, false);
        d.board.spaces[0].supports_stop = true;
        let mut t = Thread::default();
        for i in 1..=60 {
            t.append(Message {
                id: i.to_string(),
                text: format!("Report {i}"),
                mine: i == 60,
                created: chrono::DateTime::from_timestamp(i, 0).map(|t| t.fixed_offset()),
                ..Default::default()
            });
        }
        t.trace.demo();
        d.threads.insert(key.clone(), t);
        d
    });
    view.simulate_resize(gpui::size(px(1280.), px(860.)));
    view.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
    });
    app.update(view, |d, cx| {
        let list = &d.threads[&key].list;
        list.pause_following_tail();
        list.scroll_to(gpui::ListOffset {
            item_ix: 20,
            offset_in_item: px(5.),
        });
        cx.notify();
    });
    view.run_until_parked();
    let before = view.debug_bounds("message-20").unwrap();
    app.update(view, |d, cx| {
        let t = &d.threads[&key];
        let footer = Message {
            id: "end".into(),
            metadata: serde_json::json!({"type":"agent_usage"}),
            ..Default::default()
        };
        d.stream_update(
            Update::Feed(
                key.clone(),
                t.messages.len(),
                vec![footer],
                t.trace.calls.clone(),
            ),
            cx,
        );
    });
    view.run_until_parked();
    assert_eq!(view.debug_bounds("message-20").unwrap(), before);
    app.read_with(view, |d, _| {
        let t = &d.threads[&key];
        assert!(!t.trace.working.busy && !t.list.is_following_tail());
        let anchor = t.list.logical_scroll_top();
        assert_eq!((anchor.item_ix, anchor.offset_in_item), (20, px(5.)));
    });
}

#[gpui::test]
fn glance_respects_visibility_and_turn_state(cx: &mut gpui::TestAppContext) {
    use crate::worker::Update;
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let (app, view) = cx.add_window_view(|_, _| {
        let mut desktop = Desktop::new(path.into(), true, true);
        desktop.panel = true;
        let mut thread = Thread::default();
        thread.chat.queue.working = true;
        thread
            .chat
            .queue
            .items
            .push(crate::conversation::Pending::new(
                "Next".into(),
                vec![],
                false,
            ));
        thread.append(Message {
            id: "draft".into(),
            metadata: serde_json::json!({"type":"draft","thought":"Checking the result."}),
            ..Default::default()
        });
        thread.chat.fold(&thread.messages);
        thread
            .trace
            .receive(vec![std::sync::Arc::new(client::routes::ToolCall {
                id: Some("a".into()),
                tool_name: Some("Read".into()),
                input_preview: Some("data.csv".into()),
                status: Some("pending".into()),
                ..Default::default()
            })]);
        desktop.threads.insert(key.clone(), thread);
        desktop
    });
    view.simulate_resize(gpui::size(px(1056.), px(860.)));
    view.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
    });
    assert!(view.debug_bounds("Wants to read data.csv").is_some());
    assert!(view.debug_bounds("Checking the result.").is_some());
    assert!(view.debug_bounds("message-1").is_none());
    app.update(view, |d, cx| {
        d.show_tools(false, cx);
        d.stream_update(
            Update::ToolActivity(
                key.clone(),
                serde_json::json!({"toolCallId":"a","kind":"read"}),
            ),
            cx,
        );
        cx.notify();
    });
    view.run_until_parked();
    assert!(view.debug_bounds("glance-t-a").is_some());
    assert!(view.debug_bounds("Wants to read data.csv").is_none());
    assert!(view.debug_bounds("working-fold").is_some());
    app.update(view, |d, cx| {
        d.board.spaces[0].asking = true;
        cx.notify();
    });
    view.run_until_parked();
    assert!(view.debug_bounds("glance").is_none());
    assert!(view.debug_bounds("working").is_none());
    app.read_with(view, |d, _| assert!(d.threads[&key].trace.working.asking));
    view.simulate_accessibility_activation();
    view.run_until_parked();
    WORKING_DRAWS.set((0, 0));
    app.update(view, |_, cx| cx.notify());
    view.run_until_parked();
    assert!(
        WORKING_DRAWS.get().1 > 0,
        "redraw the waiting clock for accessibility"
    );
    app.update(view, |d, cx| {
        d.stream_update(Update::AgentSession(key.id.clone(), true), cx)
    });
    view.run_until_parked();
    assert!(view.debug_bounds("Resuming session…").is_some());
    assert!(view.debug_bounds("working-fold").is_none());
    assert!(view.debug_bounds("glance").is_some());
    app.update(view, |d, cx| {
        d.board.spaces[0].asking = false;
        d.stream_update(Update::Disconnected, cx);
    });
    view.run_until_parked();
    assert!(view.debug_bounds("working").is_none());
    assert!(view.debug_bounds("worked-group").is_none());
    app.update(view, |d, cx| {
        d.connection.offline = false;
        d.board.spaces[0].supports_stop = true;
        d.board.spaces[0].connected = true;
        d.show_tools(true, cx);
        let t = d.threads.get_mut(&key).unwrap();
        t.append(Message {
            text: "⚠️ The turn was cancelled before the agent finished.".into(),
            ..Default::default()
        });
        cx.notify();
    });
    view.run_until_parked();
    assert!(view.debug_bounds("working").is_none());
    assert!(view.debug_bounds("worked-group").is_some());
}

#[test]
fn live_labels_use_the_preview_and_the_permission_verdict() {
    for (name, input, status, kind, want) in [
        (
            "Shell",
            r#"{"command":"sudo pwd"}"#,
            "failed",
            RUN,
            "Ran sudo pwd",
        ),
        (
            "readFile",
            r#"{"path":"a"}"#,
            "pending",
            READ,
            "Wants to read a",
        ),
        (
            "Search",
            r#"{"pattern":"error"}"#,
            "denied",
            SEARCH,
            "Not allowed to search for error",
        ),
        ("MultiEdit", "a", "cancel", EDIT, "Cancelled: edit a"),
        (
            "WebSearch",
            "one\nmore",
            "",
            SEARCH,
            "Searched the web for one (and 1 more line)",
        ),
        (
            "Fetch",
            "https://example.com",
            "",
            READ,
            "Fetched https://example.com",
        ),
        ("write", "file", "", EDIT, "Wrote file"),
        ("delete_file", "one", "", EDIT, "Deleted one"),
        ("moveFiles", "two", "", EDIT, "Moved two"),
        ("agent", "name", "", TOOL, "Delegated name"),
        (
            "mcp__work_space__task",
            r#"{"action":"updateStatus","#,
            "",
            TOOL,
            "Task update status (work space)",
        ),
        ("TodoWrite", "{}", "", TOOL, "Updated the to-do list"),
        (
            "listItems",
            r#"{"item":"test"}"#,
            "",
            TOOL,
            "List items: test",
        ),
        ("", "", "", TOOL, "Used a tool"),
    ] {
        let e = Entry {
            label: name.into(),
            input: input.into(),
            status: status.into(),
            ..Default::default()
        };
        assert_eq!(describe(&e), (kind, want.to_owned()));
    }
    assert_eq!(first_line(&"x".repeat(81)), format!("{}…", "x".repeat(80)));
    let e = Entry {
        label: "Unknown Tool".into(),
        description: "Load".into(),
        ..Default::default()
    };
    assert_eq!(describe(&e).1, "Load");
}

#[test]
fn activity_and_elapsed_use_different_cutoffs() {
    let mut t = Thread::default();
    t.messages[0].metadata = serde_json::json!({"transitions":[{"toState":"ongoing","createdAt":"1970-01-01T00:00:09Z"}]});
    t.append(Message {
        metadata: serde_json::json!({"type":"agent_usage","turnStartedAt":"1970-01-01T00:00:05Z"}),
        ..Default::default()
    });
    t.append(Message {
        created: chrono::DateTime::from_timestamp(6, 0).map(|t| t.fixed_offset()),
        ..Default::default()
    });
    t.trace.receive(
        (4..=7)
            .map(|i| {
                std::sync::Arc::new(client::routes::ToolCall {
                    id: Some(i.to_string()),
                    created_at: Some(chrono::DateTime::from_timestamp(i, 0).unwrap().to_rfc3339()),
                    ..Default::default()
                })
            })
            .collect(),
    );
    prepare(&mut t, true, false, false);
    assert_eq!(t.trace.working.start, Some(9000));
    assert_eq!(t.trace.working.since, Some(6000));
    let ids = t
        .trace
        .working
        .recent(&t.trace)
        .map(|i| &*t.trace.rows[i].id)
        .collect::<Vec<_>>();
    assert_eq!(ids, ["t-6", "t-7"]);
    t.messages.pop();
    assert_eq!(crate::conversation::activity_since(&t.messages), Some(5000));
    t.messages[1].metadata["reportedAt"] = "1970-01-01T00:00:07Z".into();
    assert_eq!(crate::conversation::activity_since(&t.messages), None);
    assert!(!t.turn_active(true, true));
}

#[std::prelude::v1::test]
fn verdicts_keep_wrappers_and_files_count_once() {
    let e = Entry {
        label: "Shell".into(),
        input: r#"{"command":"bash -lc 'sudo npm test'"}"#.into(),
        ..Default::default()
    };
    let denied = Entry {
        status: "denied".into(),
        ..e.clone()
    };
    let live = serde_json::json!({"kind":"edit","locations":[{"path":"/tmp/src/a"}],"diff":"..."});
    let calls = [
        Call::new(&e, &Value::Null),
        Call::new(&denied, &Value::Null),
        Call::new(&e, &live),
        Call::new(&e, &live),
    ];
    assert_eq!(calls[0].label(), "npm test");
    assert_eq!(
        calls[1].label(),
        "Not allowed to run bash -lc 'sudo npm test'"
    );
    assert_eq!(calls[2].label(), "Edit src/a");
    assert_eq!(
        summary(&calls),
        "Changed 1 file, ran 1 command, 1 not allowed"
    );
}
#[std::prelude::v1::test]
fn anchors_ignore_telemetry() {
    let mut messages = vec![Message::default()];
    for n in 1..=3 {
        messages.push(Message {
            mine: n == 1,
            created: Some(
                chrono::DateTime::from_timestamp_millis(n * 10)
                    .unwrap()
                    .fixed_offset(),
            ),
            metadata: if n == 2 {
                serde_json::json!({"type":"agent_usage"})
            } else {
                Value::Null
            },
            ..Default::default()
        });
    }
    let rows = [5, 10, 24, 35].map(|time| Entry {
        time,
        tool: true,
        ..Default::default()
    });
    let g = groups(&messages, &rows);
    assert_eq!(g[&1].calls, [1, 2]);
    assert_eq!(g[&1].end, 30);
    assert_eq!(groups(&messages[..3], &rows[..2])[&1].end, 10);
    assert!(g[&0].answered && !g[&3].answered);
}

#[std::prelude::v1::test]
fn a_long_turn_refreshes_when_live_data_is_replaced_or_cleared() {
    let mut trace = Trace::default();
    trace.rows = (0..5000)
        .map(|n| Entry {
            id: format!("t-{n}"),
            label: "Shell".into(),
            tool: true,
            ..Default::default()
        })
        .collect();
    let groups = groups(&[Message::default()], &trace.rows);
    let g = &groups[&0];
    let initial = g.overview(&trace).label.clone();
    assert_eq!(g.calls.len(), 5000);
    let update = serde_json::json!({"kind":"edit","locations":[{"path":"sample.rs"}],"diff":"..."});
    trace.live.insert("0".into(), update.clone());
    assert_ne!(g.overview(&trace).label, initial);
    trace.live.insert("0".into(), Value::Null);
    assert_eq!(g.overview(&trace).label, initial);
    trace.live.insert("0".into(), update);
    trace.live.clear();
    assert_eq!(g.overview(&trace).label, initial);
}
