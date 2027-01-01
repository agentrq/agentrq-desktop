// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Live event cards, their expiry and connection notices.
use super::*;

fn snippet(line: &str) -> String {
    let flat = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.encode_utf16().count() <= 280 {
        return flat;
    }
    let mut len = 0;
    let mut result = flat
        .chars()
        .take_while(|c| {
            len += c.len_utf16();
            len <= 279
        })
        .collect::<String>();
    result.push('…');
    result
}

/// Only stream news that adds to the desktop's ordinary reply notifications.
pub(crate) fn stream_toast(event: &str, p: &serde_json::Value) -> Option<Toast> {
    let mut toast = Toast {
        tone: "info",
        ..Default::default()
    };
    let get = |k: &str| p[k].as_str().unwrap_or_default();
    let mut task = get("id");
    let ws = get("workspaceId");
    match event {
        "session.updated" if !get("error").is_empty() && get("kind") != "acp-login" => {
            toast.title = match get("status") {
                "failed" => "Agent could not start",
                "exited" => "Agent exited",
                _ => return None,
            }
            .into();
            toast.kind = "failed";
            toast.tone = "error";
            toast.message = get("error").into();
            return Some(toast);
        }
        "task.status" => {
            task = get("taskId");
            toast.kind = "status";
            toast.from = get("from").into();
            toast.to = get("to").into();
            if toast.to.is_empty() || toast.to == toast.from {
                return None;
            }
            toast.message = match toast.to.as_str() {
                "notstarted" => "Moved back to not started.".into(),
                "ongoing" => "The agent is working on it.".into(),
                "blocked" => {
                    toast.tone = "error";
                    "The agent needs your input.".into()
                }
                "completed" => {
                    toast.tone = "success";
                    "The agent finished this task.".into()
                }
                "rejected" => "The agent declined this task.".into(),
                "cron" => "Turned into a scheduled task.".into(),
                "paused" => "Waits for an admin to start it again.".into(),
                other => format!("Now {other}."),
            };
        }
        "task.created" if !get("parentId").is_empty() => {
            toast.kind = "scheduled";
            toast.message = "A scheduled run just started.".into();
        }
        "task.created" if get("createdBy") == "agent" => {
            toast.kind = "created";
            toast.tone = "success";
            toast.message = "The agent opened a new task.".into();
        }
        "reply.received" => {
            let msg = p["messages"].as_array()?.last()?;
            if msg["sender"] != "agent" {
                return None;
            }
            let meta = &msg["metadata"];
            let field = |k: &str| meta[k].as_str().filter(|v| !v.is_empty());
            match field("type")? {
                "permission_request" if !matches!(field("status"), Some("allow" | "deny")) => {
                    toast.kind = "permission";
                    toast.tone = "error";
                    toast.message = format!(
                        "Permission required: {}",
                        field("toolName")
                            .or_else(|| field("tool_name"))
                            .unwrap_or("undefined")
                    );
                }
                "agent_notice" => {
                    toast.kind = "notice";
                    toast.tone = match field("severity") {
                        Some("error") => "error",
                        Some("warning") => "warning",
                        _ => "info",
                    };
                    toast.message = match (field("title"), field("description")) {
                        (Some(t), Some(d)) => snippet(&format!("{t} — {d}")),
                        (Some(t), _) => snippet(t),
                        _ => snippet(
                            field("text")
                                .or_else(|| msg["text"].as_str())
                                .unwrap_or_default(),
                        ),
                    };
                }
                _ => return None,
            }
        }
        _ => return None,
    }
    toast.title = get("title").into();
    if !ws.is_empty() && !task.is_empty() {
        toast.path = Some(format!("/workspaces/{ws}/tasks/{task}"));
    }
    Some(toast)
}

