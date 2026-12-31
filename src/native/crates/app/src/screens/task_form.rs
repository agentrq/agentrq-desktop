// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V027 · One draft for the parent form. Only its delivery target changes.
use super::*;
use chrono::{Local, TimeZone, Timelike};
use ui::forms::{Schedule, ScheduleInput};
const CHOICE: [(&str, &str); 4] = [
    ("Agent", "chosenAgent"),
    ("Model", "chosenModel"),
    ("Effort", "chosenEffort"),
    ("Mode", "chosenMode"),
];

fn cron(value: Schedule) -> Result<String, &'static str> {
    let now = Local::now();
    let (stamp, days) = match value {
        Schedule::None => return Ok(String::new()),
        Schedule::Once(dt) => {
            let utc = Local
                .from_local_datetime(&dt)
                .single()
                .ok_or("Choose an unambiguous local time.")?
                .to_utc();
            return Ok(utc.format("%-M %-H %-d %-m *").to_string());
        }
        Schedule::Daily(t) => (t, None),
        Schedule::Weekly { time, days } => (time, Some(days)),
    };
    let local = now.date_naive().and_time(stamp);
    let utc = Local
        .from_local_datetime(&local)
        .single()
        .ok_or("Choose an unambiguous local time.")?
        .to_utc();
    let delta = (utc.date_naive() - local.date()).num_days();
    let suffix = days.map_or("*".to_string(), |days| {
        (0..7)
            .filter(|&i| days[i])
            .map(|i| (i as i64 + delta).rem_euclid(7).to_string())
            .collect::<Vec<_>>()
            .join(",")
    });
    if suffix.is_empty() {
        return Err("Select a weekday.");
    }
    Ok(format!("{} {} * * {suffix}", utc.minute(), utc.hour()))
}
fn back_path(previous: Option<&str>, root: &str, scheduled: bool) -> String {
    if let Some(prev) = previous
        && (base(prev).ends_with("/board")
            || base(prev).ends_with("/kanban")
            || base(prev) == format!("/workspaces/{root}") && !scheduled)
    {
        return prev.into();
    }
    format!(
        "/workspaces/{root}{}",
        if scheduled { "?scheduled=true" } else { "" }
    )
}
fn attach(t: &mut Desktop, _: &mut Window, cx: &mut Cx) {
    let picker = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: None,
    });
    let path = base(&t.path).to_string();
    let session = t.work.session.clone();
    cx.spawn(async move |this, cx| {
        if let Ok(Ok(Some(paths))) = picker.await {
            let _ = this.update(cx, |t, cx| {
                if Rc::ptr_eq(&session, &t.work.session) {
                    t.work.files.entry(path).or_default().extend(paths);
                    cx.notify()
                }
            });
        }
    })
    .detach()
}
fn normalized(v: &Value, key: &str) -> Value {
    match key {
        "allowAllCommands" | "clearContext" => json!(v[key] == true),
        _ => json!(string(v, key)),
    }
}
fn changes(original: &Value, latest: &Value, mine: &Value) -> Result<Value, String> {
    let mut patch = json!({});
    for key in mine.as_object().unwrap().keys() {
        let old = normalized(original, key);
        let current = normalized(latest, key);
        if old == mine[key] {
            continue;
        }
        if old != current && mine[key] != current {
            return Err(key.clone());
        }
        patch[key] = mine[key].clone();
    }
    for (field, others) in [
        ("allowAllCommands", &["assignee", "cronSchedule"][..]),
        (
            "assignee",
            &["allowAllCommands", "chosenAgent", "clearContext"][..],
        ),
        ("cronSchedule", &["allowAllCommands"][..]),
    ] {
        if patch.get(field).is_some() {
            for k in others {
                if normalized(original, k) != normalized(latest, k) {
                    return Err(k.to_string());
                }
            }
        }
    }
    Ok(patch)
}
fn selected(t: &Desktop, root: &str) -> String {
    let id = t.work.or("target", query(&t.path, "fork"));
    if id == "new" || t.board.space(id).is_some_and(|s| s.parent == root) {
        id.into()
    } else {
        root.into()
    }
}
fn save(
    t: &mut Desktop,
    root: String,
    target: String,
    edit: String,
    mut body: Value,
    created: bool,
    cx: &mut Cx,
) {
    if target == "new" {
        let name = fork_name(t.board.space(&root).map_or("", |w| &w.name), &t.board);
        t.save(
            call!(
                r::post_workspaces_id_forks(&root, &Default::default()).json(&json!({"name":name}))
            ),
            move |t, data, cx| {
                let id = if t.demo {
                    "new-fork".into()
                } else {
                    string(&data["workspace"], "id").to_string()
                };
                if id.is_empty() {
                    t.work.error = "The server did not return a fork.".into();
                    return;
                }
                if t.board.space(&id).is_none() {
                    t.board.spaces.push(Space {
                        id: id.clone(),
                        parent: root.clone(),
                        name,
                        ..Default::default()
                    })
                }
                t.work.set("target", &id);
                save(t, root, id, edit, body, true, cx)
            },
            cx,
        );
        return;
    }
    let form = base(&t.path);
    let files = t.work.files.get(form).cloned().unwrap_or_default();
    let original = t.work.originals.get(form).cloned().unwrap_or_default();
    let scheduled = !string(&body["task"], "cronSchedule").is_empty();
    let return_to = if created && body["task"]["assignee"] == "agent" {
        format!("/workspaces/{target}")
    } else {
        back_path(t.history.previous(), &root, scheduled)
    };
    let title = string(&body["task"], "title").to_owned();
    let owner = target.clone();
    let editing = !edit.is_empty();
    t.save(
        move |api| async move {
            if editing {
                let latest = r::get_workspaces_id_tasks_task_id(&target, &edit)
                    .send(&api)
                    .await?;
                let latest = json!(latest);
                let patch = match changes(&original, &latest["task"], &body["task"]) {
                    Ok(patch) => patch,
                    Err(key) => return Ok(json!({"conflict":key,"current":latest["task"]})),
                };
                if latest["updatesKeepOmitted"] == true {
                    body = json!({"keepOmitted":true,"task":patch})
                } else {
                    for (k, v) in latest["task"].as_object().into_iter().flatten() {
                        if body["task"].get(k).is_some() && patch.get(k).is_none() {
                            body["task"][k] = v.clone()
                        }
                    }
                }
                return Ok(json!(
                    r::put_workspaces_id_tasks_task_id_scheduled(
                        &target,
                        &edit,
                        &Default::default()
                    )
                    .json(&body)
                    .send(&api)
                    .await?
                ));
            }
            body["task"]["attachments"] = json!(crate::worker::uploads(files)?);
            Ok(json!(
                r::post_workspaces_id_tasks(&target, &Default::default())
                    .json(&body)
                    .send(&api)
                    .await?
            ))
        },
        move |t, result, _| {
            if let Some(key) = result["conflict"].as_str() {
                t.work.set("conflict", key);
                t.work.set("latest", result["current"].to_string());
                return;
            }
            if t.demo && !editing {
                t.board.tasks.push(Task {
                    key: Key {
                        space: owner,
                        id: format!("task{}", t.board.tasks.len()),
                    },
                    title,
                    status: if scheduled { "cron" } else { "notstarted" }.into(),
                    ..Default::default()
                })
            }
            t.work.clear();
            t.visit(return_to)
        },
        cx,
    )
}
fn submit(t: &mut Desktop, cx: &mut Cx) {
    let id = segment(&t.path, "workspaces");
    let edit = segment(&t.path, "tasks");
    let editing = edit != "new";
    let title = t.work.value("Task Title", cx).trim().to_owned();
    let body = t.work.value("Instructions", cx);
    if body.trim().is_empty() || editing && title.is_empty() {
        t.work.error = "Enter instructions and a title for an edited task.".into();
        return;
    }
    let form = base(&t.path);
    let data = t.work.originals.get(form).cloned().unwrap_or_default();
    let root = t
        .board
        .space(&id)
        .filter(|w| !w.parent.is_empty())
        .map_or(&id, |w| &w.parent)
        .to_owned();
    let target = if editing { id } else { selected(t, &root) };
    let assignee = t
        .work
        .or("assignee", data["assignee"].as_str().unwrap_or("agent"));
    let agent = assignee == "agent";
    let schedule = match t.work.get("schedule-mode") {
        "picker" => match t
            .work
            .schedules
            .get(form)
            .and_then(|e| e.read(cx).value(cx).ok())
            .and_then(|s| cron(s).ok())
        {
            Some(s) => s,
            None => {
                t.work.error = "Check the date, time and selected weekdays.".into();
                return;
            }
        },
        "custom" => t.work.value("Cron (UTC)", cx),
        "none" => String::new(),
        _ => string(&data, "cronSchedule").to_owned(),
    };
    if !schedule.is_empty() && schedule.split_whitespace().count() != 5 {
        t.work.error = "Enter a five-field cron schedule.".into();
        return;
    }
    let mut task = json!({"title":title,"body":body,"assignee":assignee,"cronSchedule":schedule,
        "allowAllCommands":agent&&t.work.enabled("YOLO",data["allowAllCommands"]==true),
        "clearContext":agent&&target!="new"&&t.work.enabled("Clear context",data["clearContext"]==true)});
    for (name, k) in CHOICE {
        let v = if !agent {
            String::new()
        } else if t.work.fields.contains_key(&t.work.key(name)) {
            t.work.value(name, cx)
        } else {
            string(&data, k).into()
        };
        if editing || !v.is_empty() {
            task[k] = json!(v)
        }
    }
    let mut payload = json!({});
    if !editing {
        task["status"] = json!(if schedule.is_empty() {
            "notstarted"
        } else {
            "cron"
        });
        task["createdBy"] = json!("human");
        if let Some((kind, id)) = t.work.get("trigger").split_once(':') {
            task[kind] = json!(id)
        }
        if schedule.is_empty()
            || schedule
                .split_whitespace()
                .nth(3)
                .is_some_and(|m| m.parse::<u8>().is_ok())
        {
            let ids: Vec<_> = t.work.get("blockers").split_whitespace().collect();
            if !ids.is_empty() {
                payload["blockerTaskIds"] = json!(ids)
            }
        }
    }
    payload["task"] = task;
    save(
        t,
        root,
        target,
        if editing { edit } else { String::new() },
        payload,
        false,
        cx,
    );
}
async fn read(api: Api, ws: String, edit: String) -> ApiResult<Value> {
    let workspace = r::get_workspaces_id(&ws).send(&api).await?.workspace;
    let task = if edit != "new" {
        r::get_workspaces_id_tasks_task_id(&ws, &edit)
            .send(&api)
            .await?
            .task
    } else {
        None
    };
    let (presets, account, events, flows) = tokio::join!(
        r::get_workspaces_id_presets(&ws).send(&api),
        r::get_account_presets().send(&api),
        r::get_events().send(&api),
        r::get_workflows().send(&api)
    );
    Ok(
        json!({"workspace":workspace,"task":task,"presets":presets.ok().and_then(|x|x.presets),"account":account.ok().and_then(|x|x.presets),"events":events.ok().and_then(|x|x.events),"workflows":flows.ok().and_then(|x|x.workflows)}),
    )
}
fn options(
    t: &mut Desktop,
    root: &str,
    target: &str,
    data: &Value,
    original: &Value,
    p: Palette,
    cx: &mut Cx,
) -> Div {
    let mut panel = column().p(px(16.)).gap(px(10.));
    let mut row = actions();
    match t.work.get("option") {
        "Fork" => {
            for w in t
                .board
                .spaces
                .iter()
                .filter(|w| w.id == root || w.parent == root)
            {
                row = row.child(choice(t, "target", &w.name, &w.id, target, p, cx));
            }
            row = row.child(choice(t, "target", "New fork", "new", target, p, cx))
        }
        "Schedule" => {
            let key = base(&t.path).to_string();
            let picker = t
                .work
                .schedules
                .entry(key)
                .or_insert_with(|| {
                    cx.new(|cx| {
                        ScheduleInput::new(Schedule::None, Local::now().date_naive(), p, cx)
                    })
                })
                .clone();
            for (v, name) in [
                ("none", "None"),
                ("picker", "Date and time"),
                ("custom", "Cron"),
            ] {
                row = row.child(choice(t, "schedule-mode", name, v, "", p, cx))
            }
            for (label, s) in [
                ("15 min", "*/15 * * * *"),
                ("30 min", "*/30 * * * *"),
                ("Hourly", "0 * * * *"),
                ("2 hours", "0 */2 * * *"),
                ("12 hours", "0 */12 * * *"),
                ("Monthly", "0 9 1 * *"),
            ] {
                row = row.child(chip(label, false, p, cx, move |t, _, cx| {
                    t.work.set("schedule-mode", "custom");
                    t.field("Cron (UTC)", s, 1, p, cx);
                    t.work.replace("Cron (UTC)", s, cx)
                }))
            }
            panel = panel.child(row);
            return match t.work.get("schedule-mode") {
                "picker" => panel.child(picker),
                "custom" => panel.child(field_row(
                    t,
                    "Cron (UTC)",
                    string(original, "cronSchedule"),
                    1,
                    p,
                    cx,
                )),
                _ => panel.child(hint(string(original, "cronSchedule").to_owned(), p)),
            };
        }
        "Wait for" => {
            let current = t.work.get("blockers");
            for task in &t.board.tasks {
                if matches!(task.status.as_str(), "completed" | "rejected" | "cron") {
                    continue;
                }
                let id = task.key.id.clone();
                let checked = current.split_whitespace().any(|k| k == id);
                row = row.child(chip(
                    task.title.chars().take(45).collect::<String>(),
                    checked,
                    p,
                    cx,
                    move |t, _, _| {
                        let mut ids = t
                            .work
                            .get("blockers")
                            .split_whitespace()
                            .filter(|v| *v != id)
                            .collect::<Vec<_>>();
                        if !checked {
                            ids.push(&id)
                        }
                        t.work.set("blockers", ids.join(" "))
                    },
                ))
            }
            panel = panel.child(hint("Wait until these tasks finish.", p))
        }
        "On completion" => {
            row = row.child(choice(t, "trigger", "None", "none", "none", p, cx));
            for (list_key, key) in [("events", "eventId"), ("workflows", "workflowId")] {
                for v in list(data, list_key) {
                    row = row.child(choice(
                        t,
                        "trigger",
                        string(v, "name"),
                        format!("{key}:{}", string(v, "id")),
                        "",
                        p,
                        cx,
                    ))
                }
            }
        }
        "Presets" => {
            for preset in list(data, "presets").iter().chain(list(data, "account")) {
                let body = string(preset, "body").to_string();
                row = row.child(chip(
                    string(preset, "name"),
                    false,
                    p,
                    cx,
                    move |t, _, cx| {
                        let before = t.work.value("Instructions", cx);
                        t.work
                            .replace("Instructions", &format!("{before}{body}"), cx);
                    },
                ))
            }
            row = row.child(link(
                "Manage presets",
                format!("/workspaces/{root}/settings?tab=presets"),
                p,
                cx,
            ))
        }
        "Default" => {
            for (name, k) in CHOICE {
                panel = panel.child(field_row(t, name, string(original, k), 1, p, cx))
            }
            row = row.child(toggle(
                t,
                "Clear context",
                original["clearContext"] == true,
                p,
                cx,
            ))
        }
        _ => return div(),
    }
    panel.child(row)
}
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    let ws = segment(&t.path, "workspaces");
    let edit = segment(&t.path, "tasks");
    let editing = edit != "new";
    let home = t
        .board
        .space(&ws)
        .filter(|s| !s.parent.is_empty())
        .map_or(&ws, |w| &w.parent)
        .clone();
    if !editing && home != ws {
        t.path = new_task(&ws, &home);
        t.work.route = t.path.clone();
    }
    let requested = query(&t.path, "fork").to_owned();
    if t.work.get("last-link") != requested {
        t.work.set("target", &requested);
        t.work.set("last-link", requested)
    }
    let target = if editing {
        ws.clone()
    } else {
        selected(t, &home)
    };
    let load_ws = ws.clone();
    let demo = json!({"task":if editing{json!({"title":"Compare nightly observations","body":"Check the northern field.","cronSchedule":"0 9 * * *","assignee":"agent"})}else{Value::Null},"presets":[{"name":"Review","body":"Check the observations."}],"events":[{"id":"e0","name":"Published"}]});
    let Some(data) = t.load(demo, move |api| read(api, load_ws, edit), cx) else {
        return t.pending(p);
    };
    let form = base(&t.path).to_owned();
    let original=t.work.originals.entry(form.clone()).or_insert_with(||if editing{data["task"].clone()}else{json!({"allowAllCommands":data["workspace"]["allowAllCommands"],"clearContext":data["workspace"]["clearContextDefault"]})}).clone();
    let name = t
        .board
        .space(&home)
        .map_or_else(|| home.clone(), |w| w.name.clone());
    let back = back_path(t.history.previous(), &home, false);
    let title = t.field("Task Title", string(&original, "title"), 1, p, cx);
    let body = t.field(
        "Instructions",
        string(&original, "body"),
        if t.work.enabled("expanded", false) {
            18
        } else {
            6
        },
        p,
        cx,
    );
    let assigned = original["assignee"].as_str().unwrap_or("agent");
    let mut toolbar = actions();
    if !editing {
        toolbar = toolbar.child(chip("Attach", false, p, cx, attach))
    }
    for (name, value) in [("AGENT", "agent"), ("HUMAN", "human")] {
        toolbar = toolbar.child(choice(t, "assignee", name, value, assigned, p, cx))
    }
    for opt in [
        "Fork",
        "YOLO",
        "Schedule",
        "Wait for",
        "On completion",
        "Presets",
        "Default",
    ] {
        if editing && matches!(opt, "Fork" | "Wait for" | "On completion") {
            continue;
        }
        if opt == "YOLO" {
            if t.work.or("assignee", assigned) == "agent" {
                toolbar = toolbar.child(toggle(t, opt, original["allowAllCommands"] == true, p, cx))
            }
            continue;
        }
        let on = t.work.get("option") == opt;
        let label = if opt == "Fork" && target != home {
            if target == "new" {
                "New fork"
            } else {
                t.board.space(&target).map_or("Fork", |w| &w.name)
            }
        } else {
            opt
        };
        toolbar = toolbar.child(chip(label, on, p, cx, move |t, _, _| {
            t.work.set("option", if on { "" } else { opt })
        }))
    }
    toolbar = toolbar.child(fill()).child(
        chip(
            if editing { "Save" } else { "↑" },
            true,
            p,
            cx,
            |t, _, cx| submit(t, cx),
        )
        .h(px(36.))
        .rounded_full(),
    );
    let mut files = actions();
    for (i, file) in t.work.files.get(&form).into_iter().flatten().enumerate() {
        files = files.child(chip(
            format!(
                "{} ×",
                file.file_name().unwrap_or_default().to_string_lossy()
            ),
            false,
            p,
            cx,
            move |t, _, _| {
                if let Some(files) = t.work.files.get_mut(base(&t.path))
                    && i < files.len()
                {
                    files.remove(i);
                }
            },
        ))
    }
    let mut box_ = card(p)
        .border_color(rgb(p.ink))
        .p(px(8.))
        .gap(px(6.))
        .child(
            row()
                .child(workspace_form::placeholder(
                    title,
                    if editing {
                        "Task Title"
                    } else {
                        "Task Title (optional)"
                    },
                    p,
                    cx,
                ))
                .child(chip("Expand", false, p, cx, move |t, _, cx| {
                    let key = t.work.key("Instructions");
                    let before = t.work.value("Instructions", cx);
                    let expanded = !t.work.enabled("expanded", false);
                    t.work.set("expanded", expanded.to_string());
                    t.work.fields.remove(&key);
                    t.field(
                        "Instructions",
                        &before,
                        if expanded { 18 } else { 6 },
                        p,
                        cx,
                    );
                })),
        )
        .child(row().child(workspace_form::placeholder(
            body,
            "Provide detailed context or instructions...",
            p,
            cx,
        )))
        .child(files)
        .child(toolbar)
        .child(options(t, &home, &target, &data, &original, p, cx));
    if !t.work.get("conflict").is_empty() {
        let current: Value = serde_json::from_str(t.work.get("latest")).unwrap_or_default();
        let key = t.work.get("conflict");
        box_ = box_
            .child(caption(
                format!("{key} changed elsewhere. Saved value: {}", current[key]),
                p,
            ))
            .child(
                actions()
                    .child(chip("Use saved", false, p, cx, |t, _, _| {
                        t.work.clear();
                        t.work.refresh()
                    }))
                    .child(chip("Keep mine", false, p, cx, move |t, _, _| {
                        t.work
                            .originals
                            .insert(base(&t.path).to_string(), current.clone());
                        t.work.set("conflict", "")
                    })),
            );
    }
    let cancel = back.clone();
    column()
        .flex_1()
        .min_h_0()
        .pt(px(8.))
        .on_key_down(cx.listener(move |t, e: &KeyDownEvent, _, cx| {
            let k = &e.keystroke;
            if k.key == "enter" && (k.modifiers.control || k.modifiers.platform) {
                submit(t, cx);
                cx.stop_propagation();
                cx.notify()
            } else if k.key == "escape" {
                t.visit(cancel.clone());
                cx.stop_propagation();
                cx.notify()
            }
        }))
        .child(workspace_form::header(
            &name,
            if editing { "Edit Task" } else { "New Task" },
            back.clone(),
            p,
            cx,
        ))
        .child(
            scroll("task-form")
                .items_center()
                .pt(px(if small { 24. } else { 64. }))
                .px(px(16.))
                .child(
                    column()
                        .flex_shrink_0()
                        .w_full()
                        .max_w(px(1024.))
                        .child(
                            text(
                                if editing {
                                    "Edit Task"
                                } else {
                                    "What do you want to achieve?"
                                },
                                if small { 20. } else { 30. },
                                36.,
                                p.button,
                            )
                            .font_weight(FontWeight::BLACK)
                            .text_center()
                            .mb(px(32.)),
                        )
                        .child(box_)
                        .child(
                            row()
                                .justify_end()
                                .mt(px(16.))
                                .child(link("CANCEL", back, p, cx).border_0()),
                        ),
                ),
        )
}
#[test]
fn draft_and_conflict() {
    let mut pages = Pages {
        route: "/workspaces/w/tasks/new?fork=a".into(),
        ..Default::default()
    };
    pages.set("target", "f");
    pages.route = "/workspaces/w/tasks/new?fork=b".into();
    assert_eq!(pages.get("target"), "f");
    pages.route = "/workspaces/z/tasks/new".into();
    assert_eq!(pages.get("target"), "");
    let orig = json!({"title":"old","body":"text"});
    let latest = json!({"title":"old","body":"other"});
    let mine = json!({"title":"new","body":"text"});
    assert_eq!(
        changes(&orig, &latest, &mine).unwrap(),
        json!({"title":"new"})
    );
    assert_eq!(
        changes(&orig, &json!({"title":"their"}), &mine).unwrap_err(),
        "title"
    );
    assert_eq!(
        back_path(Some("/kanban?member=x"), "w", true),
        "/kanban?member=x"
    );
    assert_eq!(back_path(None, "w", true), "/workspaces/w?scheduled=true");
    assert_eq!(cron(Schedule::None).unwrap(), "");
    assert!(
        cron(Schedule::Daily(chrono::NaiveTime::MIN))
            .unwrap()
            .ends_with("* * *")
    );
}

