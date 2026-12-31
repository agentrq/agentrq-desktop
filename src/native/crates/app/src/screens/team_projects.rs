// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV006 · Search projects and edit project and issue properties.
use super::account::*;
const STATUS: &[&str] = &[
    "backlog",
    "notstarted",
    "ongoing",
    "blocked",
    "completed",
    "rejected",
    "archived",
];
const PRIORITY: &[&str] = &["urgent", "high", "medium", "low", "none"];
pub(super) fn example() -> Value {
    json!({"id":"design","name":"Dashboard","summary":"Workspace overview and navigation","description":"Plan the next release.","priority":"high","status":"ongoing","version":1,"lead":{"name":"Kai Patel"}})
}
pub(super) fn document(p: &Page, v: &Value, cx: &mut Ctx<Page>) -> View {
    let view = content::View::new(
        p.p,
        std::rc::Rc::new(|action, _, cx| {
            if let content::Action::Link(url) = action
                && url.starts_with("https://")
            {
                cx.open_url(&url)
            }
        }),
        cx,
    );
    content::Document::parse(s(v)).view(&view)
}
pub(super) fn properties(p: &mut Page, source: &Value, issue: bool, cx: &mut Ctx<Page>) -> View {
    let mut b = col().gap(px(12.));
    let fields = if issue {
        &[
            ("title", "Title"),
            ("dueDate", "Due date"),
            ("milestoneId", "Milestone"),
            ("parentId", "Parent issue"),
            ("projectId", "Project"),
        ][..]
    } else {
        &[
            ("name", "Name"),
            ("summary", "Summary"),
            ("startDate", "Start date"),
            ("targetDate", "Target date"),
            ("color", "Color"),
            ("icon", "Icon"),
        ][..]
    };
    for &(key, label) in fields {
        b = b.child(p.field(key, label, s(&source[key]), cx))
    }
    b = b.child(p.area("description", "Description", s(&source["description"]), cx));
    for (key, options) in [("status", STATUS), ("priority", PRIORITY)] {
        let value = p
            .choices
            .get(key)
            .map(String::as_str)
            .unwrap_or(s(&source[key]));
        let mut choices = row();
        for &option in options {
            if issue && option == "archived" {
                continue;
            }
            choices = choices.child(p.button(
                &format!("{}{option}", if value == option { "✓ " } else { "" }),
                cx,
                move |p, _, _| {
                    p.choices.insert(key.into(), option.into());
                },
            ));
        }
        b = b.child(p.heading(key)).child(choices)
    }
    let key = if issue { "assignee" } else { "lead" };
    let mut people = row().child(p.button("Unassigned", cx, move |p, _, _| {
        p.choices.insert(key.into(), String::new());
    }));
    for member in list(&p.data["roster"]["members"]) {
        let id = s(&member["userId"]).to_owned();
        let selected = p
            .choices
            .get(key)
            .map(String::as_str)
            .unwrap_or(s(&source[key]["userId"]))
            == id;
        people = people.child(p.button(
            &format!("{}{}", if selected { "✓ " } else { "" }, s(&member["name"])),
            cx,
            move |p, _, _| {
                p.choices.insert(key.into(), id.clone());
            },
        ));
    }
    b.child(p.heading(key)).child(people)
}
pub(super) fn patch(p: &Page, cx: &Ctx<Page>, source: &Value) -> Value {
    let mut patch = json!({});
    for key in [
        "name",
        "title",
        "description",
        "summary",
        "startDate",
        "targetDate",
        "dueDate",
        "milestoneId",
        "parentId",
        "projectId",
        "icon",
        "color",
        "issueKey",
    ] {
        if p.fields.contains_key(key) {
            let value = p.value(key, cx);
            if !value.is_empty() || source.get(key).is_some() {
                patch[key] = json!(value)
            }
        }
    }
    for key in ["status", "priority", "lead", "assignee"] {
        if let Some(value) = p.choices.get(key) {
            patch[match key {
                "lead" => "leadUserId",
                "assignee" => "assigneeUserId",
                _ => key,
            }] = json!(value)
        }
    }
    if source["version"].is_number() {
        patch["version"] = source["version"].clone()
    }
    patch
}
pub(super) fn roster(p: &mut Page, cx: &mut Ctx<Page>) -> bool {
    p.read(
        "roster",
        json!({"members":[{"userId":"kai","name":"Kai Patel"}]}),
        request!(r::get_teams_team_id_members(&p.segment(2))),
        cx,
    )
    .is_some()
}
pub(super) fn more(
    p: &Page,
    key: &'static str,
    items: &'static str,
    request: impl Fn(&Page) -> client::api::Request<r::SearchIssuesResponse> + 'static,
    cx: &Ctx<Page>,
) -> View {
    p.button("Load more", cx, move |p, _, cx| {
        p.run(
            request!(request(p)),
            move |p, v, _| append(&mut p.data[key], items, v),
            cx,
        )
    })
}
pub(super) fn append(page: &mut Value, key: &str, next: Value) {
    if let Some(items) = page[key].as_array_mut() {
        items.extend_from_slice(list(&next[key]))
    }
    page["nextCursor"] = next["nextCursor"].clone()
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let team = p.segment(2);
    let q = p.choices.get("q").cloned().unwrap_or_default();
    let Some(data) = p.read(
        "projects",
        json!({"projects":[example()]}),
        request!(r::get_teams_team_projects(&team).query("q", &q)),
        cx,
    ) else {
        return p.wait(cx);
    };
    let mut b = col().gap(px(16.));
    if p.mode == "create" {
        if !roster(p, cx) {
            return p.wait(cx);
        }
        let Some(keys) = p.read(
            "key",
            json!({"issueKey":"DES"}),
            request!(r::get_teams_team_issue_key(&team)),
            cx,
        ) else {
            return p.wait(cx);
        };
        b = b.child(properties(p, &Value::Null, false, cx));
        if s(&keys["issueKey"]).is_empty() {
            b = b.child(p.field("issueKey", "Issue key", "", cx))
        }
        b = b.child(row().child(p.choose("Cancel", "", cx)).child(p.button(
            "Create project",
            cx,
            |p, _, cx| {
                if p.required("name", cx).is_none() {
                    return;
                }
                let fields = patch(p, cx, &Value::Null);
                p.run(
                    request!(
                        r::post_teams_team_projects(&p.segment(2), &Default::default())
                            .json(&fields)
                    ),
                    |p, v, cx| {
                        p.go(
                            &format!(
                                "/teams/{}/projects/{}",
                                p.segment(2),
                                s(&v["project"]["id"])
                            ),
                            cx,
                        )
                    },
                    cx,
                )
            },
        )));
    } else {
        b = b.child(
            row()
                .child(p.field("q", "Search projects", &q, cx).flex_1())
                .child(p.button("Search", cx, |p, _, cx| {
                    p.choices.insert("q".into(), p.value("q", cx));
                    p.refresh()
                }))
                .child(p.choose("New project", "create", cx)),
        );
        let projects = list(&data["projects"]);
        if projects.is_empty() {
            b = b.child(p.help(if q.is_empty() {
                "No projects yet."
            } else {
                "No matching projects."
            }))
        }
        for &status in STATUS {
            let group = projects
                .iter()
                .filter(|pr| pr["status"] == status)
                .collect::<Vec<_>>();
            if group.is_empty() {
                continue;
            }
            b = b.child(p.heading(format!("{} · {}", status, group.len())));
            for pr in group {
                b = b.child(
                    row()
                        .child(p.link(
                            s(&pr["name"]),
                            format!("/teams/{team}/projects/{}", s(&pr["id"])),
                            cx,
                        ))
                        .child(p.help(s(&pr["summary"]).to_owned()).flex_1())
                        .child(p.help(format!(
                            "{}   {}   {}",
                            s(&pr["priority"]),
                            s(&pr["lead"]["name"]),
                            s(&pr["targetDate"])
                        ))),
                );
            }
        }
        let cursor = s(&data["nextCursor"]).to_owned();
        if !cursor.is_empty() {
            b = b.child(p.button("Load more", cx, move |p, _, cx| {
                p.run(
                    request!(
                        r::get_teams_team_projects(&team)
                            .query("q", &q)
                            .query("cursor", &cursor)
                    ),
                    |p, v, _| append(&mut p.data["projects"], "projects", v),
                    cx,
                )
            }))
        }
    }
    p.layout(
        "Projects",
        "What the team is building, and how far each has come.",
        b,
    )
}
#[test]
fn last_page() {
    let mut v = json!({"projects":[1],"nextCursor":"two"});
    append(&mut v, "projects", json!({"projects":[2]}));
    assert_eq!(v["projects"], json!([1, 2]));
    assert!(s(&v["nextCursor"]).is_empty())
}
