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
/// One level: adding from a sub-issue adds beside it, under its parent.
fn sub_parent(issue: &Value) -> &str {
    match s(&issue["parentId"]) {
        "" => s(&issue["id"]),
        parent => parent,
    }
}
#[test]
fn a_sub_issue_adds_a_sibling() {
    assert_eq!(sub_parent(&json!({"id":"a","parentId":""})), "a");
    assert_eq!(sub_parent(&json!({"id":"b","parentId":"a"})), "a");
}
/// Said when working in a workspace also adds it to the project.
fn adds_note(project: &Value, mapped: &Value, choices: &[Value], ws: &str) -> Option<String> {
    if list(mapped).iter().any(|w| w["workspaceId"] == ws) {
        return None;
    }
    let name = s(&choices.iter().find(|w| w["id"] == ws)?["name"]);
    let project = match s(&project["name"]) {
        "" => "this project",
        name => name,
    };
    Some(format!(
        "{name} isn’t working on {project} yet. Working on it here adds it, so its agent can reach this project’s issues."
    ))
}
#[test]
fn only_a_workspace_off_the_project_is_said_to_be_added() {
    let mapped = json!([{"workspaceId":"a"}]);
    let choices = [json!({"id":"a","name":"A"}), json!({"id":"b","name":"B"})];
    let project = json!({"name":"Sky"});
    assert_eq!(adds_note(&project, &mapped, &choices, "a"), None);
    assert!(
        adds_note(&project, &mapped, &choices, "b")
            .unwrap()
            .starts_with("B isn’t working on Sky yet.")
    );
    assert_eq!(adds_note(&project, &mapped, &choices, "c"), None);
}
fn work(p: &mut Page, issue: &Value, cx: &mut Ctx<Page>) -> View {
    let team = p.segment(2);
    let Some(project) = p.read(
        "parent-project",
        json!({}),
        request!(r::get_teams_team_projects_id(&team, s(&issue["projectId"]))),
        cx,
    ) else {
        return p.wait(cx);
    };
    let Some(choices) = shared_choices(p, &project, true, cx) else {
        return p.wait(cx);
    };
    let mut b = col().gap(px(12.));
    if choices.is_empty() {
        return b
            .child(p.help("Share a workspace and its tasks with this team to work on the issue."))
            .child(p.link(
                "Share your workspaces",
                format!("/teams/{team}/settings?tab=workspaces"),
                cx,
            ))
            .child(p.choose("Cancel", "", cx));
    }
    if !choices
        .iter()
        .any(|w| p.choices.get("workspaceId").is_some_and(|v| w["id"] == *v))
    {
        p.choices
            .insert("workspaceId".into(), s(&choices[0]["id"]).into());
    }
    let Some(spaces) = p.read(
        "spaces",
        json!({"workspaces":[{"id":"studio","name":"Studio"}]}),
        request!(r::get_workspaces()),
        cx,
    ) else {
        return p.wait(cx);
    };
    let workspace_label = |w: &Value| {
        let mapped = list(&project["workspaces"])
            .iter()
            .any(|m| m["workspaceId"] == w["id"]);
        format!(
            "{} · {}",
            s(&w["name"]),
            if mapped {
                "on this project"
            } else {
                "adds it to the project"
            }
        )
    };
    b = b
        .child(p.heading("Workspace"))
        .child(if choices.len() == 1 {
            p.help(workspace_label(&choices[0]))
        } else {
            form_choice(
                p,
                "workspaceId",
                "",
                choices
                    .iter()
                    .map(|w| (s(&w["id"]).into(), workspace_label(w)))
                    .collect(),
                cx,
            )
        });
    if let Some(ws) = p.choices.get("workspaceId")
        && let Some(note) = adds_note(&project["project"], &project["workspaces"], &choices, ws)
    {
        b = b.child(p.help(note))
    }
    let origin = cx
        .try_global::<terminal::SessionClient>()
        .map(|v| v.0.server().trim_end_matches('/'))
        .unwrap_or_default();
    let initial = work_body(issue, &team, origin);
    for note in work_notes(&p.data["detail"], my_member(&p.data)) {
        b = b.child(p.help(note))
    }
    let title = format!("{} {}", s(&issue["identifier"]), s(&issue["title"]))
        .trim()
        .chars()
        .take(255)
        .collect::<String>();
    b = b.child(p.field("title", "Title", &title, cx));
    b = b.child(p.area("body", "Task description", &initial, cx));
    let assignee = p
        .choices
        .entry("assignee".into())
        .or_insert_with(|| "agent".into())
        .clone();
    let choose = cx.listener(|p, i: &usize, _, cx| {
        p.choices.insert(
            "assignee".into(),
            if *i == 0 { "agent" } else { "human" }.into(),
        );
        cx.notify();
    });
    b = b
        .child(form_label(p, "Who works on it"))
        .child(ui::forms::segmented(
            "work-assignee",
            "Who works on it",
            vec!["Agent".into(), "Human".into()],
            usize::from(assignee == "human"),
            ui::forms::SegmentStyle::Default,
            p.p,
            move |i, w, cx| choose(&i, w, cx),
        ));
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
    b.child(
        row()
            .child(p.choose("Cancel", "", cx))
            .child(p.project_action("Create task", cx, move |p, cx| {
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
                let description = p.value("body", cx);
                if description != initial.trim() {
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
                        let name = v["workspace"]["name"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("your workspace");
                        p.refresh();
                        p.message.clear();
                        p.notify(format!("Task created in {name}"), cx);
                    },
                    cx,
                )
            })),
    )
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
        let mut related = list(&data[key]).iter().collect::<Vec<_>>();
        related.sort_by_key(|i| closed(i));
        if !related.is_empty() {
            let done = related
                .iter()
                .filter(|i| i["status"] == "completed")
                .count();
            let total = related.iter().filter(|i| i["status"] != "rejected").count();
            b = b.child(p.help(format!("{done} of {total} completed")));
        }
        for i in related {
            let other = s(&i["id"]);
            let (a, z) = if key == "blocks" {
                (other.to_owned(), id.to_owned())
            } else {
                (id.to_owned(), other.to_owned())
            };
            b = b.child(
                row()
                    .child(status_mark(p, s(&i["status"])))
                    .child(
                        p.link(
                            s(&i["identifier"]),
                            format!("/teams/{}/issues/{other}", p.segment(2)),
                            cx,
                        )
                        .id(format!("dependency-{key}-{other}"))
                        .tooltip(ui::tooltip::title(format!(
                            "{} {}",
                            s(&i["identifier"]),
                            s(&i["title"])
                        ))),
                    )
                    .child(p.help(s(&i["title"]).to_owned()))
                    .when(key != "subIssues", |d| {
                        d.child(remove_relation(
                            p,
                            format!("remove-{a}-{z}"),
                            format!(
                                "Remove {} from {}",
                                s(&i["identifier"]),
                                if key == "blocks" {
                                    "blocks"
                                } else {
                                    "blocked by"
                                }
                            ),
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
            let parent = s(&data["parent"]["identifier"]);
            let label = if parent.is_empty() {
                "+  Add a sub-issue".to_owned()
            } else {
                format!("+  Add to {parent}")
            };
            b = b.child(secondary(p, &label, "sub", cx));
            continue;
        }
        if p.mode == key {
            let team = p.segment(2);
            let Some(all) = p.read(
                "all",
                super::team_project::project_issues(),
                move |api, account| load_all(api, account, team, String::new()),
                cx,
            ) else {
                return p.wait(cx);
            };
            b = b.child(p.field("find-issue", "Search issues", "", cx));
            let words = p.value("find-issue", cx).to_lowercase();
            let mut found = false;
            for i in list(&all["issues"])
                .iter()
                .filter(|i| candidate(data, i, &words))
            {
                found = true;
                let other = s(&i["id"]);
                let (a, z) = if key == "blocks" {
                    (other.to_owned(), id.to_owned())
                } else {
                    (id.to_owned(), other.to_owned())
                };
                b = b.child(p.button(
                    &format!(
                        "{} · {} · {}",
                        s(&i["identifier"]),
                        s(&i["title"]),
                        super::team_projects::label(s(&i["status"]))
                    ),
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
            if !found {
                b = b.child(p.help("No matching issues."))
            }
            b = b.child(p.choose("Cancel", "", cx))
        }
    }
    b
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let team = p.segment(2);
    let data = match detail(
        p,
        "issue",
        json!({"issue":issue_example()}),
        request!(r::get_teams_team_issues_id(&team, &p.segment(4))),
        cx,
    ) {
        Ok(data) => data,
        Err(view) => return view,
    };
    let issue = &data["issue"];
    let id = s(&issue["id"]).to_owned();
    let v = issue["version"].as_i64().unwrap_or_default();
    let project = format!("/teams/{team}/projects/{}", s(&issue["projectId"]));
    let mut b = col().gap(px(12.));
    let jump = project.clone() + "?tab=issues";
    let breadcrumb = row()
        .flex_nowrap()
        .min_w_0()
        .gap(px(6.))
        .child(
            control(
                p,
                "issue-project",
                s(&issue["projectName"]),
                cx,
                move |p, cx| p.go(&jump, cx),
            )
            .min_w_0()
            .gap(px(6.))
            .child(project_icon(p, issue, 14.))
            .child(
                p.help(s(&issue["projectName"]).to_owned())
                    .min_w_0()
                    .truncate(),
            ),
        )
        .child(line("/", 12., 16., p.p.muted).flex_none())
        .child(p.help(s(&issue["identifier"]).to_owned()).flex_none());
    let title = control(p, "issue-title", "Edit issue", cx, |p, _| {
        p.set_mode("edit")
    })
    .min_w_0()
    .child(p.page_title(s(&issue["title"])));
    let edit = header_action(p, "Edit issue", PENCIL, "issue-head", cx, |p, _| {
        p.set_mode("edit")
    });
    let delete = header_action(p, "Delete issue", TRASH, "issue-head", cx, |p, _| {
        p.set_mode("delete")
    });
    let actions = row()
        .flex_none()
        .flex_nowrap()
        .child(
            row()
                .flex_nowrap()
                .gap(px(4.))
                .child(edit.size(px(32.)))
                .child(delete.size(px(32.))),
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
    let mut header = if p.small {
        col()
            .group("issue-head")
            .gap(px(8.))
            .child(
                row()
                    .flex_nowrap()
                    .gap(px(16.))
                    .child(breadcrumb.flex_1())
                    .child(actions),
            )
            .child(title)
    } else {
        row()
            .group("issue-head")
            .items_start()
            .flex_nowrap()
            .gap(px(16.))
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(breadcrumb)
                    .child(title),
            )
            .child(actions)
    };
    let waiting = list(&data["blockedBy"])
        .iter()
        .filter(|v| !closed(v))
        .collect::<Vec<_>>();
    if let Some(first) = waiting.first() {
        header = col().gap(px(6.)).child(header).child(
            row()
                .child(p.help("Waiting on"))
                .child(p.link(
                    s(&first["identifier"]),
                    format!("/teams/{team}/issues/{}", s(&first["id"])),
                    cx,
                ))
                .when(waiting.len() > 1, |d| {
                    d.child(secondary(
                        p,
                        &format!("and {} more", waiting.len() - 1),
                        "blockedBy",
                        cx,
                    ))
                }),
        );
    }
    if p.mode == "delete" {
        let form = col()
            .gap(px(12.))
            .child(p.confirm_with("Delete issue", "delete","Delete issue",
                format!("Delete {} for the whole team? Its history goes with it. Its tasks stay, and stop working on it{}.",s(&issue["identifier"]),if !list(&data["subIssues"]).is_empty() && data["parent"].is_null(){"; its sub-issues become top-level issues"}else{""}),cx, move |p, cx| {
                let back = project.clone();
                p.run(
                    request!(
                        r::delete_teams_team_issues_id(&p.segment(2), &id).query("version", v)
                    ),
                    move |p, _, cx| p.go(&back, cx),
                    cx,
                )
            }));
        return dialog(p, "Delete issue", form, cx);
    }
    match p.mode.as_str() {
        "link" => {
            let body = links(p, &data, true, cx);
            return dialog(p, "Add a link", body, cx);
        }
        "work" => b = b.child(work(p, issue, cx)),
        "edit" | "describe" => b = b.child(issue_form(p, issue.clone(), cx)),
        "sub" => {
            b = b.child(issue_form(
                p,
                json!({"projectId":issue["projectId"],"parentId":sub_parent(issue)}),
                cx,
            ))
        }
        _ => {
            let panel = properties_panel(p, &data, cx);
            b = col()
                .gap(px(12.))
                .child(if s(&issue["description"]).is_empty() {
                    secondary(p, "+ Add a description", "describe", cx)
                } else {
                    document(p, &issue["description"], cx)
                })
                .child(dependencies(p, &data, "subIssues", cx).mt(px(28.)))
                .child(section_title(p, "Worked on by", list(&data["tasks"]).len()).mt(px(28.)));
            if list(&data["tasks"]).is_empty() {
                b = b.child(
                    p.help(
                        "No one yet. Use Work on it above, and your workspace's agent picks it up.",
                    )
                    .text_size(px(11.8))
                    .mt(px(10.)),
                );
            }
            let mut tasks = list(&data["tasks"]).iter().collect::<Vec<_>>();
            tasks.sort_by_key(|t| closed(t) || t["status"] == "archived");
            for t in tasks {
                let task = s(&t["taskId"]).to_owned();
                let issue = id.clone();
                b = b.child(
                    div().id(format!("task-row-{task}")).child(
                        row()
                            .child(status_mark(p, s(&t["status"])))
                            .child(p.avatar(&t["owner"], 16., cx))
                            .child(p.help(s(&t["workspace"]["name"]).to_owned()))
                            .child(
                                p.link(
                                    t["title"]
                                        .as_str()
                                        .filter(|s| !s.is_empty())
                                        .unwrap_or("Unavailable task"),
                                    format!(
                                        "/teams/{team}/tasks/active/{}/{task}",
                                        s(&t["workspace"]["workspaceId"])
                                    ),
                                    cx,
                                )
                                .id("linked-task-name")
                                .tooltip(ui::tooltip::title(s(&t["title"]).to_owned())),
                            )
                            .when(!p.small, |d| {
                                d.child(p.help(label(s(&t["status"])))).child(
                                    p.help(display_day(
                                        s(&t["createdAt"]).get(..10).unwrap_or_default(),
                                    ))
                                    .id("linked-task-date")
                                    .tooltip(
                                        ui::tooltip::title(moment(
                                            s(&t["createdAt"]),
                                            cx.try_global::<crate::shell::AccountClock>()
                                                .is_some_and(|clock| clock.0),
                                        )),
                                    ),
                                )
                            })
                            .child(
                                p.confirm_with(
                                    "Unlink task",
                                    &format!("task-{task}"), "Unlink the task",
                                    format!("{} in {} stops working on {}. The task itself stays, and the issue {}.",
                                        t["owner"]["name"].as_str().filter(|v|!v.is_empty()).map(|v|format!("{v}'s task")).unwrap_or_else(||"The task".into()),
                                        t["workspace"]["name"].as_str().filter(|v|!v.is_empty()).unwrap_or("its workspace"),s(&data["issue"]["identifier"]),
                                        if list(&data["tasks"]).len()>1 {"follows the others"} else {"keeps its status"}),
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
                                )
                                .id("unlink-task")
                                .tooltip(ui::tooltip::title("Unlink the task")),
                            ),
                    ),
                );
            }
            b = b.child(links(p, &data, true, cx).mt(px(35.)));
            let Some(history) = p.read(
                "history",
                json!({"activities":[{"id":"a1","actor":{"name":"Kai Patel"},"action":"created","createdAt":"2027-01-01T01:10:00Z"}]}),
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
                                .flex_nowrap()
                                .w_full()
                                .child(
                                    line(s(&a["actor"]["name"]).to_owned(), 12., 16., p.p.ink)
                                        .font_weight(FontWeight::MEDIUM),
                                )
                                .child(p.help(history_phrase(a)).flex_1().min_w_0().truncate())
                                .child(line(
                                    moment(
                                        s(&a["createdAt"]),
                                        cx.try_global::<crate::shell::AccountClock>()
                                            .is_some_and(|clock| clock.0),
                                    ),
                                    11.,
                                    16.,
                                    p.p.muted,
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
            b = if p.project_layout != Layout::Columns {
                col().gap(px(30.)).child(panel).child(b)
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
        "edit" | "describe" => dialog(p, "Edit issue", b, cx),
        "sub" => dialog(p, "New sub-issue", b, cx),
        "work" => dialog(p, "Work on it in my workspace", b, cx),
        _ => project_page(p, header, b, cx),
    }
}
use gpui::{FontWeight, div, rgb};

pub(super) fn moment(raw: &str, clock24: bool) -> String {
    chrono::DateTime::parse_from_rfc3339(raw)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format(if clock24 {
                    "%b %-d, %H:%M"
                } else {
                    "%b %-d, %I:%M %p"
                })
                .to_string()
        })
        .unwrap_or_default()
}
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
    assert!(moment("invalid", false).is_empty());
    assert!(moment("2027-01-01T00:00:00Z", false).ends_with("M"));
    assert!(!moment("2027-01-01T00:00:00Z", true).is_empty());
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
    let mut out = col()
        .gap(px(2.))
        .when(p.project_layout == Layout::Columns, |d| {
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
        (
            "created",
            "Created",
            format!(
                "{}{} · {}",
                s(&i["createdBy"]["name"]),
                if !s(&i["triggerId"]).is_empty() {
                    "'s event trigger"
                } else {
                    ""
                },
                display_day(s(&i["createdAt"]).get(..10).unwrap_or_default())
            ),
        ),
    ] {
        if p.project_layout != Layout::Columns && key == "created" {
            continue;
        }
        let dependency = matches!(key, "blockedBy" | "blocks");
        let target = key;
        let empty = display.is_empty();
        let value = if empty {
            match key {
                "parentId" => "No parent",
                "assignee" => "Unassigned",
                "milestoneId" => "No milestone",
                "created" => "·",
                "dueDate" => "No due date",
                _ => "Add",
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
        .tooltip(ui::tooltip::title(if key == "created" {
            moment(
                s(&i["createdAt"]),
                cx.try_global::<crate::shell::AccountClock>()
                    .is_some_and(|clock| clock.0),
            )
        } else {
            value.clone()
        }))
        .when(key == "assignee" && empty, |d| {
            d.child(
                div()
                    .size(px(16.))
                    .rounded_full()
                    .border_dashed()
                    .border_1()
                    .border_color(rgb(p.p.muted)),
            )
        })
        .when((key == "assignee" && !empty) || key == "created", |d| {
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
        .when(key == "parentId" || key == "milestoneId" && empty, |d| {
            d.child(div().w(px(14.)))
        })
        .when(key == "projectId", |d| d.child(project_icon(p, i, 14.)))
        .when(key == "milestoneId" && !empty, |d| {
            d.child(ui::icons::icon(
                r#"<path stroke-width="2" d="M12 2L22 12L12 22L2 12Z"/>"#,
                14.,
                p.p.muted,
            ))
        })
        .when(dependency, |d| {
            d.child(ui::icons::icon(ui::icons::ADD, 14., p.p.quiet))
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
                if dependency {
                    p.p.quiet
                } else if key == "dueDate" && empty {
                    p.p.muted
                } else {
                    p.p.ink
                },
            )
            .truncate(),
        );
        out = out.child(row.child(item));
        if dependency && (!list(&data[key]).is_empty() || p.mode == key) {
            out = out.child(dependencies(p, data, key, cx));
        }
        if p.mode == key && key == "dueDate" {
            let id = s(&i["id"]).to_owned();
            let version = i["version"].clone();
            out = out
                .child(day_field(p, "dueDate", "Due date", s(&i[key]), cx))
                .child(row_actions(p, cx, move |p, cx| {
                    let patch = json!({"version":version,"dueDate":p.value("dueDate",cx)});
                    p.run(
                        request!(
                            r::patch_teams_team_issues_id(&p.segment(2), &id, &Default::default())
                                .json(&patch)
                        ),
                        Page::saved,
                        cx,
                    )
                }));
        }
        if p.mode == key
            && matches!(
                key,
                "status" | "priority" | "assignee" | "milestoneId" | "parentId" | "projectId"
            )
        {
            let mut options = Vec::<(String, String)>::new();
            let team = p.segment(2);
            let project = s(&i["projectId"]).to_owned();
            if key == "milestoneId" {
                let Some(detail) = p.read(
                    "parent-project",
                    json!({"milestones":[{"id":"m","name":"First release"}]}),
                    request!(r::get_teams_team_projects_id(&team, &project)),
                    cx,
                ) else {
                    return p.wait(cx);
                };
                options.push(("".into(), "No milestone".into()));
                options.extend(
                    list(&detail["milestones"])
                        .iter()
                        .map(|v| (s(&v["id"]).into(), s(&v["name"]).into())),
                );
            } else if key == "projectId" {
                let Some(all) = p.read(
                    "all-projects",
                    json!({"projects":[example()]}),
                    move |api, account| projects(api, account, team),
                    cx,
                ) else {
                    return p.wait(cx);
                };
                options.extend(
                    list(&all["projects"])
                        .iter()
                        .filter(|v| v["status"] != "archived" || v["id"] == project)
                        .map(|v| (s(&v["id"]).into(), s(&v["name"]).into())),
                );
            } else if key == "parentId" {
                let Some(all) = p.read(
                    "possible-parents",
                    project_issues(),
                    move |api, account| load_all(api, account, team, project),
                    cx,
                ) else {
                    return p.wait(cx);
                };
                options.push(("".into(), "No parent".into()));
                options.extend(
                    list(&all["issues"])
                        .iter()
                        // One level: only a top-level issue takes sub-issues.
                        .filter(|v| v["id"] != i["id"] && s(&v["parentId"]).is_empty())
                        .map(|v| {
                            (
                                s(&v["id"]).into(),
                                format!("{} {}", s(&v["identifier"]), s(&v["title"])),
                            )
                        }),
                );
            } else if key == "assignee" {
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
            if key == "status" && !list(&data["tasks"]).is_empty() {
                let count = list(&data["tasks"]).len();
                out = out.child(p.help(if i["statusByHand"] == true {
                    "Set by hand, until its tasks change it".into()
                } else if count == 1 {
                    "Follows its task".into()
                } else {
                    format!("Follows its {count} tasks")
                }));
            }
            out = out.child(p.field(
                "property-search",
                &format!("Search {}", name.to_lowercase()),
                "",
                cx,
            ));
            let find = p.value("property-search", cx).to_lowercase();
            options.retain(|(_, name)| name.to_lowercase().contains(&find));
            let count = options.len();
            for (index, (value, name)) in options.into_iter().enumerate() {
                let field = if key == "assignee" {
                    "assigneeUserId"
                } else {
                    key
                };
                let selected = if key == "assignee" {
                    s(&i["assignee"]["userId"])
                } else {
                    s(&i[key])
                } == value;
                let mark = match key {
                    "assignee" | "priority" | "status" => {
                        super::team_project::property_mark(p, key, &value, cx)
                    }
                    "projectId" => div().when_some(
                        list(&p.data["projects"]["projects"])
                            .iter()
                            .find(|pr| pr["id"] == value),
                        |d, pr| d.child(project_icon(p, pr, 14.)),
                    ),
                    "milestoneId" if !value.is_empty() => div().child(ui::icons::icon(
                        r#"<path stroke-width="2" d="M12 2L22 12L12 22L2 12Z"/>"#,
                        14.,
                        p.p.muted,
                    )),
                    _ => div(),
                };
                let mut patch = json!({(field):value,"version":i["version"]});
                if key == "projectId" && i["projectId"] != value {
                    patch["milestoneId"] = json!("");
                    patch["parentId"] = json!("");
                }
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
                    .on_key_down(ui::rows::tab_arrows(index, count))
                    .pl(px(88.))
                    .h(px(32.))
                    .pr(px(8.))
                    .aria_selected(selected)
                    .child(mark.w(px(16.)))
                    .child(
                        line(name, 12., 16., p.p.ink)
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .when(selected, |d| d.font_weight(FontWeight::SEMIBOLD)),
                    )
                    .when(selected, |d| {
                        d.child(ui::icons::icon(
                            r#"<path stroke-width="2.5" d="M5 13l4 4L19 7"/>"#,
                            14.,
                            p.p.ink,
                        ))
                    }),
                )
            }
        }
    }
    out
}

fn row_actions(
    p: &Page,
    cx: &Ctx<Page>,
    save: impl Fn(&mut Page, &mut Ctx<Page>) + 'static,
) -> View {
    row()
        .child(p.choose("Cancel", "", cx))
        .child(p.button("Save", cx, move |p, _, cx| save(p, cx)))
}
fn closed(i: &Value) -> bool {
    matches!(s(&i["status"]), "completed" | "rejected")
}
fn candidate(data: &Value, issue: &Value, words: &str) -> bool {
    issue["id"] != data["issue"]["id"]
        && !["blocks", "blockedBy"].iter().any(|key| {
            list(&data[*key])
                .iter()
                .any(|other| other["id"] == issue["id"])
        })
        && format!("{} {}", s(&issue["identifier"]), s(&issue["title"]))
            .to_lowercase()
            .contains(words)
}
fn work_body(issue: &Value, team: &str, origin: &str) -> String {
    let key = s(&issue["identifier"]);
    let mut body = format!(
        "{key}: {}\n\n{origin}/teams/{team}/issues/{key}\n",
        s(&issue["title"])
    );
    let description = s(&issue["description"]).trim();
    if !description.is_empty() {
        body.push_str(&format!("\n{description}\n"))
    }
    body
}
fn work_notes(data: &Value, me: &str) -> Vec<String> {
    let mut notes = vec![];
    let assigned = &data["issue"]["assignee"];
    if assigned.is_null() {
        notes.push("You’ll be the assignee".into())
    } else if assigned["userId"] != me {
        notes.push(format!(
            "{} will stay assigned to this issue.",
            assigned["name"].as_str().unwrap_or("Someone else")
        ))
    }
    let open = list(&data["tasks"])
        .iter()
        .filter(|t| !closed(t) && !matches!(s(&t["status"]), "" | "archived"))
        .collect::<Vec<_>>();
    if let Some(task) = open.first() {
        let text = if open.len() > 1 {
            format!("It has {} open tasks already", open.len())
        } else {
            let who = if task["owner"]["userId"] == me {
                "You have".into()
            } else {
                format!(
                    "{} has",
                    task["owner"]["name"].as_str().unwrap_or("Someone")
                )
            };
            format!(
                "{who} an open task on it in {}",
                task["workspace"]["name"].as_str().unwrap_or("a workspace")
            )
        };
        notes.push(format!("{text}. The issue completes once every task does."));
    }
    let waiting = list(&data["blockedBy"])
        .iter()
        .filter(|i| !closed(i))
        .map(|i| format!("{} ({})", s(&i["identifier"]), label(s(&i["status"]))))
        .collect::<Vec<_>>();
    if !waiting.is_empty() {
        let text = if waiting.len() <= 2 {
            waiting.join(" and ")
        } else {
            format!("{} and {} more", waiting[..2].join(", "), waiting.len() - 2)
        };
        notes.push(format!("Waits on {text}. You can still start."));
    }
    notes
}
#[test]
fn issue_work_defaults_and_dependency_candidates() {
    let data = json!({"issue":{"id":"one","title":"Fix","identifier":"ABC-1","description":" Body "},"blockedBy":[{"id":"b","identifier":"ABC-2","status":"ongoing"},{"id":"d","status":"completed"}],"blocks":[{"id":"c"}],"tasks":[{"status":"ongoing","owner":{"userId":"me"}},{"status":"rejected"}]});
    assert_eq!(
        work_body(&data["issue"], "red", "https://example.org"),
        "ABC-1: Fix\n\nhttps://example.org/teams/red/issues/ABC-1\n\nBody\n"
    );
    let notes = work_notes(&data, "me");
    assert_eq!(notes.len(), 3);
    assert!(notes[1].starts_with("You have"));
    assert_eq!(notes[2], "Waits on ABC-2 (Ongoing). You can still start.");
    for id in ["one", "b", "c", "d"] {
        assert!(!candidate(&data, &json!({"id":id}), ""))
    }
    assert!(candidate(&data, &json!({"id":"e","title":"Hello"}), "ell"));
    assert!(!candidate(
        &data,
        &json!({"id":"e","title":"Hello"}),
        "other"
    ));
}
