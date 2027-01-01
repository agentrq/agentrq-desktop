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

struct Overview {
    revision: u64,
    label: String,
    expanded: bool,
    running: Option<String>,
}

#[derive(Default)]
pub struct Group {
    calls: Vec<usize>,
    overview: std::cell::RefCell<Option<Overview>>,
    patch: std::cell::RefCell<Option<(String, Patch)>>,
    start: i64,
    end: i64,
    answered: bool,
}
pub fn groups(messages: &[Message], rows: &[Entry]) -> HashMap<usize, Group> {
    let mut anchors = vec![(i64::MIN, 0)];
    let mut replies = vec![];
    let mut events = vec![];
    for (i, m) in messages.iter().enumerate().skip(1) {
        let Some(at) = m.created.map(|v| v.timestamp_millis()) else {
            continue;
        };
        if !m.mine {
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
        let starts = |keys: &[&str]| keys.iter().any(|s| name.starts_with(s));
        static EDIT_FILE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\b(?:edit|write|replace|create|delete|move)_?files?\b").unwrap()
        });
        static READ_FILE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\b(?:view|read|open)_?files?\b").unwrap());
        let live_kind = live["kind"].as_str();
        let kind = match live_kind {
            Some("execute") => RUN,
            Some("read" | "fetch") => READ,
            Some("edit" | "delete" | "move") => EDIT,
            Some("search") => SEARCH,
            Some(_) => TOOL,
            None if EDIT_FILE.is_match(&name) => EDIT,
            None if READ_FILE.is_match(&name) => READ,
            None if given.is_some() || starts(&["bash", "shell", "exec", "run"]) => RUN,
            None if starts(&["read", "fetch", "webfetch"]) => READ,
            None if starts(&["edit", "multiedit", "write", "create", "delete", "move"]) => EDIT,
            None if starts(&["grep", "glob", "search", "find", "websearch"]) => SEARCH,
            _ => TOOL,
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
    fn label(&self, running: bool) -> String {
        let file = self
            .files
            .first()
            .map(|s| short_path(s))
            .unwrap_or_default();
        let (did, todo) = match self.kind {
            RUN if !self.command.is_empty() || running => {
                let cmd = [&self.command, &self.e.description, &self.e.label]
                    .into_iter()
                    .find(|s| !s.is_empty())
                    .and_then(|s| s.lines().next())
                    .unwrap_or("");
                if running {
                    return format!("Running {cmd}");
                }
                (cmd.into(), format!("run {cmd}"))
            }
            READ | EDIT if !file.is_empty() => {
                let verb = if self.kind == READ {
                    "Read"
                } else {
                    self.change
                };
                if running {
                    return format!("{}ing {file}", verb.trim_end_matches('e'));
                }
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
            .get(e.id.trim_start_matches("t-"))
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
            let running = calls
                .iter()
                .rev()
                .find(|c| c.status == "Running" && !self.answered)
                .map(|c| c.label(true));
            self.overview.replace(Some(Overview {
                revision,
                expanded,
                running,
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
        let label = c.label(false);
        let svg = [
            FILE,
            r#"<path stroke-width="2" d="M12 20h9M16.5 3.5a2.1 2.1 0 013 3L7 19l-4 1 1-4z"/>"#,
            r#"<path stroke-width="2" d="M4 17l6-6-6-6M12 19h8"/>"#,
            ui::icons::SEARCH,
            WRENCH,
        ][c.kind];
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
    let current = overview.running.as_ref();
    let end = if current.is_some() {
        chrono::Utc::now().timestamp_millis()
    } else {
        g.end
    };
    let s = end.saturating_sub(g.start).max(0) / 1000;
    let elapsed = if s >= 3600 {
        format!("{}h {:02}m", s / 3600, s / 60 % 60)
    } else if s >= 60 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{s}s")
    };
    let title = format!("Worked for {elapsed} · {}", overview.label);
    let k = mid.clone();
    let d = column()
        .ml(px(4.))
        .pl(px(12.))
        // The message action row already includes the gap before this group.
        .when(i == 0, |d| d.my(px(8.)))
        .when(i > 0, |d| d.mb(px(16.)))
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
        return Some(d.when_some(current, |d, c| {
            d.child(
                row()
                    .mt(px(6.))
                    .gap(px(8.))
                    .child(div().rounded_full().size(px(6.)).bg(rgb(p.muted)))
                    .child(text(c.clone(), 11., 16.5, p.button).truncate()),
            )
        }));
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
    assert_eq!(calls[0].label(false), "npm test");
    assert_eq!(
        calls[1].label(false),
        "Not allowed to run bash -lc 'sudo npm test'"
    );
    assert_eq!(calls[2].label(false), "Edit src/a");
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
