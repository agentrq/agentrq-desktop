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
fn people(a: &Value) -> String {
    fn named(person: &Value) -> &str {
        ["name", "email"]
            .into_iter()
            .map(|k| string(person, k))
            .find(|v| !v.is_empty())
            .unwrap_or("somebody whose account was deleted")
    }
    let made = &a["madeBy"];
    let changed = &a["changedBy"];
    if string(made, "id").is_empty() {
        return format!("Last changed by {}", named(changed));
    }
    let mut label = format!("Made by {}", named(made));
    if !string(changed, "id").is_empty() && changed["id"] != made["id"] {
        label.push_str(&format!(", last changed by {}", named(changed)));
    }
    label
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
fn away(error: &client::api::Error) -> bool {
    use client::api::Error;
    matches!(
        error,
        Error::Network(_)
            | Error::Timeout
            | Error::Maintenance(_)
            | Error::Http(429 | 501..=599, _)
    )
}

const SERVER_AWAY: &str = "The server is not available right now. Trying again…";
#[test]
fn only_retry_transient_reads() {
    use client::api::Error;
    assert!(away(&Error::Timeout));
    for code in [429, 502, 503] {
        assert!(away(&Error::Http(code, Value::Null)));
    }
    for code in [401, 404, 500] {
        assert!(!away(&Error::Http(code, Value::Null)));
    }
}
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    let demo = json!({"tasks":[{"id":"t0","title":"Compare nightly observations","workspaceId":"w0","cronSchedule":"0 9 * * *"}],"paused":[{"id":"a","kind":"trigger","title":"Review new observations","eventName":"Upload","eventId":"e0"}],"total":2});
    let Some(data) = t.load(
        demo,
        |api| async move {
            let (tasks, work) = match tokio::try_join!(
                r::get_account_paused_tasks().send(&api),
                r::get_account_paused_work().send(&api)
            ) {
                Ok(data) => data,
                Err(e) if away(&e) => return Ok(json!({"away":true})),
                Err(e) => return Err(e),
            };
            let mut data = serde_json::to_value(&work)?;
            data["tasks"] = json!(tasks.tasks);
            if !list(&data, "tasks").is_empty() {
                data["clock24"] = json!(scheduled_task_instances::clock_24(&api).await);
            }
            data["taskCount"] = json!(tasks.total);
            data["workCount"] = json!(work.total);
            data["total"] = json!(tasks.total.unwrap_or_default() + work.total.unwrap_or_default());
            Ok(data)
        },
        cx,
    ) else {
        return if t.work.loading {
            hint(
                if t.work.get("retry-delay").is_empty() {
                    "Loading paused work…"
                } else {
                    SERVER_AWAY
                },
                p,
            )
            .p(px(24.))
        } else {
            t.pending(p)
        };
    };
    if data["away"] == true {
        // Schedule once per read. Navigation invalidates the timer along with the result.
        if t.work.data.as_ref().is_some_and(|v| v["scheduled"] != true) {
            t.work.data.as_mut().unwrap()["scheduled"] = json!(true);
            let delay = t.work.get("retry-delay").parse::<u64>().unwrap_or(1);
            t.work.set("retry-delay", (delay * 2).min(30).to_string());
            let revision = t.work.revision;
            let session = t.work.session.clone();
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(delay))
                    .await;
                let _ = this.update(cx, |t, cx| {
                    if Rc::ptr_eq(&session, &t.work.session)
                        && revision == t.work.revision
                        && base(&t.path) == "/tasks/paused"
                    {
                        t.work.refresh();
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        return hint(SERVER_AWAY, p).p(px(24.));
    }
    if !t.work.get("retry-delay").is_empty() {
        t.work.set("retry-delay", "");
    }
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
        let total = data[if group == "tasks" {
            "taskCount"
        } else {
            "workCount"
        }]
        .as_u64()
        .unwrap_or_default();
        let shown = list(&data, group).len() as u64;
        let mut section = column()
            .gap(px(8.))
            .flex_shrink_0()
            .child(text(title, 14., 20., p.ink).font_weight(FontWeight::BOLD))
            .when(!help.is_empty(), |d| d.child(hint(help, p)));
        if shown < total && matches!(group, "paused" | "tasks") {
            section = section.child(hint(
                if group == "tasks" {
                    format!("The {shown} longest paused of {total}.")
                } else {
                    format!("{shown} of {total} are listed.")
                },
                p,
            ));
        }
        for a in list(&data, group) {
            let kind = a["kind"].as_str().unwrap_or(group).to_owned();
            let ws = string(a, "workspaceId");
            let id = a["id"].as_str().unwrap_or(ws).to_owned();
            let title = a["title"].as_str().unwrap_or(string(a, "name")).to_owned();
            let name = t.board.space(ws).map_or("a workspace", |w| &w.name);
            let mut detail = match kind.as_str() {
                "step" => format!(
                    "Step of {} on {}",
                    a["workflowName"]
                        .as_str()
                        .filter(|v| !v.is_empty())
                        .unwrap_or("a deleted workflow"),
                    a["eventName"]
                        .as_str()
                        .filter(|v| !v.is_empty())
                        .unwrap_or("a deleted event")
                ),
                "trigger" => format!(
                    "Trigger on {}",
                    a["eventName"]
                        .as_str()
                        .filter(|v| !v.is_empty())
                        .unwrap_or("a deleted event")
                ),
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
            if matches!(kind.as_str(), "step" | "trigger") && !ws.is_empty() {
                detail.push_str(&format!(", in {name}"));
            }
            if group == "agentMade" {
                detail.push_str(" · made by an agent");
            }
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
                        .child(text(title.clone(), 13., 20., p.button).truncate()),
                    )
                })
                .child(hint(detail, p));
            if let Some(date) = a["pausedAt"].as_str() {
                let full = chrono::DateTime::parse_from_rfc3339(date)
                    .map(|v| {
                        v.with_timezone(&chrono::Local)
                            .format("%b %-d, %Y, %H:%M:%S")
                            .to_string()
                    })
                    .unwrap_or_else(|_| date.to_owned());
                let relative = chrono::DateTime::parse_from_rfc3339(date)
                    .map(|v| {
                        let secs = (chrono::Utc::now() - v.to_utc()).num_seconds();
                        match secs {
                            ..60 => "just now".into(),
                            60..3600 => format!("{}m ago", secs / 60),
                            3600..86400 => format!("{}h ago", secs / 3600),
                            _ => format!("{}d ago", secs / 86400),
                        }
                    })
                    .unwrap_or_else(|_| date.to_owned());
                info = info.child(
                    hint(format!("{} · paused {relative}", people(a)), p)
                        .id(format!("paused-{group}-{id}"))
                        .tooltip(move |_, cx| {
                            cx.new(|_| ui::overlay::Tooltip(full.clone())).into()
                        }),
                );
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
                let confirm = format!("{group}-{id}");
                if t.work.get("confirm") == confirm {
                    let (question, message) = if rotate {
                        (
                            "Give the address a new secret?",
                            format!(
                                "The address of {title} stops working at once. Until the service has the new one, its requests are not saved."
                            ),
                        )
                    } else {
                        (
                            "Disconnect Slack?",
                            format!(
                                "#{title} stops reaching {name}. You can connect it again in the workspace's settings."
                            ),
                        )
                    };
                    line = line
                        .flex_col()
                        .items_start()
                        .child(caption(question, p))
                        .child(hint(message, p));
                    line = line
                        .child(chip("Cancel", false, p, cx, |t, _, _| {
                            t.work.set("confirm", "")
                        }))
                        .child(chip(label, true, p, cx, move |t, _, cx| {
                            t.work.set("confirm", "");
                            if rotate {
                                let hook = id.clone();
                                t.save(
                                    call!(r::post_hooks_registrations_id_rotate_token(&id)),
                                    move |t, v, _| {
                                        t.visit(format!("/events/hooks/{hook}"));
                                        t.new_hook_url = v["urlWithToken"]
                                            .as_str()
                                            .map(|url| (hook.clone(), url.to_owned()));
                                        t.toast = Some(
                                            "New secret made. The old address no longer works."
                                                .into(),
                                        );
                                    },
                                    cx,
                                )
                            } else {
                                t.save(
                                    call!(r::delete_workspaces_id_slack(&id)),
                                    |t, _, _| t.toast = Some("Disconnected".into()),
                                    cx,
                                )
                            }
                        }))
                } else {
                    line = line.child(chip(label, false, p, cx, move |t, _, _| {
                        t.work.set("confirm", &confirm)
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

#[test]
fn attribution_uses_change_only_for_different_people() {
    assert_eq!(
        people(&json!({"changedBy":{"email":"x"}})),
        "Last changed by x"
    );
    let mut row = json!({"madeBy":{"id":"1","name":"A"},"changedBy":{"id":"1"}});
    assert_eq!(people(&row), "Made by A");
    row["changedBy"]["id"] = json!("2");
    assert_eq!(
        people(&row),
        "Made by A, last changed by somebody whose account was deleted"
    );
}
