// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V034 · Workspace settings. Preserve the base snapshot of each draft across tab switches.
use super::*;
#[path = "workspace_integrations.rs"]
mod integrations;
const TABS: &[(&str, &str, &str)] = &[
    (
        "general",
        "General",
        r#"<path d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z M15 12a3 3 0 11-6 0 3 3 0 016 0z"/>"#,
    ),
    (
        "automations",
        "Automations",
        r#"<path d="M13 10V3L4 14h7v7l9-11h-7z"/>"#,
    ),
    (
        "notifications",
        "Notifications",
        r#"<path d="M15 17h5l-1.405-1.405A2.032 2.032 0 0118 14.158V11a6.002 6.002 0 00-4-5.659V5a2 2 0 10-4 0v.341C7.67 6.165 6 8.388 6 11v3.159c0 .538-.214 1.055-.595 1.436L4 17h5m6 0v1a3 3 0 11-6 0v-1m6 0H9"/>"#,
    ),
    (
        "memories",
        "Memories",
        r#"<path d="M12 6.253v13m0-13C10.832 5.477 9.246 5 7.5 5S4.168 5.477 3 6.253v13C4.168 18.477 5.754 18 7.5 18s3.332.477 4.5 1.253m0-13C13.168 5.477 14.754 5 16.5 5c1.747 0 3.332.477 4.5 1.253v13C19.832 18.477 18.247 18 16.5 18c-1.746 0-3.332.477-4.5 1.253"/>"#,
    ),
    (
        "presets",
        "Presets",
        r#"<path d="M7 20l4-16m2 16l4-16M6 9h14M4 15h14"/>"#,
    ),
    (
        "skills",
        "Skills",
        r#"<path d="M12 11.5v9M12 11.5c-2-1.3-4.5-2-7.5-2V19c3 0 5.5.7 7.5 2M12 11.5c2-1.3 4.5-2 7.5-2V19c-3 0-5.5.7-7.5 2M15.5 1.5c.3 1.6 1.4 2.7 3 3-1.6.3-2.7 1.4-3 3-.3-1.6-1.4-2.7-3-3 1.6-.3 2.7-1.4 3-3zM8 3.5c.2.9.6 1.3 1.5 1.5-.9.2-1.3.6-1.5 1.5-.2-.9-.6-1.3-1.5-1.5.9-.2 1.3-.6 1.5-1.5z"/>"#,
    ),
    (
        "sharing",
        "Sharing",
        r#"<path d="M3 20v-2a4 4 0 018 0v2H3M13 20v-2a4 4 0 018 0v2h-8M8 10a3 3 0 110-6 3 3 0 010 6M16 10a3 3 0 110-6 3 3 0 010 6"/>"#,
    ),
    (
        "git",
        "Git Sync",
        r#"<path d="M6 3v12M18 9a3 3 0 100-6 3 3 0 000 6zM6 21a3 3 0 100-6 3 3 0 000 6zM18 9a9 9 0 01-9 9"/>"#,
    ),
    (
        "slack",
        "Slack",
        r#"<path d="M8 3v8M16 13v8M3 16h8M13 8h8M3 8h2M19 16h2M16 3v2M8 19v2"/>"#,
    ),
    (
        "input",
        "Input",
        r#"<path d="M8 12h.01M12 12h.01M16 12h.01M21 12c0 4.418-4.03 8-9 8a9.863 9.863 0 01-4.255-.949L3 20l1.395-3.72C3.512 15.042 3 13.574 3 12c0-4.418 4.03-8 9-8s9 3.582 9 8z"/>"#,
    ),
    (
        "storage",
        "Local Storage",
        r#"<path d="M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4"/>"#,
    ),
    (
        "addon-webhook-webhooks",
        "Webhooks",
        r#"<path d="M3 12h18M12 3l9 9-9 9"/>"#,
    ),
    (
        "danger",
        "Danger Zone",
        r#"<path d="M12 3L2 20h20zM12 9v4m0 3v1"/>"#,
    ),
];
pub(super) const EVENTS: [(&str, &str); 4] = [
    ("taskCreated", "Task Created"),
    ("taskStatusUpdated", "Status Update"),
    ("taskReceivedMessage", "New Message"),
    ("agentNeedsInput", "Agent Needs You"),
];

