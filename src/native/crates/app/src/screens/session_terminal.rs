// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V024 · Bind the session to this profile and keep its socket through prompts.
use super::*;
use terminal::{Status, Terminal};
pub(super) fn demo(_: &str) -> Value {
    json!({"session":machine_detail::demo("")["sessions"][0]})
}
pub(super) async fn load(api: Api, key: &str) -> Result<Value> {
    match get_sessions_id(key).send(&api).await {
        Ok(reply) => {
            let mut data = json!(reply);
            let key = s(&data["session"]["machineId"]);
            if !key.is_empty()
                && let Ok(m) = get_machines_id(key).send(&api).await
            {
                data["machine"] = json!(m.machine)
            }
            Ok(data)
        }
        Err(client::api::Error::Http(404, _)) => Ok(json!({"session":null})),
        Err(e) => Err(e),
    }
}
// The daemon can remove a failed session immediately. Only the stream
// carries the failure reason, and only the read carries workspace names.
pub(super) fn apply_end(data: &mut Value, key: &str, change: &Value) -> bool {
    if key.is_empty()
        || change["id"] != key
        || !matches!(
            s(&change["status"]),
            "failed" | "killed" | "exited" | "ended"
        )
    {
        return false;
    }
    for field in ["id", "machineId", "status", "error", "exitCode", "kind"] {
        if !change[field].is_null() && change[field] != "" {
            data["session"][field] = change[field].clone();
        }
    }
    true
}

pub(super) fn apply_read(data: &mut Value, mut reply: Value) {
    if reply["session"].is_null() && !data["session"].is_null() {
        if machine_detail::live(&data["session"]) {
            data["session"]["status"] = json!("ended");
        }
        return;
    }
    let previous = &data["session"];
    apply_end(&mut reply, &id(previous), previous);
    *data = reply;
}

fn reason(v: &Value) -> String {
    if v.is_null() {
        return "This session has ended and is no longer on the machine.".into();
    }
    match s(&v["status"]) {
        "failed" => match s(&v["error"]) {
            "" => "This agent failed to start.".into(),
            error => format!("This agent failed to start: {error}"),
        },
        "killed" => "This session was stopped.".into(),
        _ => match v["exitCode"].as_i64() {
            Some(code) if code != 0 => format!("This agent exited with code {code}."),
            _ => "This agent has exited.".into(),
        },
    }
}
#[std::prelude::v1::test]
fn terminal_explains_why_the_session_disappeared() {
    for (session, expected) in [
        (
            Value::Null,
            "This session has ended and is no longer on the machine.",
        ),
        (json!({"status":"failed"}), "This agent failed to start."),
        (
            json!({"status":"failed","error":"No command"}),
            "This agent failed to start: No command",
        ),
        (
            json!({"status":"killed","exitCode":1}),
            "This session was stopped.",
        ),
        (
            json!({"status":"exited","exitCode":2}),
            "This agent exited with code 2.",
        ),
        (
            json!({"status":"ended","exitCode":0}),
            "This agent has exited.",
        ),
    ] {
        assert_eq!(reason(&session), expected);
    }
}
fn crumb_label(name: &str) -> String {
    let label = format!("← {}", name.to_uppercase());
    if !name.is_ascii() {
        return label;
    }
    label
        .chars()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\u{200a}")
}

