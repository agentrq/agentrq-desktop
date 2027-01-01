// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV004 · The address may use an issue key. Mutations always use its ID.
use super::{account::*, team_project::*, team_projects::*};
fn apply_agent_choice(
    body: &mut Value,
    assignee: &str,
    opened: &crate::model::Pick,
    choice: &crate::model::Pick,
) {
    if assignee == "agent" && choice != opened {
        body["chosenAgent"] = json!(choice.agent);
        body["chosenModel"] = json!(choice.model);
        body["chosenEffort"] = json!(choice.effort);
    }
}
#[std::prelude::v1::test]
fn issue_agent_choices_only_apply_to_explicit_agent_tasks() {
    let mut body = json!({});
    let opened = crate::model::Pick::default();
    let choice = crate::model::Pick {
        agent: "test".into(),
        model: "small".into(),
        ..Default::default()
    };
    apply_agent_choice(&mut body, "agent", &opened, &opened);
    apply_agent_choice(&mut body, "human", &opened, &choice);
    assert_eq!(body, json!({}));
    apply_agent_choice(&mut body, "agent", &opened, &choice);
    assert_eq!(
        body,
        json!({"chosenAgent":"test","chosenModel":"small","chosenEffort":""})
    );
}
fn work(p: &mut Page, issue: &Value, cx: &mut Ctx<Page>) -> View {
    let Some(spaces) = p.read(
        "spaces",
        json!({"workspaces":[{"id":"studio","name":"Studio"}]}),
        request!(r::get_workspaces()),
        cx,
    ) else {
        return p.wait(cx);
    };
    let mut b = col().gap(px(12.));
    if list(&spaces["workspaces"]).is_empty() {
        b = b.child(p.link("New workspace", "/workspaces/new", cx))
    }
    if let Some(space) = list(&spaces["workspaces"])
        .iter()
        .find(|w| w["archivedAt"].is_null() && w["id"].is_string())
    {
        p.choices
            .entry("workspaceId".into())
            .or_insert_with(|| s(&space["id"]).to_owned());
    }
    for w in list(&spaces["workspaces"])
        .iter()
        .filter(|w| w["archivedAt"].is_null())
    {
        let id = s(&w["id"]).to_owned();
        let label = format!(
            "{}{}",
            if p.choices.get("workspaceId") == Some(&id) {
                "✓ "
            } else {
                ""
            },
            s(&w["name"])
        );
        b = b.child(p.button(&label, cx, move |p, _, _| {
            p.choices.insert("workspaceId".into(), id.clone());
        }))
    }
    let title = format!("{} {}", s(&issue["identifier"]), s(&issue["title"]))
        .trim()
        .chars()
        .take(255)
        .collect::<String>();
    b = b.child(p.field("title", "Title", &title, cx));
    b = b.child(p.area("body", "Task description", s(&issue["description"]), cx));
    let assignee = p
        .choices
        .entry("assignee".into())
        .or_insert_with(|| "agent".into())
        .clone();
    let mut who = row();
    for (key, label) in [("agent", "Agent"), ("human", "Human")] {
        who = who.child(p.action(
            ui::forms::Action::Primary,
            key == assignee,
            label,
            cx,
            move |p, _, _| {
                p.choices.insert("assignee".into(), key.into());
            },
        ));
    }
    b = b.child(who);
    if assignee == "agent"
        && let Some(ws) = p.choices.get("workspaceId")
        && let Some(w) = list(&spaces["workspaces"]).iter().find(|v| v["id"] == *ws)
    {
        use crate::agent_picker::{self, Picker, Purpose};
        if p.agent_panel
            .as_ref()
            .is_none_or(|e| e.read(cx).workspace != *ws)
        {
            let agents = serde_json::from_value(w.clone())
                .ok()
                .and_then(crate::records::workspace)
                .map(|v| v.agents)
                .unwrap_or_default();
            let live = agents
                .first()
                .map(agent_picker::reported)
                .unwrap_or_default();
            let picker = cx.new(|cx| {
                Picker::new(
                    ws.clone(),
                    String::new(),
                    Purpose::Task,
                    agents,
                    vec![],
                    live.clone(),
                    live,
                    p.p,
                    cx,
                )
            });
            p.agent_panel = Some(picker);
        }
        b = b.child(agent_picker::embedded(
            p.agent_panel.as_ref().unwrap(),
            p.p,
            cx,
        ));
    }
    if assignee == "agent" {
        for (key, label) in [
            ("clearContext", "Clear context"),
            ("allowAllCommands", "Allow all commands"),
        ] {
            b = b.child(p.toggle(key, label, p.checked(key, false), cx));
        }
    }
    b.child(row().child(p.choose("Cancel", "", cx)).child(p.button(
        "Create task",
        cx,
        |p, _, cx| {
            let Some(ws) = p.choices.get("workspaceId") else {
                p.error = "Choose a workspace.".into();
                return;
            };
            let assignee = p
                .choices
                .get("assignee")
                .map(String::as_str)
                .unwrap_or("agent");
            let title = p.value("title", cx);
            if title.trim().is_empty() {
                p.error = "Enter a title.".into();
                return;
            }
            let mut body = json!({"workspaceId":ws,"assignee":assignee,"title":title.trim()});
            if assignee == "agent" {
                for key in ["clearContext", "allowAllCommands"] {
                    if p.checked(key, false) {
                        body[key] = json!(true)
                    }
                }
            }
            let description = p.value("body", cx);
            if description != s(&p.data["detail"]["issue"]["description"]) {
                body["body"] = json!(description)
            }
            if let Some(panel) = &p.agent_panel
                && panel.read(cx).workspace == *ws
            {
                let picker = panel.read(cx);
                apply_agent_choice(&mut body, assignee, &picker.opened, &picker.draft);
            }
            p.run(
                request!(
                    r::post_teams_team_issues_id_work(
                        &p.segment(2),
                        s(&p.data["detail"]["issue"]["id"]),
                        &Default::default()
                    )
                    .json(&body)
                ),
                |p, v, cx| {
                    if let Some(task) = v["task"]["id"].as_str() {
                        p.go(
                            &format!("/tasks/active/{}/{task}", s(&v["task"]["workspaceId"])),
                            cx,
                        )
                    } else {
                        p.refresh()
                    }
                },
                cx,
            )
        },
    )))
}
fn dependencies(p: &mut Page, data: &Value, kind: &str, cx: &mut Ctx<Page>) -> View {
    let mut b = col().gap(px(if kind == "subIssues" { 16. } else { 8. }));
    let id = s(&data["issue"]["id"]);
    for (key, label) in [
        ("blockedBy", "Blocked by"),
        ("blocks", "Blocks"),
        ("subIssues", "Sub-issues"),
    ] {
        if key != kind {
            continue;
        }
        if key == "subIssues" {
            b = b.child(line(label, 12., 16., p.p.ink).font_weight(FontWeight::SEMIBOLD));
        }
        for i in list(&data[key]) {
            let other = s(&i["id"]);
            let (a, z) = if key == "blocks" {
                (other.to_owned(), id.to_owned())
            } else {
                (id.to_owned(), other.to_owned())
            };
            b = b.child(
                row()
                    .child(p.link(
                        s(&i["identifier"]),
                        format!("/teams/{}/issues/{other}", p.segment(2)),
                        cx,
                    ))
                    .child(p.help(s(&i["title"]).to_owned()))
                    .when(key != "subIssues", |d| {
                        d.child(p.confirm(
                            "Remove",
                            &format!("remove-{a}-{z}"),
                            cx,
                            move |p, cx| {
                                p.run(
                                    request!(r::delete_teams_team_issues_id_blockers_blocker(
                                        &p.segment(2),
                                        &a,
                                        &z
                                    )),
                                    Page::saved,
                                    cx,
                                )
                            },
                        ))
                    }),
            );
        }
        if key == "subIssues" {
            b = b.child(secondary(p, "+  Add a sub-issue", "sub", cx));
            continue;
        }
        if p.mode == key {
            let Some(all) = p.read(
                "all",
                super::team_project::project_issues(),
                request!(r::get_teams_team_issues(&p.segment(2))),
                cx,
            ) else {
                return p.wait(cx);
            };
            for i in list(&all["issues"]).iter().filter(|i| i["id"] != id) {
                let other = s(&i["id"]);
                let (a, z) = if key == "blocks" {
                    (other.to_owned(), id.to_owned())
                } else {
                    (id.to_owned(), other.to_owned())
                };
                b = b.child(p.button(
                    &format!("{} · {}", s(&i["identifier"]), s(&i["title"])),
                    cx,
                    move |p, _, cx| {
                        p.run(
                            request!(
                                r::post_teams_team_issues_id_blockers(
                                    &p.segment(2),
                                    &a,
                                    &Default::default()
                                )
                                .json(&json!({"blockerId":z}))
                            ),
                            Page::saved,
                            cx,
                        )
                    },
                ))
            }
            b = b.child(p.choose("Cancel", "", cx))
        }
    }
    b
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let team = p.segment(2);
    let Some(data) = p.read(
        "detail",
        json!({"issue":issue_example()}),
        request!(r::get_teams_team_issues_id(&team, &p.segment(4))),
        cx,
    ) else {
        return p.wait(cx);
    };
    let issue = &data["issue"];
    let id = s(&issue["id"]).to_owned();
    let v = issue["version"].as_i64().unwrap_or_default();
    let project = format!("/teams/{team}/projects/{}", s(&issue["projectId"]));
    let mut b = col().gap(px(12.));
    let jump = project.clone() + "?tab=issues";
    let header = row()
        .items_start()
        .flex_nowrap()
        .child(
            col()
                .flex_1()
                .min_w_0()
                .gap(px(if p.small { 14. } else { 4. }))
                .when(p.small, |d| d.pt(px(9.)))
                .child(
                    row()
                        .child(
                            control(
                                p,
                                "issue-project",
                                s(&issue["projectName"]),
                                cx,
                                move |p, cx| p.go(&jump, cx),
                            )
                            .child(project_icon(p, issue, 14.))
                            .child(p.help(s(&issue["projectName"]).to_owned())),
                        )
                        .child(line("/", 12., 16., p.p.muted))
                        .child(p.help(s(&issue["identifier"]).to_owned())),
                )
                .child(
                    control(p, "issue-title", "Edit issue", cx, |p, _| {
                        p.set_mode("edit")
                    })
                    .child(p.page_title(s(&issue["title"]))),
                ),
        )
        .child(primary(
            p,
            if p.small {
                "Work on it"
            } else {
                "Work on it in my workspace"
            },
            "work",
            cx,
        ));
    match p.mode.as_str() {
        "link" => {
            let body = links(p, &data, true, cx);
            return dialog(p, "Add a link", body, cx);
        }
        "work" => b = b.child(work(p, issue, cx)),
        "edit" => b = b.child(issue_form(p, issue.clone(), cx)),
        "sub" => {
            b = b.child(issue_form(
                p,
                json!({"projectId":issue["projectId"],"parentId":id}),
                cx,
            ))
        }
        _ => {
            let del = id.clone();
            let panel = properties_panel(p, &data, cx);
            b = col()
                .gap(px(12.))
                .child(document(p, &issue["description"], cx))
                .child(dependencies(p, &data, "subIssues", cx).mt(px(30.)))
                .child(section_title(p, "Worked on by", list(&data["tasks"]).len()).mt(px(28.)));
            if list(&data["tasks"]).is_empty() {
                b = b.child(
                    p.help(
                        "No one yet. Use Work on it above, and your workspace's agent picks it up.",
                    )
                    .mt(px(8.)),
                );
            }
            for t in list(&data["tasks"]) {
                let task = s(&t["taskId"]).to_owned();
                let issue = id.clone();
                b = b.child(
                    div().id(format!("task-row-{task}")).child(
                        row()
                            .child(status_mark(p, s(&t["status"])))
                            .child(p.avatar(&t["owner"], 16., cx))
                            .child(p.help(s(&t["workspace"]["name"]).to_owned()))
                            .child(p.link(
                                s(&t["title"]),
                                format!(
                                    "/teams/{team}/tasks/active/{}/{task}",
                                    s(&t["workspace"]["workspaceId"])
                                ),
                                cx,
                            ))
                            .child(p.confirm(
                                "Unlink task",
                                &format!("task-{task}"),
                                cx,
                                move |p, cx| {
                                    p.run(
                                        request!(r::delete_teams_team_issues_id_tasks_task(
                                            &p.segment(2),
                                            &issue,
                                            &task
                                        )),
                                        Page::saved,
                                        cx,
                                    )
                                },
                            )),
                    ),
                );
            }
            b = b.child(links(p, &data, true, cx).mt(px(36.)));
            let Some(history) = p.read(
                "history",
                json!({"activities":[{"actor":{"name":"Kai Patel"},"action":"created"}]}),
                request!(r::get_teams_team_issues_id_history(&team, &id)),
                cx,
            ) else {
                return p.wait(cx);
            };
            b = b.child(
                line("History", 12., 16., p.p.ink)
                    .font_weight(FontWeight::SEMIBOLD)
                    .mt(px(24.)),
            );
            let entries = list(&history["activities"]);
            if !entries.is_empty() {
                b = b.child(
                    p.sections
                        .rows("issue-history", entries.len(), 18., 12.)
                        .render(|index| {
                            let a = &entries[index];
                            row()
                                .id(("issue-actor", index))
                                .gap(px(6.))
                                .when(a["actor"].is_object(), |d| {
                                    d.child(p.avatar(&a["actor"], 16., cx))
                                })
                                .child(p.help(format!(
                                    "{} · {} {}",
                                    s(&a["actor"]["name"]),
                                    history_phrase(a),
                                    s(&a["createdAt"])
                                )))
                                .into_any_element()
                        }),
                );
            }
            let cursor = s(&history["nextCursor"]).to_owned();
            if !cursor.is_empty() {
                b = b.child(p.button("Load more", cx, move |p, _, cx| {
                    p.run(
                        request!(
                            r::get_teams_team_issues_id_history(&team, &id)
                                .query("cursor", &cursor)
                        ),
                        |p, v, _| append(&mut p.data["history"], "activities", v),
                        cx,
                    )
                }))
            }
            let actions =
                row()
                    .child(secondary(p, "Edit issue", "edit", cx))
                    .child(if p.mode == "delete" {
                        p.confirm("Delete issue", "delete", cx, move |p, cx| {
                            let back = project.clone();
                            p.run(
                                request!(
                                    r::delete_teams_team_issues_id(&p.segment(2), &del)
                                        .query("version", v)
                                ),
                                move |p, _, cx| p.go(&back, cx),
                                cx,
                            )
                        })
                    } else {
                        secondary(p, "Delete issue", "delete", cx)
                    });
            b = b.child(actions);
            b = if p.compact {
                col().gap(px(32.)).child(panel).child(b)
            } else {
                div()
                    .flex()
                    .gap(px(40.))
                    .child(b.flex_1().min_w_0())
                    .child(panel)
            };
        }
    }
    match p.mode.as_str() {
        "edit" => dialog(p, "Edit issue", b, cx),
        "sub" => dialog(p, "New sub-issue", b, cx),
        "work" => dialog(p, "Work on it in my workspace", b, cx),
        _ => p.with_header(header, b),
    }
}
use gpui::{FontWeight, div, rgb};

