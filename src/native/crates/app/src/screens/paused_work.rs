// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V022 · Recover work left behind by a former account member.
use super::*;
fn start_body(kind: &str, id: &str) -> Value {
    match kind {
        "step" => json!({"stepIds":[id]}),
        "trigger" => json!({"triggerIds":[id]}),
        "all" => json!({"all":true}),
        _ => json!({"taskIds":[id]}),
    }
}
fn start(t: &mut Desktop, kind: &str, id: &str, cx: &mut Cx) {
    let body = start_body(kind, id);
    let tasks = body["taskIds"].is_array() || kind == "all";
    let events = !tasks || kind == "all";
    t.save(
        move |api| async move {
            let mut count = 0;
            if tasks {
                count += r::post_account_paused_tasks_start(&Default::default())
                    .json(&body)
                    .send(&api)
                    .await?
                    .started
                    .unwrap_or_default()
                    .len()
            }
            if events {
                count += r::post_account_paused_work_start(&Default::default())
                    .json(&body)
                    .send(&api)
                    .await?
                    .started
                    .unwrap_or_default()
                    .len()
            }
            Ok(json!(count))
        },
        |t, n, _| {
            t.toast = Some(if n == 0 {
                "Somebody started it already".into()
            } else {
                format!("Started {n} again")
            })
        },
        cx,
    );
}
fn destination(kind: &str, a: &Value) -> String {
    match kind {
        "step" => format!("/workflows/{}", string(a, "workflowId")),
        "trigger" => format!("/events/{}", string(a, "eventId")),
        "hooks" => format!("/events/hooks/{}", string(a, "id")),
        _ => format!(
            "/workspaces/{}/tasks/{}",
            string(a, "workspaceId"),
            string(a, "id")
        ),
    }
}
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    let demo = json!({"tasks":[{"id":"t0","title":"Compare nightly observations","workspaceId":"w0","cronSchedule":"0 9 * * *"}],"paused":[{"id":"a","kind":"trigger","title":"Review new observations","eventName":"Upload","eventId":"e0"}],"total":2});
    let Some(data) = t.load(
        demo,
        |api| async move {
            let tasks = r::get_account_paused_tasks().send(&api).await?;
            let work = r::get_account_paused_work().send(&api).await?;
            let mut data = serde_json::to_value(&work)?;
            data["tasks"] = json!(tasks.tasks);
            if !list(&data, "tasks").is_empty() {
                data["clock24"] = json!(scheduled_task_instances::clock_24(&api).await);
            }
            data["total"] = json!(tasks.total.unwrap_or_default() + work.total.unwrap_or_default());
            Ok(data)
        },
        cx,
    ) else {
        return t.pending(p);
    };
    let count = data["total"].as_u64().unwrap_or_default();
    let mut page=scroll("paused").px(px(if small{24.}else{16.})).pt(px(if small{24.}else{16.})).gap(px(24.)).child(div().flex().when(small,|d|d.flex_col()).gap(px(16.)).flex_shrink_0()
        .child(column().gap(px(2.)).mb(px(8.)).min_w_0().when(!small,|d|d.flex_1()).child(ui::typography::page_title("Paused work",small,false,p)).child(hint("What people who left had set up. What you start again is yours from then on.",p)))
        .when(count>1,|d|d.child(chip(format!("Start all {count}"),true,p,cx,|t,_,cx|start(t,"all","",cx)).h(px(38.)))));
    if count == 0 {
        page = page.child(
            card(p)
                .bg(rgba(0))
                .shadow_none()
                .border_dashed()
                .p(px(16.))
                .child(hint("Nothing is paused.", p)),
        )
    }
    for (group, title, help) in [
        ("tasks", "Schedules and tasks", ""),
        (
            "paused",
            "Event triggers and workflow steps",
            "Their events make nothing of these until you start them.",
        ),
        (
            "agentMade",
            "Made by an agent",
            "These run. No person is known for them: change or delete what should not go on.",
        ),
        (
            "hooks",
            "Hook addresses",
            "Whoever has an address can still call it.",
        ),
        (
            "slackChannels",
            "Slack channels",
            "Whoever is in a connected channel can still act in its workspace.",
        ),
    ] {
        if list(&data, group).is_empty() {
            continue;
        }
        let mut section = column()
            .gap(px(8.))
            .flex_shrink_0()
            .child(text(title, 14., 20., p.ink).font_weight(FontWeight::BOLD))
            .when(!help.is_empty(), |d| d.child(hint(help, p)));
        for a in list(&data, group) {
            let kind = a["kind"].as_str().unwrap_or(group).to_owned();
            let ws = string(a, "workspaceId");
            let id = a["id"].as_str().unwrap_or(ws).to_owned();
            let title = a["title"].as_str().unwrap_or(string(a, "name")).to_owned();
            let name = t.board.space(ws).map_or(ws, |w| &w.name);
            let detail = match kind.as_str() {
                "step" => format!(
                    "Step of {} on {}",
                    string(a, "workflowName"),
                    string(a, "eventName")
                ),
                "trigger" => format!("Trigger on {}", string(a, "eventName")),
                "hooks" => {
                    if a["enabled"] == false {
                        "Turned off".into()
                    } else {
                        String::new()
                    }
                }
                "slackChannels" => format!("Connected to {name}"),
                _ if a["cronSchedule"].is_string() => {
                    format!(
                        "Schedule, {}, in {name}",
                        scheduled_task_instances::description(
                            string(a, "cronSchedule"),
                            data["clock24"] == true
                        )
                    )
                }
                _ => format!("Task not begun in {name}"),
            };
            let path = destination(&kind, a);
            let mut info = column()
                .min_w_0()
                .when(!small, |d| d.flex_1())
                .gap(px(4.))
                .child(if group == "slackChannels" {
                    caption(format!("#{title}"), p)
                } else {
                    div().child(
                        button(path.clone(), title.clone(), p, cx, move |t, _, _| {
                            t.visit(path.clone())
                        })
                        .child(text(title, 13., 20., p.button).truncate()),
                    )
                })
                .child(hint(detail, p));
            if let Some(date) = a["pausedAt"].as_str() {
                let who = &a["changedBy"];
                info = info.child(hint(
                    format!(
                        "Last changed by {} · paused {date}",
                        who["name"].as_str().unwrap_or("a former member")
                    ),
                    p,
                ));
            }
            let mut line = card(p)
                .id(format!("{group}-{id}"))
                .gap(px(12.))
                .p(px(16.))
                .when(!small, |d| d.flex_row().items_center())
                .child(info);
            if group == "hooks" || group == "slackChannels" {
                let rotate = group == "hooks";
                let label = if rotate { "New secret" } else { "Disconnect" };
                if t.work.get("confirm") == id {
                    line = line
                        .child(chip("Cancel", false, p, cx, |t, _, _| {
                            t.work.set("confirm", "")
                        }))
                        .child(chip(
                            format!("Confirm {label}"),
                            true,
                            p,
                            cx,
                            move |t, _, cx| {
                                t.work.set("confirm", "");
                                if rotate {
                                    t.save(
                                        call!(r::post_hooks_registrations_id_rotate_token(&id)),
                                        |t, v, _| t.work.set("secret", string(&v, "urlWithToken")),
                                        cx,
                                    )
                                } else {
                                    t.save(
                                        call!(r::delete_workspaces_id_slack(&id)),
                                        |t, _, _| t.toast = Some("Disconnected".into()),
                                        cx,
                                    )
                                }
                            },
                        ))
                } else {
                    line = line.child(chip(label, false, p, cx, move |t, _, _| {
                        t.work.set("confirm", &id)
                    }))
                }
            } else if group != "agentMade" {
                line = line.child(
                    chip("Start again", false, p, cx, move |t, _, cx| {
                        start(t, &kind, &id, cx)
                    })
                    .h(px(38.)),
                )
            }
            section = section.child(line)
        }
        page = page.child(section);
    }
    if !t.work.get("secret").is_empty() {
        page = page.child(chip("Copy new hook address", true, p, cx, |t, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(t.work.get("secret").into()));
            t.work.set("secret", "");
        }))
    }
    column().flex_1().min_h_0().child(page.child(hint("A task that was to run once, at a time now past, runs at once when you start it. What waits in an archived workspace is listed here once you unarchive that.",p).mt(px(-12.))))
}
#[test]
fn recovery_routes() {
    for (k, f) in [
        ("step", "stepIds"),
        ("trigger", "triggerIds"),
        ("schedule", "taskIds"),
    ] {
        assert_eq!(start_body(k, "x")[f], json!(["x"]))
    }
    assert_eq!(start_body("all", ""), json!({"all":true}));
    assert_eq!(
        destination("step", &json!({"workflowId":"w"})),
        "/workflows/w"
    );
    assert_eq!(
        destination("tasks", &json!({"workspaceId":"w","id":"t"})),
        "/workspaces/w/tasks/t"
    )
}
