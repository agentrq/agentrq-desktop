// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V027 · One draft for the parent form. Only its delivery target changes.
use super::*;
use crate::shell::preferences::AccountClock;
use chrono::Datelike;
use chrono::{Local, TimeZone, Timelike};
use ui::forms::{
    Choice, ClockInput, Clocked, DateInput, Dated, Schedule, SegmentStyle, Select, SelectKind,
    segmented,
};
use ui::tooltip::{Hint, Side};
#[path = "task_form/schedule.rs"]
mod schedule;
use schedule::*;
#[path = "task_form/files.rs"]
mod files;
pub(super) use files::take_files;
use files::*;
#[path = "task_form/takers.rs"]
mod takers;
use takers::*;
#[path = "task_form/size.rs"]
mod size;
pub(super) use size::FormSize;
use size::*;
#[path = "task_form/options.rs"]
mod options;
use options::*;
#[path = "task_form/toolbar.rs"]
mod toolbar;
use toolbar::*;
#[path = "task_form/title.rs"]
mod local_title;
pub(super) use local_title::Generation;
pub(super) const CHOICE: [(&str, &str); 4] = [
    ("Agent", "chosenAgent"),
    ("Model", "chosenModel"),
    ("Effort", "chosenEffort"),
    ("Mode", "chosenMode"),
];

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
fn normalized(v: &Value, key: &str) -> Value {
    match key {
        "allowAllCommands" | "clearContext" => json!(v[key] == true),
        _ => json!(string(v, key)),
    }
}
fn changes(original: &Value, latest: &Value, mine: &Value) -> Result<Value, String> {
    let mut patch = json!({});
    for key in mine
        .as_object()
        .expect("a form's values are an object")
        .keys()
    {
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
fn save(t: &mut Desktop, root: String, target: String, edit: String, mut body: Value, cx: &mut Cx) {
    // The fork is made by the same request as its task, so leaving the form
    // while it runs cannot create the one and forget the other.
    let fork = (target == "new")
        .then(|| fork_name(t.board.space(&root).map_or("", |w| &w.name), &t.board));
    let forking = fork.clone();
    let parent = root.clone();
    let form = base(&t.path);
    let files = t.work.files.get(form).cloned().unwrap_or_default();
    let original = t.work.originals.get(form).cloned().unwrap_or_default();
    let scheduled = !string(&body["task"], "cronSchedule").is_empty();
    let to_fork = fork.is_some() && body["task"]["assignee"] == "agent";
    let back = back_path(t.history.previous(), &root, scheduled);
    let title = string(&body["task"], "title").to_owned();
    let to_new = fork.is_some();
    let owner = target.clone();
    let editing = !edit.is_empty();
    let inbox = t.connection.titles.clone();
    t.save(
        move |api| async move {
            if editing {
                let latest = r::get_workspaces_id_tasks_task_id(&target, &edit)
                    .send(&api)
                    .await?;
                let latest = json!(latest);
                let patch = match changes(&original, &latest["task"], &body["task"]) {
                    Ok(patch) => patch,
                    Err(key) => return Ok(json!({"conflict":key,"current":latest["task"],"mine":body["task"][&key]})),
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
            body["task"]["attachments"] = json!(crate::worker::encode_files(files)?);
            let mut target = target;
            if let Some(name) = forking {
                let made = r::post_workspaces_id_forks(&parent, &Default::default())
                    .json(&json!({"name":name}))
                    .send(&api)
                    .await?;
                target = string(&json!(made)["workspace"], "id").to_string();
                if target.is_empty() {
                    return Ok(json!({"error":"The server did not return a fork."}));
                }
            }
            let sent = r::post_workspaces_id_tasks(&target, &Default::default())
                .json(&body)
                .send(&api)
                .await;
            let mut result = match sent {
                Ok(sent) => json!(sent),
                Err(e) if to_new => {
                    return Ok(json!({"forked":target,"error":e.to_string()}));
                }
                Err(e) => return Err(e),
            };
            local_title::created(inbox, &target, &body, &result);
            if to_new {
                result["forked"] = json!(target);
            }
            // Delivery is committed. A failed launch must not invite duplicate submission.
            let agent = string(&body["task"], "chosenAgent");
            if !scheduled
                && !agent.is_empty()
                && let Err(reason) = crate::worker::start_agent(&api, &target, agent).await
            {
                result["launchError"] = json!(reason.to_string());
            }
            Ok(result)
        },
        move |t, result, _| {
            if let Some(key) = result["conflict"].as_str() {
                t.work.set("conflict", key);
                t.work.set("latest", result["current"].to_string());
                t.work.set("mine",result["mine"].to_string());
                return;
            }
            let mut owner = owner;
            if let Some(name) = fork {
                let made = if t.demo {
                    "new-fork"
                } else {
                    string(&result, "forked")
                };
                if !made.is_empty() {
                    owner = made.to_string();
                    if t.board.space(&owner).is_none() {
                        t.board.spaces.push(Space {
                            id: owner.clone(),
                            parent: root,
                            name,
                            ..Default::default()
                        })
                    }
                    // A retry goes to this fork rather than making another.
                    t.work.set("target", &owner);
                }
            }
            if let Some(reason) = result["error"].as_str() {
                t.work.error = reason.into();
                return;
            }
            let return_to = if to_fork {
                format!("/workspaces/{owner}")
            } else {
                back
            };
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
            t.visit(return_to);
            if let Some(reason) = result["launchError"].as_str() {
                t.toast = Some(format!("Task created. {reason}"))
            }
        },
        cx,
    )
}
/// Sends the form. What it refuses is said in a toast, as the web does.
fn submit(t: &mut Desktop, cx: &mut Cx) {
    send(t, cx);
    if !t.work.error.is_empty() {
        t.toast = Some(std::mem::take(&mut t.work.error))
    }
}
fn send(t: &mut Desktop, cx: &mut Cx) {
    if !t.work.get("conflict").is_empty() {
        return;
    }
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
    let Some(payload) = task_payload(t, &target, editing, &data, &title, &body, cx) else {
        return;
    };
    save(
        t,
        root,
        target,
        if editing { edit } else { String::new() },
        payload,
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
    let (presets, account, events, flows, skills) = tokio::join!(
        r::get_workspaces_id_presets(&ws).send(&api),
        r::get_account_presets().send(&api),
        r::get_events().send(&api),
        r::get_workflows().send(&api),
        r::get_workspaces_id_skills(&ws).send(&api)
    );
    // A task can wait for any open one, not only those the lists have loaded.
    let mut open = Vec::new();
    for status in ["ongoing,blocked", "notstarted,paused", "cron"] {
        let reply = r::get_tasks()
            .query("status", status)
            .query("limit", 50)
            .send(&api)
            .await;
        open.extend(reply.ok().and_then(|x| x.tasks).unwrap_or_default());
    }
    Ok(
        json!({"open":open,"workspace":workspace,"task":task,"skills":skills.ok().and_then(|x|x.skills),"presets":presets.ok().and_then(|x|x.presets),"account":account.ok().and_then(|x|x.presets),"events":events.ok().and_then(|x|x.events),"workflows":flows.ok().and_then(|x|x.workflows)}),
    )
}
/// The workspaces, of those the task can go to, with a running session that
/// takes /clear. It is typed into a terminal, so no other kind will do.
async fn clearable(api: &Api, family: Vec<String>) -> Vec<String> {
    let mut found = Vec::new();
    for id in family {
        if let Ok(reply) = r::get_workspaces_id_session(&id).send(api).await
            && reply.session.as_ref().is_some_and(takes_clear)
        {
            found.push(id)
        }
    }
    found
}
fn takes_clear(session: &r::SessionView) -> bool {
    session.kind.as_deref() == Some(crate::agent_picker::TERMINAL)
        && session.status.as_deref() == Some("running")
}
fn offers_clear(data: &Value, target: &str) -> bool {
    data["clearable"]
        .as_array()
        .is_some_and(|ids| ids.iter().any(|id| id == target))
}
#[test]
fn clear_context_needs_a_running_terminal_agent() {
    use serde_json::json;
    let session = |kind: &str, status: &str| r::SessionView {
        kind: Some(kind.into()),
        status: Some(status.into()),
        ..Default::default()
    };
    assert!(takes_clear(&session("claude-code", "running")));
    assert!(!takes_clear(&session("claude-code", "starting")));
    assert!(!takes_clear(&session("acp", "running")));
    let data = json!({"clearable":["w"]});
    assert!(offers_clear(&data, "w"));
    assert!(!offers_clear(&data, "fork"));
    assert!(!offers_clear(&json!({}), "w"));
}
// The tasks offered to wait for: the open ones just read, and any the board
// holds beyond them.
pub(super) fn waitable(loaded: &[Task], data: &Value) -> Vec<Task> {
    let mut tasks: Vec<_> = loaded
        .iter()
        .filter(|t| t.status != "cron")
        .cloned()
        .collect();
    let read = data["open"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| serde_json::from_value(v.clone()).ok())
        .filter(|t: &r::Task| blockers::single(t.cron_schedule.as_deref()))
        .filter_map(crate::records::summary);
    for task in read {
        if !tasks.iter().any(|t| t.key.id == task.key.id) {
            tasks.push(task)
        }
    }
    tasks.retain(|t| {
        matches!(
            t.status.as_str(),
            "notstarted" | "ongoing" | "blocked" | "paused" | "cron"
        )
    });
    tasks
}
#[test]
fn waiting_offers_open_tasks_beyond_the_loaded_ones() {
    let task = |id: &str, status: &str| Task {
        status: status.into(),
        key: crate::model::Key {
            space: "w".into(),
            id: id.into(),
        },
        ..Default::default()
    };
    let data = json!({"open":[
        {"id":"a","workspaceId":"w","status":"ongoing"},
        {"id":"c","workspaceId":"w","status":"notstarted"},
        {"id":"d","workspaceId":"w","status":"cron","cronSchedule":"0 9 2 1 *"},
        {"id":"e","workspaceId":"w","status":"paused","cronSchedule":"0 9 * * *"},
        7
    ]});
    let ids: Vec<_> = waitable(&[task("a", "ongoing"), task("b", "completed")], &data)
        .into_iter()
        .map(|t| t.key.id)
        .collect();
    assert_eq!(ids, ["a", "c", "d"]);
}
fn task_choice(t: &Desktop, space: &str, cx: &Cx) -> Pick {
    let agent = t.work.value("Agent", cx);
    if agent.is_empty()
        && let Some(a) = t.picker_agent(space, "", crate::agent_picker::Purpose::Task)
    {
        return crate::agent_picker::reported(a);
    }
    Pick {
        agent,
        model: t.work.value("Model", cx),
        effort: t.work.value("Effort", cx),
        mode: t.work.value("Mode", cx),
        ..Default::default()
    }
}
/// Who the agent chip names and what it says of the choice: "Agent" and
/// "Default" until one runs or is picked.
fn chip_names(
    live: Option<&crate::model::Agent>,
    selection: &Pick,
    registry: &[(String, String)],
) -> (String, String) {
    if let Some(a) = live {
        return (
            crate::agent_picker::display_name(a, true).to_owned(),
            crate::agent_picker::title(a, selection, true),
        );
    }
    let name = match selection.agent.as_str() {
        "" => "Agent".into(),
        "claude-code" => "Claude Code".into(),
        id => crate::agent_picker::name_in(registry, id).to_owned(),
    };
    let label = if selection.model.is_empty() {
        "Default".into()
    } else {
        selection.model.clone()
    };
    (name, label)
}
#[test]
fn the_chip_names_an_agent_that_is_not_running() {
    let registry = [("codex-acp".to_owned(), "Codex".to_owned())];
    let names = |agent: &str, model: &str| {
        let pick = Pick {
            agent: agent.into(),
            model: model.into(),
            ..Default::default()
        };
        chip_names(None, &pick, &registry)
    };
    assert_eq!(names("", ""), ("Agent".into(), "Default".into()));
    assert_eq!(
        names("claude-code", "opus"),
        ("Claude Code".into(), "opus".into())
    );
    assert_eq!(names("codex-acp", ""), ("Codex".into(), "Default".into()));
    assert_eq!(names("house-agent", "").0, "house-agent");
    let running = crate::model::Agent {
        id: "codex-acp".into(),
        name: "Codex CLI".into(),
        ..Default::default()
    };
    assert_eq!(
        chip_names(Some(&running), &Pick::default(), &registry),
        ("Codex CLI".into(), "Default".into())
    );
}

fn task_presets(data: &Value) -> Suggestions {
    let mut menu = Suggestions::default();
    menu.presets(&data["presets"], "Workspace preset");
    menu.presets(&data["account"], "Account preset");
    menu
}
#[test]
fn workspace_presets_take_precedence() {
    let data = json!({"presets":[{"name":"review","body":"local"}],
        "account":[{},{"name":"review","body":"other"},{"name":"publish","body":"share"}]});
    assert_eq!(
        task_presets(&data).presets,
        vec![
            ("#review".into(), "local".into()),
            ("#publish".into(), "share".into())
        ]
    );
    assert!(task_presets(&Value::Null).presets.is_empty());
}

fn completion_hint(data: &Value, choice: &str) -> String {
    match choice.split_once(':') {
        Some(("workflowId", id)) if !id.is_empty() => {
            let name = list(data, "workflows")
                .iter()
                .find(|v| string(v, "id") == id)
                .map_or("", |v| string(v, "name"));
            format!("Runs workflow {name} on completion")
        }
        Some(("eventId", id)) if !id.is_empty() => "Event Emitted on Completion".into(),
        _ => "Emit Event or Run Workflow on Completion".into(),
    }
}

#[test]
fn completion_hint_tracks_selection() {
    let data = json!({"workflows":[{"id":"w","name":"Review"}]});
    assert_eq!(
        completion_hint(&data, "workflowId:w"),
        "Runs workflow Review on completion"
    );
    assert_eq!(
        completion_hint(&data, "eventId:e"),
        "Event Emitted on Completion"
    );
    assert_eq!(
        completion_hint(&data, "none"),
        "Emit Event or Run Workflow on Completion"
    );
}
fn has_triggers(data: &Value) -> bool {
    ["events", "workflows"]
        .iter()
        .any(|key| !list(data, key).is_empty())
}

fn task_payload(
    t: &mut Desktop,
    target: &str,
    editing: bool,
    data: &Value,
    title: &str,
    body: &str,
    cx: &Cx,
) -> Option<Value> {
    let assignee = t
        .work
        .or("assignee", data["assignee"].as_str().unwrap_or("agent"));
    let agent = assignee == "agent";
    let Some(schedule) = schedule_line(t, data, cx) else {
        t.work.error = "Check the date, time and selected weekdays.".into();
        return None;
    };
    if !schedule.is_empty() && schedule.split_whitespace().count() != 5 {
        t.work.error = "Enter a five-field cron schedule.".into();
        return None;
    }
    let mut task = json!({"title":title,"body":body,"assignee":assignee,"cronSchedule":schedule,
        "allowAllCommands":agent&&t.work.enabled("YOLO",data["allowAllCommands"]==true),
        "clearContext":agent&&target!="new"&&(editing||t.work.data.as_ref().is_some_and(|d|offers_clear(d,target)))&&t.work.enabled("Clear context",data["clearContext"]==true)});
    for (name, k) in CHOICE {
        let v = if !agent {
            String::new()
        } else if t.work.fields.contains_key(&t.work.key(name)) {
            t.work.value(name, cx)
        } else {
            string(data, k).into()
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
        if schedule.is_empty() || scheduled_task_instances::one_time(&schedule) {
            let ids: Vec<_> = t.work.get("blockers").split_whitespace().collect();
            if !ids.is_empty() {
                payload["blockerTaskIds"] = json!(ids)
            }
        }
    }
    t.cancel_voice();
    payload["task"] = task;
    Some(payload)
}

fn pano_defaults(data: &Value, allow: bool, ws: &str) -> Value {
    json!({"allowAllCommands":data["workspace"]["allowAllCommands"].as_bool().unwrap_or(allow),
        "clearContext":offers_clear(data,ws)&&data["workspace"]["clearContextDefault"]==true})
}
impl Desktop {
    pub(in crate::shell) fn pano_options(
        &mut self,
        ws: String,
        allow: bool,
        compact: bool,
        busy: bool,
        field: &Entity<Editor>,
        attach: fn(&mut Desktop, &mut Window, &mut Cx),
        p: Palette,
        cx: &mut Cx,
    ) -> Div {
        if self.work.route != self.path {
            self.work.refresh();
            self.work.route = self.path.clone();
        }
        if self.work.get("supervisor") != ws {
            self.work.clear();
            self.work.refresh();
            self.work.set("supervisor", ws.clone());
        }
        let id = ws.clone();
        let data=self.load(json!({"events":[{"id":"e0","name":"Published"}]}),move|api|async move{
        let (space,session,events,flows)=tokio::join!(r::get_workspaces_id(&id).send(&api),r::get_workspaces_id_session(&id).send(&api),r::get_events().send(&api),r::get_workflows().send(&api));
        let clear = session.ok().and_then(|r|r.session).is_some_and(|s|s.id.as_ref().is_some_and(|id|!id.is_empty())&&takes_clear(&s));
        Ok(json!({"workspace":space.ok().and_then(|r|r.workspace),"clearable":if clear{vec![id]}else{vec![]},
            "events":events.ok().and_then(|r|r.events),"workflows":flows.ok().and_then(|r|r.workflows)}))
    },cx).unwrap_or_default();
        let defaults = pano_defaults(&data, allow, &ws);
        task_tools(
            self,
            ws.clone(),
            ws.clone(),
            &data,
            &defaults,
            false,
            compact,
            true,
            busy,
            field,
            attach,
            p,
            cx,
        )
    }
    pub(in crate::shell) fn pano_payload(
        &mut self,
        ws: &str,
        allow: bool,
        title: &str,
        body: &str,
        cx: &Cx,
    ) -> Option<Value> {
        let defaults = pano_defaults(self.work.data.as_ref().unwrap_or(&Value::Null), allow, ws);
        let payload = task_payload(self, ws, false, &defaults, title, body, cx);
        if payload.is_none() {
            self.toast = Some(std::mem::take(&mut self.work.error))
        }
        payload
    }
    pub(in crate::shell) fn close_pano_options(&mut self) -> bool {
        if self.work.get("option").is_empty() {
            return false;
        }
        self.work.set("option", "");
        true
    }
    pub(in crate::shell) fn reset_pano_options(&mut self) {
        if base(&self.work.route) == "/pano" {
            self.work.clear()
        }
    }
}
#[test]
fn pano_uses_only_the_supervisors_clear_default() {
    let data = json!({"clearable":["w"],"workspace":{"clearContextDefault":true}});
    assert_eq!(
        pano_defaults(&data, true, "w"),
        json!({"allowAllCommands":true,"clearContext":true})
    );
    assert_eq!(
        pano_defaults(&data, false, "x"),
        json!({"allowAllCommands":false,"clearContext":false})
    );
}

pub(super) fn render(
    t: &mut Desktop,
    p: Palette,
    viewport: f32,
    viewport_height: f32,
    w: &mut Window,
    cx: &mut Cx,
) -> Div {
    use ui::editor::Inline;
    let page_width = viewport
        - if viewport < 1024. {
            0.
        } else if t.collapsed {
            34.
        } else {
            274.
        };
    let small = page_width < 768.;
    let compact = page_width < 640.;
    let room = page_width - if compact { 24. } else { 32. };
    // The web pads its column by 4, 8 and 16 px as it widens.
    let padding = if compact {
        4.
    } else if small {
        8.
    } else {
        16.
    };
    let expanded = t.work.enabled("expanded", false);
    let width = t
        .work
        .form_size
        .width
        .unwrap_or(if expanded { room } else { 1024. })
        .min(room);
    let limit = (viewport_height - 395.).max(160.);
    let height = t
        .work
        .form_size
        .height
        .unwrap_or(if expanded { limit } else { 160. })
        .clamp(160., limit);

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
    let family: Vec<String> = std::iter::once(home.clone())
        .chain(
            t.board
                .spaces
                .iter()
                .filter(|w| w.parent == home)
                .map(|w| w.id.clone()),
        )
        .collect();
    let demo = json!({"clearable":[home],"task":if editing{json!({"title":"Compare nightly observations","body":"Check the northern field.","cronSchedule":"0 9 * * *","assignee":"agent"})}else{Value::Null},"presets":[{"name":"Review","body":"Check the observations."}],"events":[{"id":"e0","name":"Published"}]});
    let load = move |api: Api| async move {
        let mut data = read(api.clone(), load_ws, edit).await?;
        data["clearable"] = json!(clearable(&api, family).await);
        Ok(data)
    };
    let Some(data) = t.load(demo, load, cx) else {
        return t.pending(p);
    };
    let form = base(&t.path).to_owned();
    let original=t.work.originals.entry(form.clone()).or_insert_with(||if editing{data["task"].clone()}else{json!({"allowAllCommands":data["workspace"]["allowAllCommands"],"clearContext":data["workspace"]["clearContextDefault"]})}).clone();
    let name = t
        .board
        .space(&home)
        .map_or_else(|| home.clone(), |w| w.name.clone());
    let back = back_path(t.history.previous(), &home, false);
    let plain = Palette {
        rail: p.stage,
        accent: p.stage,
        ..p
    };
    let title = t.field("Task Title", string(&original, "title"), 1, plain, cx);
    title.update(cx, |e, _| {
        e.inline = Some(Inline {
            size: 13.,
            weight: FontWeight::BOLD,
            line: 19.5,
            height: 19.5,
        })
    });
    let body = t.field(
        "Instructions",
        string(&original, "body"),
        if t.work.enabled("expanded", false) {
            18
        } else {
            6
        },
        plain,
        cx,
    );
    body.update(cx, |e, _| {
        let mut menu = task_presets(&data);
        for skill in list(&data, "skills") {
            if skill["enabled"] == false || string(skill, "name").is_empty() {
                continue;
            }
            let name = format!("/{}", string(skill, "name"));
            menu.details.insert(
                name.clone(),
                (string(skill, "description").into(), "skill".into()),
            );
            menu.skills.push(name);
        }
        e.descriptions = menu.details;
        e.candidates = menu.skills;
        e.presets = menu.presets;
        e.inline = Some(Inline {
            size: 13.,
            weight: FontWeight::MEDIUM,
            line: 19.5,
            height: height - 20.,
        })
    });
    let form_workspace = if target == "new" { &home } else { &target };
    let toolbar = task_tools(
        t,
        home.clone(),
        target.clone(),
        &data,
        &original,
        editing,
        compact,
        false,
        t.work.saving,
        &body,
        attach,
        p,
        cx,
    );
    let sparkle = local_title::control(t, form_workspace, &title, &body, p, cx);
    let ready = !body.read(cx).value().trim().is_empty();
    let toolbar = row()
        .gap(px(if compact { 4. } else { 8. }))
        .px(px(12.))
        .py(px(8.))
        .bg(rgb(if t.dark { p.stage } else { 0xfcfcfd }))
        .min_h(px(if compact { 45. } else { 53. }))
        .border_t_1()
        .border_color(rgb(if t.dark { p.line } else { 0xf3f4f6 }))
        .justify_between()
        .child(toolbar)
        .when(!compact, |d| {
            d.child(
                text(
                    if editing {
                        shortcut_hint!("", enter, " to save")
                    } else {
                        shortcut_hint!("", enter, " to create")
                    },
                    10.,
                    15.,
                    p.muted,
                )
                .flex_none()
                .font_weight(FontWeight::MEDIUM),
            )
        })
        .child(
            button(
                "send",
                if editing { "Save task" } else { "Create task" },
                p,
                cx,
                |t, _, cx| submit(t, cx),
            )
            .size(px(if compact { 28. } else { 36. }))
            .rounded_full()
            .justify_center()
            .bg(rgb(p.accent))
            .when(!ready, |d| d.opacity(0.30))
            .child(icon(
                r#"<path stroke-width="2.5" d="M5 10l7-7m0 0l7 7m-7-7v18"/>"#,
                16.,
                p.stage,
            )),
        );
    let mut files = actions();
    for (i, file) in t.work.files.get(&form).into_iter().flatten().enumerate() {
        files = files.child(chip(
            format!("{} ×", file.name()),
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
    let scope = t.work.form_focus.get_or_insert_with(|| {
        w.focus(&body.focus_handle(cx), cx);
        cx.focus_handle()
    });
    let edge = ui::editor::card_edge(
        p,
        scope.contains_focused(w, cx) || body.focus_handle(cx).is_focused(w),
    );
    let scope = scope.clone();
    let mut box_ = card(p).track_focus(&scope).child(t.measure_agent_box())
        .border_color(rgb(edge)).shadow(ui::theme::shadow_lg()).relative()
        .child(
            row()
                .h(px(39.)).pt(px(8.)).gap(px(8.))
                .px(px(16.))
                .border_b_1()
                .border_color(rgb(p.line))
                .child(icon(
                    r#"<path stroke-width="2" d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z"/>"#,
                    14.,
                    p.muted,
                ))
                .child(fill().relative().ml(px(4.)).child(title.clone()).when(title.read(cx).value().is_empty(),|v|v.child(
                    text(local_title::placeholder(t,editing),13.,19.5,if t.dark {0x52525c}else{p.muted}).font_weight(FontWeight::BOLD).absolute().inset_0().truncate())))
                .children(sparkle)
                .child(
                    button("expand", if expanded {"Restore editor size"}else{"Expand editor"}, p, cx, move |t, _, cx| {
                        let expanded = !t.work.enabled("expanded", false);
                        t.work.set("expanded", expanded.to_string());
                        t.work.form_size.width=None;
                        t.work.form_size.height=None;
                        cx.notify();
                    }).hint(if expanded {"Restore editor size"}else{"Expand editor"},Side::Top,p).size(px(22.)).justify_center()
                    .child(icon(
                        r#"<path stroke-width="2" d="M3.75 3.75v4.5m0-4.5h4.5m-4.5 0L9 9M3.75 20.25v-4.5m0 4.5h4.5m-4.5 0L9 15M20.25 3.75h-4.5m4.5 0v4.5m0-4.5L15 9m5.25 11.25h-4.5m4.5 0v-4.5m0 4.5L15 15"/>"#,
                        14.,
                        p.muted,
                    )),
                ),
        )
        .child(
            div().relative().min_h(px(height)).px(px(16.)).pt(px(12.)).pb(px(8.))
                .child(body.clone()).when(body.read(cx).value().is_empty(),|d|d.child(text("Provide detailed context or instructions...",13.,19.5,p.muted).font_weight(FontWeight::MEDIUM).absolute().top(px(12.)).left(px(16.)).right(px(16.))))
                .child(grip(Edge::Bottom,height,limit,p,cx)))
        .child(files);
    #[cfg(feature = "voice")]
    {
        box_ = box_.children(t.voice_status(&body, form_workspace, p, cx));
    }
    box_ = box_
        .child(toolbar)
        .when(t.work.get("option") == "Fork", |d| {
            d.child(
                options(t, &home, &target, &data, &original, p, cx).on_mouse_down_out(cx.listener(
                    |t, _, _, cx| {
                        t.work.set("option", "");
                        cx.notify()
                    },
                )),
            )
        })
        .when(!small, |d| {
            d.child(grip(Edge::Left, width, room, p, cx)).child(grip(
                Edge::Right,
                width,
                room,
                p,
                cx,
            ))
        });
    let host = cx.weak_entity();
    let dragging = t.work.form_size.drag.is_some();
    box_ = box_.child(
        gpui::canvas(
            |_, _, _| (),
            move |_, _, w, _| {
                if !dragging {
                    return;
                }
                let drag = host.clone();
                w.on_mouse_event(move |e: &gpui::MouseMoveEvent, phase, _, cx| {
                    if phase.capture() {
                        let _ = drag.update(cx, |t, cx| {
                            t.work.form_size.resize(
                                ui::scale::units(e.position.x),
                                ui::scale::units(e.position.y),
                                room,
                                limit,
                            );
                            cx.notify();
                        });
                    }
                });
                w.on_mouse_event(move |_: &gpui::MouseUpEvent, phase, _, cx| {
                    if phase.capture() {
                        let _ = host.update(cx, |t, cx| {
                            t.work.form_size.drag = None;
                            cx.notify();
                        });
                    }
                });
            },
        )
        .absolute()
        .inset_0(),
    );
    if !t.work.get("conflict").is_empty() {
        let current: Value = serde_json::from_str(t.work.get("latest")).unwrap_or_default();
        let key = t.work.get("conflict");
        let mine: Value = serde_json::from_str(t.work.get("mine")).unwrap_or_default();
        box_ =
            box_.child(crate::screens::field_clash(
                key,
                &current[key],
                &mine,
                p,
                small,
            ))
            .child(actions().children(
                [("Keep mine", false), ("Use the saved one", true)].map(|(label, replace)| {
                    let saved = current[key].clone();
                    chip(label, false, p, cx, move |t, _, _| {
                        t.work.resolve(saved.clone(), replace)
                    })
                }),
            ));
    }
    let cancel = back.clone();
    let cancel_style = p.on(ui::theme::Interaction::Menu);
    column()
        .on_drop(cx.listener(move |t, paths: &gpui::ExternalPaths, _, cx| {
            // An edit saves no new files, so none are taken.
            if !t.work.saving && !editing {
                let files = paths.0.iter().filter(|p| p.is_file());
                let files = files.cloned().map(Upload::File).collect();
                let form = base(&t.path).to_owned();
                take_files(t, form, files, cx);
            }
        }))
        .when(cx.has_active_drag() && !editing, |d| {
            d.child(hint("Drop files to attach", p))
        })
        .flex_1()
        .min_h_0()
        .pt(crate::screens::page_top(48.))
        .when(small, |d| d.px(px(8.)))
        .on_key_down(cx.listener(move |t, e: &KeyDownEvent, _, cx| {
            let k = &e.keystroke;
            if k.key == "enter" && (k.modifiers.control || k.modifiers.platform) {
                submit(t, cx);
                cx.stop_propagation();
                cx.notify()
            } else if k.key == "escape" {
                // An open option closes first; the next press leaves.
                if t.work.get("option").is_empty() {
                    t.visit(cancel.clone());
                } else {
                    t.work.set("option", "");
                }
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
                .pt(px(if small { 32. } else { 64. }))
                .px(px(padding))
                .child(
                    column()
                        .flex_shrink_0()
                        .w_full()
                        .max_w(px(width))
                        .child(
                            {
                                let prompt = if editing {
                                    "Edit Task"
                                } else {
                                    "What do you want to achieve?"
                                };
                                if small {
                                    ui::rows::tracked(
                                        prompt,
                                        20.,
                                        -0.5,
                                        p.button,
                                        FontWeight::BLACK,
                                    )
                                    .line_height(px(28.))
                                    .justify_center()
                                } else {
                                    ui::rows::tracked(
                                        prompt,
                                        30.,
                                        -0.75,
                                        p.button,
                                        FontWeight::BLACK,
                                    )
                                    .line_height(px(36.))
                                    .justify_center()
                                }
                            }
                            .mb(px(32.)),
                        )
                        .child(box_)
                        .child(
                            row().justify_end().mt(px(16.)).child(
                                button("cancel", "Cancel", cancel_style, cx, move |t, _, _| {
                                    t.visit(back.clone())
                                })
                                .h(px(38.))
                                .px(px(17.))
                                .child(ui::rows::tracked(
                                    "CANCEL",
                                    11.,
                                    1.1,
                                    p.control_text(),
                                    FontWeight::BLACK,
                                )),
                            ),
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
    let current = r::get_workspaces_id(&id).send(&api).await?;
    let base = json!(current.workspace);
    let draft = json!({"description":"Review calibration","inputSendDelaySeconds":5});
    let changes = workspace_settings::patch(
        &base,
        &base,
        &draft,
        current.updates_keep_omitted == Some(true),
    )
    .unwrap();
    r::patch_workspaces_id(&id, &Default::default())
        .json(&json!({"workspace":changes}))
        .send(&api)
        .await?;
    let updated = r::get_workspaces_id(&id)
        .send(&api)
        .await?
        .workspace
        .unwrap();
    assert_eq!(updated.name.as_deref(), Some(name.as_str()));
    assert_eq!(updated.description.as_deref(), Some("Review calibration"));
    assert_eq!(updated.input_send_delay_seconds, Some(5));
    let preset = json!({"name":"review","body":"Check results"});
    r::post_workspaces_id_presets(&id, &Default::default())
        .json(&preset)
        .send(&api)
        .await?;
    assert_eq!(
        read(api.clone(), id.clone(), "new".into()).await?["presets"][0]["body"],
        "Check results"
    );
    r::put_workspaces_id_presets_name(&id, "review", &Default::default())
        .json(&json!({"name":"review","body":"Check again"}))
        .send(&api)
        .await?;
    r::delete_workspaces_id_presets_name(&id, "review")
        .send(&api)
        .await?;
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
    r::delete_workspaces_id_tasks_task_id(&fork, &key)
        .send(&api)
        .await?;
    r::post_workspaces_id_merge(&fork, &Default::default())
        .json(&json!({"deleteFolder":false}))
        .send(&api)
        .await?;
    r::delete_workspaces_id(&id).send(&api).await?;
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn task_editor_focus_pixels() {
    for (path, label, dark) in [
        ("/workspaces/w0/tasks/new", "Instructions", false),
        ("/workspaces/w0/tasks/new", "Instructions", true),
        ("/workspaces/w0/tasks/new", "Task Title", false),
        ("/workspaces/w0/tasks/t0/edit", "Instructions", false),
    ] {
        super::super::tests::editor_focus_pixels(path, label, dark, |d| {
            d.work.fields[&d.work.key(label)].clone()
        });
    }
}

#[gpui::test]
fn escape_closes_an_open_option_before_leaving(cx: &mut gpui::TestAppContext) {
    let path = "/workspaces/w0/tasks/new";
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            d.work.set("option", "Schedule");
            let field = d.work.fields[&d.work.key("Instructions")].clone();
            w.focus(&field.focus_handle(cx), cx);
        });
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| {
        let d = app.read(cx);
        assert_eq!(d.path, path);
        assert!(d.work.get("option").is_empty());
    });
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert_ne!(app.read(cx).path, path));
}
