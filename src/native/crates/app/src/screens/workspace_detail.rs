// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V032 · Keep each task's owning workspace when displaying a whole fork family.
use super::*;
pub(super) const STATS: &str =
    r#"<path d="M7 12l3-3 3 3 4-4M8 21l4-4 4 4M3 4h18M4 4h16v12a1 1 0 01-1 1H5a1 1 0 01-1-1V4z"/>"#;
pub(super) const SKILLS: &str = r#"<path d="M12 11v10C9 19 6 19 3 19V9c4 0 7 1 9 2 2-1 5-2 9-2v10c-3 0-6 0-9 2M15 2v5m-2-2h5M8 4v3M6 5h4"/>"#;
const SETTINGS: &str = workspace_settings::TABS[0].2;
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
    for (_, status) in sections(&filter) {
        let request = r::get_workspaces_id_tasks(parent)
            .query("withForks", true)
            .query("limit", limit);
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
    let machines = if session.is_none() && ws.agent_connected != Some(true) {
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
fn launcher(t: &mut Desktop, id: &str, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let mut panel = card(p)
        .p(px(24.))
        .gap(px(12.))
        .child(heading("Agent is Offline", true, p))
        .child(hint("Start an agent on a connected machine.", p));
    let machines = list(data, "machines");
    let mut options = actions();
    for m in machines {
        let key = string(m, "id");
        if m["online"] == true {
            options = options.child(choice(t, "machine", string(m, "name"), key, "", p, cx))
        } else {
            options = options.child(link(
                format!("{} · Offline", string(m, "name")),
                format!("/machines/{key}"),
                p,
                cx,
            ))
        }
    }
    panel = panel.child(options.child(link("Machines", "/machines", p, cx)));
    let machine = t.work.get("machine").to_string();
    if !machine.is_empty() {
        let ws = id.to_string();
        panel=panel.child(field_row(t,"Agent kind","",1,p,cx)).child(field_row(t,"Model","",1,p,cx))
        .child(chip("Start agent",true,p,cx,move|t,_,cx|{
            let payload=json!({"machineId":machine,"kind":t.work.value("Agent kind",cx),"model":t.work.value("Model",cx),"cols":100,"rows":30});
            t.save(call!(r::post_workspaces_id_agent(&ws,&Default::default()).json(&payload)),|t,v,_|{
                if let Some(id)=v["session"]["id"].as_str(){t.visit(format!("/sessions/{id}"))}
            },cx)
        }));
    }
    panel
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
fn menu(t: &Desktop, task: &Task, p: Palette, cx: &Cx) -> Div {
    let key = &task.key;
    let path = format!("/workspaces/{}/tasks/{}", key.space, key.id);
    let mut d = actions().child(link("Open", &path, p, cx)).child(chip(
        "Copy link",
        false,
        p,
        cx,
        move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(format!(
                "agentrq://{}",
                path.trim_start_matches('/')
            )))
        },
    ));
    if t.board.task(key).is_some() {
        let selected = key.clone();
        d = d.child(chip("More actions", false, p, cx, move |t, _, _| {
            t.selected = selected.clone();
            t.popup = Some(Popup::Task);
            t.work.set("row", "");
        }))
    }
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
    let k = key.clone();
    let confirm = t.work.get("delete") == k.id;
    d.child(chip(
        if confirm { "Confirm delete" } else { "Delete" },
        false,
        p,
        cx,
        move |t, _, cx| {
            if !confirm {
                t.work.set("delete", &k.id);
                return;
            }
            t.save(
                call!(r::delete_workspaces_id_tasks_task_id(&k.space, &k.id)),
                |t, _, _| {
                    t.work.set("row", "");
                    t.work.set("delete", "")
                },
                cx,
            )
        },
    ))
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
    let limit = t.work.get("limit").parse::<usize>().unwrap_or(50);
    let (i, s, f) = (id.clone(), team.clone(), filter.clone());
    let demo = json!({"machines":[{"id":"m0","name":"Observatory","online":true}]});
    let Some(data) = t.load(demo, move |api| read(api, i, s, f, limit), cx) else {
        return t.pending(p);
    };
    let ws = &data["workspace"];
    let owned = t.board.space(&id).cloned();
    let space = owned.as_ref();
    let parent = ws["forkOfId"]
        .as_str()
        .unwrap_or_else(|| space.map_or("", |s| s.parent.as_str()));
    let root = if parent.is_empty() { &id } else { parent };
    let connected = space.map_or(ws["agentConnected"] == true, |s| s.connected);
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
        .child(div().size(px(10.)).rounded_full().bg(rgb(if connected {
            0x00c950
        } else {
            p.muted
        })))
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
            .when(view == filter, |d| d.bg(rgb(p.stage)).shadow_sm())
            .child(icon(svg, 14., if view == filter { p.ink } else { p.quiet })),
        );
    }
    let mut tools = row()
        .gap(px(8.))
        .when(!t.work.stack, |d| {
            d.child(workspace_settings::search_hint(p))
        })
        .child(
            button("search", "Search tasks", p, cx, |t, _, _| {
                let on = t.work.get("search") == "yes";
                t.work.set("search", if on { "" } else { "yes" })
            })
            .p(px(4.))
            .child(icon(SEARCH, 14., p.quiet)),
        );
    if !small {
        tools = tools.child(tabs)
    } else {
        tools = tools.child(chip("Filters", false, p, cx, |t, _, _| {
            let open = t.work.enabled("filters", false);
            t.work.set("filters", (!open).to_string())
        }));
        if t.work.enabled("filters", false) {
            title = title.child(tabs)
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
            ("Settings", SETTINGS, format!("/workspaces/{id}/settings")),
        ] {
            if readonly && label == "Skills" {
                continue;
            }
            tools = tools.child(
                button(label, label, p, cx, move |t, _, _| t.visit(to.clone()))
                    .size(px(32.))
                    .justify_center()
                    .border_1()
                    .border_color(rgb(p.line))
                    .shadow_sm()
                    .child(icon(svg, 14., p.quiet)),
            )
        }
    }
    if !readonly {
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
            .child(icon(PLUS, 16., p.stage))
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
    let search = if t.work.get("search") == "yes" {
        page = page.child(t.field("Search tasks", "", 1, p, cx));
        t.work.value("Search tasks", cx).to_lowercase()
    } else {
        String::new()
    };
    if let Some(sid) = data["session"]["id"].as_str() {
        page = page.child(link("Open terminal", format!("/sessions/{sid}"), p, cx))
    }
    let mut feed = scroll(&t.path)
        .track_scroll(t.scrolls.entry(t.path.clone()).or_default())
        .gap(px(16.));
    if !readonly && !connected {
        feed = feed.child(launcher(t, &id, &data, p, cx))
    }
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
    for &(status, allowed) in sections(&filter) {
        let group = tasks
            .iter()
            .filter(|task| {
                (if status == "pending" {
                    task.pending || !t.demo
                } else {
                    allowed.split(',').any(|s| task.status == s)
                }) && task.title.to_lowercase().contains(&search)
            })
            .collect::<Vec<_>>();
        let mut section = column().flex_shrink_0().child(
            row()
                .gap(px(12.))
                .mb(px(12.))
                .child(caps(label(status), p.quiet).font_weight(FontWeight::SEMIBOLD))
                .child(badge(group.len(), p)),
        );
        if group.is_empty() {
            section = section.child(card(p).border_dashed().p(px(16.)).child(hint(
                format!("No {} tasks found.", label(status).to_lowercase()),
                p,
            )))
        }
        for task in &group {
            let key = task.key.clone();
            let fork = t.board.space(&key.space).filter(|w| !w.parent.is_empty());
            let path = format!("{prefix}/workspaces/{}/tasks/{}", key.space, key.id);
            let open = t.work.get("row") == key.id;
            let more = key.id.clone();
            let selected = key.clone();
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
                    .h(px(if small && fork.is_some() { 48. } else { 40. }))
                    .gap(px(8.))
                    .child(
                        button(path.clone(), task.title.clone(), p, cx, move |t, _, _| {
                            t.visit(path.clone())
                        })
                        .when(!readonly, |d| {
                            d.on_mouse_down(
                                gpui::MouseButton::Right,
                                cx.listener(move |t, _, _, cx| {
                                    if t.board.task(&selected).is_some() {
                                        t.selected = selected.clone();
                                        t.popup = Some(Popup::Task)
                                    } else {
                                        t.work.set("row", &selected.id)
                                    }
                                    cx.notify()
                                }),
                            )
                        })
                        .min_w_0()
                        .flex_1()
                        .gap(px(10.))
                        .child(
                            div()
                                .size(px(6.))
                                .rounded_full()
                                .bg(rgb(task.tone().color(p))),
                        )
                        .child(
                            div()
                                .flex()
                                .when(small, |d| d.flex_col())
                                .when(!small, |d| d.items_center().gap(px(12.)))
                                .flex_1()
                                .min_w_0()
                                .child(
                                    text(task.title.clone(), 13., 20., p.button)
                                        .font_weight(FontWeight::MEDIUM)
                                        .truncate()
                                        .when(!small, |d| d.flex_1()),
                                )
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
                            .invisible()
                            .group_hover("workspace-task", |d| d.visible())
                            .focus_visible(|d| d.visible())
                            .child("⋯"),
                        )
                    }),
            );
            if open && !readonly {
                section = section.child(menu(t, task, p, cx))
            }
        }
        if group.len() >= limit {
            section = section.child(chip("Load more", false, p, cx, move |t, _, _| {
                t.work.set("limit", (limit + 50).to_string());
                t.work.refresh()
            }))
        }
        feed = feed.child(section)
    }
    page.child(feed)
}
#[test]
fn fork_destinations_and_filters() {
    assert_eq!(new_task("f", "p"), "/workspaces/p/tasks/new?fork=f");
    assert_eq!(new_task("p", ""), "/workspaces/p/tasks/new");
    assert_eq!(active("/workspaces/p?scheduled=true"), "scheduled");
    assert_eq!(active("/workspaces/p?filter=ongoing"), "ongoing");
    assert_eq!(sections(active("/workspaces/p?filter=unknown")).len(), 3);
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
