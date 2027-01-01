// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V032 · Keep each task's owning workspace when displaying a whole fork family.
use super::*;
pub(super) use ui::icons::ANALYTICS as STATS;
use ui::icons::SETTINGS;
pub(super) use ui::icons::{SKILLS, TERMINAL};
pub(super) fn active(path: &str) -> &str {
    if query(path, "scheduled") == "true" {
        "scheduled"
    } else {
        match query(path, "filter") {
            s @ ("notstarted" | "pending" | "ongoing" | "completed" | "scheduled") => s,
            _ => "active",
        }
    }
}
fn sections(filter: &str) -> &'static [(&'static str, &'static str)] {
    match filter {
        "pending" => &[("pending", "pending")],
        "notstarted" => &[("notstarted", "notstarted")],
        "scheduled" => &[("cron", "cron")],
        "completed" => &[("completed", "completed,rejected")],
        "ongoing" => &[("ongoing", "ongoing,blocked")],
        _ => &[
            ("ongoing", "ongoing,blocked"),
            ("notstarted", "notstarted"),
            ("cron", "cron"),
            ("recent", "completed,rejected"),
        ],
    }
}
async fn read(
    api: Api,
    id: String,
    team: String,
    filter: String,
    limit: usize,
) -> ApiResult<Value> {
    if !team.is_empty() {
        let tasks = r::get_teams_team_id_tasks(&team).send(&api).await?;
        return Ok(json!({"tasks":tasks.tasks}));
    }
    let ws = r::get_workspaces_id(&id)
        .send(&api)
        .await?
        .workspace
        .unwrap_or_default();
    let parent = ws
        .fork_of_id
        .as_ref()
        .filter(|v| !v.is_empty())
        .unwrap_or(&id);
    let mut tasks = Vec::new();
    for (group, status) in sections(&filter) {
        let request = r::get_workspaces_id_tasks(parent)
            .query("withForks", true)
            .query("limit", if *group == "recent" { 10 } else { limit });
        let request = if *status == "pending" {
            request.query("filter", "pending_approval")
        } else {
            request.query("status", status)
        };
        tasks.extend(request.send(&api).await?.tasks.unwrap_or_default());
    }
    let session = r::get_workspaces_id_session(&id)
        .send(&api)
        .await
        .ok()
        .and_then(|s| s.session);
    let machines = if ws.agent_connected != Some(true) {
        r::get_machines()
            .send(&api)
            .await
            .ok()
            .and_then(|m| m.machines)
    } else {
        None
    };
    Ok(json!({"workspace":ws,"tasks":tasks,"session":session,"machines":machines}))
}
fn available(m: &Value) -> bool {
    m["enabled"] == true && m["online"] == true && m["needsConfirmation"] != true
}
fn held_machine<'a>(machines: &'a [Value], session: &Value) -> Option<&'a Value> {
    let live = matches!(string(session, "status"), "starting" | "running");
    let any = machines.iter().any(available);
    machines.iter().find(|m| {
        m["enabled"] == true
            && m["online"] == true
            && m["needsConfirmation"] == true
            && (!any || live && session["machineId"] == m["id"])
    })
}
fn launch_params(
    machine: &str,
    agent: &str,
    agents: &[Value],
    allowed: bool,
    fields: [String; 3],
) -> Result<Value, String> {
    let gateway = agent != "claude-code";
    if machine.is_empty() || agent.is_empty() || !screens::launch_value("agent", agent) {
        return Err("Pick what to run.".into());
    }
    let mut body = json!({"machineId":machine,"kind":if gateway{"acp-gateway"}else{"claude-code"},"cols":100,"rows":30});
    if gateway {
        body["agent"] = json!(agent);
        if agents
            .iter()
            .any(|a| a["id"] == agent && a["unverified"] == true)
        {
            if !allowed {
                return Err("Confirm installing this agent without a checksum.".into());
            }
            body["allowUnverified"] = json!(true);
        }
    }
    for (key, value) in [
        "model",
        "effort",
        if gateway { "mode" } else { "autocompact" },
    ]
    .into_iter()
    .zip(fields)
    {
        let v = value.trim();
        if !screens::launch_value(key, v) {
            return Err(format!(
                "Check the {key} value. The daemon cannot accept it."
            ));
        }
        if !v.is_empty() {
            body[key] = json!(v)
        }
    }
    Ok(body)
}
fn launcher(t: &mut Desktop, id: &str, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    if t.demo && t.work.data.is_none() {
        t.work.data = Some(data.clone())
    }
    let machines = list(data, "machines");
    let empty = list(data, "tasks").is_empty() && !t.board.tasks.iter().any(|v| v.key.space == id);
    let mut panel = column()
        .items_center()
        .gap(px(8.))
        .child(
            row()
                .size(px(64.))
                .justify_center()
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(p.line))
                .bg(rgb(p.stage))
                .shadow(ui::theme::shadow_sm())
                .mb(px(12.))
                .child(icon(workspace_settings::TABS[1].2, 32., p.muted)),
        )
        .child(
            text(
                if empty {
                    "Start your first agent"
                } else {
                    "Agent is Offline"
                },
                20.,
                28.,
                p.button,
            )
            .font_weight(FontWeight::BLACK),
        );
    if machines.is_empty() {
        return panel
            .child(
                text(
                    "This workspace is offline. Set up a machine to run its agent.",
                    14.,
                    22.,
                    p.quiet,
                )
                .text_center(),
            )
            .child(
                button(
                    "setup",
                    "Set up a machine",
                    Palette {
                        line: p.accent,
                        ..p
                    },
                    cx,
                    |t, _, _| t.visit("/machines".into()),
                )
                .mt(px(24.))
                .bg(rgb(p.accent))
                .w_full()
                .max_w(px(420.))
                .h(px(38.))
                .rounded(px(4.))
                .justify_center()
                .child(caps("Set up a machine", p.stage)),
            );
    }
    panel = panel.child(hint(
        "No agent is running here. Start one on your machine.",
        p,
    ));
    if let Some(held) = held_machine(machines, &data["session"]) {
        let name = held["name"]
            .as_str()
            .filter(|n| !n.is_empty())
            .unwrap_or(string(held, "hostname"));
        panel = panel
            .child(text(
                format!("Agent Offline. {name} waits to be confirmed."),
                11.,
                16.5,
                0xe7000b,
            ))
            .child(link(
                "Confirm the machine",
                format!("/machines/{}", string(held, "id")),
                p,
                cx,
            ));
    }
    let mut options = actions();
    for m in machines {
        let key = string(m, "id");
        if available(m) {
            let selected = t.work.get("machine") == key;
            let machine = key.to_owned();
            options = options.child(chip(string(m, "name"), selected, p, cx, move |t, _, _| {
                if selected {
                    return;
                }
                t.work.set("machine", &machine);
                if let Some(d) = t.work.data.as_mut() {
                    d["catalogue"] = Value::Null;
                }
            }))
        } else {
            let why = if m["online"] != true {
                "Offline"
            } else if m["enabled"] == false {
                "Disabled"
            } else {
                "Confirm the machine"
            };
            options = options.child(link(
                format!("{} · {why}", string(m, "name")),
                format!("/machines/{key}"),
                p,
                cx,
            ))
        }
    }
    panel = panel.child(options.child(link("Machines", "/machines", p, cx)));
    let machine = t.work.get("machine").to_string();
    if machines
        .iter()
        .any(|m| available(m) && string(m, "id") == machine)
    {
        if let Some(space) = t.board.space(id).filter(|s| s.directory.is_empty()) {
            if space.parent.is_empty() {
                return panel.child(hint("This workspace has no working directory, so there is nowhere on the machine to run.",p))
                    .child(link("Set one in workspace settings",format!("/workspaces/{id}/settings"),p,cx));
            }
            if let Some(parent) = t
                .board
                .space(&space.parent)
                .filter(|s| s.directory.is_empty())
            {
                return panel.child(hint(format!("This fork's folder is made from {0}'s, and {0} has no working directory.",parent.name),p))
                    .child(link(format!("Set one in {}'s settings",parent.name),format!("/workspaces/{}/settings",parent.id),p,cx));
            }
        }
        if let Some(space) = t
            .board
            .space(id)
            .filter(|s| !s.parent.is_empty() && s.directory.is_empty())
        {
            let note = t
                .board
                .space(&space.parent)
                .filter(|s| !s.directory.is_empty())
                .map_or_else(
                    || "a folder will be made for this fork".into(),
                    |s| format!("a folder will be made from {}", s.directory),
                );
            panel = panel.child(hint(format!("Runs in a folder of its own — {note}"), p));
        }
        let catalogue = &data["catalogue"];
        let agent = catalogue["selected"]
            .as_str()
            .unwrap_or("claude-code")
            .to_string();
        let agents = list(catalogue, "agents");
        let adding = catalogue["open"] == true;
        let key = machine.clone();
        let mut rail = actions().child(chip(
            "Claude Code",
            agent == "claude-code" && t.work.get("last-acp").is_empty(),
            p,
            cx,
            |t, _, cx| {
                if !t.work.get("last-acp").is_empty() {
                    t.work.replace("Model", "", cx);
                    t.work.set("last-acp", "");
                }
                if let Some(d) = &mut t.work.data {
                    d["catalogue"] = Value::Null;
                }
            },
        ));
        if agent != "claude-code" {
            rail = rail.child(hint(agent.clone(), p))
        }
        panel = panel.child(
            rail.child(chip("Add an agent", adding, p, cx, move |t, _, cx| {
                if let Some(d) = &mut t.work.data {
                    if adding && d["catalogue"]["loading"] != true {
                        d["catalogue"]["open"] = json!(false);
                        return;
                    }
                    if adding {
                        return;
                    }
                    d["catalogue"]["open"] = json!(true);
                    d["catalogue"]["loading"] = json!(!t.demo);
                    d["catalogue"]["allowed"] = json!(false);
                }
                if t.demo {
                    return;
                }
                t.work.revision += 1;
                if t.registry.is_empty() {
                    t.dispatch(Command::Registry)
                }
                t.work.replace("Search agents", "", cx);
                let machine = key.clone();
                t.run_request(
                    move |api| async move {
                        let result = r::get_machines_id_acp_agents(&machine).send(&api).await;
                        Ok(match result {
                            Ok(v) => json!({"agents":v.agents}),
                            Err(_) => json!({"failed":true}),
                        })
                    },
                    false,
                    {
                        let machine = key.clone();
                        move |t, v, _| {
                            if t.work.get("machine") == machine
                                && let Some(d) = &mut t.work.data
                                && d["catalogue"]["loading"] == true
                            {
                                d["catalogue"]["loading"] = json!(false);
                                d["catalogue"]["agents"] = v["agents"].clone();
                                d["catalogue"]["failed"] = v["failed"].clone();
                            }
                        }
                    },
                    cx,
                )
            })),
        );
        if adding {
            if catalogue["loading"] == true {
                return panel.child(hint("Loading…", p));
            }
            if catalogue["failed"] == true {
                panel = panel.child(hint("Could not load this machine’s agents.", p))
            }
            let mut all = t.registry.clone();
            all.extend(agents.iter().map(|v| {
                let id = string(v, "id").to_owned();
                let name = v["name"].as_str().unwrap_or(&id).to_string();
                (id, name)
            }));
            panel = panel.child(field_row(t, "Search agents", "", 1, p, cx));
            let choices =
                super::super::composer::agent_options(&all, &t.work.value("Search agents", cx));
            if choices.is_empty() {
                return panel.child(hint("No match", p));
            }
            let mut rows = column()
                .id("launch-choices")
                .max_h(px(224.))
                .overflow_y_scroll();
            for (id, name) in choices {
                rows = rows.child(
                    button(
                        format!("launch-{id}"),
                        name.clone(),
                        p,
                        cx,
                        move |t, _, cx| {
                            if let Some(d) = &mut t.work.data {
                                d["catalogue"]["open"] = json!(false);
                                d["catalogue"]["selected"] = json!(id);
                                d["catalogue"]["allowed"] = json!(false);
                            }
                            t.work.set("last-acp", &id);
                            t.work.replace("Model", "", cx);
                            t.work.replace("Mode", "", cx);
                        },
                    )
                    .p(px(6.))
                    .child(name),
                )
            }
            return panel.child(rows);
        }
        if catalogue["selected"].is_null() && !t.work.get("last-acp").is_empty() {
            return panel.child(hint("Pick what to run.", p));
        }
        let allowed = catalogue["allowed"] == true;
        if agent != "claude-code"
            && agents
                .iter()
                .any(|a| a["id"] == agent && a["unverified"] == true)
        {
            let weak = cx.weak_entity();
            let selected = agent.clone();
            panel = panel.child(ui::forms::Toggle::CheckBox.render(
                "launch-consent",
                &screens::install_warning(&agent),
                allowed,
                p,
                move |on, _, cx| {
                    let _ = weak.update(cx, |t, cx| {
                        if let Some(d) = &mut t.work.data
                            && d["catalogue"]["selected"] == selected
                        {
                            d["catalogue"]["allowed"] = json!(on);
                            cx.notify()
                        }
                    });
                },
            ));
        }
        let names = [
            "Model",
            "Effort",
            if agent == "claude-code" {
                "Autocompact"
            } else {
                "Mode"
            },
        ];
        for k in names {
            panel = panel.child(field_row(t, k, "", 1, p, cx))
        }
        let fields = names.map(|k| t.work.value(k, cx));
        let payload = match launch_params(&machine, &agent, agents, allowed, fields) {
            Ok(v) => v,
            Err(why) => return panel.child(hint(why, p)),
        };
        if t.work.saving {
            return panel.child(hint("Starting…", p));
        }
        let ws = id.to_string();
        panel = panel.child(chip("Start agent", true, p, cx, move |t, _, cx| {
            if t.work.get("machine") != machine {
                return;
            }
            t.save(
                call!(r::post_workspaces_id_agent(&ws, &Default::default()).json(&payload)),
                |t, v, _| {
                    if let Some(id) = v["session"]["id"].as_str() {
                        t.visit(format!("/sessions/{id}"))
                    }
                },
                cx,
            )
        }));
    }
    panel
}
#[std::prelude::v1::test]
fn held_session_and_launch_consent() {
    let machines = json!([{"id":"one","online":true,"enabled":true},{"id":"held","online":true,"enabled":true,"needsConfirmation":true}]);
    let all = machines.as_array().unwrap();
    assert!(held_machine(all, &Value::Null).is_none());
    assert!(held_machine(&all[1..], &Value::Null).is_some());
    assert!(held_machine(all, &json!({"machineId":"held","status":"running"})).is_some());
    assert!(held_machine(all, &json!({"machineId":"held","status":"stopped"})).is_none());
    let agents = [json!({"id":"unsafe","unverified":true})];
    let params = |id, on, model: &str| {
        launch_params(
            "m",
            id,
            &agents,
            on,
            [model.to_string(), "".into(), " slow ".into()],
        )
    };
    for id in ["", "--flag", "unsafe"] {
        assert!(params(id, false, "").is_err())
    }
    assert!(params("safe", true, "--flag").is_err());
    let v = params("unsafe", true, " model ").unwrap();
    assert_eq!(v["allowUnverified"], true);
    assert_eq!(v["model"], "model");
    assert_eq!(v["mode"], "slow");
    assert_eq!(v["kind"], "acp-gateway");
    let v = params("claude-code", true, "").unwrap();
    assert_eq!(v["autocompact"], "slow");
    for key in ["agent", "allowUnverified", "mode", "model", "effort"] {
        assert!(v.get(key).is_none())
    }
    assert!(
        params("safe", true, "")
            .unwrap()
            .get("allowUnverified")
            .is_none()
    );
}
// Only invalidate a workspace feed when a list field changes, not for each
// conversation token on the live stream.
fn stamp(board: &Board, id: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    let root = board
        .space(id)
        .filter(|w| !w.parent.is_empty())
        .map_or(id, |w| w.parent.as_str());
    let spaces = board
        .spaces
        .iter()
        .filter(|w| w.id == root || w.parent == root)
        .map(|w| {
            (&w.id, &w.name, w.connected, w.queued).hash(&mut h);
            w.id.as_str()
        })
        .collect::<HashSet<_>>();
    for v in &board.tasks {
        if spaces.contains(v.key.space.as_str()) {
            (
                &v.key,
                &v.title,
                &v.status,
                v.pending,
                v.order.to_bits(),
                v.human,
                v.yolo,
            )
                .hash(&mut h)
        }
    }
    h.finish()
}
fn menu(task: &Task, p: Palette, cx: &Cx) -> Div {
    let key = &task.key;
    let path = format!("/workspaces/{}/tasks/{}", key.space, key.id);
    let mut d = actions().child(link("Open", &path, p, cx)).child(
        ui::copy::button(
            "copy-link",
            "Copy link",
            format!("agentrq://{}", path.trim_start_matches('/')),
            p,
        )
        .caption("Copy link")
        .h(px(27.))
        .px(px(10.))
        .text_size(px(11.)),
    );
    let picked = task.clone();
    d = d.child(chip("More actions", false, p, cx, move |t, _, _| {
        t.selected = picked.key.clone();
        t.picked = Some(picked.clone());
        t.popup = Some(Popup::Task);
        t.work.set("row", "");
    }));
    let path = format!("/workspaces/{}/tasks/{}", key.space, key.id);
    if task.status == "cron" {
        d = d
            .child(link("Edit", format!("{path}/edit"), p, cx))
            .child(link("Instances", format!("{path}/instances"), p, cx));
    } else {
        for (status, name) in [
            ("notstarted", "Reopen"),
            ("ongoing", "Start"),
            ("completed", "Complete"),
            ("rejected", "Reject"),
        ] {
            if task.status == status {
                continue;
            }
            let k = key.clone();
            d = d.child(chip(name, false, p, cx, move |t, _, cx| {
                t.save(
                    call!(
                        r::patch_workspaces_id_tasks_task_id_status(
                            &k.space,
                            &k.id,
                            &Default::default()
                        )
                        .json(&json!({"status":{"value":status}}))
                    ),
                    |t, _, _| t.work.set("row", ""),
                    cx,
                )
            }));
        }
    }
    let picked = task.clone();
    d.child(chip("Delete", false, p, cx, move |t, _, _| {
        t.selected = picked.key.clone();
        t.picked = Some(picked.clone());
        t.popup = Some(Popup::Delete);
        t.work.set("row", "");
    }))
}
fn task_path(team: &str, key: &Key, status: &str, path: &str) -> String {
    let mut to = if status == "cron" && !team.is_empty() {
        format!("{team}/tasks/scheduled/{}/{}", key.space, key.id)
    } else {
        format!("{team}/workspaces/{}/tasks/{}", key.space, key.id)
    };
    if status == "cron" {
        to.push_str("/instances");
    }
    if let Some((_, query)) = path.split_once('?') {
        to.push('?');
        to.push_str(query);
    }
    to
}
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    let id = segment(&t.path, "workspaces");
    let team = segment(&t.path, "teams");
    let filter = active(&t.path).to_owned();
    if team.is_empty() && !t.demo && !t.work.saving && !t.work.loading && t.work.error.is_empty() {
        let current = stamp(&t.board, &id).to_string();
        if t.work.get("stamp") != current {
            t.work.set("stamp", current);
            t.work.refresh()
        }
    }
    let limit = t.work.get("limit").parse::<usize>().unwrap_or(10);
    let (i, s, f) = (id.clone(), team.clone(), filter.clone());
    let demo = json!({"machines":[{"id":"m0","name":"Observatory","online":true,"enabled":true}]});
    let demo = t
        .work
        .data
        .as_ref()
        .filter(|_| t.demo)
        .cloned()
        .unwrap_or(demo);
    let Some(data) = t.load(demo, move |api| read(api, i, s, f, limit), cx) else {
        return t.workspace_pending("Loading workspace context…", p);
    };
    let ws = &data["workspace"];
    let owned = t.board.space(&id).cloned();
    let space = owned.as_ref();
    let parent = ws["forkOfId"]
        .as_str()
        .unwrap_or_else(|| space.map_or("", |s| s.parent.as_str()));
    let root = if parent.is_empty() { &id } else { parent };
    let connected = space.map_or(ws["agentConnected"] == true, |s| s.connected);
    if connected && !parent.is_empty() && team.is_empty() {
        let redirect = format!("/workspaces/{parent}");
        let current = t.path.clone();
        let desktop = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = desktop.update(cx, |t, cx| {
                if t.path == current {
                    t.path = redirect;
                    t.route_changed();
                    t.dismiss();
                    cx.notify()
                }
            });
        });
        return hint("Loading workspace context…", p);
    }
    let asking = team.is_empty() && space.map_or(ws["agentAsking"] == true, |s| s.asking);
    let question = asking && !t.work.task_question(&id);
    t.watch_terminal(&id, false, question, team.is_empty() && !connected, cx);
    let name = ws["name"]
        .as_str()
        .unwrap_or_else(|| space.map_or(id.as_str(), |s| s.name.as_str()));
    let readonly = !team.is_empty() || ws["archivedAt"].is_string();
    let prefix = if team.is_empty() {
        String::new()
    } else {
        format!("/teams/{team}")
    };
    let home = format!("{prefix}/workspaces/{root}");
    let mut title = row()
        .gap(px(12.))
        .min_w_0()
        .flex_1()
        .child(
            div()
                .size(px(10.))
                .rounded_full()
                .id("workspace-status")
                .role(Role::Status)
                .aria_label(if asking {
                    "Waiting for you in its terminal"
                } else if connected {
                    "Agent Online"
                } else {
                    "Agent Offline"
                })
                .bg(rgb(if asking {
                    p.pending
                } else if connected {
                    0x00c950
                } else {
                    p.muted
                })),
        )
        .child(heading(name.to_lowercase(), small, p));
    if !parent.is_empty() {
        title = title.child(link("Parent", &home, p, cx))
    }
    let mut tabs = bar(p);
    for (view, svg) in task_list::VIEWS {
        if view == "kanban" && (t.work.stack || !team.is_empty())
            || view == "pending" && !team.is_empty()
        {
            continue;
        }
        let to = if view == "kanban" {
            format!("{home}/board")
        } else {
            format!("{home}?filter={view}")
        };
        tabs = tabs.child(
            button(
                view,
                if view == "kanban" {
                    "Kanban board"
                } else {
                    label(view)
                },
                p,
                cx,
                move |t, _, _| t.visit(to.clone()),
            )
            .w(px(30.))
            .h(px(28.))
            .justify_center()
            .when(view == filter, |d| {
                d.bg(rgb(p.stage)).shadow(ui::theme::shadow_sm())
            })
            .child(icon(svg, 14., if view == filter { p.ink } else { p.quiet })),
        );
    }
    let mut tools = row().gap(px(8.)).when(!t.work.stack, |d| {
        d.child(workspace_settings::search_hint(p))
    });
    let mut show_filters = None;
    if !small {
        tools = tools.child(tabs.mr(px(8.)))
    } else {
        for (label, svg) in [("Search tasks", SEARCH), ("Filters", ui::icons::FILTERS)] {
            tools = tools.child(
                button(label, label, p, cx, move |t, _, _| {
                    if label == "Filters" {
                        t.work
                            .set("filters", (!t.work.enabled("filters", false)).to_string())
                    } else {
                        t.popup = Some(Popup::Find)
                    }
                })
                .size(px(32.))
                .justify_center()
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(p.line))
                .bg(rgb(p.stage))
                .child(icon(svg, 14., p.quiet)),
            );
        }
        if t.work.enabled("filters", false) {
            show_filters = Some(tabs)
        }
    }
    if team.is_empty() {
        for (label, svg, to) in [
            ("Analytics", STATS, format!("{home}/analytics")),
            (
                "Skills",
                SKILLS,
                format!("/workspaces/{id}/settings?tab=skills"),
            ),
            (
                "Start an agent",
                TERMINAL,
                format!("/workspaces/{id}?start=agent"),
            ),
            ("Settings", SETTINGS, format!("/workspaces/{id}/settings")),
        ] {
            if readonly && label != "Analytics"
                || label == "Start an agent" && (!small || connected)
            {
                continue;
            }
            tools = tools.child(
                button(label, label, p, cx, move |t, _, _| t.visit(to.clone()))
                    .size(px(32.))
                    .justify_center()
                    .border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(p.stage))
                    .shadow(ui::theme::shadow_sm())
                    .child(icon(svg, 14., p.quiet)),
            )
        }
    }
    if !readonly {
        tools = tools.child(div().h(px(16.)).w(px(1.)).bg(rgb(p.line)));
        let new = new_task(&id, parent);
        tools = tools.child(
            button(
                "new",
                "New task",
                Palette { line: p.ink, ..p },
                cx,
                move |t, _, _| t.visit(new.clone()),
            )
            .gap(px(8.))
            .h(px(32.))
            .px(px(12.))
            .bg(rgb(p.ink))
            .child(icon(ui::icons::ADD, 14., p.stage))
            .when(!small, |d| {
                d.child(caps("New Task", p.stage).font_weight(FontWeight::BOLD))
            }),
        );
    }
    let mut page = column()
        .size_full()
        .p(px(if small { 24. } else { 16. }))
        .gap(px(16.))
        .child(
            div()
                .flex()
                .when(small, |d| d.flex_col())
                .gap(px(12.))
                .mb(px(16.))
                .child(title)
                .child(tools),
        );
    page = page
        .children(show_filters)
        .when(ws["archivedAt"].is_string(), |d| {
            d.child(hint("Archived Workspace • Read Only", p))
        });
    let offline = !readonly && !connected;
    let start = small && offline && query(&t.path, "start") == "agent";
    let fork_page = !parent.is_empty() && !readonly;
    let split = fork_page
        || !small && !readonly && (!connected || list(&data, "tasks").is_empty() && !t.demo);
    if start {
        let to = home.clone();
        return page.child(
            scroll("start-agent")
                .gap(px(16.))
                .child(
                    button("back", "Back to tasks", p, cx, move |t, _, _| {
                        t.visit(to.clone())
                    })
                    .child(caption("‹ Back to tasks", p)),
                )
                .child(launcher(t, &id, &data, p, cx)),
        );
    }
    if question {
        page = page.child(
            t.question_row(
                &crate::conversation::agent_name(t.board.space(&id), &t.registry, "claude-code"),
                None,
                small,
                p,
                cx,
            )
            .mx(px(if small { -24. } else { -16. }))
            .mb(px(-16.))
            .px(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(rgb(if t.dark { 0x733e0a } else { 0xfff085 }))
            .bg(if t.dark {
                rgba(0x4320044d)
            } else {
                rgba(0xfefce8ff)
            }),
        );
    } else if let Some(sid) = data["session"]["id"].as_str().filter(|s| !s.is_empty()) {
        page = page.child(link("Open terminal", format!("/sessions/{sid}"), p, cx))
    }
    if connected
        && !readonly
        && team.is_empty()
        && let Some(space) = t.board.space(&id)
    {
        for a in space.agents.iter().filter(|a| a.modes.len() > 1) {
            let mut modes = actions().child(caption(format!("{} · Mode", a.name), p));
            for (mode, name) in &a.modes {
                let active = mode == &a.mode;
                let (ws, agent, mode) = (id.clone(), a.id.clone(), mode.clone());
                modes = modes.child(chip(name.clone(), active, p, cx, move |t, _, cx| {
                    if active
                        || !t.board.space(&ws).is_some_and(|s| {
                            s.connected
                                && s.current(&agent).is_some_and(|a| {
                                    a.modes.len() > 1 && a.modes.iter().any(|m| m.0 == mode)
                                })
                        })
                    {
                        return;
                    }
                    let body = r::PostWorkspacesIdAgentModeBody {
                        agent: Some(agent.clone()),
                        mode: Some(mode.clone()),
                        ..Default::default()
                    };
                    t.save(
                        call!(r::post_workspaces_id_agent_mode(&ws, &body)),
                        |_, _, _| {},
                        cx,
                    )
                }))
            }
            page = page.child(modes);
            if let Some(note) = a.mode_notes.get(&a.mode) {
                page = page.child(hint(note.clone(), p))
            }
        }
    }
    if !connected && !question {
        page = page.children(terminal_text::last_screen(t, p, cx));
    }
    let mut feed = scroll(&t.path)
        .track_scroll(t.scrolls.entry(t.path.clone()).or_default())
        .gap(px(16.));

    let mut tasks: Vec<Task> = list(&data, "tasks")
        .iter()
        .filter_map(|v| serde_json::from_value(v.clone()).ok())
        .filter_map(crate::records::summary)
        .collect();
    if t.demo {
        tasks = t.board.tasks.clone()
    }
    if !team.is_empty() {
        tasks.retain(|v| {
            v.key.space == root
                || t.board
                    .space(&v.key.space)
                    .is_some_and(|w| w.parent == root)
        })
    }
    let details = list(&data, "tasks")
        .iter()
        .map(|item| (string(item, "id"), item))
        .collect::<HashMap<_, _>>();
    let detail = |task: &Task| {
        details
            .get(task.key.id.as_str())
            .copied()
            .unwrap_or(&Value::Null)
    };
    for &(status, allowed) in sections(&filter) {
        let mut group = tasks
            .iter()
            .filter(|task| {
                if status == "pending" {
                    task.pending || (!t.demo && team.is_empty())
                } else {
                    allowed.split(',').any(|s| task.status == s)
                }
            })
            .collect::<Vec<_>>();
        match status {
            "recent" | "completed" => {
                group.sort_by(|a, b| {
                    string(detail(b), "updatedAt").cmp(string(detail(a), "updatedAt"))
                });
                if status == "recent" {
                    if group.is_empty() {
                        continue;
                    }
                    group.truncate(3);
                }
            }
            "ongoing" => group.sort_by(|a, b| b.order.total_cmp(&a.order)),
            "notstarted" => group.sort_by(|a, b| a.order.total_cmp(&b.order)),
            "cron" => group.sort_by_cached_key(|task| scheduled_task_instances::due(detail(task))),
            _ => {}
        }
        let mut section = column().flex_shrink_0().child(
            row()
                .gap(px(12.))
                .mb(px(6.))
                .child(
                    caps(
                        if status == "recent" {
                            "Recently Completed"
                        } else {
                            label(status)
                        },
                        p.quiet,
                    )
                    .font_weight(FontWeight::SEMIBOLD),
                )
                .child(badge(group.len(), p)),
        );
        if group.is_empty() {
            section = section.child(
                card(p)
                    .bg(rgba(0))
                    .shadow_none()
                    .border_dashed()
                    .p(px(16.))
                    .child(hint(
                        format!("No {} tasks found.", label(status).to_lowercase()),
                        p,
                    )),
            )
        }
        let visible = t
            .sections
            .rows(format!("workspace-{status}"), group.len(), 40., 0.);
        section = section.child(visible.render(|index| {
            let task = group[index];
            let mut section = column();
            let key = task.key.clone();
            let fork = t.board.space(&key.space).filter(|w| !w.parent.is_empty());
            let path = task_path(&prefix, &key, &task.status, &t.path);
            let open = t.work.get("row") == key.id;
            let more = key.id.clone();
            let picked = (*task).clone();
            let fork_label = fork.map(|w| {
                row()
                    .gap(px(4.))
                    .child(icon(icons::FORK, 10., p.quiet))
                    .child(hint(
                        w.name.rsplit('-').next().unwrap_or("").to_lowercase(),
                        p,
                    ))
            });
            section = section.child(
                row()
                    .id(format!("task-{more}"))
                    .relative()
                    .group("workspace-task")
                    .h(px(if task.status == "cron" || small && fork.is_some() {
                        48.
                    } else {
                        40.
                    }))
                    .gap(px(8.))
                    .child(
                        button(path.clone(), task.title.clone(), p, cx, move |t, _, _| {
                            t.visit(path.clone())
                        })
                        .when(!readonly, |d| {
                            d.on_mouse_down(
                                gpui::MouseButton::Right,
                                cx.listener(move |t, _, _, cx| {
                                    t.selected = picked.key.clone();
                                    t.picked = Some(picked.clone());
                                    t.popup = Some(Popup::Task);
                                    cx.notify()
                                }),
                            )
                        })
                        .min_w_0()
                        .flex_1()
                        .gap(px(10.))
                        .child(div().size(px(6.)).rounded_full().bg(rgb(
                            if task.status == "cron" {
                                0x22d3ee
                            } else {
                                task.tone().color(p)
                            },
                        )))
                        .child(
                            div()
                                .flex()
                                .when(small || task.status == "cron", |d| d.flex_col())
                                .when(!small && task.status != "cron", |d| {
                                    d.items_center().gap(px(12.))
                                })
                                .flex_1()
                                .min_w_0()
                                .child(
                                    text(
                                        task.title.clone(),
                                        13.,
                                        20.,
                                        if status == "recent" {
                                            p.quiet
                                        } else {
                                            p.button
                                        },
                                    )
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate()
                                    .when(!small && task.status != "cron", |d| d.flex_1()),
                                )
                                .when(task.status == "cron", |d| {
                                    d.child(text(
                                        scheduled_task_instances::relative_due(detail(task)),
                                        9.,
                                        14.,
                                        p.quiet,
                                    ))
                                })
                                .children(fork_label),
                        )
                        .child(hint(task.age.to_lowercase(), p)),
                    )
                    .when(!readonly, |d| {
                        d.child(
                            button("more", "Task actions", p, cx, move |t, _, _| {
                                t.work.set("delete", "");
                                t.work.set("row", if open { "" } else { &more })
                            })
                            .absolute()
                            .right_0()
                            .bg(rgb(p.stage))
                            .p(px(5.))
                            .opacity(0.)
                            .group_hover("workspace-task", |d| d.opacity(1.))
                            .focus_visible(|d| d.opacity(1.))
                            .child("⋯"),
                        )
                    }),
            );
            if open && !readonly {
                section = section.child(menu(task, p, cx))
            }
            section.into_any_element()
        }));
        if status != "recent" && group.len() >= limit && team.is_empty() {
            section = section.child(chip("Load more", false, p, cx, move |t, _, _| {
                t.work.set("limit", (limit + 10).to_string());
                t.work.refresh()
            }))
        }
        feed = feed.child(section)
    }
    if !split {
        return page.child(feed);
    }
    let side = if offline {
        launcher(t, &id, &data, p, cx)
    } else if !tasks.is_empty() {
        column().items_center().gap(px(8.))
            .child(text("Select a task",20.,28.,p.button).font_weight(FontWeight::BLACK))
            .child(text("Choose a task from the list to view its details, conversation history, and take actions.",14.,22.75,p.quiet)
                .max_w(px(420.)).text_center().whitespace_normal().font_weight(FontWeight::MEDIUM))
    } else {
        let to = new_task(&id, parent);
        column()
            .items_center()
            .gap(px(12.))
            .child(heading("No tasks yet", true, p))
            .child(hint(
                "Agent is connected and ready. Create your first task to see the agent in action.",
                p,
            ))
            .child(chip("Create First Task", true, p, cx, move |t, _, _| {
                t.visit(to.clone())
            }))
    };
    if fork_page {
        return page.child(
            scroll("fork-agent")
                .p(px(if small { 8. } else { 32. }))
                .child(side),
        );
    }
    page.child(
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(px(16.))
            .child(
                column()
                    .w(px(368.))
                    .flex_none()
                    .border_r_1()
                    .border_color(rgb(p.line))
                    .pr(px(16.))
                    .child(feed),
            )
            .child(
                scroll("agent-pane")
                    .mt(px(16.))
                    .p(px(32.))
                    .bg(if t.dark {
                        rgba(0x18181b80)
                    } else {
                        rgb(0xf9fafb)
                    })
                    .border_dashed()
                    .border_1()
                    .border_color(rgb(p.line))
                    .rounded(px(4.))
                    .child(div().flex_1())
                    .child(side)
                    .child(div().flex_1()),
            ),
    )
}
#[test]
fn fork_destinations_and_filters() {
    assert_eq!(new_task("f", "p"), "/workspaces/p/tasks/new?fork=f");
    assert_eq!(new_task("p", ""), "/workspaces/p/tasks/new");
    assert_eq!(active("/workspaces/p?scheduled=true"), "scheduled");
    assert_eq!(active("/workspaces/p?filter=ongoing"), "ongoing");
    assert_eq!(sections(active("/workspaces/p?filter=unknown")).len(), 4);
    assert_eq!(fork_name("Sky Lab", &Board::default()), "sky-lab-fork001");
}

#[test]
fn live_workspace_scope() {
    let mut b = Board::demo();
    let start = stamp(&b, "w0");
    b.tasks.push(Task {
        key: Key {
            space: "other".into(),
            id: "x".into(),
        },
        ..Default::default()
    });
    assert_eq!(stamp(&b, "w0"), start);
    b.tasks[0].status = "completed".into();
    assert_ne!(stamp(&b, "w0"), start);
    assert_eq!(stamp(&b, "w1"), stamp(&b, "w0"))
}

#[test]
fn schedule_links_preserve_filters() {
    let k = Key {
        space: "f".into(),
        id: "x".into(),
    };
    assert_eq!(
        task_path("", &k, "cron", "/workspaces/p?filter=scheduled"),
        "/workspaces/f/tasks/x/instances?filter=scheduled"
    );
    assert_eq!(
        task_path("/teams/t", &k, "cron", ""),
        "/teams/t/tasks/scheduled/f/x/instances"
    );
    assert_eq!(task_path("", &k, "ongoing", ""), "/workspaces/f/tasks/x");
}