impl Desktop {
    pub(super) fn remove_toast(&mut self, id: usize) {
        if self.plain_toast == Some(id) {
            if self
                .toasts
                .iter()
                .any(|(key, t, _)| *key == id && Some(&t.message) == self.toast.as_ref())
            {
                self.toast = None;
            }
            self.plain_toast = None;
        }
        self.toasts.retain(|t| t.0 != id);
    }
    pub(super) fn add_toast(&mut self, toast: Toast, cx: &mut Context<Self>) {
        self.toast_serial += 1;
        let id = self.toast_serial;
        let duration = std::time::Duration::from_millis(toast.duration());
        let expiry = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(duration).await;
            let _ = view.update(cx, |t, cx| {
                t.remove_toast(id);
                cx.notify()
            });
        });
        if self.toasts.len() == 4 {
            self.remove_toast(self.toasts[0].0);
        }
        self.toasts.push((id, toast, expiry));
        cx.notify();
    }
    pub(super) fn presence(
        &mut self,
        ws: String,
        before: Option<bool>,
        connected: bool,
        muted: bool,
        cx: &mut Context<Self>,
    ) {
        if ws.is_empty() {
            return;
        }
        if connected && self.disconnects.remove(&ws).is_some() {
            return;
        }
        if before != Some(!connected) || self.disconnects.contains_key(&ws) {
            return;
        }
        let notify = move |t: &mut Desktop, ws: &str, cx: &mut Context<Self>| {
            if muted || screens::account_notifications::muted(&t.profile, ws, "agent.connection") {
                return;
            }
            let (tone, kind, title, message) = if connected {
                (
                    "success",
                    "connected",
                    "Agent connected",
                    "Ready to take tasks.",
                )
            } else {
                (
                    "info",
                    "disconnected",
                    "Agent disconnected",
                    "Tasks will wait until it is back.",
                )
            };
            let workspace = t
                .board
                .space(ws)
                .map(|w| w.name.clone())
                .unwrap_or_default();
            t.add_toast(
                Toast {
                    tone,
                    kind,
                    title: title.into(),
                    message: message.into(),
                    workspace,
                    ..Default::default()
                },
                cx,
            );
        };
        if connected {
            notify(self, &ws, cx);
            return;
        }
        self.disconnects.insert(
            ws.clone(),
            cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(15))
                    .await;
                let _ = view.update(cx, |t, cx| {
                    t.disconnects.remove(&ws);
                    notify(t, &ws, cx);
                });
            }),
        );
    }
}
#[test]
fn stream_card_filters_and_targets() {
    use serde_json::json;
    for status in [
        "blocked",
        "ongoing",
        "completed",
        "rejected",
        "cron",
        "paused",
        "notstarted",
        "future",
    ] {
        let t = stream_toast(
            "task.status",
            &json!({"from":"old","to":status,"workspaceId":"w","taskId":"t"}),
        )
        .unwrap();
        assert_eq!(t.path.as_deref(), Some("/workspaces/w/tasks/t"));
        assert_eq!(t.duration(), if status == "blocked" { 20000 } else { 6000 });
    }
    for payload in [json!({}), json!({"from":"a","to":"a"})] {
        assert!(stream_toast("task.status", &payload).is_none());
    }
    assert!(stream_toast("task.created", &json!({"createdBy":"user"})).is_none());
    assert_eq!(
        stream_toast("task.created", &json!({"createdBy":"agent"}))
            .unwrap()
            .kind,
        "created"
    );
    assert_eq!(
        stream_toast("task.created", &json!({"parentId":"p"}))
            .unwrap()
            .kind,
        "scheduled"
    );
    let reply = |meta| {
        stream_toast(
            "reply.received",
            &json!({"messages":[{"sender":"agent","metadata":meta}]}),
        )
    };
    for m in [
        json!({}),
        json!({"type":"permission_request","status":"allow"}),
        json!({"type":"permission_request","status":"deny"}),
    ] {
        assert!(reply(m).is_none());
    }
    assert_eq!(
        reply(json!({"type":"permission_request","tool_name":"Read"}))
            .unwrap()
            .message,
        "Permission required: Read"
    );
    assert_eq!(
        reply(json!({"type":"agent_notice","title":"Tip","description":" A\nB "}))
            .unwrap()
            .message,
        "Tip — A B"
    );
    assert_eq!(snippet(&"x".repeat(281)), format!("{}…", "x".repeat(279)));
    for status in ["failed", "exited"] {
        let session = |kind| {
            stream_toast(
                "session.updated",
                &json!({"kind":kind,"error":"Oops","status":status}),
            )
        };
        assert!(session("acp-login").is_none());
        assert!(session("agent").unwrap().path.is_none());
    }
}
#[gpui::test]
fn toast_bursts_expire_independently_and_reconnect_cancels(cx: &mut gpui::TestAppContext) {
    let app = cx.new(|_| Desktop::new("/".into(), true, false));
    app.update(cx, |t, cx| {
        t.presence("w".into(), Some(true), false, false, cx);
        t.presence("w".into(), Some(false), true, false, cx);
        assert!(t.disconnects.is_empty() && t.toasts.is_empty());
        for _ in 0..5 {
            t.add_toast(Toast::default(), cx);
        }
        t.presence("w".into(), Some(false), true, false, cx);
        assert_eq!(t.toasts.len(), 4);
        assert_eq!(t.toasts[0].0, 3);
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(4));
    cx.run_until_parked();
    app.update(cx, |t, _| assert_eq!(t.toasts.len(), 1));
}

#[gpui::test]
fn a_live_card_does_not_replace_a_save_error(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    let message = "Not saved: workspace unavailable";
    cx.update(|w, cx| {
        app.update(cx, |d, _| d.toast = Some(message.into()));
        w.draw(cx).clear(cx);
        let id = app.read(cx).plain_toast.unwrap();
        app.update(cx, |d, cx| {
            d.add_toast(
                stream_toast(
                    "task.status",
                    &serde_json::json!({
                        "from":"ongoing", "to":"completed", "taskId":"t1", "workspaceId":"w1"
                    }),
                )
                .unwrap(),
                cx,
            );
        });
        w.draw(cx).clear(cx);
        app.update(cx, |d, _| {
            assert_eq!(d.toast.as_deref(), Some(message));
            assert_eq!(d.toasts.len(), 2);
            let (key, error, _) = &d.toasts[0];
            assert_eq!(*key, id);
            assert_eq!(error.message, message);
            assert_eq!(error.duration(), 20_000);
            assert_eq!(d.toasts[1].1.kind, "status");
            d.remove_toast(d.toasts[1].0);
            assert_eq!(d.toast.as_deref(), Some(message));
            d.remove_toast(id);
            assert!(d.toast.is_none());
        });
        w.draw(cx).clear(cx);
        assert!(app.read(cx).toasts.is_empty());
    });
}

impl Desktop {
    pub(super) fn show_toasts(
        &mut self,
        mut frame: Div,
        inline_error: bool,
        p: Palette,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        // The server and sign-in forms already announce the error inline.
        if let Some(message) = self.toast.as_ref().filter(|_| !inline_error) {
            if !self
                .toasts
                .iter()
                .any(|(id, t, _)| Some(*id) == self.plain_toast && &t.message == message)
            {
                let tone = if !self.connection.signed && !self.demo
                    || message.starts_with("Not saved:")
                    || message.starts_with("Download failed")
                {
                    "error"
                } else {
                    "info"
                };
                self.add_toast(
                    Toast {
                        message: message.clone(),
                        tone,
                        ..Default::default()
                    },
                    cx,
                );
                self.plain_toast = Some(self.toast_serial);
            }
        } else {
            self.plain_toast = None;
        }
        if !self.toasts.is_empty() {
            let mut stack = ui::overlay::toast_stack(w);
            for (id, toast, _) in &self.toasts {
                let id = *id;
                let card = toast
                    .card(
                        id,
                        p,
                        cx.listener(move |t, _, _, cx| {
                            t.remove_toast(id);
                            cx.notify()
                        }),
                    )
                    .when_some(toast.path.clone(), |d, path| {
                        d.on_click(cx.listener(move |t, _, _, cx| {
                            t.remove_toast(id);
                            t.visit(path.clone());
                            cx.notify()
                        }))
                    })
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .h(px(2.))
                            .bg(rgb(if self.dark { 0x9cc3a2 } else { 0x3d5a42 }))
                            .opacity(0.35)
                            .with_animation(
                                ("countdown", id),
                                gpui::Animation::new(std::time::Duration::from_millis(
                                    toast.duration(),
                                ))
                                .with_max_fps(24.),
                                |d, t| d.w(gpui::relative(1. - t)),
                            ),
                    );
                stack = stack.child(card.with_animation(
                    ("toast-in", id),
                    ui::motion::PANEL.animation(),
                    |d, t| d.opacity(t).top(ui::motion::slide(12., t)),
                ));
            }
            frame = frame.child(stack);
        }
        frame
    }
}
