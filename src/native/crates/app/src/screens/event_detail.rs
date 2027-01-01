// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V006 · Event configuration, triggers and runs.
use super::*;
use ui::tooltip::{Hint, Side};
pub(super) fn demo(key: &str) -> Value {
    let base = events::demo("");
    let event = base["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| id(e) == key)
        .unwrap_or(&base["events"][0]);
    if key == "e1" {
        return json!({"event":event,"events":base["events"],"workspaces":[{"id":"w0","name":"Observatory"}],"tasks":[],"triggers":[],"projectTargets":true,"projects":[{"id":"a","name":"Sky survey / Field notes","title":"Field notes","group":"Sky survey","teamId":"red","color":"sky","icon":"book"}]});
    }
    json!({"event":event,"events":base["events"],"workspaces":[{"id":"w0","name":"Observatory"}],"triggers":[{"id":"t0","workspaceId":"w0","assignee":"agent","title":"Check the northern field","body":"Review {{EVENT_PAYLOAD}}"}],"tasks":[{"id":"t0","workspaceId":"w0","title":"Check the northern field","status":"ongoing"}]})
}
// Teams can be absent on a personal server. A failure to load project
// choices must still leave the workspace picker available.
pub(super) async fn projects(api: &Api) -> Result<Vec<Value>> {
    let mut result = vec![];
    for team in get_teams().send(api).await?.teams.unwrap_or_default() {
        let Some(key) = team.id else { continue };
        let mut cursor = String::new();
        for _ in 0..20 {
            let batch = get_teams_team_projects(&key)
                .query(
                    "status",
                    "backlog,notstarted,ongoing,blocked,completed,rejected,archived",
                )
                .query("limit", 50)
                .query("cursor", &cursor)
                .send(api)
                .await?;
            for p in batch.projects.unwrap_or_default() {
                let mut project = serde_json::to_value(p)?;
                project["title"] = project["name"].take();
                project["name"] = json!(format!(
                    "{} / {}",
                    team.name.as_deref().unwrap_or_default(),
                    s(&project["title"])
                ));
                project["teamId"] = json!(key);
                project["group"] = json!(team.name);
                project["archived"] = json!(project["status"] == "archived");
                result.push(project);
            }
            cursor = batch.next_cursor.unwrap_or_default();
            if cursor.is_empty() {
                break;
            }
        }
    }
    Ok(result)
}
pub(super) async fn load(api: Api, key: &str) -> Result<Value> {
    let (ev, all, ws, tr, runs, user) = tokio::join!(
        get_events_id(key).send(&api),
        get_events().send(&api),
        get_workspaces().send(&api),
        get_events_id_triggers(key).send(&api),
        get_events_id_tasks(key).send(&api),
        get_auth_user().send(&api)
    );
    let enabled = user
        .ok()
        .and_then(|user| user.addons)
        .is_some_and(|addons| addons.iter().any(|a| a == "projects"));
    let ev = ev?;
    let all = all?;
    let ws = ws?;
    let trigger_error = tr.as_ref().err().map(ToString::to_string);
    let runs_error = runs.as_ref().err().map(ToString::to_string);
    let triggers = tr.ok().and_then(|v| v.event_triggers);
    let runs = runs.ok().unwrap_or_default();
    Ok(
        json!({"triggerError":trigger_error,"runsError":runs_error,"projectTargets":enabled,"projects":if enabled{projects(&api).await.unwrap_or_default()}else{vec![]},"event":ev.event,"events":all.events,"workspaces":ws.workspaces,"triggers":triggers,"tasks":runs.tasks,"made":runs.made}),
    )
}
fn task_body(item: &Value, title: String, body: String) -> Option<Value> {
    let workspace = s(&item["workspaceId"]);
    let who = if item["assignee"] == "human" {
        "human"
    } else {
        "agent"
    };
    if workspace.is_empty() || title.is_empty() || title.chars().count() > 255 {
        return None;
    }
    if let Some(project) = workspace.strip_prefix("project:") {
        return (!project.is_empty())
            .then(|| json!({"targetKind":"project","targetId":project,"title":title,"body":body}));
    }
    Some(
        json!({"cronSchedule":s(&item["cronSchedule"]),"workspaceId":workspace,"title":title,"body":body,"assignee":who,"allowAllCommands":who=="agent"&&item["allowAllCommands"]==true,"emitEventId":s(&item["emitEventId"])}),
    )
}
/// A clashing field as the person knows it: a place or an event by its name
/// rather than its id.
fn shown(key: &str, value: &Value, places: &[(String, String)], events: &[Value]) -> Value {
    let raw = s(value);
    match key {
        "workspaceId" => places
            .iter()
            .find(|(id, _)| id == raw)
            .map_or("Another workspace", |(_, name)| name)
            .into(),
        "emitEventId" if raw.is_empty() => "No event".into(),
        "emitEventId" => events
            .iter()
            .find(|e| s(&e["id"]) == raw)
            .map_or("Another event", |e| s(&e["name"]))
            .into(),
        "assignee" if raw == "human" => "Human".into(),
        "assignee" => "Agent".into(),
        _ => value.clone(),
    }
}
#[std::prelude::v1::test]
fn clashes_name_places_and_events() {
    let places = [("w1".to_owned(), "North".to_owned())];
    let events = [json!({"id":"e1","name":"sky_clear"})];
    for (key, value, want) in [
        ("workspaceId", "w1", "North"),
        ("workspaceId", "w9", "Another workspace"),
        ("emitEventId", "e1", "sky_clear"),
        ("emitEventId", "", "No event"),
        ("emitEventId", "e9", "Another event"),
        ("assignee", "agent", "Agent"),
        ("assignee", "human", "Human"),
        ("title", "w1", "w1"),
    ] {
        assert_eq!(shown(key, &json!(value), &places, &events), want, "{key}");
    }
    assert_eq!(
        shown("allowAllCommands", &json!(true), &places, &events),
        true
    );
}
// Compare destinations as one field, including when moving between a
// workspace and a project. Missing fields have the form's default values.
pub(super) fn fields(row: &Value) -> Value {
    let target = if row["targetKind"] == "project" {
        format!("project:{}", s(&row["targetId"]))
    } else {
        s(&row["workspaceId"]).to_owned()
    };
    json!({"workspaceId":target, "assignee":if row["assignee"]=="human" {"human"} else {"agent"},
        "allowAllCommands":row["allowAllCommands"]==true,"emitEventId":s(&row["emitEventId"]),
        "title":s(&row["title"]), "body":s(&row["body"])})
}

pub(super) fn reconcile(
    base: &Value,
    mine: &mut Value,
    saved: &Value,
    step: bool,
) -> std::result::Result<Value, Value> {
    let base = fields(base);
    let saved = fields(saved);
    let moving = mine["workspaceId"] != base["workspaceId"] || mine["assignee"] != base["assignee"];
    let granting = mine["allowAllCommands"] == true && base["allowAllCommands"] != true;
    let runs = ["assignee", "allowAllCommands", "emitEventId"]
        .iter()
        .any(|k| mine[*k] != base[*k]);
    let mut clashes = json!({});
    for (k, v) in saved.as_object().unwrap() {
        let held = match k.as_str() {
            "workspaceId" => granting || (runs && s(&saved[k]).starts_with("project:")),
            "assignee" => granting,
            "allowAllCommands" => moving,
            _ => false,
        };
        if !held && mine[k] == base[k] {
            mine[k] = v.clone()
        } else if *v != base[k] && mine[k] != *v {
            clashes[k] = v.clone()
        }
    }
    if clashes != json!({}) {
        return Err(clashes);
    }
    let mut patch = json!({});
    let changed = |k: &str| mine[k] != saved[k];
    for k in ["title", "body"] {
        if changed(k) {
            patch[k] = mine[k].clone()
        }
    }
    if let Some(project) = s(&mine["workspaceId"]).strip_prefix("project:") {
        if changed("workspaceId") {
            patch["targetKind"] = json!("project");
            patch["targetId"] = json!(project);
        }
    } else {
        if changed("workspaceId") {
            patch["workspaceId"] = mine["workspaceId"].clone()
        }
        if changed("workspaceId") || changed("assignee") {
            patch["assignee"] = mine["assignee"].clone()
        }
        if !patch["assignee"].is_null() || changed("allowAllCommands") {
            patch["allowAllCommands"] =
                json!(mine["assignee"] == "agent" && mine["allowAllCommands"] == true);
            if patch["allowAllCommands"] == true {
                patch["workspaceId"] = mine["workspaceId"].clone()
            }
        }
        if changed("emitEventId") {
            patch["emitEventId"] = mine["emitEventId"].clone()
        }
    }
    if !step && patch != json!({}) {
        patch["keepOmitted"] = json!(true)
    }
    Ok(patch)
}

impl Ops {
    fn apply_task_fields(&mut self, values: &Value, cx: &mut Cx) {
        for (key, value) in values.as_object().unwrap() {
            self.item[key] = value.clone();
            if let Some(editor) = self.fields.get(key)
                && editor.read(cx).value() != s(value)
            {
                editor.update(cx, |e, cx| e.set_value(s(value), cx))
            }
        }
    }
    pub(super) fn update_task(&mut self, cx: &mut Cx) {
        let step = self.key == "V029";
        let key = id(&self.item);
        let parent = self.id.clone();
        self.request(
            cx,
            move |api| async move {
                if step {
                    Ok(json!(get_workflows_id_steps(&parent).send(&api).await?))
                } else {
                    Ok(json!(get_events_id_triggers(&parent).send(&api).await?))
                }
            },
            move |o, response, cx| {
                let (rows, source, noun) = if step {
                    ("steps", "workflowSteps", "step")
                } else {
                    ("triggers", "eventTriggers", "trigger")
                };
                let Some(saved) = list(&response[source]).iter().find(|v| id(v) == key) else {
                    o.data[rows] = response[source].clone();
                    o.error = format!(
                        "This {noun} was deleted somewhere else. Copy your draft before closing."
                    );
                    return;
                };
                let mut mine = fields(&o.item);
                mine["title"] = json!(o.val("title", cx));
                mine["body"] = json!(o.fields["body"].read(cx).value());
                let base = if o.item["opened"].is_object() {
                    &o.item["opened"]
                } else {
                    let Some(row) = list(&o.data[rows]).iter().find(|v| id(v) == key) else {
                        return;
                    };
                    row
                };
                let result = reconcile(base, &mut mine, saved, step);
                o.apply_task_fields(&mine, cx);
                o.item["opened"] = fields(saved);
                o.data[rows] = response[source].clone();
                let patch = match result {
                    Err(clashes) => {
                        o.item["clashes"] = clashes;
                        return;
                    }
                    Ok(v) => v,
                };
                if patch == json!({}) {
                    o.saved(Value::Null, cx);
                    return;
                }
                if response["updatesKeepOmitted"] != true {
                    o.error =
                        "This server cannot safely save partial edits. Your draft is still here."
                            .into();
                    return;
                }
                if step {
                    save!(
                        o,
                        cx,
                        patch_workflows_id_steps_step_id(&o.id, &key, &Default::default())
                            .json(&patch),
                        Ops::saved
                    )
                } else {
                    save!(
                        o,
                        cx,
                        patch_events_id_triggers_trigger_id(&o.id, &key, &Default::default())
                            .json(&patch),
                        Ops::saved
                    )
                }
            },
        )
    }

    pub(super) fn binary_choice(&self, key: &str, label: &str, on: bool, cx: &Cx) -> Stateful<Div> {
        let weak = cx.weak_entity();
        let field = key.to_owned();
        ui::forms::segmented(
            format!("toggle-{key}"),
            label,
            vec!["ON".into(), "OFF".into()],
            usize::from(!on),
            ui::forms::SegmentStyle::Default,
            self.p,
            move |i, _, cx| {
                let _ = weak.update(cx, |o, cx| {
                    if !o.busy {
                        o.item[&field] = json!(i == 0);
                        cx.notify()
                    }
                });
            },
        )
    }
    fn choice(
        &mut self,
        key: &str,
        label: &str,
        choices: Vec<(String, String)>,
        cx: &mut Cx,
    ) -> Div {
        use ui::forms::{Choice, Picked, Select, SelectKind};
        let form = col().gap(px(6.)).when(!key.starts_with("route-"), |d| {
            d.child(
                line()
                    .justify_between()
                    .child(
                        text(label.to_owned(), 12., 16., self.p.button)
                            .font_weight(FontWeight::BOLD),
                    )
                    .when(key == "workspaceId", |d| {
                        d.justify_start()
                            .gap(px(3.))
                            .child(text("*", 12., 16., 0xfb2c36))
                    })
                    .when(key == "startEventId", |d| {
                        d.child(text("Optional", 11., 16., self.p.muted))
                    }),
            )
        });
        let current = s(&self.item[key]);
        let field = self.selects.entry(key.into()).or_insert_with(|| {
            let items = choices
                .into_iter()
                .map(|(id, name)| Choice {
                    id,
                    name,
                    detail: String::new(),
                })
                .collect();
            let field = cx.new(|cx| {
                Select::new(SelectKind::Select, label, items, current, self.p, cx).paired_arrows()
            });
            let k = key.to_owned();
            cx.subscribe(&field, move |o, source, event: &Picked, cx| {
                if !o.busy && o.selects.get(&k) == Some(&source) {
                    o.item[&k] = json!(event.0);
                    cx.notify();
                }
            })
            .detach();
            field
        });
        if field.read(cx).selected().is_some_and(|v| v.id != current) {
            field.update(cx, |v, cx| v.choose(current, cx));
        }
        form.child(field.clone())
    }
    pub(super) fn options(
        &mut self,
        key: &str,
        label: &str,
        source: &str,
        empty: bool,
        cx: &mut Cx,
    ) -> Div {
        let mut choices: Vec<_> = list(&self.data[source])
            .iter()
            .filter(|v| {
                if key != "emitEventId" {
                    return true;
                }
                if self.key == "V006" {
                    return id(v) != self.id;
                }
                !workflow_detail::graph::cycle(
                    list(&self.data["steps"]),
                    s(&self.item["id"]),
                    s(&self.item["eventId"]),
                    s(&v["id"]),
                )
            })
            .map(|v| (id(v), name(v)))
            .collect();
        if empty {
            choices.insert(
                0,
                (
                    String::new(),
                    match (key, self.panel.as_str()) {
                        ("startEventId", "Edit workflow") => "None: nothing can run it",
                        ("startEventId", _) => "Choose later",
                        ("emitEventId", _) => "No event",
                        (route, _) if route.starts_with("route-") => "Not routed",
                        _ => "None",
                    }
                    .into(),
                ),
            )
        }
        self.choice(key, label, choices, cx)
    }
    pub(super) fn task_form(&mut self, cx: &mut Cx) -> Div {
        let item = self.item.clone();
        let mut targets: Vec<_> = list(&self.data["workspaces"])
            .iter()
            .filter(|w| s(&w["forkOfId"]).is_empty())
            .map(|w| (id(w), name(w)))
            .collect();
        let mut label = "Workspace";
        if self.key == "V006"
            && (self.data["projectTargets"] == true || !list(&self.data["projects"]).is_empty())
        {
            label = "Workspace or project";
            for p in list(&self.data["projects"]) {
                let k = format!("project:{}", id(p));
                if p["archived"] != true || item["workspaceId"] == k {
                    targets.push((k, name(p)));
                }
            }
        }
        let step = self.panel == "Step";
        let project = s(&item["workspaceId"]).starts_with("project:");
        let intro: String = if label == "Workspace" {
            "Each time this event fires, a task is created in the workspace you pick.".into()
        } else {
            "Each time this event fires, a task is created in the workspace you pick, or an issue in the project.".into()
        };
        // Forks are not offered, but a clash can still name one.
        let mut places = targets.clone();
        places.extend(
            list(&self.data["workspaces"])
                .iter()
                .map(|w| (id(w), name(w))),
        );
        let destination = if step {
            self.choice("workspaceId", label, targets, cx)
        } else {
            self.trigger_target(label != "Workspace", cx)
        };
        let p = self.p;
        let dark = p.stage == ui::theme::DARK.stage;
        let help = |s| text(s, 11., 18., p.quiet).font_weight(FontWeight::MEDIUM);
        let label = |s| text(s, 12., 16., p.button).font_weight(FontWeight::BOLD);
        let variable = |editor: Entity<Editor>,
                        name: &'static str,
                        token: &'static str,
                        tip: &'static str,
                        compact: bool| {
            button(token, name, p, move |_, w, cx| {
                cx.stop_propagation();
                editor.update(cx, |e, cx| e.replace_text_in_range(None, token, w, cx));
                w.focus(&editor.focus_handle(cx), cx)
            })
            .tooltip(ui::tooltip::title(tip))
            .gap(px(4.))
            .px(px(8.))
            .h(px(if compact { 24. } else { 28. }))
            .flex_none()
            .border_1()
            .rounded(px(6.))
            .border_color(rgb(if dark { p.rail } else { p.line }))
            .bg(rgb(if dark { p.stage } else { p.hover }))
            .child(icon(ui::icons::ADD, 14., p.muted))
            .child(
                text(
                    name,
                    if compact { 11. } else { 12. },
                    16.,
                    if dark { 0xe4e4e7 } else { 0x364153 },
                )
                .font_weight(FontWeight::SEMIBOLD),
            )
        };
        let insert = |editor: Entity<Editor>,
                      tokens: &[(&'static str, &'static str, &'static str)]| {
            let mut row = wrap()
                .gap(px(6.))
                .mt(px(2.))
                .min_h(px(20.))
                .child(text("Insert:", 11., 16., p.muted));
            for &(token, what, tip) in tokens {
                let editor = editor.clone();
                row = row.child(
                    button(
                        token,
                        what,
                        p.on(ui::theme::Interaction::Violet),
                        move |_, w, cx| {
                            cx.stop_propagation();
                            editor.update(cx, |e, cx| e.replace_text_in_range(None, token, w, cx));
                            w.focus(&editor.focus_handle(cx), cx)
                        },
                    )
                    .px(px(6.))
                    .py(px(2.))
                    .font_family(ui::fonts::system_mono())
                    .text_size(px(10.))
                    .bg(rgb(if dark { 0x30165e } else { 0xf5f3ff }))
                    .text_color(rgb(if dark { 0xa684ff } else { 0x7f22fe }))
                    .hint(tip, Side::Top, p)
                    .child(token),
                )
            }
            row
        };
        let title = if step {
            let field = self.field("title", "Task title", s(&item["title"]), 1, cx);
            col().gap(px(6.)).child(line().gap(px(3.)).child(label("Task title")).child(text("*",12.,16.,0xfb2c36)))
                .child(field.clone()).when(item["eventId"]==self.data["workflow"]["startEventId"],|d|d.child(insert(field,&[("{{EVENT_SUBJECT}}","Event subject","Replaced with the event's one-line subject, such as Jira issue ABC-1234")])))
        } else {
            let title = self.field(
                "title",
                if project { "Issue title" } else { "Task title" },
                s(&item["title"]),
                1,
                cx,
            );
            col().gap(px(6.))
                .child(line().justify_between().h(px(16.))
                    .child(line().gap(px(3.)).child(label(if project {"Issue title"} else {"Task title"})).child(text("*",12.,16.,0xfb2c36)))
                    .child(variable(title.clone(),"Event subject","{{EVENT_SUBJECT}}","Insert the event's one-line subject",true)))
                .child(title)
                .child(help("{{EVENT_SUBJECT}} becomes the event's one-line subject, such as Jira issue ABC-1234; the rest is used word for word."))
        };
        let intro = if step {
            let event = workflows::lookup(&self.data, "events", s(&item["eventId"]));
            line()
                .gap_0()
                .flex_wrap()
                .child(text("When ", 14., 20., p.quiet))
                .child(
                    text(event, 14., 20., if dark { 0xc4b4ff } else { 0x7f22fe })
                        .font_family(ui::fonts::system_mono()),
                )
                .child(text(" fires, create this task.", 14., 20., p.quiet))
        } else {
            text(intro, 11., 18., p.quiet).font_weight(FontWeight::MEDIUM)
        };
        let mut form = col().gap(px(if step { 16. } else { 24. })).child(intro);
        if step || self.narrow {
            form = form.child(destination).child(title)
        } else {
            form = form.child(
                line()
                    .items_start()
                    .gap(px(24.))
                    .child(col().flex_1().child(destination))
                    .child(col().flex_1().child(title)),
            )
        }
        if step {
            let field = self.field("body", "Instructions", s(&item["body"]), 5, cx);
            form = form
                .child(
                    col()
                        .gap(px(6.))
                        .child(label("Instructions"))
                        .child(
                            div()
                                .id("step-instructions")
                                .mb(px(8.))
                                .border_1()
                                .border_color(rgb(p.rail))
                                .in_focus(move |d| d.border_color(rgb(p.accent)))
                                .bg(rgb(if dark { 0x09090b } else { p.stage }))
                                .rounded(px(8.))
                                .py(px(10.))
                                .px(px(12.))
                                .child(field.clone()),
                        )
                        .child(insert(
                            field,
                            &[
                                (
                                    "{{EVENT_PAYLOAD}}",
                                    "Event payload",
                                    "Replaced with the payload the publisher sent",
                                ),
                                (
                                    "{{EVENT_FAQ}}",
                                    "Event FAQ",
                                    "Replaced with the publisher's question/answer context",
                                ),
                            ],
                        )),
                )
                .child(self.options(
                    "emitEventId",
                    "When the task is completed, fire",
                    "events",
                    true,
                    cx,
                ));
        } else {
            let caption = if project {
                "Description"
            } else {
                "Instructions"
            };
            let body = self.field("body", caption, s(&item["body"]), 6, cx);
            let tools = line()
                .gap(px(6.))
                .h(px(42.))
                .px(px(12.))
                .border_1()
                .border_color(rgb(p.rail))
                .rounded_t(px(8.))
                .bg(rgb(if dark { 0x09090b } else { 0xffffff }))
                .child(
                    text("Insert", 11., 16., p.quiet)
                        .mr(px(4.))
                        .font_weight(FontWeight::BOLD),
                )
                .child(variable(
                    body.clone(),
                    "Event payload",
                    "{{EVENT_PAYLOAD}}",
                    "What the publisher sent with the event",
                    false,
                ))
                .child(variable(
                    body.clone(),
                    "Event FAQ",
                    "{{EVENT_FAQ}}",
                    "The questions and answers sent with the event",
                    false,
                ));
            form = form.child(col().gap(px(6.))
                .child(line().justify_between().child(label(caption)).child(text("Optional",11.,16.,p.muted)))
                .child(col().child(tools).child(body))
                .child(help("{{EVENT_PAYLOAD}} becomes what the publisher sent with the event, {{EVENT_FAQ}} the questions and answers that came with it.")));
        }
        if let Some(clashes) = item["clashes"].as_object() {
            for (key, value) in clashes {
                let keep = key.clone();
                let use_key = key.clone();
                let saved = value.clone();
                let mine = self
                    .fields
                    .get(key)
                    .map(|e| json!(e.read(cx).value().to_string()))
                    .unwrap_or_else(|| item[key].clone());
                form = form.child(
                    col()
                        .child(crate::screens::field_clash(
                            key,
                            &shown(key, value, &places, list(&self.data["events"])),
                            &shown(key, &mine, &places, list(&self.data["events"])),
                            self.p,
                            self.narrow,
                        ))
                        .child(
                            wrap()
                                .child(self.action(
                                    format!("keep-{key}"),
                                    "Keep mine",
                                    cx,
                                    move |o, _| {
                                        o.item["clashes"].as_object_mut().unwrap().remove(&keep);
                                    },
                                ))
                                .child(self.action(
                                    format!("use-{key}"),
                                    "Use the saved one",
                                    cx,
                                    move |o, cx| {
                                        o.apply_task_fields(&json!({(use_key.clone()):saved}), cx);
                                        o.item["clashes"].as_object_mut().unwrap().remove(&use_key);
                                    },
                                )),
                        ),
                );
            }
        }
        if !step {
            if !self.val("body", cx).contains("{{EVENT_PAYLOAD}}") {
                let editor = self.fields["body"].clone();
                let sky = if dark { 0xb8e6fe } else { 0x00598a };
                const INFO: &str = r#"<path fill="currentColor" stroke="none" fill-rule="evenodd" d="M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0ZM11 6h2v2h-2zM10 10h3v6h1v2h-4v-2h1v-4h-1z"/>"#;
                form = form.child(
                    wrap()
                        .gap_y(px(4.))
                        .mt(px(-16.))
                        .px(px(12.))
                        .py(px(8.))
                        .border_1()
                        .border_color(rgb(if dark { 0x12506b } else { 0xb8e6fe }))
                        .bg(rgb(if dark { 0x162630 } else { 0xf0f9ff }))
                        .rounded(px(8.))
                        .child(icon(INFO, 16., sky))
                        .child(
                            text(
                                if project {
                                    "This issue won't include what the event carried."
                                } else {
                                    "This task won't include what the event carried."
                                },
                                12.,
                                16.,
                                sky,
                            )
                            .flex_1()
                            .min_w(px(192.)),
                        )
                        .child(
                            button(
                                "insert-missing-payload",
                                "Insert the payload",
                                self.p,
                                move |_, w, cx| {
                                    cx.stop_propagation();
                                    editor.update(cx, |e, cx| {
                                        e.replace_text_in_range(None, "{{EVENT_PAYLOAD}}", w, cx)
                                    });
                                    w.focus(&editor.focus_handle(cx), cx)
                                },
                            )
                            .underline()
                            .child(
                                text("Insert the payload", 12., 16., sky)
                                    .font_weight(FontWeight::BOLD),
                            ),
                        ),
                );
            }
        }
        if project {
            return form;
        }
        let agent = item["assignee"] != "human";
        let caption = if step { "Assignee" } else { "Who works on it" };
        let weak = cx.weak_entity();
        let who = col()
            .gap(px(6.))
            .child(label(caption))
            .child(ui::forms::segmented(
                "assignee",
                caption,
                if step {
                    vec!["AGENT".into(), "HUMAN".into()]
                } else {
                    vec!["Agent".into(), "Human".into()]
                },
                usize::from(!agent),
                ui::forms::SegmentStyle::Default,
                p,
                move |i, _, cx| {
                    let _ = weak.update(cx, |o, cx| {
                        if !o.busy {
                            o.item["assignee"] = json!(if i == 0 { "agent" } else { "human" });
                            cx.notify()
                        }
                    });
                },
            ))
            .when(!step, |d| {
                d.child(help(if agent {
                    "The workspace's agent picks the task up and works on it."
                } else {
                    "The task waits for you. No agent works on it."
                }))
            });
        let mut controls = div()
            .flex()
            .gap(px(if step {
                if self.narrow { 12. } else { 40. }
            } else {
                24.
            }))
            .when(self.narrow && !step, |d| d.flex_col())
            .child(who.when(!self.narrow && !step, |d| d.flex_1()));
        if agent {
            let on = item["allowAllCommands"] == true;
            let switches = self.binary_choice("allowAllCommands", "YOLO mode", on, cx);
            controls = controls.child(
                col()
                    .gap(px(6.))
                    .when(!self.narrow, |d| d.flex_1())
                    .child(label("YOLO mode"))
                    .child(line().child(switches))
                    .when(!step, |d| {
                        d.child(help(
                            "The agent runs every command without asking you first.",
                        ))
                    }),
            );
            form = form.child(controls).when(step, |d| {
                d.child(
                    help(
                        "With YOLO mode on, the agent runs every command without asking you first.",
                    )
                    .mt(px(-10.)),
                )
            });
            if on && !step {
                form=form.child(text("These tasks can carry text from whoever fired the event, an outside service through a hook included. Turn this on only if you trust them all.",12.,18.,if self.p.stage==ui::theme::DARK.stage{0xffb900}else{0xbb4d00}).font_weight(FontWeight::SEMIBOLD));
            }
        } else {
            form = form.child(controls);
        }
        if !step && list(&self.data["events"]).iter().any(|v| id(v) != self.id) {
            form = form.child(self.options(
                "emitEventId",
                "When the task is completed, fire",
                "events",
                true,
                cx,
            ).when(!step,|d|d.child(help("Its agent publishes this event before completing the task, so another workspace can pick up from there."))));
        }
        form
    }
    pub(super) fn task_input(&mut self, cx: &Cx) -> Option<Value> {
        if self.item["clashes"]
            .as_object()
            .is_some_and(|v| !v.is_empty())
        {
            self.error = "Resolve the fields changed elsewhere before saving.".into();
            return None;
        }
        if self.panel == "Trigger" && s(&self.item["workspaceId"]).is_empty() {
            self.item["missingTarget"] = json!(true);
            return None;
        }
        let result = task_body(
            &self.item,
            self.val("title", cx),
            self.fields["body"].read(cx).value().to_owned(),
        );
        if result.is_none() {
            self.error = "Choose a destination and enter a title of up to 255 characters.".into()
        }
        result
    }
    pub(super) fn runs(&mut self, cx: &mut Cx) -> Div {
        if let Some(error) = self.data["runsError"].as_str() {
            return col().child(self.note(error.to_owned())).child(self.action(
                "retry-runs",
                "Try again",
                cx,
                Ops::reload,
            ));
        }
        let made = !list(&self.data["made"]["issues"]).is_empty();
        let has_tasks = !list(&self.data["tasks"]).is_empty();
        let mut rows = col().gap(px(8.));
        for issues in [true, false] {
            if (issues && !made) || (!issues && made && !has_tasks) {
                continue;
            }
            let items = if issues {
                &self.data["made"]["issues"]
            } else {
                &self.data["tasks"]
            }
            .clone();
            let search_key = run_search_key(issues, has_tasks);
            let query = self.val(search_key, cx);
            let q = query.to_lowercase();
            let title = if issues {
                "Issues"
            } else if made {
                "Tasks"
            } else {
                "Runs"
            };
            rows = rows.child(
                line()
                    .items_start()
                    .gap(px(12.))
                    .mb(px(4.))
                    .when(!issues && made, |d| d.mt(px(16.)))
                    .child(
                        grow()
                            .gap(px(2.))
                            .child(text(title, 14., 20., self.p.ink).font_weight(FontWeight::BOLD))
                            .when(!issues, |d| {
                                d.child(text(if self.key == "V029" {
                        "The tasks this workflow's steps made, newest first."
                    } else {
                        "What this event's triggers made each time it fired, newest first."
                    },12.,16.,self.p.quiet))
                            }),
                    )
                    .when(!list(&items).is_empty(), |d| {
                        d.child(self.search_field(
                            search_key,
                            if issues { "issues" } else { "tasks" },
                            cx,
                        ))
                    }),
            );
            if !self.narrow && !list(&items).is_empty() {
                rows = rows.child(
                    line()
                        .pl(px(28.))
                        .child(self.note(if issues { "Issue" } else { "Task" }).flex_1())
                        .child(
                            self.note(if issues { "Project" } else { "Workspace" })
                                .w(px(160.)),
                        )
                        .child(self.note("Created")),
                );
            }
            let spaces = self.data["workspaces"].clone();
            let place = |task: &Value| {
                if issues {
                    return s(&task["projectName"]).to_owned();
                }
                list(&spaces)
                    .iter()
                    .find(|w| w["id"] == task["workspaceId"])
                    .map(name)
                    .unwrap_or_default()
            };
            let filtered = list(&items)
                .iter()
                .filter(|item| q.is_empty() || run_matches(item, &place(item), issues, &q));
            let groups = run_groups(filtered, issues, false);
            if groups.is_empty() && !q.is_empty() {
                let noun = if issues { "issue" } else { "run" };
                rows = rows.child(
                    self.note(format!("No {noun} matches “{query}”."))
                        .px(px(8.))
                        .py(px(24.)),
                );
            }
            for (label, items) in groups {
                rows = rows.child(
                    self.group_heading(
                        &label,
                        items.len(),
                        "",
                        Some(run_icon(s(&items[0]["status"]), self.p)),
                        cx,
                    )
                    .mt_0()
                    .mb_0(),
                );
                if self.folded.contains(&label) {
                    continue;
                }
                let section =
                    self.sections
                        .rows(format!("runs-{issues}-{label}"), items.len(), 40., 8.);
                rows = rows.child(section.render(|index| {
                    let task = items[index];
                    let where_to = place(task);
                    let title = s(&task["title"]).to_owned();
                    let content = line()
                        .w_full()
                        .min_h(px(40.))
                        .gap(px(12.))
                        .pl(px(28.))
                        .child(run_icon(s(&task["status"]), self.p))
                        .when(issues, |d| {
                            d.child(self.note(s(&task["identifier"]).to_owned()))
                        })
                        .child(
                            grow()
                                .child(text(title, 13., 19.5, self.p.button).truncate())
                                .when(self.narrow, |v| {
                                    v.child(self.note(where_to.clone()).truncate())
                                }),
                        )
                        .when(!self.narrow, |v| {
                            v.child(self.note(where_to).w(px(160.)).truncate())
                        })
                        .child(tipped(
                            self.note(age(&task["createdAt"])),
                            format!("run-time-{issues}-{}", id(task)),
                            full_time(&task["createdAt"]),
                        ));
                    if issues {
                        content.into_any_element()
                    } else {
                        self.entry(
                            format!("/workspaces/{}/tasks/{}", s(&task["workspaceId"]), id(task)),
                            task,
                            cx,
                        )
                        .child(content)
                        .into_any_element()
                    }
                }));
            }
        }
        if !made && !has_tasks {
            let message = if self.key == "V029" {
                self.note("A run begins when the start event fires; the task each step makes is listed here.")
            } else {
                example(
                    &[
                        (
                            "Each time this event fires, what its triggers make is listed here. A hook fires it when its service calls; an agent fires it with ",
                            false,
                        ),
                        ("workspace publishEvent", true),
                        (".", false),
                    ],
                    12.,
                    20.,
                    self.p.quiet,
                )
            };
            return rows.child(
                col()
                    .items_center()
                    .py(px(50.))
                    .gap(px(4.))
                    .child(
                        text("No runs yet", 14., 20., self.p.ink).font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(message.line_height(px(20.)).text_center().max_w(px(448.))),
            );
        }
        rows
    }
}
fn run_matches(item: &Value, place: &str, issue: bool, query: &str) -> bool {
    let status = match s(&item["status"]) {
        "notstarted" => "not started",
        "completed" if !issue => "done",
        "cron" if !issue => "scheduled",
        other => other,
    };
    [s(&item["title"]), place, status]
        .iter()
        .any(|v| v.to_lowercase().contains(query))
}

#[std::prelude::v1::test]
fn runs_match_individual_visible_fields_with_the_displayed_status() {
    let mut row = json!({"identifier":"STF-2","title":"QA issue","status":"notstarted"});
    for query in ["qa issue", "not started", "checkout"] {
        assert!(run_matches(&row, "Checkout", true, query));
    }
    for query in ["stf", "issue checkout", "notstarted"] {
        assert!(!run_matches(&row, "Checkout", true, query));
    }
    row["status"] = json!("completed");
    assert!(run_matches(&row, "", false, "done"));
    assert!(run_matches(&row, "", true, "completed"));
    row["status"] = json!("cron");
    assert!(run_matches(&row, "", false, "scheduled"));
}

fn run_search_key(issues: bool, has_tasks: bool) -> &'static str {
    if issues && has_tasks {
        "issue-search"
    } else {
        "search"
    }
}

#[std::prelude::v1::test]
fn mixed_runs_have_independent_searches_and_single_lists_keep_the_shortcut() {
    assert_ne!(run_search_key(true, true), run_search_key(false, true));
    assert_eq!(run_search_key(false, true), "search");
    assert_eq!(run_search_key(true, false), "search");
}

pub(super) const PAUSED_SINCE_LEFT: &str = "Paused since its person left the account: it makes nothing until an admin starts it again under Paused work";

fn who(row: &Value) -> &'static str {
    if !s(&row["targetKind"]).is_empty() {
        "Issue"
    } else if row["assignee"] == "human" {
        "Human"
    } else if row["allowAllCommands"] == true {
        "Agent · YOLO"
    } else {
        "Agent"
    }
}

fn matches_trigger(v: &Value, place: &str, fires: &str, q: &str) -> bool {
    let actor = if who(v) == "Human" {
        "human person"
    } else {
        who(v)
    };
    [
        s(&v["title"]),
        s(&v["body"]).lines().next().unwrap_or_default(),
        place,
        fires,
        actor,
    ]
    .iter()
    .any(|v| v.to_lowercase().contains(q))
}

#[std::prelude::v1::test]
fn trigger_search_covers_who_where_and_next_event() {
    let mut v = json!({"assignee":"agent","allowAllCommands":true,"body":"Check logs\nprivate"});
    for query in ["agent", "yolo", "logs", "here", "next"] {
        assert!(matches_trigger(&v, "Here", "Next", query));
    }
    assert!(!matches_trigger(&v, "", "", "private"));
    v["assignee"] = json!("human");
    assert!(matches_trigger(&v, "", "", "person"));
    assert!(!matches_trigger(&v, "", "", "yolo"));
    v["targetKind"] = json!("project");
    assert_eq!(who(&v), "Issue");
}

pub(super) fn save_trigger(o: &mut Ops, cx: &mut Cx) {
    let Some(payload) = o.task_input(cx) else {
        return;
    };
    let key = id(&o.item);
    if key.is_empty() {
        save!(
            o,
            cx,
            post_events_id_triggers(&o.id, &Default::default()).json(&payload),
            Ops::saved
        )
    } else {
        o.update_task(cx)
    }
}
pub(super) fn save_guidelines(o: &mut Ops, cx: &mut Cx) {
    let v = o.val("guide", cx);
    save!(
        o,
        cx,
        patch_events_id(
            &o.id,
            &PatchEventsIdBody {
                payload_guidelines: Some(v.clone()),
                ..Default::default()
            }
        ),
        move |o, d, cx| {
            o.data["event"]["payloadGuidelines"] = json!(v);
            o.saved(d, cx)
        }
    )
}

fn trigger_delete_message(data: &Value, trigger: &Value) -> String {
    let (what, places, field) = if trigger["targetKind"] == "project" {
        ("an issue", "projects", "targetId")
    } else {
        ("a task", "workspaces", "workspaceId")
    };
    let place = list(&data[places])
        .iter()
        .find(|w| w["id"] == trigger[field])
        .map(|w| format!(" in {}", name(w)))
        .unwrap_or_default();
    format!(
        "Delete the trigger “{}”? Firing {} no longer makes {what}{place}.",
        s(&trigger["title"]),
        name(&data["event"])
    )
}

#[std::prelude::v1::test]
fn trigger_delete_names_only_visible_destinations() {
    let data = json!({"event":{"name":"done"},"projects":[{"id":"p","name":"Sky"}],"workspaces":[{"id":"w","name":"Air"}]});
    for (mut trigger, result) in [
        (
            json!({"targetKind":"project","targetId":"p"}),
            "an issue in Sky",
        ),
        (json!({"workspaceId":"w"}), "a task in Air"),
        (json!({}), "a task"),
    ] {
        trigger["title"] = json!("Check");
        assert_eq!(
            trigger_delete_message(&data, &trigger),
            format!("Delete the trigger “Check”? Firing done no longer makes {result}.")
        );
    }
}

pub(super) fn render(o: &mut Ops, cx: &mut Cx) -> Div {
    let event = o.data["event"].clone();
    if event.is_null() {
        return col().child(o.link("Event not found · All events", "/events", cx));
    }
    let tabs = || o.tabs(&["Configure", "Triggers", "Runs"], cx);
    let header = line()
        .gap(px(2.))
        .child(o.detail_heading("Events", "/events", name(&event), "", cx))
        .when(!o.narrow, |d| d.child(tabs().mr(px(14.))))
        .child(
            o.action("edit", "", cx, |o, _| {
                o.tab = "Configure".into();
                o.open("Guidelines", Value::Null)
            })
            .h(px(24.))
            .aria_label("Edit payload guidelines")
            .child(icon(PENCIL, 16., o.p.muted)),
        )
        .child(o.delete(&event, cx).h(px(24.)));
    let mut page = col().flex_none().gap(px(32.)).child(
        col()
            .gap(px(12.))
            .child(header)
            .when(o.narrow, |d| d.child(tabs())),
    );
    if matches!(o.panel.as_str(), "Delete" | "Delete trigger") {
        // Losing access to a trigger's destination must never turn its delete into an event delete.
        let trigger = o.panel == "Delete trigger";
        return page.child(o.confirm(
            if trigger {
                "Delete trigger"
            } else {
                "Delete Event"
            },
            if trigger {
                trigger_delete_message(&o.data, &o.item)
            } else {
                delete_detail(s(&event["name"]))
            },
            "Delete",
            cx,
            move |o, cx| {
                if trigger {
                    save!(
                        o,
                        cx,
                        delete_events_id_triggers_trigger_id(&o.id, &id(&o.item)),
                        |o, d, cx| {
                            o.notice("Trigger deleted", cx);
                            o.saved(d, cx)
                        }
                    )
                } else {
                    save!(o, cx, delete_events_id(&o.id), |o, _, cx| {
                        o.go("/events".into(), cx);
                        o.notice("Event deleted", cx);
                    })
                }
            },
        ));
    }
    let add = |o: &mut Ops, _: &mut Cx| {
        o.tab = "Triggers".into();
        o.open("Trigger", json!({"assignee":"agent"}))
    };
    match o.tab.as_str() {
        "Runs" => page
            .child(o.runs(cx))
            .when(list(&o.data["triggers"]).is_empty(), |d| {
                d.child(o.primary("+  Add trigger", cx, add))
            }),
        "Triggers" => {
            if o.panel == "Trigger" {
                let body = o.task_form(cx);
                return page.child(o.form(
                    if id(&o.item).is_empty() {
                        "New trigger"
                    } else {
                        "Edit trigger"
                    },
                    body,
                    if id(&o.item).is_empty() {
                        "Create trigger"
                    } else {
                        "Save trigger"
                    },
                    cx,
                    save_trigger,
                ));
            }
            let has_rows = !list(&o.data["triggers"]).is_empty();
            let p = o.p;
            let help = if list(&o.data["projects"]).is_empty() {
                "Each one creates a task in a workspace when this event fires."
            } else {
                "Each one creates a task in a workspace or an issue in a project when this event fires."
            };
            let mut toolbar = line().items_start().gap(px(12.)).child(
                col()
                    .flex_1()
                    .gap(px(2.))
                    .child(text("Triggers", 14., 20., p.ink).font_weight(FontWeight::BOLD))
                    .child(text(help, 12., 16., p.quiet)),
            );
            if has_rows && !o.narrow {
                toolbar = toolbar.child(o.search("triggers", cx));
            }
            let add_button = o
                .primary(if o.narrow { "+" } else { "+  Add trigger" }, cx, add)
                .when(o.narrow, |d| d.w(px(32.)))
                .aria_label("Add trigger")
                .tooltip(ui::tooltip::title("Add trigger (C)"));
            let mut heading = col().gap(px(12.)).child(toolbar.child(add_button));
            if has_rows && o.narrow {
                heading = heading.child(o.search("triggers", cx).w_full());
            }
            page = page.gap_0().child(heading.mt(px(32.)).mb(px(12.)));
            if let Some(error) = o.data["triggerError"].as_str() {
                return page
                    .child(o.note("The triggers didn't load"))
                    .child(o.note(error.to_owned()))
                    .child(o.action("retry-triggers", "Try again", cx, Ops::reload));
            }
            if !has_rows {
                return page.child(col().items_center().gap(px(8.)).child(text("No triggers yet",14.,20.,o.p.ink).font_weight(FontWeight::SEMIBOLD))
                .child(o.note("Firing this event does nothing until a trigger turns it into work. An agent adds one with events createTrigger.").max_w(px(448.)).text_center()).child(o.primary("+  Add trigger",cx,add)));
            }
            let query = o.val("search", cx);
            let q = query.to_lowercase();
            let mut groups = std::collections::BTreeMap::new();
            for v in list(&o.data["triggers"]) {
                let project = v["targetKind"] == "project";
                let place = list(&o.data[if project { "projects" } else { "workspaces" }])
                    .iter()
                    .find(|w| w["id"] == v[if project { "targetId" } else { "workspaceId" }]);
                let label = place.map(name).unwrap_or_else(|| {
                    if project {
                        "Project you cannot see".into()
                    } else {
                        "Workspace you cannot see".into()
                    }
                });
                let fires = list(&o.data["events"])
                    .iter()
                    .find(|e| e["id"] == v["emitEventId"])
                    .map(name)
                    .unwrap_or_default();
                if matches_trigger(v, &label, &fires, &q) {
                    groups
                        .entry((project, label))
                        .or_insert_with(Vec::new)
                        .push((v, fires, place.is_some_and(|w| w["archived"] == true)));
                }
            }
            if groups.is_empty() {
                return page.child(o.note(format!("No trigger matches “{query}”.")));
            }
            let mut body = col();
            let column = |name: &str| text(name.to_owned(), 11., 16.5, p.muted);
            if !o.narrow {
                body = body.child(
                    line()
                        .gap(px(12.))
                        .h(px(24.))
                        .child(column("Task").flex_1().pl(px(46.)))
                        .child(column("Then fires").w(px(160.)))
                        .child(column("Added").w(px(64.)).text_right())
                        .child(div().w(px(32.))),
                );
            }
            for ((project, label), mut rows) in groups {
                let mark = if project {
                    ui::icons::STEP
                } else {
                    ui::icons::WORKSPACE_ICON
                };
                body = body.child(
                    o.group_heading(
                        &label,
                        rows.len(),
                        "",
                        Some(div().child(icon(mark, 14., p.muted))),
                        cx,
                    )
                    .ml(px(-8.))
                    .when(o.narrow, |d| d.mt_0()),
                );
                if o.folded.contains(&label) {
                    continue;
                }
                rows.sort_by(|a, b| s(&b.0["createdAt"]).cmp(s(&a.0["createdAt"])));
                for (v, fires, archived) in rows {
                    let mut item = v.clone();
                    let project = v["targetKind"] == "project";
                    if project {
                        item["workspaceId"] = json!(format!("project:{}", s(&v["targetId"])));
                        item["targetKind"] = Value::Null;
                    }
                    let tip = if s(&v["emitEventId"]).is_empty() {
                        "Fires nothing once done".into()
                    } else if fires.is_empty() {
                        "The event it fired was deleted: edit the trigger to pick another".into()
                    } else {
                        format!("Fires {fires} once its work is done")
                    };
                    let mut info =
                        line().child(text(s(&v["title"]).to_owned(), 13., 20., p.ink).truncate());
                    let actor = who(v);
                    let description = match actor {
                        "Agent · YOLO" => "The agent runs every command without asking",
                        "Human" => "Its task waits for a person",
                        "Agent" => "An agent works on its task",
                        _ => "It makes an issue in the project",
                    };
                    let glyph = match actor {
                        "Human" => ui::icons::PERSON,
                        "Agent" | "Agent · YOLO" => ui::icons::AGENT,
                        _ => ui::icons::STEP,
                    };
                    let who = tipped(
                        div().child(icon(glyph, 14., p.quiet)),
                        format!("actor-{}", id(v)),
                        description.into(),
                    );
                    if actor == "Agent · YOLO" {
                        info = info.child(
                            text("YOLO", 10., 16., 0xb45309).font_weight(FontWeight::SEMIBOLD),
                        );
                    }
                    if archived || v["status"] == "paused" {
                        info=info.child(tipped(o.note("Paused"),format!("pause-{}",id(v)),if v["status"]=="paused"{PAUSED_SINCE_LEFT}else{"The project is archived: it makes nothing until the project is unarchived"}.into()));
                    }
                    let next = if fires.is_empty() && !s(&v["emitEventId"]).is_empty() {
                        "Deleted event".into()
                    } else {
                        fires
                    };
                    if !o.narrow {
                        info = info.child(
                            text(
                                s(&v["body"]).lines().next().unwrap_or_default().to_owned(),
                                12.,
                                16.,
                                p.quiet,
                            )
                            .flex_1()
                            .truncate(),
                        );
                    }
                    let mut content = col().flex_1().child(info);
                    if o.narrow && !next.is_empty() {
                        content = content.child(
                            text(format!("Then fires {next}"), 11., 16., p.quiet).truncate(),
                        );
                    }
                    let can_edit = project || !v["workspaceId"].is_null();
                    let row = o
                        .action(format!("edit-{}", id(v)), "", cx, move |o, _| {
                            if can_edit {
                                o.open("Trigger", item.clone())
                            }
                        })
                        .when(!can_edit, |d| d.cursor_default().tab_stop(false))
                        .aria_label(if can_edit {
                            format!("Edit trigger: {}", s(&v["title"]))
                        } else {
                            s(&v["title"]).to_owned()
                        })
                        .gap(px(12.))
                        .px_0()
                        .pl(px(20.))
                        .flex_1()
                        .h_auto()
                        .min_h(px(40.))
                        .font_weight(FontWeight::NORMAL)
                        .child(who)
                        .child(content)
                        .when(!o.narrow, |d| {
                            d.child(tipped(
                                text(next, 12., 16., p.quiet)
                                    .font_family(ui::fonts::system_mono())
                                    .truncate()
                                    .w(px(160.))
                                    .flex_none(),
                                format!("fires-{}", id(v)),
                                tip,
                            ))
                        })
                        .child(
                            column(&age(&v["createdAt"]))
                                .w(px(64.))
                                .flex_none()
                                .text_right(),
                        );
                    body = body.child(
                        line().group("trigger-row").gap(px(12.)).child(row).child(
                            o.delete_button(v, "Delete trigger", cx)
                                .w(px(32.))
                                .opacity(0.)
                                .group_hover("trigger-row", |d| d.opacity(1.))
                                .focus_visible(|d| d.opacity(1.)),
                        ),
                    );
                }
            }
            page.child(body)
        }
        _ => {
            let value = s(&event["payloadGuidelines"]);
            if o.panel == "Guidelines" {
                let body = o.input("guide", "Guidelines", value, 4, cx).child(o.note("Agents read this before they publish. Name the fields the triggered tasks need."));
                page.child(o.form(
                    "Edit payload guidelines",
                    body,
                    "Save guidelines",
                    cx,
                    save_guidelines,
                ))
            } else {
                page.child(
                    col()
                        .child(
                            text("Payload guidelines", 14., 20., o.p.ink)
                                .font_weight(FontWeight::BOLD),
                        )
                        .child(text("What an agent includes in the payload when it publishes this event.",12.,16.,o.p.quiet).mt(px(2.)))
                        .when(value.is_empty(), |d| {
                            d.child(
                                wrap()
                                    .mt(px(12.))
                                    .gap(px(3.))
                                    .border_1()
                                    .border_dashed()
                                    .border_color(rgb(o.p.line))
                                    .rounded(px(12.))
                                    .px(px(16.))
                                    .py(px(12.))
                                    .child(text("None yet, so agents choose what to send.",12.,16.,o.p.quiet))
                                    .child(
                                        o.action("add-guide", "Add guidelines", cx, |o, _| {
                                            o.open("Guidelines", Value::Null)
                                        })
                                        .px_0()
                                        .h(px(16.)).text_size(px(12.)).line_height(px(16.))
                                        .underline()
                                        .font_weight(FontWeight::BOLD),
                                    ),
                            )
                        })
                        .when(!value.is_empty(), |d| {
                            d.child(o.detail_card().mt(px(12.)).py(px(12.)).child(text(
                                value.to_owned(),
                                14.,
                                20.,
                                if o.p.stage == ui::theme::DARK.stage { 0xd4d4d8 } else { 0x364153 },
                            )))
                        }),
                )
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{fields, reconcile};
    use serde_json::json;

    #[test]
    fn concurrent_edits() {
        let base = json!({"workspaceId":"w","title":"a","body":"b"});
        let mut mine = fields(&base);
        mine["body"] = json!("  draft\n");
        let mut saved = base.clone();
        saved["title"] = json!("remote");
        assert_eq!(
            reconcile(&base, &mut mine, &saved, false).unwrap(),
            json!({"keepOmitted":true,"body":"  draft\n"})
        );
        assert_eq!(mine["title"], "remote");
        saved["body"] = json!("elsewhere");
        assert_eq!(
            reconcile(&base, &mut mine, &saved, true).unwrap_err(),
            json!({"body":"elsewhere"})
        );
        assert_eq!(
            reconcile(&saved, &mut mine, &saved, true).unwrap(),
            json!({"body":"  draft\n"})
        );
        assert_eq!(
            reconcile(&base, &mut fields(&saved), &saved, true).unwrap(),
            json!({})
        );
    }

    #[test]
    fn permissions_and_destinations_move_together() {
        let base = json!({"workspaceId":"w"});
        let moved = json!({"workspaceId":"z","assignee":"human"});
        let mut mine = fields(&base);
        mine["allowAllCommands"] = json!(true);
        assert_eq!(
            reconcile(&base, &mut mine, &moved, true).unwrap_err(),
            moved
        );
        assert_eq!(
            reconcile(&base, &mut mine, &base, true).unwrap(),
            json!({"workspaceId":"w","allowAllCommands":true})
        );
        assert_eq!(
            reconcile(&base, &mut fields(&moved), &mine, true).unwrap_err(),
            json!({"allowAllCommands":true})
        );
        assert_eq!(
            reconcile(&base, &mut fields(&moved), &base, true).unwrap(),
            json!({"workspaceId":"z","assignee":"human","allowAllCommands":false})
        );
        let project = json!({"targetKind":"project","targetId":"p"});
        assert_eq!(
            reconcile(&base, &mut fields(&project), &base, false).unwrap(),
            json!({"targetKind":"project","targetId":"p","keepOmitted":true})
        );
        mine["emitEventId"] = json!("e");
        assert!(reconcile(&base, &mut mine, &project, false).is_err());
        assert_eq!(
            reconcile(&base, &mut mine, &base, true).unwrap()["emitEventId"],
            "e"
        );
    }
    #[test]
    fn project_issues_never_carry_workspace_permissions() {
        let item = serde_json::json!({"workspaceId":"project:abc","assignee":"agent","allowAllCommands":true,"emitEventId":"e"});
        assert_eq!(
            super::task_body(&item, "Title".into(), "Body".into()).unwrap(),
            serde_json::json!({"targetKind":"project","targetId":"abc","title":"Title","body":"Body"})
        );
        assert!(
            super::task_body(
                &serde_json::json!({"workspaceId":"project:"}),
                "T".into(),
                "".into()
            )
            .is_none()
        );
    }
    #[test]
    fn permissions_follow_assignee() {
        let mut v =
            serde_json::json!({"workspaceId":"w","assignee":"human","allowAllCommands":true});
        assert_eq!(
            super::task_body(&v, "title".into(), String::new()).unwrap()["allowAllCommands"],
            false
        );
        v["assignee"] = "agent".into();
        assert_eq!(
            super::task_body(&v, "title".into(), String::new()).unwrap()["allowAllCommands"],
            true
        );
        assert!(super::task_body(&v, String::new(), String::new()).is_none());
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Destination {
    key: String,
    label: String,
    group: String,
    group_id: String,
    project: Option<Value>,
}
impl Destination {
    fn icon(&self, p: Palette, size: f32) -> Svg {
        if let Some(v) = &self.project {
            return crate::screens::team_projects::target_icon(p, v, size);
        }
        icon(
            r#"<path stroke-width="1.75" d="M6.429 9.75L2.25 12l4.179 2.25m0-4.5l5.571 3 5.571-3m-11.142 0L2.25 7.5 12 2.25l9.75 5.25-4.179 2.25m0 0L21.75 12l-4.179 2.25m0 0l4.179 2.25L12 21.75 2.25 16.5l4.179-2.25m11.142 0l-5.571 3-5.571-3"/>"#,
            size,
            p.quiet,
        )
    }
    fn search_text(&self) -> String {
        if self.project.is_some() {
            format!("{}\n{}", self.label, self.group)
        } else {
            self.label.clone()
        }
    }
}
fn destinations(data: &Value, chosen: &str) -> Vec<Destination> {
    let mut items: Vec<_> = list(&data["workspaces"])
        .iter()
        .filter(|w| s(&w["forkOfId"]).is_empty())
        .map(|w| Destination {
            key: id(w),
            label: name(w),
            group: "Workspaces".into(),
            group_id: "workspaces".into(),
            project: None,
        })
        .collect();
    for v in list(&data["projects"]) {
        let key = format!("project:{}", id(v));
        if v["archived"] == true && key != chosen {
            continue;
        }
        items.push(Destination {
            key,
            label: s(&v["title"]).to_owned(),
            group: s(&v["group"]).into(),
            group_id: format!("team:{}", s(&v["teamId"])),
            project: Some(v.clone()),
        })
    }
    items
}
struct TargetChosen(String);
pub(super) struct TargetPicker {
    items: Vec<Destination>,
    picker: ui::picker::Picker,
    projects: bool,
    invalid: bool,
    search: Entity<Editor>,
    button: FocusHandle,
    anchor: Bounds<Pixels>,
    scroll: ScrollHandle,
    initial_focus: bool,
    show: bool,
    p: Palette,
}
impl EventEmitter<TargetChosen> for TargetPicker {}
impl Ops {
    fn trigger_target(&mut self, projects: bool, cx: &mut Cx) -> Div {
        let chosen = s(&self.item["workspaceId"]);
        let items = destinations(&self.data, chosen);
        let selected = items
            .iter()
            .position(|v| v.key == chosen)
            .unwrap_or(items.len());
        let p = self.p;
        let invalid = self.item["missingTarget"] == true;
        let initial_focus = id(&self.item).is_empty();
        let show = self.demo && self.item["showPicker"] == true;
        let view = self.target.get_or_insert_with(|| {
            let view = cx.new(|cx| TargetPicker::new(projects, initial_focus, show, p, cx));
            cx.subscribe(&view, |o, _, selected: &TargetChosen, cx| {
                o.item["workspaceId"] = json!(selected.0);
                o.item["missingTarget"] = json!(false);
                cx.notify()
            })
            .detach();
            view
        });
        view.update(cx, |v, cx| {
            if v.items != items
                || v.picker.selected != selected
                || v.p.stage != p.stage
                || v.invalid != invalid
                || v.projects != projects
            {
                v.picker.selected = selected;
                v.picker.items = items.iter().map(Destination::search_text).collect();
                v.items = items;
                v.projects = projects;
                v.p = p;
                v.invalid = invalid;
                v.search.update(cx, |e, _| e.palette = p);
                cx.notify()
            }
        });
        let help = if chosen.starts_with("project:") {
            "A team's project: each time, an issue in it, not started."
        } else if projects {
            "A workspace gets a task, a project an issue."
        } else {
            "It gets a task each time."
        };
        col()
            .gap(px(6.))
            .child(
                line()
                    .gap(px(4.))
                    .child(text("Create in", 12., 16., p.ink).font_weight(FontWeight::BOLD))
                    .child(text("*", 12., 16., 0xe7000b)),
            )
            .child(view.clone())
            .child(text(help, 11., 18., p.quiet))
            .when(invalid, |d| {
                d.child(
                    text(
                        if projects {
                            "Pick the workspace or project that gets it."
                        } else {
                            "Pick the workspace that gets it."
                        },
                        12.,
                        20.,
                        0xe7000b,
                    )
                    .id("target-error")
                    .role(Role::Alert),
                )
            })
    }
}
impl TargetPicker {
    fn new(
        projects: bool,
        initial_focus: bool,
        show: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Self {
        let label = if projects {
            "Search workspaces and projects"
        } else {
            "Search workspaces"
        };
        let search = cx.new(|cx| {
            let mut e = Editor::new(Mode::Field, label, p, cx);
            e.placeholder = Some(label);
            e
        });
        cx.subscribe(&search, |v, e, event, cx| {
            if matches!(event, EditorEvent::Changed) {
                v.picker.query = e.read(cx).value().to_owned();
                v.picker.active = (!v.picker.rows().is_empty()).then_some(0);
                v.scroll.set_offset(Default::default());
                cx.notify();
            }
        })
        .detach();
        Self {
            items: vec![],
            picker: Default::default(),
            projects,
            invalid: false,
            search,
            button: cx.focus_handle().tab_stop(true),
            anchor: Default::default(),
            scroll: ScrollHandle::new(),
            initial_focus,
            show,
            p,
        }
    }
    fn reveal(&self) {
        let mut group = None;
        let mut offset = 0;
        for (pos, (idx, _)) in self.picker.rows().into_iter().enumerate() {
            let key = &self.items[idx].group_id;
            if group != Some(key) {
                offset += 1;
                group = Some(key)
            }
            if self.picker.active == Some(pos) {
                self.scroll.scroll_to_item(pos + offset);
                break;
            }
        }
    }
    fn toggle(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.picker.open {
            self.picker.open = false;
            w.focus(&self.button, cx)
        } else {
            self.picker.show();
            self.search.update(cx, |e, cx| e.set_value("", cx));
            if self.picker.searchable() {
                w.focus(&self.search.focus_handle(cx), cx)
            } else {
                w.focus(&self.button, cx)
            }
            self.reveal()
        }
        cx.notify()
    }
    fn pick(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.picker.pick(i);
        w.focus(&self.button, cx);
        cx.emit(TargetChosen(self.items[i].key.clone()));
        cx.notify()
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = e.keystroke.key.as_str();
        let m = e.keystroke.modifiers;
        if m.control || m.platform || m.alt {
            return;
        }
        if !self.picker.open {
            if !matches!(k, "down" | "up" | "enter" | "space") {
                return;
            }
            self.toggle(w, cx)
        } else {
            match k {
                "tab" => {
                    self.picker.open = false;
                    cx.notify();
                    return;
                }
                "escape" => self.toggle(w, cx),
                "enter" => {
                    if let Some((i, _)) = self
                        .picker
                        .active
                        .and_then(|a| self.picker.rows().get(a).copied())
                    {
                        self.pick(i, w, cx)
                    }
                }
                "up" | "down" => {
                    self.picker.key(k, std::time::Instant::now());
                    self.reveal()
                }
                _ if !self.picker.searchable()
                    && (matches!(k, "home" | "end") || k.chars().count() == 1) =>
                {
                    self.picker.key(k, std::time::Instant::now());
                    self.reveal()
                }
                _ => return,
            }
        }
        cx.stop_propagation();
        w.prevent_default();
        cx.notify()
    }
}
impl Render for TargetPicker {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        if std::mem::take(&mut self.initial_focus) {
            w.focus(&self.button, cx)
        }
        if std::mem::take(&mut self.show) {
            self.toggle(w, cx)
        }
        let selected = self.items.get(self.picker.selected);
        let placeholder = if self.projects {
            "Select a workspace or a project…"
        } else {
            "Select a workspace…"
        };
        let label = selected
            .map_or(placeholder, |it| it.label.as_str())
            .to_owned();
        let view = cx.entity();
        let open = self.picker.open;
        let mut root = div()
            .relative()
            .id("trigger-target")
            .w_full()
            .capture_key_down(cx.listener(Self::key))
            .on_action(cx.listener(|v, _: &ui::Next, _, cx| {
                v.picker.open = false;
                cx.notify();
                cx.propagate()
            }))
            .on_action(cx.listener(|v, _: &ui::Previous, _, cx| {
                v.picker.open = false;
                cx.notify();
                cx.propagate()
            }))
            .child(
                button(
                    "destination",
                    "Create in",
                    p,
                    cx.listener(|v, _, w, cx| v.toggle(w, cx)),
                )
                .track_focus(&self.button)
                .bg(rgb(if p.stage == ui::theme::DARK.stage {
                    0x09090b
                } else {
                    p.stage
                }))
                .role(Role::ComboBox)
                .aria_expanded(open)
                .aria_value(label.clone())
                .w_full()
                .h(px(42.))
                .px(px(12.))
                .gap(px(8.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(if self.invalid {
                    0xe7000b
                } else if open {
                    p.ink
                } else {
                    p.rail
                }))
                .when_some(selected, |d, i| d.child(i.icon(p, 16.)))
                .child(
                    text(
                        label,
                        14.,
                        20.,
                        if selected.is_some() {
                            p.ink
                        } else if p.stage == ui::theme::DARK.stage {
                            0x52525c
                        } else {
                            0x99a1af
                        },
                    )
                    .flex_1()
                    .min_w_0()
                    .truncate(),
                )
                .when_some(selected.filter(|i| i.project.is_some()), |d, i| {
                    d.child(
                        text(i.group.clone(), 12., 16., p.quiet)
                            .max_w(relative(0.45))
                            .truncate(),
                    )
                })
                .child(icon(
                    if open {
                        r#"<path stroke-width="2.5" d="M5 15l7-7 7 7"/>"#
                    } else {
                        r#"<path stroke-width="2.5" d="M5 9l7 7 7-7"/>"#
                    },
                    12.,
                    p.muted,
                )),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, _, cx| {
                        view.update(cx, |v, cx| {
                            if v.anchor != bounds {
                                v.anchor = bounds;
                                if v.picker.open {
                                    cx.notify()
                                }
                            }
                        })
                    },
                )
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full(),
            );
        if !open {
            return root;
        }
        let rows = self.picker.rows();
        let search = self.picker.searchable();
        let mut list = col()
            .id("target-options")
            .role(Role::ListBox)
            .aria_label(if self.projects {
                "Workspaces and projects"
            } else {
                "Workspaces"
            })
            .min_h_0()
            .max_h(px(288.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        let mut height = 0f32;
        if rows.is_empty() {
            height = 28.;
            let empty = if !self.items.is_empty() {
                "No match"
            } else if self.projects {
                "No workspaces or projects yet"
            } else {
                "No workspaces yet"
            };
            list = list.child(text(empty, 12., 16., p.muted).px(px(8.)).py(px(6.)))
        }
        let mut group = None;
        for (pos, (idx, _)) in rows.into_iter().enumerate() {
            let item = &self.items[idx];
            if group != Some(&item.group_id) {
                group = Some(&item.group_id);
                height += 27.;
                list = list.child(
                    ui::rows::tracked(
                        &item.group.to_uppercase(),
                        10.,
                        0.5,
                        p.muted,
                        FontWeight::BOLD,
                    )
                    .px(px(8.))
                    .pt(px(8.))
                    .h(px(27.))
                    .flex_none()
                    .truncate(),
                )
            }
            height += 28.;
            let checked = idx == self.picker.selected;
            list = list.child(
                button(
                    ("target-row", idx),
                    item.label.clone(),
                    p,
                    cx.listener(move |v, _, w, cx| v.pick(idx, w, cx)),
                )
                .tab_stop(false)
                .role(Role::ListBoxOption)
                .aria_selected(checked)
                .flex_none()
                .h(px(28.))
                .gap(px(8.))
                .px(px(8.))
                .rounded(px(6.))
                .on_mouse_move(cx.listener(move |v, _, _, cx| {
                    if v.picker.active != Some(pos) {
                        v.picker.active = Some(pos);
                        cx.notify()
                    }
                }))
                .when(self.picker.active == Some(pos), |d| {
                    d.bg(rgb(if p.stage == ui::theme::DARK.stage {
                        0x27272a
                    } else {
                        0xf3f4f6
                    }))
                })
                .child(div().size(px(14.)).flex_none().when(checked, |d| {
                    d.child(icon(
                        r#"<path stroke-width="2.5" d="M5 13l4 4L19 7"/>"#,
                        14.,
                        p.ink,
                    ))
                }))
                .child(item.icon(p, 14.))
                .child(
                    text(item.label.clone(), 12., 16., p.ink)
                        .font_weight(if checked {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .flex_1()
                        .truncate(),
                )
                .when(
                    item.project.as_ref().is_some_and(|v| v["archived"] == true),
                    |d| {
                        d.child(
                            text("Archived", 10., 15., p.muted).font_weight(FontWeight::SEMIBOLD),
                        )
                    },
                ),
            )
        }
        let area = ui::picker::place(
            self.anchor,
            Bounds::new(point(px(0.), px(0.)), w.viewport_size()),
            size(
                px(256.),
                px(10. + height.min(288.) + if search { 46. } else { 0. }),
            ),
            None,
            false,
        );
        let menu = col()
            .id("target-menu")
            .occlude()
            .w(area.size.width)
            .max_h(area.size.height)
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(12.))
            .shadow(ui::theme::shadow_lg())
            .p(px(4.))
            .on_mouse_down_out(cx.listener(|v, e: &MouseDownEvent, _, cx| {
                if !v.anchor.contains(&e.position) {
                    v.picker.open = false;
                    cx.notify()
                }
            }))
            .when(search, |d| d.child(self.search.clone()))
            .child(list);
        root = root.child(
            deferred(
                anchored()
                    .position(area.origin)
                    .snap_to_window()
                    .child(menu),
            )
            .with_priority(3),
        );
        root
    }
}

#[std::prelude::v1::test]
fn target_picker_keeps_only_the_current_archive_and_searches_by_team() {
    let data = json!({"workspaces":[{"id":"a","name":"Observatory"},{"id":"f","forkOfId":"a","name":"Fork"}],"projects":[{"id":"1","group":"North","title":"Sky","teamId":"n"},{"id":"2","group":"South","teamId":"s","title":"Light","archived":true}]});
    let targets = destinations(&data, "");
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].key, "a");
    assert_eq!(targets[1].key, "project:1");
    let all = destinations(&data, "project:2");
    assert_eq!(all.len(), 3);
    let mut picker = ui::picker::Picker::default();
    picker.items = all.iter().map(Destination::search_text).collect();
    picker.show();
    picker.query = "south".into();
    assert_eq!(picker.rows()[0].0, 2);
    picker.query = "SKY".into();
    assert_eq!(picker.rows()[0].0, 1);
    picker.query = "none".into();
    assert!(picker.rows().is_empty())
}
