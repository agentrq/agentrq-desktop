// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV005 · Project overview, milestones, links, workspace and issue lists.
use super::{account::*, team_projects::*};
pub(super) fn issue_example() -> Value {
    json!({"assignee":people()[0],"dueDate":"2027-01-18","milestoneId":"m","milestoneName":"First release","id":"i0","identifier":"DES-12","projectId":"design","projectName":"Dashboard","priority":"high","title":"Review navigation","status":"ongoing","description":"Check the **narrow** window.","version":2})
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
        row()
            .child(p.choose("Cancel", "", cx))
            .child(p.project_action(
                if edit { "Save" } else { "Create issue" },
                cx,
                move |p, cx| {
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
                            p.refresh();
                            if !edit {
                                p.message.clear();
                                p.notify(format!("{} created", s(&v["issue"]["identifier"])), cx)
                            }
                        },
                        cx,
                    )
                },
            )),
    )
}
pub(super) fn links(p: &mut Page, data: &Value, issue: bool, cx: &mut Ctx<Page>) -> View {
    let mut visible = list(&data["links"])
        .iter()
        .filter(|v| s(&v["removedAt"]).is_empty())
        .collect::<Vec<_>>();
    if p.mode == "link" {
        return link_form(p, &visible, issue, cx);
    }
    visible.sort_by_key(|v| link_group(v));
    let mut b = col()
        .gap(px(8.))
        .child(section_title(p, "Links", visible.len()));
    if visible.is_empty() && issue {
        b = b.child(
            p.help("No links yet: the pull requests, runs and docs its tasks mention show here.")
                .text_size(px(11.8)),
        )
    }
    let mut group = "";
    for link in visible {
        let next = link_group(link);
        if group != next {
            group = next;
            b = b.child(p.help(group))
        }
        let key = s(&link["id"]).to_owned();
        let url = s(&link["url"]).to_owned();
        let doc = doc_id(link).to_owned();
        let label = link["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if doc.is_empty() {
                    s(&link["url"])
                } else {
                    doc.as_str()
                }
            })
            .to_owned();
        b=b.child(div().id(format!("link-{key}")).child(row().flex_nowrap()
            .child(control(p,"open-link",label.clone(),cx,move|p,cx|{
                if !doc.is_empty(){p.go(&format!("/teams/{}/pano/{doc}",p.segment(2)),cx)}
                else if valid_url(&url){cx.open_url(&url)}
            }).h(px(32.)).flex_1().min_w_0().child(ui::icons::icon(r#"<path stroke-width="2" d="M9 15L15 9M10 7L13 4A5 5 0 0 1 20 11L17 14M14 17L11 20A5 5 0 0 1 4 13L7 10"/>"#,14.,p.p.muted))
            .child(line(label,12.,16.,p.p.ink).truncate()))
            .when(link["addedBy"].is_object(),|d|d.child(p.avatar(&link["addedBy"],16.,cx)))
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
                )));
    }
    b.child(secondary(p, "+ Add a link", "link", cx))
}
fn doc_id(link: &Value) -> &str {
    link["docId"]
        .as_str()
        .filter(|v| !v.is_empty())
        .or_else(|| (link["kind"] == "pano").then(|| s(&link["targetId"])))
        .unwrap_or_default()
}
fn link_group(link: &Value) -> &'static str {
    if !doc_id(link).is_empty() {
        "Pano docs"
    } else if link["kind"] == "task" || link["taskId"].is_string() {
        "Tasks"
    } else if link["kind"] == "issue" {
        "Issues"
    } else {
        "Links"
    }
}
fn valid_url(url: &str) -> bool {
    !url.chars().any(char::is_whitespace)
        && url::Url::parse(url)
            .is_ok_and(|u| u.host_str().is_some() && matches!(u.scheme(), "http" | "https"))
}
#[test]
fn project_link_kinds_and_addresses() {
    assert_eq!(
        link_group(&json!({"kind":"pano","targetId":"d"})),
        "Pano docs"
    );
    assert_eq!(link_group(&json!({"docId":"d"})), "Pano docs");
    assert_eq!(link_group(&json!({"taskId":"t"})), "Tasks");
    assert_eq!(link_group(&json!({"kind":"issue"})), "Issues");
    assert_eq!(link_group(&json!({"url":"https://example.org"})), "Links");
    for url in [
        "file:///tmp/a",
        "https://",
        "https://example.org/a b",
        "data:text/plain,abc",
    ] {
        assert!(!valid_url(url))
    }
    assert!(valid_url("https://example.org/path?q=1"));
}
fn link_form(p: &mut Page, visible: &[&Value], issue: bool, cx: &mut Ctx<Page>) -> View {
    let pano = p.choices.get("link-kind").is_none_or(|v| v == "pano");
    let mut form = col().gap(px(12.)).child(
        row()
            .child(p.button("Pano doc", cx, |p, _, _| {
                p.choices.remove("link-kind");
                p.error.clear()
            }))
            .child(p.button("URL", cx, |p, _, _| {
                p.choices.insert("link-kind".into(), "url".into());
                p.error.clear()
            })),
    );
    if pano {
        let Some(mine) = p.read(
            "my-docs",
            json!({"docs":[{"id":"plan","title":"Release plan"}]}),
            request!(r::get_pano()),
            cx,
        ) else {
            return p.wait(cx);
        };
        let Some(shared) = p.read(
            "team-docs",
            json!({"docs":[]}),
            request!(r::get_teams_team_id_pano(&p.segment(2))),
            cx,
        ) else {
            return p.wait(cx);
        };
        form = form.child(p.field("find-doc", "Search Pano docs", "", cx));
        let q = p.value("find-doc", cx).to_lowercase();
        let mut seen = std::collections::HashSet::new();
        let mut shown = 0;
        for doc in list(&mine["docs"]).iter().chain(list(&shared["docs"])) {
            let id = s(&doc["id"]).to_string();
            let title = doc["title"]
                .as_str()
                .filter(|v| !v.is_empty())
                .unwrap_or("Untitled");
            if id.is_empty() || !seen.insert(id.clone()) || !title.to_lowercase().contains(&q) {
                continue;
            }
            shown += 1;
            let linked = visible.iter().any(|l| doc_id(l) == id);
            let selected = p.choices.get("document") == Some(&id);
            let owned = list(&mine["docs"]).iter().any(|v| v["id"] == id);
            let already_shared = list(&shared["docs"]).iter().any(|v| v["id"] == id);
            form = form.child(p.action(
                ui::forms::Action::Cancel,
                linked,
                &format!(
                    "{}{} · {}",
                    if selected { "✓ " } else { "" },
                    title,
                    if linked {
                        "Already linked"
                    } else if owned {
                        "Yours"
                    } else {
                        doc["ownerName"].as_str().unwrap_or("A teammate")
                    }
                ),
                cx,
                move |p, _, _| {
                    p.choices.insert("document".into(), id.clone());
                },
            ));
            if selected && owned && !already_shared {
                form = form.child(p.help("Adding this document shares it with this team."))
            }
        }
        if shown == 0 {
            form = form.child(p.help("No matching Pano docs."))
        }
    } else {
        form =
            form.child(p.field("url", "URL", "", cx))
                .child(p.field("link_title", "Title", "", cx))
    }
    form.child(
        row()
            .child(p.choose("Cancel", "", cx))
            .child(p.project_action("Add", cx, move |p, cx| {
                let body = if pano {
                    let Some(doc) = p.choices.get("document") else {
                        p.error = "Choose a Pano doc.".into();
                        return;
                    };
                    json!({"docId":doc})
                } else {
                    let url = p.value("url", cx);
                    if !valid_url(&url) {
                        p.error = "Enter an HTTP or HTTPS URL.".into();
                        return;
                    }
                    json!({"url":url,"title":p.value("link_title",cx)})
                };
                let team = p.segment(2);
                if issue {
                    p.run(
                        request!(
                            r::post_teams_team_issues_id_links(
                                &team,
                                s(&p.data["detail"]["issue"]["id"]),
                                &Default::default()
                            )
                            .json(&body)
                        ),
                        Page::saved,
                        cx,
                    )
                } else {
                    p.run(
                        request!(
                            r::post_teams_team_projects_id_links(
                                &team,
                                &p.segment(4),
                                &Default::default()
                            )
                            .json(&body)
                        ),
                        Page::saved,
                        cx,
                    )
                }
            })),
    )
}
fn milestones(p: &mut Page, data: &Value, cx: &mut Ctx<Page>) -> View {
    let mut b = col().gap(px(8.)).child(section_title(
        p,
        "Milestones",
        list(&data["milestones"]).len(),
    ));
    let mut editing = Value::Null;
    for m in list(&data["milestones"]) {
        let key = s(&m["id"]).to_owned();
        let v = m["version"].as_i64().unwrap_or_default();
        let mode = format!("milestone-{key}");
        if mode == p.mode {
            editing = m.clone()
        }
        let url = format!(
            "/teams/{}/projects/{}?tab=issues&milestone={key}",
            p.segment(2),
            p.segment(4)
        );
        b = b.child(
            row()
                .group("milestone-row")
                .flex_nowrap()
                .child(ui::icons::icon(
                    r#"<path stroke-width="1.7" d="M5 21V3H18L15 8L18 13H5"/>"#,
                    14.,
                    p.p.muted,
                ))
                .child(
                    control(
                        p,
                        format!("point-{key}"),
                        s(&m["name"]),
                        cx,
                        move |p, cx| p.go(&url, cx),
                    )
                    .flex_1()
                    .min_w_0()
                    .child(line(s(&m["name"]).to_owned(), 13., 18., p.p.ink).truncate())
                    .tooltip(ui::tooltip::title(s(&m["description"]).to_owned())),
                )
                .child(
                    p.help(display_day(s(&m["targetDate"])))
                        .id(format!("milestone-target-{key}"))
                        .tooltip(ui::tooltip::title(target_title(s(&m["targetDate"])))),
                )
                .when(!p.small, |d| {
                    d.child(row().w(px(116.)).child(meter(
                        p,
                        m["done"].as_u64().unwrap_or(0),
                        m["total"].as_u64().unwrap_or(0),
                    )))
                })
                .child(p.help(format!(
                    "{} / {}",
                    m["done"].as_u64().unwrap_or_default(),
                    m["total"].as_u64().unwrap_or_default()
                )))
                .child(header_action(
                    p,
                    &format!("Edit milestone {key}"),
                    PENCIL,
                    "milestone-row",
                    cx,
                    move |p, _| p.set_mode(&mode),
                ))
                .child(if p.mode != format!("delete-{key}") {
                    div().child(header_action(
                        p,
                        &format!("Delete milestone {key}"),
                        TRASH,
                        "milestone-row",
                        cx,
                        move |p, _| p.set_mode(&format!("delete-{key}")),
                    ))
                } else {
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
                    })
                }),
        );
    }
    if !p.mode.starts_with("milestone") {
        return b.child(secondary(p, "+ Add a milestone", "milestone", cx));
    }
    if p.mode != "milestone" && editing.is_null() {
        return b
            .child(p.help("This milestone was deleted. Your draft is still here."))
            .child(p.field("name", "Name", "", cx))
            .child(p.area("description", "Description", "", cx))
            .child(day_field(p, "targetDate", "Target date", "", cx))
            .child(p.choose("Discard draft", "", cx));
    }
    col()
        .gap(px(12.))
        .child(p.field("name", "Name", s(&editing["name"]), cx))
        .child(p.area("description", "Description", s(&editing["description"]), cx))
        .child(day_field(
            p,
            "targetDate",
            "Target date",
            s(&editing["targetDate"]),
            cx,
        ))
        .child(
            row()
                .child(p.choose("Cancel", "", cx))
                .child(p.project_action("Save milestone", cx, move |p, cx| {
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
                })),
        )
}
use gpui::{FontWeight, div, rgb};
pub(super) fn project_issues() -> Value {
    let mut out = vec![];
    for (i, title) in [
        "Review navigation",
        "Show recent workspaces",
        "Connect data sources",
        "Improve contrast",
        "Test keyboard navigation",
        "Polish empty state",
    ]
    .iter()
    .enumerate()
    {
        let mut issue = issue_example();
        issue["id"] = json!(format!("i{i}"));
        issue["title"] = json!(title);
        issue["identifier"] = json!(format!("DES-{}", 12 + i));
        issue["assignee"] = people()[i % 2].clone();
        issue["status"] = json!(
            [
                "ongoing",
                "backlog",
                "blocked",
                "notstarted",
                "completed",
                "completed"
            ][i]
        );
        if i % 2 == 1 {
            issue["priority"] = json!("medium")
        }
        if i == 2 {
            issue["blockedByOpen"] = json!(1)
        }
        out.push(issue)
    }
    json!({"issues":out})
}
pub(super) async fn load_all(
    api: Api,
    account: String,
    team: String,
    id: String,
) -> client::api::Result<Value> {
    load_issues(api, account, team, id, false).await
}
async fn load_issues(
    api: Api,
    account: String,
    team: String,
    id: String,
    worked: bool,
) -> client::api::Result<Value> {
    let mut data = json!({"issues":[]});
    let mut seen = std::collections::HashSet::new();
    loop {
        let cursor = s(&data["nextCursor"]).to_owned();
        if !seen.insert(cursor.clone()) {
            return Err(Error::Invalid("Repeated issue cursor"));
        }
        let mut req = r::get_teams_team_issues(&team).query("cursor", cursor);
        if worked {
            req = req.query("workedBy", "me")
        }
        if !id.is_empty() {
            req = req.query("project", &id)
        }
        if !account.is_empty() {
            req = req.account(&account)
        }
        let next = serde_json::to_value(req.send(&api).await?)?;
        append(&mut data, "issues", next);
        if s(&data["nextCursor"]).is_empty() {
            return Ok(data);
        }
    }
}
fn matches_issue(
    i: &Value,
    q: &str,
    who: &str,
    priority: &str,
    milestone: &str,
    blocked: bool,
) -> bool {
    (q.is_empty()
        || ["identifier", "title"]
            .iter()
            .any(|k| s(&i[k]).to_lowercase().contains(q)))
        && match who {
            "" => true,
            "unassigned" => s(&i["assignee"]["userId"]).is_empty(),
            _ => s(&i["assignee"]["userId"]) == who,
        }
        && (priority.is_empty() || i["priority"] == priority)
        && (milestone.is_empty() || i["milestoneId"] == milestone)
        && (!blocked || i["blockedByOpen"].as_u64().unwrap_or(0) > 0)
}
fn order_between(before: Option<f64>, after: Option<f64>) -> f64 {
    match (before, after) {
        (Some(a), Some(b)) => (a + b) / 2.,
        (Some(a), None) => a + 1.,
        (None, Some(b)) => b - 1.,
        _ => 0.,
    }
}
#[derive(Clone)]
struct DragIssue {
    id: String,
    version: i64,
    title: String,
    project: String,
    team: String,
    palette: ui::theme::Palette,
}
impl gpui::Render for DragIssue {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Ctx<Self>) -> impl gpui::IntoElement {
        line(self.title.clone(), 13., 18., self.palette.ink)
            .p(px(12.))
            .w(px(172.))
            .bg(rgb(self.palette.line))
            .rounded(px(12.))
            .shadow(ui::theme::shadow_md())
    }
}
fn drop_issue(
    p: &mut Page,
    drag: &DragIssue,
    status: &str,
    before_id: Option<&str>,
    cx: &mut Ctx<Page>,
) {
    if p.busy
        || drag.team != p.segment(2)
        || drag.project != p.segment(4)
        || before_id == Some(drag.id.as_str())
    {
        return;
    }
    let page = if p.choices.get("filter:who").is_some_and(|v| v == "worked") {
        "worked-issues"
    } else {
        "issues"
    };
    let mut others: Vec<_> = list(&p.data[page]["issues"])
        .iter()
        .filter(|i| i["status"] == status && i["id"] != drag.id)
        .collect();
    others.sort_by(|a, b| order(a).total_cmp(&order(b)));
    let pos = others
        .iter()
        .position(|i| Some(s(&i["id"])) == before_id)
        .unwrap_or(others.len());
    let next = order_between(
        pos.checked_sub(1).map(|n| order(others[n])),
        others.get(pos).map(|i| order(i)),
    );
    let patch = json!({"status":status,"sortOrder":next,"version":drag.version});
    if p.demo {
        if let Some(items) = p.data[page]["issues"].as_array_mut()
            && let Some(i) = items.iter_mut().find(|i| i["id"] == drag.id)
        {
            i["status"] = json!(status);
            i["sortOrder"] = json!(next);
        }
    } else {
        p.run(
            request!(
                r::patch_teams_team_issues_id(&drag.team, &drag.id, &Default::default())
                    .json(&patch)
            ),
            Page::saved,
            cx,
        );
    }
    cx.stop_propagation();
    cx.notify()
}
fn order(i: &Value) -> f64 {
    i["sortOrder"].as_f64().unwrap_or(0.)
}
fn issue_row(p: &Page, i: &Value, board: bool, cx: &Ctx<Page>) -> View {
    let key = s(&i["identifier"]);
    let id = s(&i["id"]).to_owned();
    let url = format!(
        "/teams/{}/issues/{}",
        p.segment(2),
        if key.is_empty() { &id } else { key }
    );
    let title = s(&i["title"]).to_owned();
    let status = s(&i["status"]).to_owned();
    let muted = matches!(status.as_str(), "completed" | "rejected");
    let who = s(&i["assignee"]["name"]);
    let mut meta = row()
        .flex_nowrap()
        .child(priority_mark(p, s(&i["priority"])))
        .child(line(key.to_owned(), 11., 16., p.p.muted));
    if i["blockedByOpen"].as_u64().unwrap_or(0) > 0 {
        meta = meta.child(ui::icons::icon(
            r#"<path stroke-width="2" d="M3 7L12 2L21 7V17L12 22L3 17ZM9 9V15M15 9V15"/>"#,
            12.,
            0xfe9a00,
        ))
    }
    let mut end = row().flex_nowrap().justify_end();
    let subs = &i["subIssues"];
    let total = subs["total"]
        .as_u64()
        .or_else(|| subs.as_u64())
        .unwrap_or_default();
    if total > 0 {
        let done = subs["completed"]
            .as_u64()
            .or_else(|| i["subIssuesCompleted"].as_u64())
            .unwrap_or_default();
        end = end.child(
            p.help(format!("{done} / {total}"))
                .id("sub-issues")
                .tooltip(ui::tooltip::title(format!(
                    "{done} of {total} sub-issues completed"
                ))),
        )
    }
    if i["tasks"].as_u64().unwrap_or(0) > 1 {
        let total = i["tasks"].as_u64().unwrap_or(0);
        let done = i["tasksCompleted"].as_u64().unwrap_or(0);
        end = end.child(
            row()
                .w(px(84.))
                .child(meter(p, done, total))
                .child(p.help(format!("{done}/{total}"))),
        );
    }
    if !board && !s(&i["dueDate"]).is_empty() {
        end = end.child(p.help(display_day(s(&i["dueDate"]))))
    }
    if !who.is_empty() {
        end = end.child(p.avatar(&i["assignee"], 16., cx))
    }
    let card = control(
        p,
        format!("issue-{id}"),
        format!("{key} {title}"),
        cx,
        move |p, cx| p.go(&url, cx),
    );
    let title_line = line(
        title.clone(),
        13.,
        18.,
        if muted { p.p.muted } else { p.p.ink },
    )
    .min_w_0();
    if !board {
        return div().child(
            card.w_full()
                .h(px(36.))
                .px(px(6.))
                .gap(px(12.))
                .child(meta)
                .child(status_mark(p, &status))
                .child(title_line.flex_1().truncate())
                .child(end),
        );
    }
    let drag = DragIssue {
        id: id.clone(),
        title,
        team: p.segment(2),
        project: p.segment(4),
        version: i["version"].as_i64().unwrap_or_default(),
        palette: p.p,
    };
    div().child(
        card.w_full()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(12.))
            .bg(rgb(if p.dark { 0x27272a } else { 0xf4f4f5 }))
            .child(meta.min_h(px(16.)).mb(px(2.)))
            .child(title_line)
            .child(end.w_full().min_h(px(16.)))
            .cursor_grab()
            .on_drag(drag, |d, _, _, cx| cx.new(|_| d.clone()))
            .on_drop(
                cx.listener(move |p, d: &DragIssue, _, cx| {
                    drop_issue(p, d, &status, Some(&id), cx)
                }),
            ),
    )
}
pub(super) struct PropertyField {
    options: Vec<(String, String)>,
    dark: bool,
    field: gpui::Entity<ui::forms::Select>,
}
pub(super) fn form_choice(
    p: &mut Page,
    key: &'static str,
    default: &str,
    options: Vec<(String, String)>,
    cx: &mut Ctx<Page>,
) -> View {
    use ui::forms::{Choice, Picked, Select, SelectKind};
    let value = p.choices.get(key).map_or(default, String::as_str);
    if let Some(saved) = p.property_fields.get(key)
        && saved.dark == p.dark
        && saved.options == options
        && saved
            .field
            .read(cx)
            .selected()
            .is_some_and(|item| item.id == value)
    {
        return col().w_full().min_w_0().child(saved.field.clone());
    }
    let title = match key {
        "projectId" => "Project".into(),
        "parentId" => "Parent issue".into(),
        "milestoneId" => "Milestone".into(),
        "workspaceId" => "Workspace".into(),
        _ => label(key),
    };
    let items = options
        .iter()
        .map(|(id, name)| Choice {
            id: id.clone(),
            name: name.clone(),
            detail: String::new(),
        })
        .collect();
    let kind = if matches!(
        key,
        "lead" | "assignee" | "parentId" | "milestoneId" | "projectId" | "workspaceId"
    ) {
        SelectKind::Model
    } else {
        SelectKind::Select
    };
    let field = cx.new(|cx| Select::new(kind, &title, items, value, p.p, cx));
    let original = value.to_owned();
    cx.subscribe(&field, move |page, field, picked: &Picked, cx| {
        if !page.busy
            && page
                .property_fields
                .get(key)
                .is_some_and(|f| f.field == field)
        {
            let previous = page.choices.get(key).unwrap_or(&original).clone();
            select_relation(&mut page.choices, key, &picked.0, &previous);
            cx.notify();
        }
    })
    .detach();
    p.property_fields.insert(
        key,
        PropertyField {
            dark: p.dark,
            options,
            field: field.clone(),
        },
    );
    col().w_full().min_w_0().child(field)
}