pub(super) fn patch(
    base: &Value,
    current: &Value,
    draft: &Value,
    sparse: bool,
) -> Result<Value, String> {
    let mut out = json!({});
    for key in [
        "name",
        "description",
        "icon",
        "workingDirectory",
        "notificationSettings",
        "autoAllowedTools",
        "allowAllCommands",
        "clearContextDefault",
        "selfLearningLoopNote",
        "inputSendDelaySeconds",
    ] {
        if let Some(value) = draft.get(key).filter(|v| **v != base[key]) {
            if current[key] != base[key] && current[key] != *value {
                return Err(key.to_owned());
            }
            out[key] = value.clone()
        } else if !sparse && let Some(value) = current.get(key) {
            out[key] = value.clone()
        }
    }
    Ok(out)
}
fn commit(t: &mut Desktop, id: String, base: Value, draft: Value, cx: &mut Cx) {
    t.save(
        move |api| async move {
            let latest = r::get_workspaces_id(&id).send(&api).await?;
            let current = json!(latest.workspace);
            match patch(
                &base,
                &current,
                &draft,
                latest.updates_keep_omitted == Some(true),
            ) {
                Err(k) => Ok(json!({"conflict":k,"current":current})),
                Ok(body) => {
                    if body != json!({}) {
                        r::patch_workspaces_id(&id, &Default::default())
                            .json(&json!({"workspace":body}))
                            .send(&api)
                            .await?;
                    }
                    Ok(Value::Null)
                }
            }
        },
        |t, data, cx| {
            if let Some(k) = data["conflict"].as_str() {
                t.work.set("conflict", k);
                t.work.set("changed", data["current"][k].to_string());
            } else {
                t.work.clear();
                saved(t, data, cx)
            }
        },
        cx,
    )
}
fn save_row(t: &Desktop, id: &str, base: Value, draft: Value, p: Palette, cx: &Cx) -> Div {
    let mut line = actions().justify_end();
    let key = t.work.get("conflict").to_owned();
    if !key.is_empty() {
        let msg = format!(
            "{} changed elsewhere. Saved value {} · Your value {}",
            key,
            t.work.get("changed"),
            draft[&key]
        );
        return column()
            .gap(px(10.))
            .child(hint(msg, p))
            .child(
                line.children([("Use saved", true), ("Keep mine", false)].map(
                    |(label, replace)| {
                        chip(label, !replace, p, cx, move |t, _, _| {
                            let saved =
                                serde_json::from_str(t.work.get("changed")).unwrap_or_default();
                            t.work.resolve(saved, replace);
                        })
                    },
                )),
            );
    }
    let id = id.to_owned();
    line = line.child(
        chip("SAVE CHANGES", true, p, cx, move |t, _, cx| {
            if draft
                .get("name")
                .is_some_and(|v| v.as_str().unwrap_or_default().trim().is_empty())
            {
                t.work.error = "Enter a workspace name.".into();
                return;
            }
            commit(t, id.clone(), base.clone(), draft.clone(), cx)
        })
        .h(px(36.))
        .px(px(28.)),
    );
    line
}
fn general(t: &mut Desktop, base: &Value, fork: bool, p: Palette, cx: &mut Cx) -> (Div, Value) {
    let stack = t.work.stack;
    let mut head = div()
        .flex()
        .gap(px(24.))
        .when(stack, |d| d.flex_col())
        .child(div().when(!stack, |d| d.w(px(162.))).child(field_row(
            t,
            "Workspace Name",
            string(base, "name"),
            1,
            p,
            cx,
        )));
    let directory = string(base, "workingDirectory");
    head = head.child(if fork {
        column()
            .child(caption("Working Directory", p))
            .child(hint(directory.to_owned(), p))
    } else {
        workspace_form::directory(t, directory, p, cx)
    });
    let mut content = column().gap(px(36.)).child(head);
    let name = t.work.value("Workspace Name", cx);
    let mut draft = json!({});
    if name != string(base, "name") {
        draft["name"] = json!(workspace_form::slug(&name));
    }
    for (key, label, field, lines, placeholder) in [
        (
            "description",
            "Mission Description",
            "Mission",
            7,
            "What are we building together?",
        ),
        (
            "selfLearningLoopNote",
            "Self-Learning Strategy",
            "Self-learning loop",
            5,
            "Extract successful workarounds and record them in skills.md files…",
        ),
    ] {
        let mut group = column().gap(px(8.)).child(caption(label, p));
        if fork && key != "description" {
            content = content.child(group.child(hint(string(base, key).to_owned(), p)));
            continue;
        }
        let input = t.field(field, string(base, key), lines, p, cx);
        if key == "description" {
            group = group.child(workspace_form::templates(t, string(base, key), p, cx))
        }
        group = group.child(workspace_form::placeholder(input, placeholder, p, cx));
        if key != "description" {
            group = group.child(hint(
                "Guidance for the agent to optimize its strategy over time.",
                p,
            ))
        }
        content = content.child(group);
        let value = t.work.value(field, cx);
        if value != string(base, key) {
            draft[key] = json!(value)
        }
    }
    if !fork && t.work.value("Working directory", cx) != directory {
        draft["workingDirectory"] = json!(t.work.value("Working directory", cx))
    }
    (content, draft)
}
fn settings(t: &mut Desktop, id: &str, tab: &str, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let base = t
        .work
        .originals
        .entry(t.work.scope())
        .or_insert_with(|| data["workspace"].clone())
        .clone();
    let fork = !string(&base, "forkOfId").is_empty();
    let mut body = column().gap(px(16.));
    let mut draft = json!({});
    let dev = &data["device"];
    if tab == "notifications" {
        let key = format!("alerts:{id}");
        let on = t.work.enabled("desktop", string(dev, &key) != "false");
        body = body.child(chip(
            if on {
                "✓ Desktop notifications"
            } else {
                "○ Desktop notifications"
            },
            on,
            p,
            cx,
            move |t, _, _| {
                t.work.set("desktop", (!on).to_string());
                t.dispatch(Command::Device(json!({(key.clone()):(!on).to_string()})))
            },
        ));
    }
    if tab == "input" {
        let key = format!("stt_lang_{id}");
        body = body
            .child(field_row(
                t,
                "Voice Input Language",
                string(dev, &key),
                1,
                p,
                cx,
            ))
            .child(chip("Save language", false, p, cx, move |t, _, cx| {
                t.dispatch(Command::Device(
                    json!({(key.clone()):t.work.value("Voice Input Language",cx)}),
                ))
            }));
    }
    if fork && tab != "general" {
        return body
            .child(hint("Inherited from the parent workspace.", p))
            .child(link(
                "Parent settings",
                format!(
                    "/workspaces/{}/settings?tab={tab}",
                    string(&base, "forkOfId")
                ),
                p,
                cx,
            ));
    }
    match tab {
        "automations" => {
            body = body.child(caption("Auto-allowed tools", p));
            let mut tools = vec![];
            for tool in list(&base, "autoAllowedTools") {
                let name = tool.as_str().unwrap_or_default();
                let k = format!("remove:{name}");
                if t.work.enabled(&k, false) {
                    continue;
                }
                tools.push(tool);
                body = body.child(chip(
                    format!("Remove {name}"),
                    false,
                    p,
                    cx,
                    move |t, _, _| t.work.set(&k, "true"),
                ))
            }
            if tools.is_empty() {
                body = body.child(hint("No tools auto-allowed.", p))
            }
            if tools.len() != list(&base, "autoAllowedTools").len() {
                draft["autoAllowedTools"] = json!(tools)
            }
            for (k, label) in [
                ("allowAllCommands", "Allow all commands"),
                ("clearContextDefault", "Clear context by default"),
            ] {
                body = body.child(toggle(t, label, base[k] == true, p, cx));
                if !t.work.get(label).is_empty() {
                    draft[k] = json!(t.work.enabled(label, false))
                }
            }
        }
        "notifications" => {
            body = body.child(link(
                "Setup Slack",
                format!("/workspaces/{id}/settings?tab=slack"),
                p,
                cx,
            ));
            let mut events = base["notificationSettings"].clone();
            if !events.is_object() {
                events = json!({})
            }
            for (k, label) in EVENTS {
                body = body.child(toggle(t, label, events[k] == true, p, cx));
                if !t.work.get(label).is_empty() {
                    events[k] = json!(t.work.enabled(label, false))
                }
            }
            let mut channels = list(&events, "channels").to_vec();
            let email = channels.contains(&json!("email"));
            body = body.child(toggle(t, "Email Delivery", email, p, cx));
            if t.work.enabled("Email Delivery", email) != email {
                if email {
                    channels.retain(|c| c != "email")
                } else {
                    channels.push(json!("email"))
                }
                events["channels"] = json!(channels)
            }
            draft["notificationSettings"] = events
        }
        "input" => {
            let delay = base["inputSendDelaySeconds"]
                .as_i64()
                .unwrap_or_default()
                .to_string();
            let mut options = actions();
            for n in [0, 3, 5, 10, 15, 30, 60] {
                options = options.child(choice(
                    t,
                    "delay",
                    if n == 0 {
                        "Immediate".into()
                    } else {
                        format!("{n}s")
                    },
                    n.to_string(),
                    &delay,
                    p,
                    cx,
                ))
            }
            body = body.child(caption("Message Send Delay", p)).child(options);
            if let Ok(n) = t.work.get("delay").parse::<i64>() {
                draft["inputSendDelaySeconds"] = json!(n)
            }
        }
        _ => (body, draft) = general(t, &base, fork, p, cx),
    }
    body.child(save_row(t, id, base, draft, p, cx))
}
fn storage(t: &mut Desktop, dev: &Value, p: Palette, cx: &mut Cx) -> Div {
    let on = string(dev, "cache") == "true";
    let days = string(dev, "retention");
    let mut line = actions();
    for n in [0, 7, 30, 90] {
        line = line.child(choice(
            t,
            "retention",
            if n == 0 {
                "Forever".into()
            } else {
                format!("{n} days")
            },
            n.to_string(),
            if days.is_empty() { "0" } else { days },
            p,
            cx,
        ))
    }
    let mut body = column()
        .gap(px(12.))
        .child(heading("Local Storage", true, p))
        .child(toggle(t, "Cache opened tasks", on, p, cx))
        .child(caption("Retention", p))
        .child(line);
    let days = t.work.or("retention", days).to_owned();
    body=body.child(chip("Save storage settings",true,p,cx,move|t,_,_|{
        t.dispatch(Command::Device(json!({"cache":t.work.enabled("Cache opened tasks",on).to_string(),"retention":days})));
        t.work.refresh()
    })).child(confirm(t,"clear","Clear local cache",p,cx,|t,cx|{
        t.dispatch(Command::Device(json!({"clear":true})));t.work.refresh();cx.notify()
    })).child(field_row(t,"Search cached tasks","",1,p,cx));
    let filter = t.work.value("Search cached tasks", cx).to_lowercase();
    let mut found = false;
    for task in list(dev, "tasks") {
        let title = string(task, "title");
        let text = string(task, "body");
        if !format!("{title} {text}").to_lowercase().contains(&filter) {
            continue;
        }
        found = true;
        body = body.child(
            column()
                .child(link(
                    title,
                    format!(
                        "/workspaces/{}/tasks/{}",
                        string(task, "workspaceId"),
                        string(task, "id")
                    ),
                    p,
                    cx,
                ))
                .child(hint(text.to_owned(), p)),
        )
    }
    if found {
        body
    } else {
        body.child(hint("No cached tasks found.", p))
    }
}
fn danger(t: &Desktop, id: &str, ws: &Value, p: Palette, cx: &Cx) -> Div {
    let archived = !string(ws, "archivedAt").is_empty();
    let parent = string(ws, "forkOfId").to_owned();
    let mut body = column().gap(px(20.)).child(heading("Danger Zone", true, p));
    let key = id.to_owned();
    if !parent.is_empty() {
        let delete = t.work.enabled("Delete fork folder", false);
        body = body
            .child(toggle(t, "Delete fork folder", false, p, cx))
            .child(confirm(t, "merge", "Merge fork", p, cx, move |t, cx| {
                let path = format!("/workspaces/{parent}");
                t.save(
                    call!(
                        r::post_workspaces_id_merge(&key, &Default::default())
                            .json(&json!({"deleteFolder":delete}))
                    ),
                    move |t, _, _| t.visit(path),
                    cx,
                )
            }))
    }
    let key = id.to_owned();
    body = body.child(confirm(
        t,
        "archive",
        if archived {
            "Unarchive workspace"
        } else {
            "Archive workspace"
        },
        p,
        cx,
        move |t, cx| {
            if archived {
                t.save(call!(r::post_workspaces_id_unarchive(&key)), saved, cx)
            } else {
                t.save(
                    call!(r::post_workspaces_id_archive(&key)),
                    |t, _, _| t.visit("/tasks".into()),
                    cx,
                )
            }
        },
    ));
    let key = id.to_owned();
    let skip = t.work.enabled("Skip uncopied files", false);
    body=body.child(hint("Resetting the workspace ID invalidates existing links. Skipping uncopied files may lose data.",p))
        .child(toggle(t,"Skip uncopied files",false,p,cx))
        .child(confirm(t,"reset","Reset workspace ID",p,cx,move|t,cx|{
            t.save(call!(r::post_workspaces_id_reset_id(&key,&Default::default()).json(&json!({"skipUncopiedFiles":skip}))),|t,data,_|{
                if let Some(id)=data["id"].as_str(){t.visit(format!("/workspaces/{id}/settings"))}
            },cx)
        }));
    let key = id.to_owned();
    body.child(hint(
        "Deleting this workspace permanently removes its tasks and messages.",
        p,
    ))
    .child(confirm(
        t,
        "delete",
        "Delete workspace",
        p,
        cx,
        move |t, cx| {
            t.save(
                call!(r::delete_workspaces_id(&key)),
                |t, _, _| t.visit("/tasks".into()),
                cx,
            )
        },
    ))
}
fn panel(t: &mut Desktop, id: &str, tab: &str, p: Palette, cx: &mut Cx) -> Div {
    if tab == "memories" {
        return memories::render(t, id, p, cx);
    }
    if tab == "skills" {
        return skills::workspace(t, id, p, cx);
    }
    let profile = t.profile.clone();
    let first = t.work.features.is_none();
    let key = id.to_owned();
    let name = tab.to_owned();
    let demo = json!({"workspace":{"id":id,"name":"Observatory","forkOfId":t.board.space(id).map(|s|s.parent.clone())},
        "extra":{"presets":[{"name":"summary","body":"Summarize the observation."}],"teams":[{"id":"t0","name":"Sky survey"}],"events":["task.created","task.updated"]},"device":{}});
    let Some(data) = t.load(
        demo,
        move |api| async move {
            let mut data = json!(r::get_workspaces_id(&key).send(&api).await?);
            if first {
                let git=r::get_github().send(&api).await.ok().and_then(|v|v.enabled)==Some(true)||r::get_gitlab().send(&api).await.ok().and_then(|v|v.enabled)==Some(true);
                if let Ok(user)=r::get_auth_user().send(&api).await{let addons=user.addons.unwrap_or_default();data["features"]=json!({"git":git,"sharing":addons.iter().any(|v|v=="teams"),"addon-webhook-webhooks":addons.iter().any(|v|v=="webhook")})}
            }
            data["extra"] = integrations::load(&api, &key, &name).await?;
            if matches!(name.as_str(), "storage" | "input" | "notifications") {
                let user = r::get_auth_user().send(&api).await?;
                let local = crate::screens::workspace_device::open(&profile, &api, &user)?;
                data["device"] = crate::screens::workspace_device::snapshot(&local);
            }
            Ok(data)
        },
        cx,
    ) else {
        return t.pending(p);
    };
    if let Some(features) = data.get("features") {
        t.work.features = Some(features.clone())
    }
    let extra = &data["extra"];
    match tab {
        "presets" => integrations::presets(t, id, extra, p, cx),
        "git" => integrations::git(t, id, extra, p, cx),
        "slack" => integrations::slack(t, id, &data["workspace"]["slack"], p, cx),
        "sharing" => integrations::sharing(t, id, extra, p, cx),
        "storage" => storage(t, &data["device"], p, cx),
        "danger" => danger(t, id, &data["workspace"], p, cx),
        _ => settings(t, id, tab, &data, p, cx),
    }
}
pub(super) fn header(t: &Desktop, id: &str, page: &str, p: Palette, small: bool, cx: &Cx) -> Div {
    let home = format!("/workspaces/{id}");
    let space = t.board.space(&id).cloned().unwrap_or_default();
    let path = home.clone();
    let title = row()
        .gap(px(12.))
        .min_w_0()
        .flex_1()
        .child(
            div()
                .size(px(if small { 8. } else { 10. }))
                .rounded_full()
                .bg(rgb(if space.connected { 0x00c950 } else { p.muted })),
        )
        .child(
            button("back", "Back to workspace", p, cx, move |t, _, _| {
                t.visit(path.clone())
            })
            .min_w_0()
            .child(
                heading(format!("{} / {page}", space.name.to_lowercase()), small, p)
                    .text_color(rgb(p.muted)),
            ),
        );
    let mut tools = row().gap(px(8.)).child(
        button("search", "Search tasks", p, cx, |t, _, _| {
            t.popup = Some(Popup::Find)
        })
        .when(small, |d| {
            d.size(px(32.))
                .justify_center()
                .border_1()
                .border_color(rgb(p.line))
                .bg(rgb(p.stage))
        })
        .when(!small, |d| d.child(hint("CTRL+K   Search tasks", p)))
        .when(small, |d| d.child(icon(SEARCH, 14., p.quiet))),
    );
    let mut views = bar(p);
    for (k, svg) in task_list::VIEWS {
        let path = if k == "kanban" {
            format!("{home}/board")
        } else {
            format!("{home}?filter={k}")
        };
        views = views.child(
            button(k, k, p, cx, move |t, _, _| t.visit(path.clone()))
                .w(px(30.))
                .h(px(28.))
                .justify_center()
                .child(icon(svg, 14., p.quiet)),
        )
    }
    let mut views = Some(views);
    if !small {
        tools = tools.child(views.take().unwrap())
    } else {
        tools = tools.child(
            button("filters", "Filters", p, cx, |t, _, _| {
                t.work
                    .set("filters", (!t.work.enabled("filters", false)).to_string())
            })
            .size(px(32.))
            .bg(rgb(p.stage))
            .justify_center()
            .border_1()
            .border_color(rgb(p.line))
            .child(icon(
                r#"<path d="M3 6h12M3 11h8M3 16h6m8-7v11m-4-7 4-4 4 4"/>"#,
                14.,
                p.quiet,
            )),
        )
    }
    let mut buttons = vec![
        (
            "Analytics",
            workspace_detail::STATS,
            format!("{home}/analytics"),
        ),
        ("Settings", TABS[0].2, format!("{home}/settings")),
    ];
    if page == "Analytics" {
        buttons.insert(
            1,
            (
                "Skills",
                workspace_detail::SKILLS,
                format!("{home}/settings?tab=skills"),
            ),
        )
    }
    for (label, svg, path) in buttons {
        tools = tools.child(
            button(label, label, p, cx, move |t, _, _| t.visit(path.clone()))
                .size(px(32.))
                .justify_center()
                .border_1()
                .border_color(rgb(p.line))
                .child(icon(svg, 14., p.quiet)),
        )
    }
    let to = new_task(&id, &space.parent);
    tools = tools.child(
        button(
            "new",
            "New task",
            Palette { line: p.ink, ..p },
            cx,
            move |t, _, _| t.visit(to.clone()),
        )
        .gap(px(8.))
        .h(px(32.))
        .px(px(12.))
        .bg(rgb(p.ink))
        .child(icon(PLUS, 16., p.stage))
        .when(!small, |d| {
            d.child(text("NEW TASK", 10., 14., p.stage).font_weight(FontWeight::BOLD))
        }),
    );
    let mut header = div()
        .flex()
        .gap(px(12.))
        .flex_shrink_0()
        .when(small, |d| d.flex_col())
        .when(!small, |d| d.items_center())
        .child(title)
        .child(tools);
    if small && t.work.enabled("filters", false) {
        header = header.children(views)
    }
    header
}
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    let id = segment(&t.path, "workspaces");
    let tab = if base(&t.path).contains("/settings/skills") {
        "skills"
    } else {
        query(&t.path, "tab")
    };
    let tab = TABS
        .iter()
        .find(|(k, _, _)| *k == tab)
        .map_or("general", |entry| entry.0);
    let home = format!("/workspaces/{id}");
    let header = header(t, &id, "Settings", p, small, cx);
    let mut nav = column()
        .gap(px(4.))
        .flex_shrink_0()
        .when(!small, |d| d.w(px(192.)));
    for &(k, label, svg) in TABS {
        if k != tab
            && (t.demo && matches!(k, "git" | "addon-webhook-webhooks")
                || t.work.features.as_ref().is_some_and(|f| f[k] == false))
        {
            continue;
        }
        if k == "danger" {
            nav = nav.child(div().my(px(16.)).h(px(1.)).bg(rgb(p.line)))
        }
        let to = format!("{home}/settings?tab={k}");
        let selected = tab == k;
        let color = if selected {
            p.stage
        } else if k == "danger" {
            0xff2028
        } else {
            p.quiet
        };
        nav = nav.child(
            button(
                k,
                label,
                if selected {
                    Palette { line: p.ink, ..p }
                } else {
                    p
                },
                cx,
                move |t, _, _| t.visit(to.clone()),
            )
            .h(px(36.))
            .px(px(16.))
            .gap(px(12.))
            .when(selected, |d| d.bg(rgb(p.ink)).shadow_sm())
            .child(icon(svg, 16., color))
            .child(text(label.to_uppercase(), 10., 15., color).font_weight(FontWeight::BOLD)),
        )
    }
    let panel = panel(t, &id, tab, p, cx);
    let content = card(p)
        .rounded(px(3.))
        .min_w_0()
        .when(!small, |d| d.flex_1())
        .p(px(if small { 16. } else { 32. }))
        .child(panel);
    let panels = div()
        .flex()
        .flex_shrink_0()
        .gap(px(32.))
        .when(small, |d| d.flex_col())
        .when(!small, |d| d.items_start())
        .child(nav)
        .child(content);
    column()
        .flex_1()
        .min_h_0()
        .p(px(if small { 24. } else { 16. }))
        .gap(px(32.))
        .child(header)
        .child(scroll(&t.path).pr(px(6.)).child(panels))
}

#[test]
fn concurrent_workspace_edits() {
    let base = json!({"name":"One","description":"A"});
    let latest = json!({"name":"Two","description":"A","mcpToken":"private"});
    let changes = json!({"name":"One","description":"B"});
    assert_eq!(
        patch(&base, &latest, &changes, true).unwrap(),
        json!({"description":"B"})
    );
    assert_eq!(
        patch(&base, &latest, &changes, false).unwrap(),
        json!({"name":"Two","description":"B"})
    );
    assert_eq!(
        patch(&base, &latest, &json!({"name":"Three"}), true).unwrap_err(),
        "name"
    );
    assert!(patch(&base, &latest, &json!({"name":"Two"}), true).is_ok());
}
