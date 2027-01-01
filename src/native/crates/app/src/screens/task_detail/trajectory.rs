// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use content::activity::{Activity, ToolState};

struct Entry<'a> {
    id: String,
    time: i64,
    label: String,
    payload: &'a str,
    output: &'a str,
}
fn entries<'a>(thread: &'a Thread, query: &str) -> Vec<Entry<'a>> {
    let mut rows = vec![];
    if let Some(Activity::Trajectory(calls)) = &thread.activity {
        for c in calls {
            let state = match c.state {
                ToolState::Running => "Running",
                ToolState::Complete => "Completed",
                ToolState::Failed => "Failed",
            };
            rows.push(Entry {
                id: format!("call-{}", c.id),
                time: c.created_ms,
                label: format!("{} · {state}", c.name),
                payload: &c.input,
                output: c.result.as_deref().unwrap_or_default(),
            })
        }
    }
    for m in thread
        .messages
        .iter()
        .skip(1)
        .filter(|m| !m.text.is_empty())
    {
        rows.push(Entry {
            id: format!("message-{}", m.id),
            time: m.created.map_or(0, |s| s.timestamp_millis()),
            label: if m.mine {
                "You".into()
            } else {
                m.agent.clone().unwrap_or_else(|| "Agent".into())
            },
            payload: &m.text,
            output: "",
        })
    }
    let q = query.trim().to_lowercase();
    if !q.is_empty() {
        rows.retain(|e| {
            [e.label.as_str(), e.payload, e.output]
                .iter()
                .any(|s| s.to_lowercase().contains(&q))
        });
    }
    rows.sort_by_key(|e| e.time);
    rows
}

impl Desktop {
    pub(super) fn trajectory_view(&mut self, key: &Key, p: Palette, cx: &mut Context<Self>) -> Div {
        let thread = self.threads.get_mut(key).unwrap();
        let field = thread
            .activity_search
            .get_or_insert_with(|| {
                let input = cx.new(|cx| {
                    let mut e = Editor::new(Mode::Field, "Search tool calls and messages", p, cx);
                    e.placeholder = Some("Search tool calls and messages...");
                    e
                });
                cx.subscribe(&input, |_, _, _: &EditorEvent, cx| cx.notify())
                    .detach();
                input
            })
            .clone();
        if field.read(cx).palette.stage != p.stage {
            field.update(cx, |e, cx| {
                e.palette = p;
                cx.notify()
            });
        }
        let query = field.read(cx).value().to_owned();
        let rows = entries(thread, &query);
        let current = if thread.following {
            rows.last()
        } else {
            rows.iter()
                .find(|e| Some(&e.id) == thread.inspected.as_ref())
        };
        let following = thread.following;
        let selected = current.map(|e| e.id.clone());
        let k = key.clone();
        let bar = row()
            .gap(px(12.))
            .p(px(12.))
            .child(div().flex_1().min_w_0().child(field))
            .child(
                button(
                    "follow",
                    "Show each new entry as it arrives",
                    p,
                    cx,
                    move |t, _, _| {
                        let thread = t.threads.get_mut(&k).unwrap();
                        thread.following = !following;
                        thread.inspected = selected.clone();
                    },
                )
                .aria_selected(following)
                .p(px(6.))
                .rounded(px(4.))
                .bg(rgb(if following { p.line } else { p.hover }))
                .child(text(
                    if following { "✓ Follow" } else { "Follow" },
                    11.,
                    16.,
                    p.ink,
                )),
            );
        let mut list = column()
            .id("calls")
            .w(gpui::relative(0.4))
            .h_full()
            .overflow_y_scroll()
            .border_r_1()
            .border_color(rgb(p.line));
        if rows.is_empty() {
            list = list.child(
                text(
                    if query.trim().is_empty() {
                        "No activity recorded yet."
                    } else {
                        "No matches for this search."
                    },
                    11.,
                    16.,
                    p.quiet,
                )
                .p(px(12.)),
            );
        }
        for entry in &rows {
            let id = entry.id.clone();
            let k = key.clone();
            list = list.child(
                button(id.clone(), entry.label.clone(), p, cx, move |t, _, _| {
                    let thread = t.threads.get_mut(&k).unwrap();
                    thread.following = false;
                    thread.inspected = Some(id.clone());
                })
                .flex_none()
                .p(px(8.))
                .flex_col()
                .items_start()
                .gap(px(4.))
                .when(current.is_some_and(|e| e.id == entry.id), |d| {
                    d.bg(rgb(p.hover))
                })
                .child(
                    text(entry.label.clone(), 12., 18., p.ink)
                        .truncate()
                        .w_full(),
                )
                .child(
                    text(
                        entry.payload.lines().next().unwrap_or_default().to_owned(),
                        11.,
                        16.,
                        p.quiet,
                    )
                    .truncate()
                    .w_full(),
                ),
            );
        }
        let mut details = column()
            .id("entry")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .p(px(12.))
            .gap(px(8.));
        if let Some(entry) = current {
            details = details
                .child(text(entry.label.clone(), 13., 20., p.ink).font_weight(FontWeight::BOLD));
            for (name, raw) in [("Payload", entry.payload), ("Output", entry.output)] {
                if raw.is_empty() {
                    continue;
                }
                let value = raw.to_owned();
                details = details
                    .child(
                        row().justify_between().child(caps(name, p.quiet)).child(
                            button(
                                format!("copy-{name}"),
                                "Copy raw text",
                                p,
                                cx,
                                move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(value.clone()))
                                },
                            )
                            .child(text("Copy", 11., 16., p.quiet)),
                        ),
                    )
                    .child(
                        text(raw.to_owned(), 12., 18., p.ink)
                            .font_family(ui::fonts::system_mono())
                            .bg(rgb(p.hover))
                            .p(px(8.)),
                    );
            }
        } else {
            details = details.child(text("Select an entry to view details.", 12., 18., p.quiet));
        }
        column()
            .flex_1()
            .min_h_0()
            .child(bar)
            .child(row().flex_1().min_h_0().child(list).child(details))
    }
}

#[test]
fn search_interleaves_calls_and_messages() {
    let mut thread = Thread::default();
    thread.messages.push(Message {
        mine: true,
        id: "1".into(),
        text: "Run checks".into(),
        created: chrono::DateTime::parse_from_rfc3339("2026-10-01T00:00:00Z").ok(),
        ..Default::default()
    });
    thread.activity = Some(Activity::Trajectory(vec![content::activity::Tool {
        created_ms: 1,
        id: "1".into(),
        name: "Build".into(),
        input: "make".into(),
        result: Some("Check failed".into()),
        state: ToolState::Failed,
        elapsed_ms: None,
    }]));
    assert_eq!(entries(&thread, "check").len(), 2);
    assert_eq!(entries(&thread, "")[0].id, "call-1");
    assert_eq!(entries(&thread, "RUN")[0].id, "message-1");
    assert_eq!(entries(&thread, "make").len(), 1);
    assert!(entries(&thread, "missing").is_empty());
}
