// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV004 · The address may use an issue key. Mutations always use its ID.
use super::{account::*, team_project::*, team_projects::*};
fn work(p: &mut Page, issue: &Value, cx: &mut Ctx<Page>) -> View {
    let Some(spaces) = p.read(
        "spaces",
        json!({"workspaces":[{"id":"studio","name":"Studio"}]}),
        request!(r::get_workspaces()),
        cx,
    ) else {
        return p.wait(cx);
    };
    let mut b = col()
        .gap(px(12.))
        .child(p.heading("Work on it in my workspace"));
    if list(&spaces["workspaces"]).is_empty() {
        b = b.child(p.link("New workspace", "/workspaces/new", cx))
    }
    for w in list(&spaces["workspaces"]) {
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
    for (key, label) in [
        ("title", "Title"),
        ("assignee", "Assignee"),
        ("chosenAgent", "Agent"),
        ("chosenModel", "Model"),
        ("chosenEffort", "Effort"),
    ] {
        b = b.child(p.field(
            key,
            label,
            if key == "title" {
                s(&issue["title"])
            } else {
                ""
            },
            cx,
        ))
    }
    b = b.child(p.area("body", "Task description", s(&issue["description"]), cx));
    for (key, label) in [
        ("clearContext", "Clear context"),
        ("allowAllCommands", "Allow all commands"),
    ] {
        b = b.child(p.toggle(key, label, p.checked(key, false), cx));
    }
    b.child(row().child(p.choose("Cancel","",cx)).child(p.button("Create task",cx,|p,_,cx|{
    let Some(ws)=p.choices.get("workspaceId")else{p.error="Choose a workspace.".into();return};
    let mut body=json!({"workspaceId":ws,"allowAllCommands":p.checked("allowAllCommands",false),"clearContext":p.checked("clearContext",false)});
    for key in ["title","body","chosenAgent","chosenModel","chosenEffort","assignee"]{
        let v=p.value(key,cx);if !v.is_empty(){body[key]=json!(v)}
    }
    p.run(request!(r::post_teams_team_issues_id_work(&p.segment(2),s(&p.data["detail"]["issue"]["id"]),&Default::default()).json(&body)),|p,v,cx|{
       if let Some(task)=v["task"]["id"].as_str(){p.go(&format!("/tasks/active/{}/{task}",s(&v["task"]["workspaceId"])),cx)}else{p.refresh()}
    },cx)
 })))
}
fn dependencies(p: &mut Page, data: &Value, cx: &mut Ctx<Page>) -> View {
    let mut b = col().gap(px(8.));
    let id = s(&data["issue"]["id"]);
    for (key, label) in [
        ("blockedBy", "Blocked by"),
        ("blocks", "Blocks"),
        ("subIssues", "Sub-issues"),
    ] {
        b = b.child(p.heading(label));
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
            b = b.child(p.choose("Add sub-issue", "sub", cx));
            continue;
        }
        if p.mode == key {
            let Some(all) = p.read(
                "all",
                json!({"issues":[]}),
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
        } else {
            b = b.child(p.choose("Add issue", key, cx))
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
    let mut b = col()
        .gap(px(12.))
        .child(p.link(s(&issue["projectName"]), project.clone(), cx));
    if let Some(parent) = data["parent"]["id"].as_str() {
        b = b.child(p.link(
            s(&data["parent"]["title"]),
            format!("/teams/{team}/issues/{parent}"),
            cx,
        ))
    }
    match p.mode.as_str() {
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
            b = b
                .child(
                    row()
                        .child(p.choose("Edit issue", "edit", cx))
                        .child(p.choose("Work on it in my workspace", "work", cx))
                        .child(p.confirm("Delete issue", "delete", cx, move |p, cx| {
                            let back = project.clone();
                            p.run(
                                request!(
                                    r::delete_teams_team_issues_id(&p.segment(2), &del)
                                        .query("version", v)
                                ),
                                move |p, _, cx| p.go(&back, cx),
                                cx,
                            )
                        })),
                )
                .child(document(p, &issue["description"], cx))
                .child(dependencies(p, &data, cx))
                .child(links(p, &data, true, cx))
                .child(p.heading("Tasks"));
            if list(&data["tasks"]).is_empty() {
                b = b.child(p.help("No tasks yet."))
            }
            for t in list(&data["tasks"]) {
                let task = s(&t["taskId"]).to_owned();
                let issue = id.clone();
                b = b.child(
                    row()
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
                );
            }
            let Some(history) = p.read(
                "history",
                json!({"activities":[{"actor":{"name":"Kai Patel"},"action":"Created the issue"}]}),
                request!(r::get_teams_team_issues_id_history(&team, &id)),
                cx,
            ) else {
                return p.wait(cx);
            };
            b = b.child(p.heading("Activity"));
            let entries = list(&history["activities"]);
            if !entries.is_empty() {
                b = b.child(
                    p.sections
                        .rows("issue-history", entries.len(), 18., 12.)
                        .render(|index| {
                            let a = &entries[index];
                            p.help(format!(
                                "{} · {} {}",
                                s(&a["actor"]["name"]),
                                s(&a["action"]),
                                s(&a["createdAt"])
                            ))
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
        }
    }
    p.layout(
        s(&issue["title"]),
        &format!(
            "{} · {} · {} · {}",
            s(&issue["identifier"]),
            s(&issue["status"]),
            s(&issue["priority"]),
            s(&issue["assignee"]["name"])
        ),
        b,
    )
}