#[tokio::test]
#[ignore = "creates disposable records on an isolated pinned backend"]
async fn pinned_workspace_flow() -> ApiResult<()> {
    let api = Api::new(&std::env::var("CLIENT_TEST_SERVER").unwrap())?;
    r::post_auth_root_login(&r::PostAuthRootLoginBody {
        root_token: Some(std::env::var("CLIENT_TEST_TOKEN").unwrap()),
        ..Default::default()
    })
    .send(&api)
    .await?;
    let name = format!("workspace-{}", chrono::Utc::now().timestamp_millis());
    let id = r::post_workspaces(&Default::default())
        .json(&json!({"workspace":{"name":name,"description":"Review observations"}}))
        .send(&api)
        .await?
        .workspace
        .unwrap()
        .id
        .unwrap();
    let setup = read(api.clone(), id.clone(), "new".into()).await?;
    assert_eq!(setup["workspace"]["name"], name);
    // Workspace creation and fork creation share the server rate limit.
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    let fork = r::post_workspaces_id_forks(&id, &Default::default())
        .json(&json!({"name":format!("{name}-fork001")}))
        .send(&api)
        .await?
        .workspace
        .unwrap()
        .id
        .unwrap();
    let mut task = json!({"title":"Review","body":"Check observations","createdBy":"human","assignee":"agent","status":"cron","cronSchedule":"0 9 * * *","allowAllCommands":false,"clearContext":false});
    let key = r::post_workspaces_id_tasks(&fork, &Default::default())
        .json(&json!({"task":task}))
        .send(&api)
        .await?
        .task
        .unwrap()
        .id
        .unwrap();
    let edit = read(api.clone(), fork.clone(), key.clone()).await?;
    assert_eq!(edit["task"]["title"], "Review");
    task["title"] = json!("Updated");
    r::put_workspaces_id_tasks_task_id_scheduled(&fork, &key, &Default::default())
        .json(&json!({"task":task}))
        .send(&api)
        .await?;
    assert_eq!(
        read(api.clone(), fork.clone(), key.clone()).await?["task"]["title"],
        "Updated"
    );
    r::get_workspaces_id_memories(&id).send(&api).await?;
    r::get_workspaces_id_skills(&id).send(&api).await?;
    r::get_account_paused_tasks().send(&api).await?;
    r::get_account_paused_work().send(&api).await?;
    r::get_workspaces_id_stats(&id)
        .query("range", "7d")
        .send(&api)
        .await?;
    r::get_stats().query("range", "7d").send(&api).await?;
    r::delete_workspaces_id_tasks_task_id(&fork, &key).send(&api).await?;
    r::post_workspaces_id_merge(&fork, &Default::default())
        .json(&json!({"deleteFolder":false}))
        .send(&api)
        .await?;
    r::delete_workspaces_id(&id).send(&api).await?;
    Ok(())
}