fn history_phrase(a: &Value) -> String {
    let to = s(&a["to"]);
    let from = s(&a["from"]);
    let workspace = s(&a["workspace"]);
    let link = ["linkTitle", "linkUrl", "to"]
        .iter()
        .map(|k| s(&a[k]))
        .find(|v| !v.is_empty())
        .unwrap_or("a link");
    match s(&a["action"]) {
        "created" => "created the issue".into(),
        "statusChanged" => format!("moved it to {}", label(to)),
        "priorityChanged" => format!("set the priority to {}", label(to)),
        "assigneeChanged" if to.is_empty() => "removed the assignee".into(),
        "assigneeChanged" => format!("set the assignee to {to}"),
        "projectChanged" => format!("moved it to {to}"),
        "milestoneChanged" if to.is_empty() => format!("took it out of {from}"),
        "milestoneChanged" => format!("added it to {to}"),
        "parentChanged" if to.is_empty() => "made it a top-level issue".into(),
        "parentChanged" => format!("made it a sub-issue of {to}"),
        "taskLinked" => format!("started a task on it in {workspace}"),
        "taskUnlinked" => format!("unlinked its task in {workspace}"),
        "linkAdded" => format!("linked {link}"),
        "linkRemoved" => format!("removed the link {link}"),
        "blockedByAdded" => format!("marked it blocked by {to}"),
        "blockedByRemoved" => format!("marked it no longer blocked by {from}"),
        "blocksAdded" => format!("marked it as blocking {to}"),
        "blocksRemoved" => format!("marked it no longer blocking {from}"),
        _ => "edited it".into(),
    }
}
#[test]
fn history_names_work_and_changes() {
    for (action, to, phrase) in [
        ("created", "", "created the issue"),
        ("assigneeChanged", "", "removed the assignee"),
        ("statusChanged", "notstarted", "moved it to Not started"),
        ("linkAdded", "Build", "linked Build"),
        ("parentChanged", "DES-4", "made it a sub-issue of DES-4"),
        ("priorityChanged", "high", "set the priority to High"),
        ("unknown", "", "edited it"),
    ] {
        assert_eq!(history_phrase(&json!({"action":action,"to":to})), phrase);
    }
}
fn properties_panel(p: &mut Page, data: &Value, cx: &mut Ctx<Page>) -> View {
    let i = &data["issue"];
    let mut out = col().gap(px(2.)).when(!p.compact, |d| {
        d.w(px(288.))
            .pl(px(24.))
            .border_l_1()
            .border_color(rgb(if p.dark { p.p.line } else { 0xf3f4f6 }))
            .child(
                line("Properties", 12., 16., p.p.ink)
                    .font_weight(FontWeight::SEMIBOLD)
                    .mb(px(6.)),
            )
    });
    for (key, name, display) in [
        ("assignee", "Assignee", s(&i["assignee"]["name"]).to_owned()),
        ("status", "Status", label(s(&i["status"]))),
        ("priority", "Priority", label(s(&i["priority"]))),
        ("milestoneId", "Milestone", s(&i["milestoneName"]).into()),
        ("projectId", "Project", s(&i["projectName"]).into()),
        (
            "parentId",
            "Parent",
            s(&data["parent"]["identifier"]).into(),
        ),
        ("blockedBy", "Blocked by", String::new()),
        ("blocks", "Blocks", String::new()),
        ("dueDate", "Due date", display_day(s(&i["dueDate"]))),
        ("created", "Created", s(&i["createdBy"]["name"]).into()),
    ] {
        if p.compact && key == "created" {
            continue;
        }
        let dependency = matches!(key, "blockedBy" | "blocks");
        let target = if dependency || matches!(key, "status" | "priority" | "assignee") {
            key
        } else {
            "edit"
        };
        let value = if display.is_empty() {
            match key {
                "parentId" => "No parent",
                "assignee" => "Unassigned",
                "milestoneId" => "No milestone",
                "created" => "·",
                "dueDate" => "Set date",
                _ => "+  Add",
            }
            .into()
        } else {
            display
        };
        let row = div()
            .flex()
            .items_center()
            .min_h(px(28.))
            .child(p.help(name).w(px(88.)).flex_none());
        let item = control(
            p,
            format!("property-{key}"),
            format!("{name} {value}"),
            cx,
            move |p, _| {
                if key != "created" {
                    p.set_mode(if p.mode == target { "" } else { target });
                }
            },
        )
        .min_w_0()
        .flex_1()
        .h(px(28.))
        .tooltip(ui::tooltip::title(value.clone()))
        .when(key == "assignee" || key == "created", |d| {
            d.child(p.avatar(
                &i[if key == "created" {
                    "createdBy"
                } else {
                    "assignee"
                }],
                16.,
                cx,
            ))
        })
        .when(key == "status", |d| {
            d.child(status_mark(p, s(&i["status"])))
        })
        .when(key == "priority", |d| {
            d.child(priority_mark(p, s(&i["priority"])))
        })
        .when(key == "projectId", |d| d.child(project_icon(p, i, 14.)))
        .when(key == "milestoneId", |d| {
            d.child(ui::icons::icon(
                r#"<path stroke-width="2" d="M12 2L22 12L12 22L2 12Z"/>"#,
                14.,
                p.p.muted,
            ))
        })
        .when(key == "dueDate", |d| {
            d.child(ui::icons::icon(
                r#"<path stroke-width="1.75" d="M3 5h18v16H3zM3 10h18M8 3v4m8-4v4"/>"#,
                14.,
                p.p.muted,
            ))
        })
        .child(
            line(
                value,
                12.,
                16.,
                if dependency { p.p.quiet } else { p.p.ink },
            )
            .truncate(),
        );
        out = out.child(row.child(item));
        if dependency
            && (!list(&data[key]).is_empty() || p.mode == key || p.mode.starts_with("remove-"))
        {
            out = out.child(dependencies(p, data, key, cx));
        }
        if p.mode == key && matches!(key, "status" | "priority" | "assignee") {
            let mut options = Vec::<(String, String)>::new();
            if key == "assignee" {
                if !roster(p, cx) {
                    return p.wait(cx);
                }
                options.push(("".into(), "Unassigned".into()));
                options.extend(
                    list(&p.data["roster"]["members"])
                        .iter()
                        .map(|m| (s(&m["userId"]).into(), s(&m["name"]).into())),
                );
            } else {
                let values = if key == "status" {
                    &STATUS[..6]
                } else {
                    PRIORITY
                };
                options.extend(values.iter().map(|v| (v.to_string(), label(v))));
            }
            for (value, name) in options {
                let field = if key == "assignee" {
                    "assigneeUserId"
                } else {
                    key
                };
                let patch = json!({(field):value,"version":i["version"]});
                let id = s(&i["id"]).to_owned();
                out = out.child(
                    control(
                        p,
                        format!("pick-{key}-{value}"),
                        name.clone(),
                        cx,
                        move |p, cx| {
                            p.run(
                                request!(
                                    r::patch_teams_team_issues_id(
                                        &p.segment(2),
                                        &id,
                                        &Default::default()
                                    )
                                    .json(&patch)
                                ),
                                Page::saved,
                                cx,
                            )
                        },
                    )
                    .pl(px(88.))
                    .h(px(26.))
                    .child(p.help(name)),
                )
            }
        }
    }
    out
}
