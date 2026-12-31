// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV005 · Project overview, milestones, links, workspace and issue lists.
use super::{account::*, team_projects::*};
pub(super) fn issue_example() -> Value {
    json!({"id":"i","identifier":"DES-12","projectId":"design","projectName":"Dashboard","priority":"high","title":"Review navigation","status":"ongoing","description":"Check the **narrow** window.","version":2})
}
pub(super) fn issue_form(p: &mut Page, source: Value, cx: &mut Ctx<Page>) -> View {
    if !roster(p, cx) {
        return p.wait(cx);
    }
    let Some(links) = issue_choices(p, &source, cx) else {
        return p.wait(cx);
    };
    let edit = source["id"].is_string();
    properties(p, &source, true, cx).child(links).child(
        row().child(p.choose("Cancel", "", cx)).child(p.button(
            if edit { "Save" } else { "Create issue" },
            cx,
            move |p, _, cx| {
                if p.required("title", cx).is_none() {
                    return;
                }
                let mut fields = patch(p, cx, &source);
                for key in ["projectId", "parentId", "milestoneId"] {
                    if let Some(id) = p.choices.get(key) {
                        fields[key] = json!(id);
                    } else if let Some(id) = source[key].as_str() {
                        fields[key] = json!(id);
                    }
                }
                let team = p.segment(2);
                let req = if edit {
                    r::patch_teams_team_issues_id(&team, s(&source["id"]), &Default::default())
                } else {
                    r::post_teams_team_issues(&team, &Default::default())
                };
                p.run(
                    request!(req.json(&fields)),
                    move |p, v, cx| {
                        if edit {
                            p.refresh()
                        } else {
                            p.go(
                                &format!("/teams/{team}/issues/{}", s(&v["issue"]["id"])),
                                cx,
                            )
                        }
                    },
                    cx,
                )
            },
        )),
    )
}
pub(super) fn links(p: &mut Page, data: &Value, issue: bool, cx: &mut Ctx<Page>) -> View {
    let mut b = col().gap(px(8.)).child(p.heading("Links"));
    for link in list(&data["links"]) {
        let key = s(&link["id"]).to_owned();
        let url = s(&link["url"]).to_owned();
        let doc = s(&link["docId"]).to_owned();
        let label = link["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(s(&link["url"]));
        b = b.child(
            row()
                .child(p.button(label, cx, move |p, _, cx| {
                    if !doc.is_empty() {
                        p.go(&format!("/teams/{}/pano/{doc}", p.segment(2)), cx)
                    } else if url.starts_with("https://") || url.starts_with("http://") {
                        cx.open_url(&url)
                    }
                }))
                .child(
                    p.confirm("Remove link", &format!("unlink-{key}"), cx, move |p, cx| {
                        let team = p.segment(2);
                        let id = p.segment(4);
                        if issue {
                            p.run(
                                request!(r::delete_teams_team_issues_id_links_link(
                                    &team,
                                    s(&p.data["detail"]["issue"]["id"]),
                                    &key,
                                )),
                                Page::saved,
                                cx,
                            )
                        } else {
                            p.run(
                                request!(r::delete_teams_team_projects_id_links_link(
                                    &team, &id, &key
                                )),
                                Page::saved,
                                cx,
                            )
                        }
                    }),
                ),
        );
    }
    if p.mode != "link" {
        return b.child(p.choose("Add link", "link", cx));
    }
    b.child(p.field("url","URL","",cx)).child(p.field("doc","Or Pano document ID","",cx)).child(p.field("link_title","Title","",cx)).child(row().child(p.choose("Cancel","",cx)).child(p.button("Add",cx,move|p,_,cx|{
    let body=json!({"url":p.value("url",cx),"docId":p.value("doc",cx),"title":p.value("link_title",cx)});
    let team=p.segment(2);
    if issue{p.run(request!(r::post_teams_team_issues_id_links(&team,s(&p.data["detail"]["issue"]["id"]),&Default::default()).json(&body)),Page::saved,cx)}
    else{p.run(request!(r::post_teams_team_projects_id_links(&team,&p.segment(4),&Default::default()).json(&body)),Page::saved,cx)}
 })))
}
fn milestones(p: &mut Page, data: &Value, cx: &mut Ctx<Page>) -> View {
    let mut b = col().gap(px(8.)).child(p.heading("Milestones"));
    let mut editing = Value::Null;
    for m in list(&data["milestones"]) {
        let key = s(&m["id"]).to_owned();
        let v = m["version"].as_i64().unwrap_or_default();
        let mode = format!("milestone-{key}");
        if mode == p.mode {
            editing = m.clone()
        }
        b = b.child(
            row()
                .child(p.heading(s(&m["name"]).to_owned()))
                .child(p.help(s(&m["targetDate"]).to_owned()))
                .child(p.choose("Edit", &mode, cx))
                .child(
                    p.confirm("Delete", &format!("delete-{key}"), cx, move |p, cx| {
                        p.run(
                            request!(
                                r::delete_teams_team_projects_id_milestones_milestone(
                                    &p.segment(2),
                                    &p.segment(4),
                                    &key
                                )
                                .query("version", v)
                            ),
                            Page::saved,
                            cx,
                        )
                    }),
                ),
        );
    }
    if !p.mode.starts_with("milestone") {
        return b.child(p.choose("Add milestone", "milestone", cx));
    }
    if p.mode != "milestone" && editing.is_null() {
        return b
            .child(p.help("This milestone was deleted. Your draft is still here."))
            .child(p.field("name", "Name", "", cx))
            .child(p.area("description", "Description", "", cx))
            .child(p.field("targetDate", "Target date", "", cx))
            .child(p.choose("Discard draft", "", cx));
    }
    b.child(p.field("name", "Name", s(&editing["name"]), cx))
        .child(p.area("description", "Description", s(&editing["description"]), cx))
        .child(p.field("targetDate", "Target date", s(&editing["targetDate"]), cx))
        .child(row().child(p.choose("Cancel", "", cx)).child(p.button(
            "Save milestone",
            cx,
            move |p, _, cx| {
                let (team, id) = (p.segment(2), p.segment(4));
                let req = if let Some(key) = editing["id"].as_str() {
                    r::patch_teams_team_projects_id_milestones_milestone(
                        &team,
                        &id,
                        key,
                        &Default::default(),
                    )
                } else {
                    r::post_teams_team_projects_id_milestones(&team, &id, &Default::default())
                };
                p.run(request!(req.json(&patch(p, cx, &editing))), Page::saved, cx)
            },
        )))
}
const FILTERS: [&str; 7] = [
    "q",
    "status",
    "priority",
    "assignee",
    "milestone",
    "workedBy",
    "blocked",
];
fn issue_search(p: &Page, team: &str, id: &str) -> client::api::Request<r::SearchIssuesResponse> {
    let mut req = r::get_teams_team_issues(team).query("project", id);
    for key in FILTERS {
        if let Some(value) = p
            .choices
            .get(&format!("filter:{key}"))
            .filter(|s| !s.is_empty())
        {
            req = req.query(key, value);
        }
    }
    req
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let (team, id) = (p.segment(2), p.segment(4));
    let Some(data) = p.read(
        "detail",
        json!({"project":example(),"milestones":[{"id":"m","name":"First release"}]}),
        request!(r::get_teams_team_projects_id(&team, &id)),
        cx,
    ) else {
        return p.wait(cx);
    };
    let project = &data["project"];
    let version = project["version"].as_i64().unwrap_or_default();
    let mut b = col()
        .gap(px(16.))
        .child(p.link("Projects", format!("/teams/{team}/projects"), cx));
    if p.mode == "edit" {
        if !roster(p, cx) {
            return p.wait(cx);
        }
        b = b.child(properties(p, project, false, cx)).child(
            row()
                .child(p.choose("Cancel", "", cx))
                .child(p.button("Save", cx, move |p, _, cx| {
                    let fields = patch(p, cx, &p.data["detail"]["project"]);
                    p.run(
                        request!(
                            r::patch_teams_team_projects_id(&team, &id, &Default::default())
                                .json(&fields)
                        ),
                        Page::saved,
                        cx,
                    )
                })),
        );
    } else if p.mode == "issue" {
        b = b.child(issue_form(p, json!({"projectId":id}), cx))
    } else {
        let archived = project["status"] == "archived";
        b=b.child(row().child(p.choose("Edit project","edit",cx)).child(p.button(if archived{"Unarchive"}else{"Archive"},cx,move|p,_,cx|p.run(request!(r::patch_teams_team_projects_id(&p.segment(2),&p.segment(4),&Default::default()).json(&json!({"status":if archived{"backlog"}else{"archived"},"version":version}))),Page::saved,cx)))
      .child(p.confirm("Delete project","delete",cx,move|p,cx|p.run(request!(r::delete_teams_team_projects_id(&p.segment(2),&p.segment(4)).query("version",version)),|p,_,cx|p.go(&format!("/teams/{}/projects",p.segment(2)),cx),cx))))
      .child(document(p,&project["description"],cx)).child(milestones(p,&data,cx)).child(links(p,&data,false,cx));
        b = b.child(p.heading("Workspaces"));
        for w in list(&data["workspaces"]) {
            let wid = s(&w["workspaceId"]).to_owned();
            b = b.child(
                row()
                    .child(p.help(s(&w["name"]).to_owned()))
                    .child(
                        p.confirm("Remove", &format!("remove-{wid}"), cx, move |p, cx| {
                            p.run(
                                request!(r::delete_teams_team_projects_id_workspaces_workspace(
                                    &p.segment(2),
                                    &p.segment(4),
                                    &wid
                                )),
                                Page::saved,
                                cx,
                            )
                        }),
                    ),
            )
        }
        if p.mode == "workspace" {
            let Some(spaces) = p.read(
                "spaces",
                json!({"workspaces":[]}),
                request!(r::get_workspaces()),
                cx,
            ) else {
                return p.wait(cx);
            };
            for w in list(&spaces["workspaces"]) {
                let wid = s(&w["id"]).to_owned();
                b = b.child(p.button(s(&w["name"]), cx, move |p, _, cx| {
                    p.run(
                        request!(
                            r::post_teams_team_projects_id_workspaces(
                                &p.segment(2),
                                &p.segment(4),
                                &Default::default()
                            )
                            .json(&json!({"workspaceId":wid}))
                        ),
                        Page::saved,
                        cx,
                    )
                }))
            }
            b = b.child(p.choose("Cancel", "", cx))
        } else {
            b = b.child(p.choose("Add my workspace", "workspace", cx))
        }
        let req = issue_search(p, &team, &id);
        let mut filters = row();
        for key in FILTERS {
            if p.mode == "filters" {
                filters = filters.child(
                    p.field(
                        key,
                        key,
                        &p.choices
                            .get(&format!("filter:{key}"))
                            .cloned()
                            .unwrap_or_default(),
                        cx,
                    )
                    .w(px(160.)),
                )
            }
        }
        let Some(issues) = p.read(
            "issues",
            json!({"issues":[issue_example()]}),
            request!(req),
            cx,
        ) else {
            return p.wait(cx);
        };
        b = b.child(
            row()
                .child(p.heading("Issues"))
                .child(p.choose("New issue", "issue", cx))
                .child(p.choose("Filters", "filters", cx)),
        );
        if p.mode == "filters" {
            b = b.child(
                filters
                    .child(p.button("Apply", cx, |p, _, cx| {
                        for key in FILTERS {
                            p.choices.insert(format!("filter:{key}"), p.value(key, cx));
                        }
                        p.refresh()
                    }))
                    .child(p.button("Reset", cx, |p, _, _| {
                        p.choices.clear();
                        p.refresh()
                    })),
            )
        }
        if list(&issues["issues"]).is_empty() {
            b = b.child(p.help("No issues."))
        }
        let entries = list(&issues["issues"]);
        if !entries.is_empty() {
            b = b.child(
                p.sections
                    .rows("issues", entries.len(), 32., 16.)
                    .render(|index| {
                        let i = &entries[index];
                        row()
                            .child(p.link(
                                s(&i["identifier"]),
                                format!("/teams/{team}/issues/{}", s(&i["id"])),
                                cx,
                            ))
                            .child(p.heading(s(&i["title"]).to_owned()))
                            .child(p.help(s(&i["status"]).to_owned()))
                            .into_any_element()
                    }),
            );
        }
        let cursor = s(&issues["nextCursor"]).to_owned();
        if !cursor.is_empty() {
            b = b.child(more(
                p,
                "issues",
                "issues",
                move |p| issue_search(p, &team, &id).query("cursor", &cursor),
                cx,
            ))
        }
    }
    p.layout(s(&project["name"]), s(&project["summary"]), b)
}

// Names are for display. Retain IDs even if a related record is not on
// the first page of results. Changing projects clears incompatible links.
fn select_relation(
    choices: &mut std::collections::HashMap<String, String>,
    key: &str,
    id: &str,
    current: &str,
) {
    if key == "projectId" && id != current {
        choices.insert("milestoneId".into(), String::new());
        choices.insert("parentId".into(), String::new());
    }
    choices.insert(key.into(), id.into());
}
fn issue_choices(p: &mut Page, source: &Value, cx: &mut Ctx<Page>) -> Option<View> {
    let team = p.segment(2);
    let project = p
        .choices
        .get("projectId")
        .map_or(s(&source["projectId"]), String::as_str)
        .to_owned();
    let projects = p.read(
        "possible-projects",
        json!({"projects":[example()]}),
        request!(r::get_teams_team_projects(&team)),
        cx,
    )?;
    let detail = p.read(
        &format!("milestones-{project}"),
        json!({"milestones":[{"id":"m","name":"First release"}]}),
        request!(r::get_teams_team_projects_id(&team, &project)),
        cx,
    )?;
    let issues = p.read(
        &format!("parents-{project}"),
        json!({"issues":[issue_example()]}),
        request!(r::get_teams_team_issues(&team).query("project", &project)),
        cx,
    )?;
    let mut b = col().gap(px(8.));
    for (key, label, items) in [
        ("projectId", "Project", &projects["projects"]),
        ("milestoneId", "Milestone", &detail["milestones"]),
        ("parentId", "Parent issue", &issues["issues"]),
    ] {
        let current = p.choices.get(key).map_or(s(&source[key]), String::as_str);
        let mut options = row();
        if key != "projectId" {
            options = options.child(p.button(
                if current.is_empty() {
                    "✓ None"
                } else {
                    "None"
                },
                cx,
                move |p, _, _| {
                    p.choices.insert(key.into(), String::new());
                },
            ));
        }
        for item in list(items) {
            if key == "parentId" && item["id"] == source["id"] {
                continue;
            }
            let id = s(&item["id"]).to_owned();
            let name = if key == "parentId" {
                format!("{} · {}", s(&item["identifier"]), s(&item["title"]))
            } else {
                s(&item["name"]).to_owned()
            };
            let prior = current.to_owned();
            options = options.child(p.button(
                &format!("{}{name}", if current == id { "✓ " } else { "" }),
                cx,
                move |p, _, _| select_relation(&mut p.choices, key, &id, &prior),
            ));
        }
        if !current.is_empty() && !list(items).iter().any(|item| item["id"] == current) {
            options = options.child(p.help(format!("Current selection · {current}")));
        }
        b = b.child(p.heading(label)).child(options);
        let (page, cursor) = match key {
            "projectId" => ("possible-projects".to_owned(), s(&projects["nextCursor"])),
            "parentId" => (format!("parents-{project}"), s(&issues["nextCursor"])),
            _ => continue,
        };
        if !cursor.is_empty() {
            let (cursor, team, project) = (cursor.to_owned(), team.clone(), project.clone());
            b = b.child(p.button("Load more", cx, move |p, _, cx| {
                let page = page.clone();
                if key == "projectId" {
                    p.run(
                        request!(r::get_teams_team_projects(&team).query("cursor", &cursor)),
                        move |p, v, _| append(&mut p.data[page], "projects", v),
                        cx,
                    )
                } else {
                    p.run(
                        request!(
                            r::get_teams_team_issues(&team)
                                .query("project", &project)
                                .query("cursor", &cursor)
                        ),
                        move |p, v, _| append(&mut p.data[page], "issues", v),
                        cx,
                    )
                }
            }))
        }
    }
    Some(b)
}
#[test]
fn project_change_clears_only_dependent_selections() {
    let mut state = std::collections::HashMap::new();
    select_relation(&mut state, "parentId", "child", "");
    select_relation(&mut state, "milestoneId", "m", "");
    select_relation(&mut state, "projectId", "a", "a");
    assert_eq!(state["parentId"], "child");
    assert_eq!(state["milestoneId"], "m");
    select_relation(&mut state, "projectId", "b", "a");
    assert_eq!(state["projectId"], "b");
    assert!(state["parentId"].is_empty() && state["milestoneId"].is_empty());
}