#[std::prelude::v1::test]
fn machine_crumb_keeps_complex_scripts_intact() {
    assert_eq!(crumb_label("ab"), "←\u{200a} \u{200a}A\u{200a}B");
    assert_eq!(crumb_label("測試"), "← 測試");
}
pub(super) fn render(o: &mut Ops, cx: &mut Cx) -> Div {
    let v = o.data["session"].clone();
    let p = o.p;
    let machine = if s(&v["machineId"]).is_empty() {
        "/machines".into()
    } else {
        format!("/machines/{}", s(&v["machineId"]))
    };
    let workspace = s(&v["workspaceId"]);
    let ws = format!("/workspaces/{workspace}");
    let label = s(&v["workspaceName"]);
    let title = if label.is_empty() {
        v["kind"].as_str().unwrap_or("Terminal")
    } else {
        label
    };
    let machine_label = v["machineName"]
        .as_str()
        .filter(|v| !v.is_empty())
        .unwrap_or("Machine");
    let mut crumb = line().child(
        o.link("", machine.clone(), cx)
            .aria_label(machine_label.to_owned())
            .tooltip(ui::tooltip::title(format!("Running on {machine_label}")))
            .px_0()
            .min_w_0()
            .flex_shrink(1.)
            .h(px(16.5))
            .justify_start()
            .child(
                // Keep the breadcrumb in one text run so GPUI can ellipsize it.
                text(crumb_label(machine_label), 11., 16.5, p.muted)
                    .font_weight(FontWeight::BLACK)
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            ),
    );
    if !workspace.is_empty() && label.is_empty() {
        crumb = crumb.child(o.link("WORKSPACE", ws.clone(), cx).h(px(16.5)))
    }
    let size = if o.narrow { 18. } else { 20. };
    let name = ui::rows::tracked(title, size, -0.025 * size, p.ink, FontWeight::BLACK)
        .debug_selector(|| "page-heading".into())
        .line_height(px(28.))
        .min_w_0()
        .truncate();
    let mut heading = line()
        .h(px(32.))
        .flex_1()
        .min_w_0()
        .child(crumb.max_w(gpui::relative(0.5)));
    if !workspace.is_empty() && !label.is_empty() {
        heading = heading.child(
            o.link("", ws.clone(), cx)
                .aria_label(title.to_owned())
                .tooltip(ui::tooltip::title(format!("Open {title}")))
                .min_w_0()
                .child(name)
                .h(px(28.))
                .px_0()
                .justify_start(),
        )
    } else {
        heading = heading.child(name)
    }
    let mut header = line()
        .h(px(32.))
        .flex_none()
        .when(o.narrow, |d| d.px(px(16.)))
        .child(heading);
    let ended = v.is_null()
        || matches!(s(&v["status"]), "exited" | "killed" | "failed" | "ended")
        || o.term
            .as_ref()
            .is_some_and(|t| t.read(cx).status() == Status::Ended);
    if !ended {
        let restarting = o.busy && o.panel == "Restart";
        if restarting {
            header = header.child(o.note("Restarting…"));
        }
        for label in ["Restart", "Stop"] {
            if label == "Restart" && !machine_detail::can_restart(&v) {
                continue;
            }
            let colors = (if label == "Stop" {
                ui::forms::Action::QuietDanger
            } else {
                ui::forms::Action::Secondary
            })
            .colors(p);
            header = header.child(
                o.action(label, "", cx, move |o, _| {
                    o.open(label, o.data["session"].clone())
                })
                .aria_label(format!("{label} this session"))
                .tooltip(ui::tooltip::title(if restarting && label == "Restart" {
                    "Restarting…".to_owned()
                } else {
                    format!("{label} this session")
                }))
                .px_0()
                .justify_center()
                .child(
                    div()
                        .size(px(20.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(machine_detail::session_icon(label, colors.ink)),
                )
                .size(px(38.))
                .rounded(px(4.))
                .border_1()
                .bg(rgb(colors.fill))
                .border_color(rgb(colors.edge)),
            )
        }
    }
    let mut page = col().flex_1().min_h_0().gap(px(12.)).child(header);
    if !workspace.is_empty() && !label.is_empty() {
        page = page.child(text(s(&v["kind"]).to_string(), 11., 16.5, p.quiet));
    }
    if matches!(o.panel.as_str(), "Restart" | "Stop") {
        machine_detail::confirm_session(o, cx);
    }
    if o.panel == "Sign in" {
        return page.child(machine_detail::ways(o, cx));
    }
    let error = s(&v["error"]);
    if (o.auth
        || error.contains("[auth] Authentication failed")
        || error.contains("[auth] The agent requires authentication"))
        && !s(&v["machineId"]).is_empty()
    {
        let update = machine_detail::version_at_least(s(&o.data["machine"]["version"]), [0, 27, 2])
            == Some(false);
        let name = if machine_label == "Machine" {
            "this machine"
        } else {
            machine_label
        };
        let notice = if update {
            wrap()
                .child(o.note(format!(
                    "Update agentrqd on {name} to sign this agent in from AgentRQ."
                )))
                .child(o.link("Update daemon", machine.clone(), cx))
        } else {
            wrap()
                .child(o.note(format!(
                    "This agent isn't signed in on {name}. Sign it in from AgentRQ."
                )))
                .when(!s(&v["agent"]).is_empty(), |d| {
                    d.child(o.action("auth", "Sign in", cx, |o, cx| {
                        o.item = o.data["session"].clone();
                        machine_detail::sign_in(o, cx)
                    }))
                })
        };
        page = page.child(notice)
    }
    if ended {
        // A terminal that saw the end is kept, or `prepare` would connect to
        // the dead session again while the page still reads "running".
        if o.term
            .as_ref()
            .is_some_and(|t| t.read(cx).status() != Status::Ended)
        {
            o.term = None;
        }
        let back = ui::forms::Action::Primary.render(
            "back-to-machine",
            "Back to the machine",
            p,
            false,
            cx.listener(move |o, _, _, cx| o.go(machine.clone(), cx)),
        );
        let mut actions = wrap().justify_center().mt(px(12.)).child(back);
        if !workspace.is_empty() {
            actions = actions.child(ui::forms::Action::Secondary.render(
                "open-workspace",
                "Open workspace",
                p,
                false,
                cx.listener(move |o, _, _, cx| o.go(ws.clone(), cx)),
            ));
        }
        let dark = p.stage == ui::theme::DARK.stage;
        return page.child(
            o.card()
                .flex_1()
                .min_h_0()
                .px(px(24.))
                .gap(px(4.))
                .bg(rgb(if dark { 0x18181b } else { 0xffffff }))
                .border_color(rgb(if dark { 0x27272a } else { 0xf3f4f6 }))
                .items_center()
                .justify_center()
                .text_center()
                .child(text(reason(&v), 14., 20., p.button).font_weight(FontWeight::BOLD))
                .child(text(
                    "Its terminal is gone with it — what an agent had on screen is not kept.",
                    11.,
                    16.5,
                    p.quiet,
                ))
                .child(actions),
        );
    }
    let dark = p.stage == ui::theme::DARK.stage;
    let term = o.term.as_ref().unwrap().clone();
    term.update(cx, |t, cx| t.set_dark(dark, cx));
    page.child(term)
}
pub(super) fn prepare(o: &mut Ops, w: &mut Window, cx: &mut Cx) {
    let v = &o.data["session"];
    if !v.is_null()
        && !matches!(s(&v["status"]), "exited" | "killed" | "failed" | "ended")
        && o.term.is_none()
    {
        let term = cx.new(|cx| {
            Terminal::session(o.id.clone(), o.p.stage == ui::theme::DARK.stage, o.demo, cx)
        });
        w.focus(&term.focus_handle(cx), cx);
        cx.observe(&term, |o, t, cx| {
            let auth = t.read(cx).needs_auth();
            if auth != o.auth || t.read(cx).status() == Status::Ended {
                o.auth = auth;
                cx.notify()
            }
        })
        .detach();
        o.term = Some(term)
    }
    if !o.panel.is_empty()
        && o.term
            .as_ref()
            .is_some_and(|t| t.focus_handle(cx).is_focused(w))
    {
        w.focus(&o.focus, cx)
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn end_events_and_reads_preserve_the_reason_and_return_links_in_either_order() {
        use serde_json::json;
        let running = json!({"session":{"id":"s","workspaceId":"w","machineId":"m","kind":"agent","status":"running"}});
        let failed = json!({"id":"s","status":"failed","error":"Missing key","kind":""});
        let gone = json!({"session":null});
        let mut data = gone.clone();
        assert!(!super::apply_end(&mut data, "other", &failed));
        assert!(!super::apply_end(&mut data, "s", &running["session"]));
        assert_eq!(data, gone);
        for event_first in [true, false] {
            let mut data = serde_json::Value::Null;
            if !event_first {
                super::apply_read(&mut data, running.clone());
            }
            assert!(super::apply_end(&mut data, "s", &failed));
            super::apply_read(&mut data, running.clone());
            super::apply_read(&mut data, gone.clone());
            assert_eq!(data["session"]["kind"], "agent");
            assert_eq!(data["session"]["workspaceId"], "w");
            assert_eq!(
                super::reason(&data["session"]),
                "This agent failed to start: Missing key"
            );
        }
        super::apply_read(&mut data, running);
        super::apply_read(&mut data, gone);
        assert_eq!(data["session"]["status"], "ended");
        assert!(super::apply_end(
            &mut data,
            "s",
            &json!({"id":"s","status":"killed"})
        ));
        assert_eq!(super::reason(&data["session"]), "This session was stopped.");
        assert_eq!(data["session"]["machineId"], "m");
    }

    #[test]
    fn explains_exit() {
        for (v, expected) in [
            (serde_json::json!(null), "no longer"),
            (serde_json::json!({"exitCode":3}), "code 3"),
            (serde_json::json!({"status":"killed"}), "stopped"),
            (
                serde_json::json!({"status":"failed","error":"no key"}),
                "no key",
            ),
        ] {
            assert!(super::reason(&v).contains(expected))
        }
    }
}
