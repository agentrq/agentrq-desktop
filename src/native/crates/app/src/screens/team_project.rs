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
    let edit = source["id"].is_string();
    properties(p, &source, true, cx).child(row().child(p.choose("Cancel", "", cx)).child(p.button(
        if edit { "Save" } else { "Create issue" },
        cx,
        move |p, _, cx| {
            if p.required("title", cx).is_none() {
                return;
            }
            let fields = patch(p, cx, &source);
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
    )))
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
        let mut req = r::get_teams_team_issues(&team).query("project", &id);
        let mut filters = row();
        for key in [
            "q",
            "status",
            "priority",
            "assignee",
            "milestone",
            "workedBy",
            "blocked",
        ] {
            if let Some(val) = p.choices.get(key).filter(|s| !s.is_empty()) {
                req = req.query(key, val)
            }
            if p.mode == "filters" {
                filters = filters.child(
                    p.field(
                        key,
                        key,
                        &p.choices.get(key).cloned().unwrap_or_default(),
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
                        for key in [
                            "q",
                            "status",
                            "priority",
                            "assignee",
                            "milestone",
                            "workedBy",
                            "blocked",
                        ] {
                            p.choices.insert(key.into(), p.value(key, cx));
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
        for i in list(&issues["issues"]) {
            b = b.child(
                row()
                    .child(p.link(
                        s(&i["identifier"]),
                        format!("/teams/{team}/issues/{}", s(&i["id"])),
                        cx,
                    ))
                    .child(p.heading(s(&i["title"]).to_owned()))
                    .child(p.help(s(&i["status"]).to_owned())),
            )
        }
        let cursor = s(&issues["nextCursor"]).to_owned();
        if !cursor.is_empty() {
            b = b.child(more(
                p,
                "issues",
                "issues",
                move |_| {
                    r::get_teams_team_issues(&team)
                        .query("project", &id)
                        .query("cursor", &cursor)
                },
                cx,
            ))
        }
    }
    p.layout(s(&project["name"]), s(&project["summary"]), b)
}