fn filter_choice(
    p: &Page,
    key: &'static str,
    options: Vec<(String, String)>,
    cx: &Ctx<Page>,
) -> View {
    choice(p, key, "", options, cx)
}
pub(super) fn choice(
    p: &Page,
    key: &'static str,
    default: &str,
    options: Vec<(String, String)>,
    cx: &Ctx<Page>,
) -> View {
    let value = p.choices.get(key).map_or(default, String::as_str);
    let prior = value.to_string();
    let fallback = (prior.clone(), prior.clone());
    let current = options
        .iter()
        .find(|(id, _)| id == value)
        .or_else(|| options.first().filter(|_| value.is_empty()))
        .unwrap_or(&fallback);
    let open = p.choices.get("menu").is_some_and(|m| m == key);
    let blockers = if key == "filter:priority" { 3 } else { 0 };
    let count = options.len() + blockers + 1;
    let mut menu = col()
        .on_key_down(cx.listener(move |p, event: &gpui::KeyDownEvent, _, cx| {
            if open && event.keystroke.key == "escape" {
                p.choices.remove("menu");
                cx.stop_propagation();
                cx.notify()
            }
        }))
        .child(
            control(p, key, current.1.clone(), cx, move |p, _| {
                if open {
                    p.choices.remove("menu");
                } else {
                    p.choices.insert("menu".into(), key.into());
                }
            })
            .aria_expanded(open)
            .on_key_down(ui::rows::tab_arrows(0, if open { count } else { 1 }))
            .border_1()
            .border_color(rgb(p.p.line))
            .h(px(32.))
            .px(px(8.))
            .child(line(current.1.clone(), 12., 16., p.p.ink))
            .when(
                key == "filter:priority"
                    && p.choices
                        .get("filter:blocked")
                        .is_some_and(|v| !v.is_empty()),
                |d| {
                    d.child(p.help(if p.choices["filter:blocked"] == "yes" {
                        "Blocked"
                    } else {
                        "Not blocked"
                    }))
                },
            )
            .child(ui::icons::icon(
                r#"<path stroke-width="2" d="m6 9 6 6 6-6"/>"#,
                12.,
                p.p.muted,
            )),
        );
    if open {
        if key == "filter:priority" {
            for (index, (id, name)) in [
                ("", "Any blockers"),
                ("yes", "Blocked"),
                ("no", "Not blocked"),
            ]
            .into_iter()
            .enumerate()
            {
                menu = menu.child(
                    control(p, format!("blocked-{id}"), name, cx, move |p, _| {
                        p.choices.insert("filter:blocked".into(), id.into());
                        p.choices.remove("menu");
                    })
                    .on_key_down(ui::rows::tab_arrows(index + 1, count))
                    .h(px(28.))
                    .child(p.help(name)),
                );
            }
        }
        for (index, (id, name)) in options.into_iter().enumerate() {
            let prior = prior.clone();
            menu = menu.child(
                control(p, format!("{key}-{id}"), name.clone(), cx, move |p, _| {
                    select_relation(&mut p.choices, key, &id, &prior);
                    p.choices.remove("menu");
                })
                .on_key_down(ui::rows::tab_arrows(index + 1 + blockers, count))
                .h(px(28.))
                .px(px(8.))
                .child(p.help(name)),
            )
        }
    }
    menu
}
fn issues(p: &mut Page, data: &Value, cx: &mut Ctx<Page>) -> View {
    let team = p.segment(2);
    let id = p.segment(4);
    if !roster(p, cx) {
        return p.wait(cx);
    }
    let worked = p.choices.get("filter:who").is_some_and(|x| x == "worked");
    let Some(all) = p.read(
        if worked { "worked-issues" } else { "issues" },
        project_issues(),
        move |api, account| load_issues(api, account, team, id, worked),
        cx,
    ) else {
        return p.wait(cx);
    };
    let view = p
        .choices
        .get("filter:view")
        .cloned()
        .unwrap_or_else(|| p.query("view"));
    let board = view == "board";
    let milestones = view == "milestones";
    let mut tabs = row()
        .flex_nowrap()
        .gap_0()
        .p(px(3.))
        .bg(rgb(if p.dark { 0x09090b } else { 0xf3f4f6 }))
        .border_1()
        .border_color(rgb(p.p.line))
        .rounded(px(8.));
    for (key, name, active) in [
        ("list", "List", !board && !milestones),
        ("board", "Board", board),
        ("milestones", "Milestones", milestones),
    ] {
        tabs = tabs.child(
            control(p, key, name, cx, move |p, _| {
                p.choices.insert("filter:view".into(), key.into());
            })
            .px(px(22.))
            .h(px(24.))
            .when(active, |d| {
                d.bg(rgb(if p.dark { 0x27272a } else { p.p.stage }))
                    .shadow(ui::theme::shadow_sm())
            })
            .child(
                line(name, 10., 15., if active { p.p.accent } else { p.p.quiet })
                    .font_weight(FontWeight::SEMIBOLD),
            ),
        )
    }
    let mut who = vec![
        ("".into(), "Anyone".into()),
        ("mine".into(), "Assigned to me".into()),
        ("worked".into(), "Worked on by me".into()),
        ("unassigned".into(), "Unassigned".into()),
    ];
    who.extend(
        list(&p.data["roster"]["members"])
            .iter()
            .map(|m| (s(&m["userId"]).into(), s(&m["name"]).into())),
    );
    let mut priorities = vec![("".into(), "Any priority".into())];
    priorities.extend(PRIORITY.iter().map(|k| (k.to_string(), label(k))));
    let mut points = vec![("".into(), "Any milestone".into())];
    points.extend(
        list(&data["milestones"])
            .iter()
            .map(|m| (s(&m["id"]).into(), s(&m["name"]).into())),
    );
    let initial = p.query("milestone");
    p.choices
        .entry("filter:milestone".into())
        .or_insert(initial);
    let first = !p.fields.contains_key("q");
    let saved = p.choices.get("q").cloned().unwrap_or_default();
    p.field("q", "Search", &saved, cx);
    let search = p.fields["q"].clone();
    if first {
        search.update(cx, |e, _| {
            e.inline = Some(ui::editor::Inline {
                size: 12.,
                line: 16.,
                height: 30.,
                weight: FontWeight::NORMAL,
            })
        });
        cx.subscribe(&search, |p, e, event, cx| {
            if matches!(event, ui::editor::EditorEvent::Changed) {
                p.choices.insert("q".into(), e.read(cx).value().into());
                cx.notify()
            }
        })
        .detach();
    }
    let q = p.value("q", cx).trim().to_lowercase();
    let get = |key: &str| p.choices.get(key).map_or("", String::as_str);
    let blocked = get("filter:blocked");
    let mut toolbar =
        row()
            .child(tabs)
            .child(filter_choice(p, "filter:who", who, cx))
            .child(filter_choice(p, "filter:priority", priorities, cx))
            .child(filter_choice(p, "filter:milestone", points.clone(), cx))
            .child(
                row()
                    .flex_nowrap()
                    .border_1()
                    .border_color(rgb(p.p.line))
                    .rounded(px(8.))
                    .w(px(224.))
                    .h(px(32.))
                    .px(px(8.))
                    .child(ui::icons::icon(ui::icons::SEARCH, 14., p.p.muted))
                    .child(div().flex_1().min_w_0().relative().child(search).when(
                        q.is_empty(),
                        |d| {
                            d.child(
                                line("Search", 12., 16., p.p.muted)
                                    .absolute()
                                    .left_0()
                                    .top(px(7.)),
                            )
                        },
                    ))
                    .child(
                        line("/", 10., 14., p.p.muted)
                            .px(px(5.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(p.p.line)),
                    ),
            );
    toolbar = toolbar
        .child(div().flex_1())
        .child(primary(p, "New issue", "issue", cx));
    let mut entries: Vec<_> = list(&all["issues"])
        .iter()
        .filter(|i| {
            (blocked != "no" || i["blockedByOpen"].as_u64().unwrap_or(0) == 0)
                && matches_issue(
                    i,
                    &q,
                    match get("filter:who") {
                        "mine" => s(&p.data["user"]["id"]),
                        "worked" => "",
                        v => v,
                    },
                    get("filter:priority"),
                    get("filter:milestone"),
                    blocked == "yes",
                )
        })
        .collect();
    entries.sort_by(|a, b| order(a).total_cmp(&order(b)));
    let body = col().gap(px(16.)).child(toolbar);
    if entries.is_empty() {
        return body.child(
            p.help(if list(&all["issues"]).is_empty() {
                "No issues yet"
            } else {
                "No issues match."
            })
            .text_center()
            .mt(px(64.)),
        );
    }
    let groups = if milestones {
        points[0].1 = "No milestone".into();
        points
    } else {
        STATUS[..6]
            .iter()
            .map(|k| (k.to_string(), label(k)))
            .collect()
    };
    let mut lanes = div().flex().gap(px(16.)).when(!board, |d| d.flex_col());
    let field = if milestones { "milestoneId" } else { "status" };
    let lengths = std::rc::Rc::new(
        groups
            .iter()
            .map(|(key, _)| entries.iter().filter(|i| s(&i[field]) == key).count())
            .collect::<Vec<_>>(),
    );
    let mut offset = 0;
    for (column, (key, name)) in groups.into_iter().enumerate() {
        let rows: Vec<_> = entries.iter().filter(|i| s(&i[field]) == key).collect();
        if rows.is_empty() && !board {
            continue;
        }
        let mut lane = col()
            .id(format!("lane-{key}"))
            .flex_none()
            .min_h(px(104.))
            .when(board, |d| d.w(px(172.)))
            .child(
                row()
                    .h(px(36.))
                    .pl(px(6.))
                    .when(!milestones, |d| d.child(status_mark(p, &key)))
                    .child(section_title(p, &name, rows.len())),
            );
        if rows.is_empty() {
            lane = lane.child(
                p.help("No issues")
                    .text_center()
                    .py(px(24.))
                    .border_1()
                    .border_color(rgb(p.p.line))
                    .border_dashed()
                    .rounded(px(12.)),
            )
        }
        for (index, i) in rows.into_iter().enumerate() {
            let lengths = lengths.clone();
            let current = offset + index;
            lane = lane.child(
                issue_row(p, i, board, cx)
                    .when(board, |d| d.mb(px(8.)))
                    .on_key_down(move |e, w, cx| {
                        if e.keystroke.modifiers != gpui::Modifiers::default() {
                            return;
                        }
                        if let Some(target) =
                            neighbor(&lengths, column, index, board, &e.keystroke.key)
                        {
                            for _ in 0..current.abs_diff(target) {
                                if target < current {
                                    w.focus_prev(cx)
                                } else {
                                    w.focus_next(cx)
                                }
                            }
                            cx.stop_propagation();
                        }
                    }),
            );
        }
        offset += lengths[column];
        if board {
            let bg = p.p.hover;
            lane = lane
                .drag_over::<DragIssue>(move |d, _, _, _| d.bg(rgb(bg)))
                .on_drop(
                    cx.listener(move |p, d: &DragIssue, _, cx| drop_issue(p, d, &key, None, cx)),
                );
        }
        lanes = lanes.child(lane);
    }
    body.child(
        div()
            .id("issue-scroll")
            .w_full()
            .overflow_x_scroll()
            .child(lanes),
    )
}
#[test]
fn issue_filters_and_drop_positions() {
    let sample = project_issues();
    let i = &sample["issues"][2];
    assert!(matches_issue(i, "des-14", "u0", "high", "m", true));
    for (q, who, priority, m) in [
        ("other", "", "", ""),
        ("", "unassigned", "", ""),
        ("", "", "low", ""),
        ("", "", "", "other"),
    ] {
        assert!(!matches_issue(i, q, who, priority, m, false));
    }
    assert!(!matches_issue(&sample["issues"][0], "", "", "", "", true));
    assert_eq!(order_between(None, None), 0.);
    assert_eq!(order_between(None, Some(3.)), 2.);
    assert_eq!(order_between(Some(3.), None), 4.);
    assert_eq!(order_between(Some(3.), Some(4.)), 3.5);
}
fn progress(p: &Page, project: &Value, cx: &Ctx<Page>) -> View {
    let counts = &project["counts"];
    let (done, total, rejected) = totals(project);
    let summary = if rejected == 0 {
        format!("{done} of {total} issues completed")
    } else {
        format!("{done} of {total} issues completed · {rejected} rejected")
    };
    let ratio = done as f32 / total.max(1) as f32;
    let mut out = col()
        .gap(px(8.))
        .child(line("Progress", 12., 16., p.p.ink).font_weight(FontWeight::SEMIBOLD))
        .child(
            row()
                .child(p.page_title(&format!("{:.0}%", ratio * 100.)))
                .items_end()
                .child(p.help(summary)),
        )
        .child(
            div()
                .w_full()
                .h(px(4.))
                .bg(rgb(p.p.line))
                .rounded_full()
                .child(
                    div()
                        .w(gpui::relative(ratio.min(1.)))
                        .h_full()
                        .bg(rgb(if p.dark { 0xaec477 } else { p.p.quiet }))
                        .rounded_full(),
                ),
        )
        .when(!list(&project["working"]["people"]).is_empty(), |d| {
            d.child(
                row()
                    .mt(px(4.))
                    .mb(px(6.))
                    .child(avatars(p, &project["working"], cx))
                    .child(p.help("working on it now")),
            )
        });
    for keys in STATUS[..6].chunks(2) {
        let mut r = row().gap(px(16.)).flex_nowrap();
        for key in keys {
            r = r.child(
                row()
                    .flex_nowrap()
                    .flex_1()
                    .h(px(20.))
                    .child(status_mark(p, key))
                    .child(p.help(label(key)).flex_1())
                    .child(line(
                        counts[key].as_u64().unwrap_or_default().to_string(),
                        12.,
                        16.,
                        p.p.muted,
                    )),
            );
        }
        out = out.child(r)
    }
    out
}
fn project_header(p: &Page, project: &Value, issues: bool, cx: &Ctx<Page>) -> View {
    let url = format!("/teams/{}/projects", p.segment(2));
    let base = format!("{}/{}", url, s(&project["id"]));
    let mut tabs = row()
        .flex_nowrap()
        .gap_0()
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(p.p.line))
        .bg(rgb(if p.dark { 0x09090b } else { 0xf3f4f6 }))
        .p(px(4.));
    for (title, active, url) in [
        ("OVERVIEW", !issues, base.clone()),
        ("ISSUES", issues, format!("{base}?tab=issues")),
    ] {
        tabs = tabs.child(
            control(p, title, title, cx, move |p, cx| p.go(&url, cx))
                .px(px(19.))
                .h(px(28.))
                .when(active, |d| {
                    d.bg(rgb(if p.dark { 0x27272a } else { p.p.stage }))
                        .shadow(ui::theme::shadow_sm())
                })
                .child(
                    line(title, 10., 15., if active { p.p.accent } else { p.p.quiet })
                        .font_weight(FontWeight::SEMIBOLD),
                ),
        )
    }
    let status = s(&project["status"]);
    let priority = s(&project["priority"]);
    let lead = s(&project["lead"]["name"]);
    let day = |k: &str, fallback: &str| {
        if s(&project[k]).is_empty() {
            line(fallback.to_owned(), 12., 16., p.p.muted)
        } else {
            line(display_day(s(&project[k])), 12., 16., p.p.ink)
        }
    };
    let archived = project["status"] == "archived";
    let version = project["version"].clone();
    let heading = col().group("project-head")
        .gap(px(2.))
        .child(
            control(p, "all-projects", "Projects", cx, move |p, cx| {
                p.go(&url, cx)
            })
            .child(p.help("Projects")),
        )
        .child(
            row()
                .flex_nowrap()
                .child(project_icon(p, project, 20.))
                .child(p.page_title(s(&project["name"])).min_w_0().truncate())
                .child(header_action(p,"Edit project",PENCIL,"project-head",cx,|p,_|p.set_mode("edit")))
                .child(header_action(p,if archived{"Unarchive project"}else{"Archive project"},r#"<path stroke-width="1.8" d="M3 4H21V8H3ZM5 8V20H19V8M9 12H15"/>"#,"project-head",cx,move|p,cx|{
                    p.run(request!(r::patch_teams_team_projects_id(&p.segment(2),&p.segment(4),&Default::default()).json(&json!({"status":if archived{"notstarted"}else{"archived"},"version":version}))),Page::saved,cx)
                }))
                .child(header_action(p,"Delete project",TRASH,"project-head",cx,|p,_|p.set_mode("delete"))),
        )
        .child(
            control(p, "edit-properties", "Edit project", cx, |p, _| {
                p.set_mode("edit")
            })
            .mt(px(10.))
            .min_h(px(26.))
            .flex_wrap()
            .child(status_mark(p, status))
            .child(line(label(status), 12., 16., p.p.ink))
            .child(priority_mark(p, priority).ml(px(8.)))
            .child(line(label(priority), 12., 16., p.p.ink))
            .when(!lead.is_empty(), |d| {
                d.child(p.avatar(&project["lead"], 16., cx).ml(px(8.)))
                    .child(line(lead.to_owned(), 12., 16., p.p.ink))
            })
            .child(
                ui::icons::icon(
                    r#"<path stroke-width="1.75" d="M3 5h18v16H3zM3 10h18M8 3v4m8-4v4"/>"#,
                    14.,
                    p.p.muted,
                )
                .ml(px(8.)),
            )
            .child(day("startDate", "Start"))
            .child(p.help("→"))
            .child(day("targetDate", "Target")),
        );
    row()
        .items_start()
        .when(p.small, |d| d.flex_col())
        .child(heading.when(!p.small, |d| d.flex_1().min_w_0()))
        .child(tabs)
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let (team, id) = (p.segment(2), p.segment(4));
    let data = match detail(
        p,
        "project",
        json!({"project":example(),"milestones":[{"id":"m","name":"First release","targetDate":"2027-01-20"}]}),
        request!(r::get_teams_team_projects_id(&team, &id)),
        cx,
    ) {
        Ok(data) => data,
        Err(view) => return view,
    };
    let project = &data["project"];
    let version = project["version"].as_i64().unwrap_or_default();
    let tab = p.query("tab") == "issues";
    let header = project_header(p, project, tab, cx);
    let mut b = col().gap(px(16.));
    if p.mode == "delete" {
        return dialog(
            p,
            "Delete project",
            col()
                .gap(px(12.))
                .child(p.help("This deletes the project and its issues for everyone."))
                .child(p.confirm("Delete project", "delete", cx, move |p, cx| {
                    p.run(
                        request!(
                            r::delete_teams_team_projects_id(&p.segment(2), &p.segment(4))
                                .query("version", version)
                        ),
                        |p, _, cx| p.go(&format!("/teams/{}/projects", p.segment(2)), cx),
                        cx,
                    )
                })),
            cx,
        );
    }
    if p.mode == "link" {
        let body = links(p, &data, false, cx);
        return dialog(p, "Add a link", body, cx);
    }
    if p.mode.starts_with("milestone") {
        let body = milestones(p, &data, cx);
        return dialog(
            p,
            if p.mode == "milestone" {
                "New milestone"
            } else {
                "Edit milestone"
            },
            body,
            cx,
        );
    }
    if p.mode == "edit" {
        if !roster(p, cx) {
            return p.wait(cx);
        }
        b = b.child(properties(p, project, false, cx)).child(
            row()
                .child(p.choose("Cancel", "", cx))
                .child(p.project_action("Save", cx, move |p, cx| {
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
        return dialog(p, "Edit project", b, cx);
    } else if p.mode == "issue" {
        b = b.child(issue_form(p, json!({"projectId":id}), cx));
        return dialog(p, "New issue", b, cx);
    } else if tab {
        b = issues(p, &data, cx);
    } else {
        let left = col()
            .gap(px(10.))
            .min_w_0()
            .when(!s(&project["summary"]).is_empty(), |d| {
                d.child(line(s(&project["summary"]).to_owned(), 16., 24., p.p.ink))
            })
            .when(!s(&project["description"]).is_empty(), |d| {
                d.child(document(p, &project["description"], cx))
            })
            .when(
                s(&project["summary"]).is_empty() && s(&project["description"]).is_empty(),
                |d| d.child(secondary(p, "+ Add a description", "edit", cx)),
            )
            .child(milestones(p, &data, cx).mt(px(22.)));
        b = b
            .child(progress(p, project, cx))
            .child(section_title(p, "Working on it", list(&data["workspaces"]).len()).mt(px(20.)));
        for w in list(&data["workspaces"]) {
            let wid = s(&w["workspaceId"]).to_owned();
            if w["owner"]["userId"] != p.data["user"]["id"] || !w["owner"]["userId"].is_string() {
                b = b.child(p.help(s(&w["name"]).to_owned()));
                continue;
            }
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
            let Some(spaces) = shared_choices(p, &data, false, cx) else {
                return p.wait(cx);
            };
            b = col().gap(px(12.));
            if spaces.is_empty() {
                b=b.child(p.help("No other workspaces to add. Share a workspace and its tasks with this team first.")).child(p.link("Share your workspaces",format!("/teams/{team}/settings?tab=workspaces"),cx));
            }
            for w in spaces {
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
            b = b.child(p.choose("Cancel", "", cx));
            return dialog(p, "Add my workspace", b, cx);
        } else {
            b = b.child(secondary(p, "+ Add my workspace", "workspace", cx))
        }
        b = b.child(links(p, &data, false, cx).mt(px(16.)));
        b = col().gap(px(36.)).child(
            div()
                .flex()
                .items_start()
                .gap(px(40.))
                .when(p.compact, |d| d.flex_col())
                .child(
                    left.when(!p.compact, |d| d.flex_1())
                        .when(p.compact, |d| d.w_full()),
                )
                .child(
                    b.when(!p.compact, |d| d.w(px(320.)))
                        .when(p.compact, |d| d.w_full()),
                ),
        );
    }
    p.with_header(header, b)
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
        json!({"milestones":[{"id":"m","name":"First release","targetDate":"2027-01-20"}]}),
        request!(r::get_teams_team_projects_id(&team, &project)),
        cx,
    )?;
    let issues = p.read(
        &format!("parents-{project}"),
        json!({"issues":[issue_example()]}),
        request!(
            r::get_teams_team_issues(&team)
                .query("project", &project)
                .query("parent", "none")
        ),
        cx,
    )?;
    let mut b = col().gap(px(8.));
    for (key, label, items) in [
        ("projectId", "Project", &projects["projects"]),
        ("milestoneId", "Milestone", &detail["milestones"]),
        ("parentId", "Parent issue", &issues["issues"]),
    ] {
        let current = s(&source[key]);
        let mut options = Vec::new();
        if key != "projectId" {
            options.push((
                String::new(),
                if key == "milestoneId" {
                    "No milestone"
                } else {
                    "No parent"
                }
                .into(),
            ));
        }
        for item in list(items) {
            if !offered(key, item, source, current) {
                continue;
            }
            let id = s(&item["id"]).to_owned();
            let name = if key == "parentId" {
                format!("{} · {}", s(&item["identifier"]), s(&item["title"]))
            } else {
                s(&item["name"]).to_owned()
            };
            options.push((id, name));
        }
        b = b
            .child(p.heading(label))
            .child(form_choice(p, key, current, options, cx));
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
                                .query("parent", "none")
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
/// No archived project, and only another top-level issue as a parent.
fn offered(key: &str, item: &Value, source: &Value, current: &str) -> bool {
    match key {
        "projectId" => item["status"] != "archived" || item["id"] == current,
        "parentId" => item["id"] != source["id"] && s(&item["parentId"]).is_empty(),
        _ => true,
    }
}
#[test]
fn relations_offered() {
    let source = json!({"id":"a"});
    let archived = json!({"id":"p","status":"archived"});
    assert!(!offered("projectId", &archived, &source, ""));
    assert!(offered("projectId", &archived, &source, "p"));
    assert!(offered("parentId", &json!({"id":"b"}), &source, ""));
    assert!(!offered("parentId", &json!({"id":"a"}), &source, ""));
    assert!(!offered(
        "parentId",
        &json!({"id":"c","parentId":"b"}),
        &source,
        ""
    ));
    assert!(offered("milestoneId", &json!({"id":"m"}), &source, ""));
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

fn candidates(spaces: &Value, project: &Value, me: &str, work: bool) -> Vec<Value> {
    let mapped = list(&project["workspaces"]);
    let mut result = vec![];
    if work {
        for ws in mapped
            .iter()
            .filter(|w| w["owner"]["userId"] == me && w["workspaceId"].is_string())
        {
            result.push(json!({"id":ws["workspaceId"],"name":ws["name"]}));
        }
    }
    result.extend(
        list(&spaces["workspaces"])
            .iter()
            .filter(|ws| {
                ws["owner"]["userId"] == me
                    && ws["tasks"] == true
                    && ws["id"].is_string()
                    && s(&ws["forkOfId"]).is_empty()
                    && !mapped.iter().any(|w| w["workspaceId"] == ws["id"])
            })
            .cloned(),
    );
    result
}
pub(super) fn shared_choices(
    p: &mut Page,
    project: &Value,
    work: bool,
    cx: &mut Ctx<Page>,
) -> Option<Vec<Value>> {
    let spaces=p.read("shares",json!({"workspaces":[{"name":"Studio","id":"studio","owner":{"userId":"kai"},"tasks":true}]}),request!(r::get_teams_team_id_workspaces(&p.segment(2))),cx)?;
    Some(candidates(&spaces, project, s(&p.data["user"]["id"]), work))
}
#[test]
fn workspaces_offer_only_my_shared_roots_with_task_access() {
    let spaces = json!({"workspaces":[{"id":"a","tasks":true,"owner":{"userId":"kai"}},{"id":"b","tasks":false,"owner":{"userId":"kai"}},{"id":"c","tasks":true,"owner":{"userId":"kai"},"forkOfId":"a"},{"id":"d","tasks":true,"owner":{"userId":"other"}},{"id":"e","tasks":true,"owner":{"userId":"kai"}}]});
    let project = json!({"workspaces":[{"workspaceId":"e","owner":{"userId":"kai"}}]});
    assert_eq!(
        candidates(&spaces, &project, "kai", false),
        vec![spaces["workspaces"][0].clone()]
    );
    let choices = candidates(&spaces, &project, "kai", true);
    assert_eq!(choices.len(), 2);
    assert_eq!(choices[0]["id"], "e");
}

fn neighbor(lengths: &[usize], lane: usize, row: usize, board: bool, key: &str) -> Option<usize> {
    let offset = lengths[..lane].iter().sum::<usize>();
    let here = offset + row;
    match key {
        "up" | "k" if !board || row > 0 => here.checked_sub(1),
        "down" | "j" if !board || row + 1 < lengths[lane] => {
            (here + 1 < lengths.iter().sum()).then_some(here + 1)
        }
        "left" if board && lane > 0 => {
            let prev = lengths[lane - 1];
            Some(offset - prev + row.min(prev.checked_sub(1)?))
        }
        "right" if board => {
            Some(offset + lengths[lane] + row.min(lengths.get(lane + 1)?.checked_sub(1)?))
        }
        "home" => Some(if board { offset } else { 0 }),
        "end" => Some(if board {
            offset + lengths[lane] - 1
        } else {
            lengths.iter().sum::<usize>() - 1
        }),
        _ => None,
    }
}
#[test]
fn issue_navigation_clamps_short_columns_and_crosses_list_groups() {
    let grid = [3, 1, 0, 2];
    for (lane, row, board, key, target) in [
        (0, 2, true, "right", Some(3)),
        (1, 0, true, "left", Some(0)),
        (1, 0, true, "right", None),
        (1, 0, false, "j", Some(4)),
        (3, 0, false, "k", Some(3)),
        (0, 0, true, "up", None),
        (0, 2, true, "down", None),
        (3, 1, true, "home", Some(4)),
        (0, 2, false, "end", Some(5)),
        (3, 1, true, "right", None),
        (0, 0, false, "enter", None),
    ] {
        assert_eq!(neighbor(&grid, lane, row, board, key), target);
    }
}
