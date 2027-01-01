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
    let body = properties(p, &source, Some(links), cx);
    let footer = form_footer(p, cx).child(p.project_action(
        if edit { "Save" } else { "Create issue" },
        cx,
        move |p, cx| {
            if !edit
                && p.value("title", cx).is_empty()
                && let Some(title) = issue_title(&p.value("description", cx))
            {
                p.fields["title"].update(cx, |e, cx| e.set_value(&title, cx));
            }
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
            if edit {
                p.run(
                    request!(
                        r::patch_teams_team_issues_id(&team, s(&source["id"]), &Default::default())
                            .json(&fields)
                    ),
                    Page::saved,
                    cx,
                );
            } else {
                p.run(
                    request!(r::post_teams_team_issues(&team, &Default::default()).json(&fields)),
                    |p, v, cx| {
                        p.refresh();
                        p.message.clear();
                        p.notify(format!("{} created", s(&v["issue"]["identifier"])), cx)
                    },
                    cx,
                );
            }
        },
    ));
    if edit {
        body.child(footer)
    } else {
        large_dialog(p, "New issue", body, footer, cx)
    }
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
        let remove_label = format!("Remove {label}");
        b=b.child(div().id(format!("link-{key}")).child(row().flex_nowrap()
            .child(control(p,"open-link",label.clone(),cx,move|p,cx|{
                if !doc.is_empty(){p.go(&format!("/teams/{}/pano/{doc}",p.segment(2)),cx)}
                else if valid_url(&url){cx.open_url(&url)}
            }).h(px(32.)).flex_1().min_w_0().child(ui::icons::icon(r#"<path stroke-width="2" d="M9 15L15 9M10 7L13 4A5 5 0 0 1 20 11L17 14M14 17L11 20A5 5 0 0 1 4 13L7 10"/>"#,14.,p.p.muted))
            .child(line(label,12.,16.,p.p.ink).truncate()))
            .when(link["addedBy"].is_object(),|d|d.child(p.avatar(&link["addedBy"],16.,cx)))
                .child(
                    remove_relation(p, format!("unlink-{key}"),remove_label, cx, move |p, cx| {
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
// These actions only detach a link or dependency. The linked records stay.
pub(super) fn remove_relation(
    p: &Page,
    id: String,
    title: String,
    cx: &Ctx<Page>,
    act: impl Fn(&mut Page, &mut Ctx<Page>) + 'static,
) -> gpui::Stateful<View> {
    control(p, id, title, cx, act)
        .flex_none()
        .size(px(24.))
        .justify_center()
        .tooltip(ui::tooltip::title("Remove"))
        .child(ui::icons::icon(
            r#"<path stroke-width="2" stroke-linecap="round" d="M6 18L18 6M6 6L18 18"/>"#,
            14.,
            p.p.muted,
        ))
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
    let choose = cx.listener(|p, i: &usize, _, cx| {
        p.choices.insert(
            "link-kind".into(),
            if *i == 0 { "pano" } else { "url" }.into(),
        );
        p.error.clear();
        cx.notify();
    });
    let mut form = col().gap(px(12.)).child(ui::forms::segmented(
        "link-kind",
        "Link type",
        vec!["Pano doc".into(), "URL".into()],
        usize::from(!pano),
        ui::forms::SegmentStyle::Default,
        p.p,
        move |i, w, cx| choose(&i, w, cx),
    ));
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
    form.child(row().child(p.choose("Cancel", "", cx)).child(p.form_action(
        "Add",
        if pano {
            !p.choices.contains_key("document")
        } else {
            !valid_url(&p.value("url", cx))
        },
        cx,
        move |p, cx| {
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
        },
    )))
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
        let mode = format!("milestone-{key}");
        if mode == p.mode {
            editing = m.clone()
        }
        let url = format!(
            "/teams/{}/projects/{}?tab=issues&milestone={key}",
            p.segment(2),
            p.segment(4)
        );
        let done = m["done"].as_u64().unwrap_or_default();
        let total = m["total"].as_u64().unwrap_or_default();
        let title = s(&m["name"]);
        b=b.child(row().group("milestone-row").h(px(36.)).gap(px(4.)).mr(px(-4.)).flex_nowrap()
          .child(control(p,format!("point-{key}"),format!("Issues of milestone {title}"),cx,move|p,cx|p.go(&url,cx))
             .flex_1().gap(px(12.)).h_full().min_w_0()
             .child(ui::icons::icon(if done>0&&done==total{r#"<path fill="currentColor" stroke-width="1.7" d="M5 21V3H18L15 8L18 13H5"/>"#}else{r#"<path stroke-width="1.7" d="M5 21V3H18L15 8L18 13H5"/>"#},14.,if done>0&&done==total&&p.dark{0xaec477}else{p.p.muted}))
             .child(line(title.to_owned(),13.,18.,p.p.ink).flex_1().min_w_0().truncate().id("point-name").tooltip(ui::tooltip::title(s(&m["description"]).to_owned())))
             .child(p.help(display_day(s(&m["targetDate"]))).id("point-date").tooltip(ui::tooltip::title(target_title(s(&m["targetDate"])))))
             .child(row().flex_none().gap(px(8.)).pl(px(8.)).w(px(if p.compact{112.}else{176.}))
                .child(meter(p,done,total))
                .child(line(format!("{done} / {total}"),11.,16.,p.p.quiet).w(px(44.)).text_right())))
          .child(header_action(p,&format!("Edit milestone {title}"),PENCIL,"milestone-row",cx,move|p,_|p.set_mode(&mode))));
    }
    if !p.mode.starts_with("milestone") {
        return b.child(secondary(p, "+ Add a milestone", "milestone", cx).mt(px(-6.)));
    }
    if p.mode != "milestone" && editing.is_null() {
        return b
            .child(p.help("This milestone was deleted. Your draft is still here."))
            .child(p.field("name", "Name", "", cx))
            .child(p.area("description", "Description", "", cx))
            .child(day_field(p, "targetDate", "Target date", "", cx))
            .child(p.choose("Discard draft", "", cx));
    }
    let delete = editing["id"].as_str().map(|id| {
        let id = id.to_owned();
        let version = editing["version"].as_i64().unwrap_or_default();
        p.action(
            ui::forms::Action::QuietDanger,
            version < 1,
            "Delete",
            cx,
            move |p, _, cx| {
                p.run(
                    request!(
                        r::delete_teams_team_projects_id_milestones_milestone(
                            &p.segment(2),
                            &p.segment(4),
                            &id
                        )
                        .query("version", version)
                    ),
                    Page::saved,
                    cx,
                )
            },
        )
    });
    col()
        .gap(px(12.))
        .child(p.field("name", "Name", s(&editing["name"]), cx))
        .child(p.field("description", "Description", s(&editing["description"]), cx))
        .child(day_field(
            p,
            "targetDate",
            "Target date",
            s(&editing["targetDate"]),
            cx,
        ))
        .child(
            row()
                .children(delete)
                .child(div().flex_1())
                .child(p.choose("Cancel", "", cx))
                .child(p.project_action(
                    if editing["id"].is_string() {
                        "Save"
                    } else {
                        "Add milestone"
                    },
                    cx,
                    move |p, cx| {
                        if p.required("name", cx).is_none() {
                            return;
                        }

                        let (team, id) = (p.segment(2), p.segment(4));
                        let req = if let Some(key) = editing["id"].as_str() {
                            r::patch_teams_team_projects_id_milestones_milestone(
                                &team,
                                &id,
                                key,
                                &Default::default(),
                            )
                        } else {
                            r::post_teams_team_projects_id_milestones(
                                &team,
                                &id,
                                &Default::default(),
                            )
                        };
                        p.run(request!(req.json(&patch(p, cx, &editing))), Page::saved, cx)
                    },
                )),
        )
}
use gpui::{FontWeight, Role, div, rgb};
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
    p.choices
        .insert(format!("filter:board:{status}"), "yes".into());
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
fn nested<'a>(rows: &[&'a Value], by_status: bool) -> Vec<(&'a Value, bool)> {
    let parents: std::collections::HashMap<_, _> = rows
        .iter()
        .map(|i| (s(&i["id"]), s(&i["parentId"])))
        .collect();
    let mut children = std::collections::HashMap::<&str, Vec<&Value>>::new();
    let mut roots = vec![];
    for &issue in rows {
        let parent = s(&issue["parentId"]);
        if !parent.is_empty()
            && parents
                .get(parent)
                .is_some_and(|&grand| !parents.contains_key(grand))
        {
            children.entry(parent).or_default().push(issue);
        } else {
            roots.push(issue)
        }
    }
    if by_status {
        roots.sort_by_key(|i| {
            STATUS
                .iter()
                .position(|k| i["status"] == *k)
                .unwrap_or(STATUS.len())
        })
    }
    let mut result = Vec::with_capacity(rows.len());
    for issue in roots {
        result.push((issue, false));
        if let Some(subs) = children.remove(s(&issue["id"])) {
            result.extend(subs.into_iter().map(|i| (i, true)))
        }
    }
    result
}
fn milestone_group<'a>(issue: &'a Value, points: &[&Value]) -> &'a str {
    let id = s(&issue["milestoneId"]);
    if points.iter().any(|m| m["id"] == id) {
        id
    } else {
        ""
    }
}
fn visible_issues(count: usize, board: bool, closed: bool, expanded: Option<&str>) -> usize {
    if board {
        if closed && count > 5 && expanded != Some("yes") {
            4
        } else {
            count
        }
    } else if expanded.map_or(closed, |v| v == "no") {
        0
    } else {
        count
    }
}
fn issue_age(date: &str, now: i64) -> String {
    let Ok(at) = chrono::DateTime::parse_from_rfc3339(date) else {
        return String::new();
    };
    let minutes = (now - at.timestamp()).max(0) / 60;
    match minutes {
        0 => "now".into(),
        1..60 => format!("{minutes}m"),
        60..1440 => format!("{}h", minutes / 60),
        1440..43200 => format!("{}d", minutes / 1440),
        _ => at
            .with_timezone(&chrono::Local)
            .format("%b %-d")
            .to_string(),
    }
}
fn person_info(i: &Value) -> (&Value, String) {
    let assigned = &i["assignee"];
    let worker = &i["worker"];
    let name = |v: &Value| {
        v["name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or(v["email"].as_str())
            .unwrap_or("Someone")
            .to_owned()
    };
    if !worker.is_object() {
        return (
            assigned,
            if assigned.is_object() {
                format!("Assigned to {}", name(assigned))
            } else {
                "Unassigned".into()
            },
        );
    }
    let mut label = name(worker);
    for text in [s(&i["workspace"]["name"]), s(&i["agent"])] {
        if !text.is_empty() {
            label.push_str(" · ");
            label.push_str(text)
        }
    }
    if assigned.is_object()
        && (s(&worker["userId"]).is_empty() || worker["userId"] != assigned["userId"])
    {
        label.push_str(&format!(". Assigned to {}", name(assigned)))
    }
    (worker, label)
}
fn blocker_tip(i: &Value) -> String {
    let named = list(&i["openBlockers"])
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    let count = i["blockedByOpen"].as_u64().unwrap_or(0) as usize;
    if named.is_empty() {
        return format!("{count} open blocker{}", if count == 1 { "" } else { "s" });
    }
    let mut tip = format!("Blocked by {}", named.join(", "));
    if count > named.len() {
        tip.push_str(&format!(" +{}", count - named.len()))
    }
    tip
}
fn milestone_icon(p: &Page, m: &Value) -> gpui::Svg {
    let done = m["done"].as_u64().unwrap_or_default() > 0 && m["done"] == m["total"];
    ui::icons::icon(
        if done {
            r#"<path fill="currentColor" d="M12 2L22 12L12 22L2 12Z"/>"#
        } else {
            r#"<path stroke-width="2" d="M12 2L22 12L12 22L2 12Z"/>"#
        },
        14.,
        if !done {
            p.p.muted
        } else if p.dark {
            0xaec477
        } else {
            p.p.quiet
        },
    )
}
#[test]
fn team_issue_groups_keep_orphans_and_limit_nesting_to_one_level() {
    let items = json!([{"id":"c","parentId":"p","status":"backlog"},{"id":"deep","parentId":"c","status":"blocked"},{"id":"p","status":"ongoing","milestoneId":"m"},{"id":"orphan","parentId":"z","status":"backlog","milestoneId":"removed"}]);
    let rows = list(&items).iter().collect::<Vec<_>>();
    let order = nested(&rows, true)
        .into_iter()
        .map(|(i, nested)| (s(&i["id"]), nested))
        .collect::<Vec<_>>();
    assert_eq!(
        order,
        [
            ("orphan", false),
            ("p", false),
            ("c", true),
            ("deep", false)
        ]
    );
    assert!(!nested(&rows[..1], false)[0].1);
    let m = json!({"id":"m"});
    assert_eq!(milestone_group(rows[2], &[&m]), "m");
    assert_eq!(milestone_group(rows[3], &[&m]), "");
    for (n, board, closed, opt, want) in [
        (6, true, true, None, 4),
        (5, true, true, None, 5),
        (6, true, true, Some("yes"), 6),
        (6, false, true, None, 0),
        (6, false, false, Some("no"), 0),
        (6, false, false, None, 6),
    ] {
        assert_eq!(visible_issues(n, board, closed, opt), want)
    }
}
#[test]
fn team_issue_labels_include_the_last_worker_and_assignment() {
    let i = json!({"worker":{"name":"Kai","userId":"1"},"workspace":{"name":"Lab"},"assignee":{"name":"Lee","userId":"2"},"blockedByOpen":3,"openBlockers":["SKY-1","SKY-2"]});
    assert_eq!(person_info(&i).1, "Kai · Lab. Assigned to Lee");
    assert_eq!(person_info(&json!({})).1, "Unassigned");
    assert_eq!(
        person_info(&json!({"assignee":{"email":"team@example.org"}})).1,
        "Assigned to team@example.org"
    );
    assert_eq!(blocker_tip(&i), "Blocked by SKY-1, SKY-2 +1");
    assert_eq!(blocker_tip(&json!({"blockedByOpen":1})), "1 open blocker");
    for (seconds, expected) in [(-5, "now"), (120, "2m"), (3600, "1h"), (86400, "1d")] {
        assert_eq!(issue_age("1970-01-01T00:00:00Z", seconds), expected);
    }
    assert!(issue_age("", 0).is_empty());
}

fn card_target(current: &str, index: usize, key: &str) -> usize {
    let statuses = &STATUS[..6];
    let n = statuses.len();
    let step = if matches!(key, "end" | "up") {
        n - 1
    } else {
        1
    };
    let next = match key {
        "home" => 0,
        "end" => n - 1,
        _ => (index + step) % n,
    };
    if statuses[next] == current {
        (next + step) % n
    } else {
        next
    }
}
fn open_move(p: &mut Page, id: &str, status: &str) {
    p.choices.insert("moving".into(), id.into());
    p.choices.insert(
        "move-target".into(),
        card_target(status, 0, "home").to_string(),
    );
}
fn card_menu(p: &Page, drag: &DragIssue, status: &str, cx: &Ctx<Page>) -> View {
    let active = p
        .choices
        .get("move-target")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or_default();
    let mut menu = col()
        .id(format!("moves-{}", drag.id))
        .role(Role::Menu)
        .aria_label("Move issue")
        .w(px(204.))
        .bg(rgb(p.p.stage))
        .occlude()
        .gap(px(2.))
        .p(px(6.))
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(p.p.line))
        .shadow_lg()
        .on_mouse_down_out(cx.listener(|p, _, _, cx| {
            p.choices.remove("moving");
            cx.notify()
        }));
    for (index, &value) in STATUS[..6].iter().enumerate() {
        let here = value == status;
        let text = format!("Move to {}", label(value));
        let drag = drag.clone();
        menu = menu.child(
            control(
                p,
                format!("move-{value}"),
                text.clone(),
                cx,
                move |p, cx| {
                    if !here {
                        p.choices.remove("moving");
                        drop_issue(p, &drag, value, None, cx);
                    }
                },
            )
            .role(Role::MenuItem)
            .tab_stop(false)
            .h(px(30.))
            .px(px(8.))
            .when(index == active, |d| d.bg(rgb(p.p.hover)))
            .when(here, |d| d.opacity(0.5))
            .child(status_mark(p, value))
            .child(line(text, 12., 16., p.p.ink))
            .when(here, |d| d.child(p.help("Here now").text_size(px(10.)))),
        );
    }
    col()
        .absolute()
        .top(px(30.))
        .left(px(8.))
        .child(gpui::deferred(
            gpui::anchored().snap_to_window().child(menu),
        ))
}
#[test]
fn team_board_move_keys_skip_the_current_status_and_wrap() {
    assert_eq!(card_target("backlog", 0, "home"), 1);
    assert_eq!(card_target("rejected", 1, "end"), 4);
    assert_eq!(card_target("completed", 5, "up"), 3);
    assert_eq!(card_target("ongoing", 5, "down"), 0);
    assert_eq!(card_target("rejected", 0, "up"), 4);
}
fn issue_row(
    p: &Page,
    i: &Value,
    board: bool,
    milestones: bool,
    nested: bool,
    focus: &gpui::FocusHandle,
    cx: &Ctx<Page>,
) -> View {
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
    let (who, tip) = person_info(i);
    let mut meta = row()
        .flex_nowrap()
        .child(priority_mark(p, s(&i["priority"])))
        .child(line(key.to_owned(), 11., 16., p.p.muted));
    if i["blockedByOpen"].as_u64().unwrap_or(0) > 0 {
        meta = meta.child(
            div()
                .id("blocked")
                .tooltip(ui::tooltip::title(blocker_tip(i)))
                .child(ui::icons::icon(
                    r#"<path stroke-width="2" d="M3 7L12 2L21 7V17L12 22L3 17ZM9 9V15M15 9V15"/>"#,
                    12.,
                    0xfe9a00,
                )),
        )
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
            row()
                .gap(px(4.))
                .child(ui::icons::icon(
                    r#"<path stroke-width="2" d="M4 4v9q0 4 4 4h10m-4-4 4 4-4 4"/>"#,
                    12.,
                    p.p.muted,
                ))
                .child(p.help(format!("{done}/{total}")))
                .id("sub-issues")
                .tooltip(ui::tooltip::title(format!(
                    "{done} of {total} sub-issues completed"
                ))),
        )
    }
    if !board && !p.compact && !milestones && !s(&i["milestoneName"]).is_empty() {
        let title = s(&i["milestoneName"]);
        end = end.child(
            row()
                .id("milestone")
                .gap(px(4.))
                .max_w(px(148.))
                .tooltip(ui::tooltip::title(format!("Milestone: {title}")))
                .child(milestone_icon(p, &Value::Null))
                .child(p.help(title.to_owned()).truncate()),
        );
    }
    let tasks = i["tasks"].as_u64().unwrap_or_default();
    let done = i["tasksCompleted"].as_u64().unwrap_or_default();
    let rejected = i["tasksRejected"].as_u64().unwrap_or_default();
    let task_label = if rejected > 0 {
        format!("{done} of {tasks} tasks completed, {rejected} rejected")
    } else {
        format!("{done} of {tasks} tasks")
    };
    if !board && tasks > 1 {
        end = end.child(
            row()
                .id("task-count")
                .tooltip(ui::tooltip::title(task_label.clone()))
                .w(px(if p.small { 48. } else { 100. }))
                .child(meter(p, done, tasks))
                .when(!p.small, |d| d.child(p.help(format!("{done}/{tasks}")))),
        );
    }
    let agent = s(&i["agent"]);
    end = end.child(
        row()
            .id("issue-person")
            .gap(px(4.))
            .tooltip(ui::tooltip::title(tip))
            .when_else(
                who.is_object(),
                |d| d.child(p.avatar(who, 16., cx)),
                |d| d.child(ui::icons::icon(ui::icons::PERSON, 16., p.p.muted)),
            )
            .when(i["worker"].is_object() && !agent.is_empty(), |d| {
                d.child(ui::agent_logo(agent, 14., p.p, false, false, p.p.stage))
            }),
    );
    if !board {
        let updated = s(&i["updatedAt"]);
        end = end.child(
            p.help(issue_age(updated, chrono::Utc::now().timestamp()))
                .id("issue-age")
                .w(px(46.))
                .text_right()
                .tooltip(ui::tooltip::title(super::team_issue::moment(
                    updated,
                    cx.try_global::<crate::shell::AccountClock>()
                        .is_some_and(|c| c.0),
                ))),
        );
    }
    let card = control(
        p,
        format!("issue-{id}"),
        format!("{key} {title}"),
        cx,
        move |p, cx| p.go(&url, cx),
    )
    .track_focus(focus);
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
                .gap(px(12.))
                .when(nested, |d| d.pl(px(26.)))
                .child(meta.min_w(px(if p.small { 74. } else { 76. })))
                .child(status_mark(p, &status))
                .child(title_line.flex_1().min_w_0().truncate())
                .child(end.flex_none()),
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
    let open = p.choices.get("moving") == Some(&id);
    let target = drag.clone();
    let here = status.clone();
    let pointer = drag.clone();
    let current = status.clone();
    let clicked = id.clone();
    let initial = status.clone();
    let more = header_action(
        p,
        &format!("Move {key}"),
        r#"<path stroke-width="3" stroke-linecap="round" d="M5 12h.1M12 12h.1M19 12h.1"/>"#,
        "issue-card",
        cx,
        move |p, _| {
            if open {
                p.choices.remove("moving");
            } else {
                open_move(p, &clicked, &initial)
            }
        },
    )
    .absolute()
    .right(px(6.))
    .top(px(6.))
    .tab_stop(false)
    .aria_expanded(open);
    div()
        .relative()
        .group("issue-card")
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(move |p, _, w, cx| {
                if let Some(handle) = p.issue_handles.get(&pointer.id) {
                    w.focus(handle, cx)
                }
                open_move(p, &pointer.id, &current);
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .capture_key_down(cx.listener(move |p, e: &gpui::KeyDownEvent, w, cx| {
            let key = e.keystroke.key.as_str();
            if key == "contextmenu" || key == "f10" && e.keystroke.modifiers.shift {
                open_move(p, &target.id, &here);
            } else if open {
                let selected = p
                    .choices
                    .get("move-target")
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(0);
                match key {
                    "escape" | "tab" => {
                        p.choices.remove("moving");
                        cx.notify();
                        if key == "tab" {
                            return;
                        }
                    }
                    "up" | "down" | "home" | "end" => {
                        p.choices.insert(
                            "move-target".into(),
                            card_target(&here, selected, key).to_string(),
                        );
                    }
                    "space" | "enter" => {
                        p.choices.remove("moving");
                        if let Some(&next) = STATUS.get(selected)
                            && next != here
                        {
                            drop_issue(p, &target, next, None, cx);
                        }
                    }
                    _ => return,
                }
            } else {
                return;
            }
            w.prevent_default();
            cx.stop_propagation();
            cx.notify()
        }))
        .child(
            card.w_full()
                .flex_col()
                .items_start()
                .gap(px(8.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(rgb(if p.dark { 0x27272a } else { 0xf4f4f5 }))
                .child(meta.min_h(px(16.)).mb(px(2.)))
                .child(title_line.relative().top(px(-3.)))
                .when(tasks > 1, |d| {
                    d.child(
                        col()
                            .w_full()
                            .gap(px(4.))
                            .child(row().child(meter(p, done, tasks)))
                            .child(p.help(task_label)),
                    )
                })
                .child(end.w_full().min_h(px(16.)))
                .cursor_grab()
                .debug_selector(|| format!("issue-{}", drag.id))
                .on_drag(drag.clone(), |d, _, _, cx| cx.new(|_| d.clone()))
                .on_drop(cx.listener(move |p, d: &DragIssue, _, cx| {
                    drop_issue(p, d, &status, Some(&id), cx)
                })),
        )
        .child(more)
        .when(open, |d| d.child(card_menu(p, &drag, s(&i["status"]), cx)))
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
    let compact = key.starts_with("filter:") && (p.small || p.project_layout == Layout::Phone);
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
            .bg(rgb(p.p.stage))
            .when(compact, |d| {
                let path = match key {
                    "filter:who" => {
                        "M16 7a4 4 0 11-8 0 4 4 0 018 0zM12 14a7 7 0 00-7 7h14a7 7 0 00-7-7z"
                    }
                    "filter:priority" => "M4 19h16M7 14h10M10 9h4",
                    _ => "M5 21V3M5 4h14l-3 4.5 3 4.5H5",
                };
                d.w(px(32.))
                    .justify_center()
                    .tooltip(ui::tooltip::title(current.1.clone()))
                    .child(ui::icons::icon(
                        &format!(r#"<path stroke-width="2" d="{path}"/>"#),
                        14.,
                        if value.is_empty() { p.p.quiet } else { p.p.ink },
                    ))
            })
            .when(!compact, |d| {
                d.child(line(current.1.clone(), 12., 16., p.p.button))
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
                    ))
            }),
        );
    if open {
        let mut panel = col()
            .id(format!("options-{key}"))
            .w(px(208.))
            .max_h(px(300.))
            .overflow_y_scroll()
            .occlude()
            .mt(px(40.))
            .bg(rgb(p.p.stage))
            .border_1()
            .border_color(rgb(p.p.line))
            .rounded(px(10.))
            .p(px(4.))
            .shadow(ui::theme::shadow_lg())
            .on_mouse_down_out(cx.listener(|p, _, _, cx| {
                p.choices.remove("menu");
                cx.notify()
            }));
        if key == "filter:priority" {
            for (index, (id, name)) in [
                ("", "Any blockers"),
                ("yes", "Blocked"),
                ("no", "Not blocked"),
            ]
            .into_iter()
            .enumerate()
            {
                panel = panel.child(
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
            panel = panel.child(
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
        menu = menu.child(gpui::deferred(
            gpui::anchored().snap_to_window().child(panel),
        ));
    }
    menu
}
fn remembered_view(explicit: &str, stored: Option<String>) -> String {
    let valid = |v: &str| matches!(v, "list" | "board" | "milestones");
    if valid(explicit) {
        explicit.into()
    } else {
        stored.filter(|v| valid(v)).unwrap_or_else(|| "list".into())
    }
}
#[test]
fn issue_view_uses_route_then_preference() {
    assert_eq!(remembered_view("list", Some("board".into())), "list");
    assert_eq!(remembered_view("", Some("milestones".into())), "milestones");
    assert_eq!(remembered_view("unknown", Some("invalid".into())), "list");
    assert_eq!(remembered_view("", None), "list");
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
    let query = p.query("view");
    let demo = p.demo;
    let view = p
        .choices
        .entry("filter:view".into())
        .or_insert_with(|| {
            let stored = if demo || !query.is_empty() {
                None
            } else {
                system::directory()
                    .ok()
                    .and_then(|d| std::fs::read_to_string(d.join("issue-view")).ok())
            };
            remembered_view(&query, stored)
        })
        .clone();
    let phone = p.small || p.project_layout == Layout::Phone;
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
                if !p.demo
                    && let Ok(dir) = system::directory()
                {
                    let _ = std::fs::create_dir_all(&dir)
                        .and_then(|_| std::fs::write(dir.join("issue-view"), key));
                }
            })
            .px(px(if phone { 11.3 } else { 21. }))
            .h(px(24.))
            .when(active, |d| {
                d.bg(rgb(if p.dark { 0x27272a } else { p.p.stage }))
                    .shadow(ui::theme::shadow_sm())
            })
            .aria_selected(active)
            .when(!phone, |d| {
                d.child(
                    line(name, 10., 15., if active { p.p.accent } else { p.p.quiet })
                        .font_weight(FontWeight::SEMIBOLD),
                )
            })
            .when(phone, |d| {
                let path = match key {
                    "list" => "M4 6h16M4 12h16M4 18h16",
                    "board" => "M4 5h4v14H4zM10 5h4v9h-4zM16 5h4v11h-4z",
                    _ => "M4 5h7M8 9h12M4 14h7M8 18h12",
                };
                d.tooltip(ui::tooltip::title(name)).child(ui::icons::icon(
                    &format!(r#"<path stroke-width="2" d="{path}"/>"#),
                    14.,
                    if active { p.p.ink } else { p.p.quiet },
                ))
            }),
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
            .flex_nowrap()
            .gap(px(if phone { 6. } else { 8. }))
            .child(tabs.flex_none())
            .child(filter_choice(p, "filter:who", who, cx))
            .child(filter_choice(p, "filter:priority", priorities, cx))
            .child(filter_choice(p, "filter:milestone", points.clone(), cx))
            .child(
                row()
                    .flex_nowrap()
                    .border_1()
                    .border_color(rgb(p.p.line))
                    .rounded(px(8.))
                    .min_w_0()
                    .bg(rgb(p.p.stage))
                    .when(phone, |d| d.flex_1())
                    .when(!phone, |d| {
                        d.w(px(if p.project_layout == Layout::Columns {
                            224.
                        } else {
                            176.
                        }))
                    })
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
                    .when(!phone && q.is_empty(), |d| {
                        d.child(
                            line("/", 10., 14., p.p.muted)
                                .px(px(5.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(rgb(p.p.line)),
                        )
                    }),
            );
    toolbar = toolbar
        .when(!phone, |d| d.child(div().flex_1()))
        .child(primary(p, "New issue", "issue", cx));
    let mut entries: Vec<_> = list(&all["issues"])
        .iter()
        .filter(|i| {
            (blocked != "no" || i["blockedByOpen"].as_u64().unwrap_or(0) == 0)
                && matches_issue(
                    i,
                    &q,
                    match get("filter:who") {
                        "mine" => match my_member(&p.data) {
                            "" => "missing-member",
                            id => id,
                        },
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
    let mut points = list(&data["milestones"]).iter().collect::<Vec<_>>();
    points.sort_by(|a, b| order(a).total_cmp(&order(b)));
    let mut groups: Vec<(String, String)> = if milestones {
        points
            .iter()
            .map(|m| (s(&m["id"]).to_owned(), s(&m["name"]).to_owned()))
            .chain([(String::new(), "No milestone".into())])
            .collect()
    } else {
        STATUS[..6]
            .iter()
            .map(|k| (k.to_string(), label(k)))
            .collect()
    };
    if !milestones {
        for i in &entries {
            let status = s(&i["status"]);
            if !groups.iter().any(|(key, _)| key == status) {
                groups.push((status.to_owned(), label(status)))
            }
        }
    }
    let mut lanes = div()
        .flex()
        .gap(px(if board { 12. } else { 16. }))
        .when(!board, |d| d.flex_col());
    let mut sets = vec![];
    let mut handles = vec![];
    for (key, name) in groups {
        let items = entries
            .iter()
            .copied()
            .filter(|i| {
                if milestones {
                    milestone_group(i, &points) == key
                } else {
                    s(&i["status"]) == key
                }
            })
            .collect::<Vec<_>>();
        let state = format!(
            "filter:{}:{key}",
            if board {
                "board"
            } else if milestones {
                "points"
            } else {
                "list"
            }
        );
        let count = items.len();
        let visible = visible_issues(
            count,
            board,
            !milestones && matches!(key.as_str(), "completed" | "rejected"),
            p.choices.get(&state).map(String::as_str),
        );
        let mut rows = if board {
            items.into_iter().map(|i| (i, false)).collect()
        } else {
            nested(&items, milestones)
        };
        rows.truncate(visible);
        for (issue, _) in &rows {
            handles.push(
                p.issue_handles
                    .entry(s(&issue["id"]).into())
                    .or_insert_with(|| cx.focus_handle().tab_stop(true))
                    .clone(),
            );
        }
        sets.push((key, name, state, count, rows))
    }
    let handles = std::rc::Rc::new(handles);
    let lengths = std::rc::Rc::new(
        sets.iter()
            .map(|(_, _, _, _, rows)| rows.len())
            .collect::<Vec<_>>(),
    );
    let mut offset = 0;
    for (column, (key, name, state, count, rows)) in sets.into_iter().enumerate() {
        let hidden = count - rows.len();
        let folded = hidden > 0;
        let toggle = state.clone();
        let point = points.iter().find(|m| milestones && m["id"] == key);
        if count == 0 && !board {
            continue;
        }
        let mut lane = col()
            .id(format!("lane-{key}"))
            .debug_selector(|| format!("issue-lane-{key}"))
            .flex_none()
            .when(board, |d| {
                d.when_else(
                    phone,
                    |d| d.w(gpui::relative(0.82)),
                    |d| d.flex_grow(1.).min_w(px(172.)),
                )
                .min_h(px(104.))
            })
            .child(
                control(p, format!("group-{key}"), name.clone(), cx, move |p, _| {
                    if !board {
                        p.choices
                            .insert(toggle.clone(), if folded { "yes" } else { "no" }.into());
                    }
                })
                .w_full()
                .h(px(36.))
                .tab_stop(!board)
                .aria_expanded(!folded)
                .when(!board, |d| {
                    d.child(ui::icons::icon(
                        if folded {
                            r#"<path stroke-width="2" d="m9 6 6 6-6 6"/>"#
                        } else {
                            r#"<path stroke-width="2" d="m6 9 6 6 6-6"/>"#
                        },
                        12.,
                        p.p.muted,
                    ))
                })
                .when(!milestones, |d| d.child(status_mark(p, &key)))
                .when(milestones && point.is_none(), |d| d.child(div().w(px(14.))))
                .when_some(point, |d, m| d.child(milestone_icon(p, m)))
                .child(section_title(p, &name, count))
                .when_some(point, |d, m| {
                    d.child(
                        row()
                            .ml_auto()
                            .w(px(if p.compact { 112. } else { 176. }))
                            .child(meter(
                                p,
                                m["done"].as_u64().unwrap_or(0),
                                m["total"].as_u64().unwrap_or(0),
                            )),
                    )
                }),
            );
        if count == 0 {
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
        for (index, (i, child)) in rows.into_iter().enumerate() {
            let handles = handles.clone();
            let lengths = lengths.clone();
            let current = offset + index;
            lane = lane.child(
                issue_row(p, i, board, milestones, child, &handles[current], cx)
                    .when(board, |d| d.mb(px(8.)))
                    .on_key_down(move |e, w, cx| {
                        if e.keystroke.modifiers != gpui::Modifiers::default() {
                            return;
                        }
                        if let Some(target) =
                            neighbor(&lengths, column, index, board, &e.keystroke.key)
                        {
                            w.focus(&handles[target], cx);
                            cx.stop_propagation();
                        }
                    }),
            );
        }
        offset += lengths[column];
        if board {
            if hidden > 0 {
                lane = lane.child(
                    control(
                        p,
                        format!("show-{key}"),
                        format!("Show {hidden} more"),
                        cx,
                        move |p, _| {
                            p.choices.insert(state.clone(), "yes".into());
                        },
                    )
                    .w_full()
                    .justify_center()
                    .h(px(28.))
                    .child(p.help(format!("Show {hidden} more"))),
                );
            }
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
fn archive_patch(archived: bool, version: i64) -> Value {
    json!({"status": if archived {"notstarted"} else {"archived"}, "version":version})
}

fn toggle_archive(p: &mut Page, archived: bool, version: i64, cx: &mut Ctx<Page>) {
    p.run(
        request!(
            r::patch_teams_team_projects_id(&p.segment(2), &p.segment(4), &Default::default())
                .json(&archive_patch(archived, version))
        ),
        Page::saved,
        cx,
    )
}

#[test]
fn archive_instead_uses_the_displayed_version() {
    assert_eq!(
        archive_patch(false, 3),
        json!({"status":"archived","version":3})
    );
    assert_eq!(
        archive_patch(true, 4),
        json!({"status":"notstarted","version":4})
    );
}

fn delete_message(project: &Value) -> String {
    let (_, total, rejected) = totals(project);
    let goes = match total + rejected {
        0 => "Its milestones and links".to_owned(),
        1 => "Its issue, milestones and links".to_owned(),
        n => format!("Its {n} issues, milestones and links"),
    };
    let archive = if project["status"] == "archived" {
        ""
    } else {
        " Archiving keeps it, out of the way."
    };
    format!(
        "Delete {} for the whole team? {goes} go with it.{archive}",
        s(&project["name"])
    )
}
#[test]
fn project_delete_explains_what_goes() {
    let mut v = json!({"name":"Site","counts":{}});
    assert!(delete_message(&v).contains("Its milestones and links go with it. Archiving"));
    v["status"] = json!("archived");
    v["counts"]["rejected"] = json!(1);
    assert!(delete_message(&v).ends_with("Its issue, milestones and links go with it."));
    v["counts"]["rejected"] = json!(2);
    assert!(delete_message(&v).contains("Its 2 issues, milestones and links"));
}
fn progress_summary(done: u64, total: u64, rejected: u64) -> String {
    match (total, rejected) {
        (0, 0) => "No issues yet".into(),
        (_, 0) => format!("{done} of {total} issues completed"),
        _ => format!("{done} of {total} issues completed ({rejected} rejected not counted)"),
    }
}

#[test]
fn progress_explains_the_denominator() {
    assert_eq!(progress_summary(0, 0, 0), "No issues yet");
    assert_eq!(progress_summary(1, 2, 0), "1 of 2 issues completed");
    assert_eq!(
        progress_summary(0, 0, 1),
        "0 of 0 issues completed (1 rejected not counted)"
    );
}

fn progress(p: &Page, project: &Value, cx: &Ctx<Page>) -> View {
    let counts = &project["counts"];
    let (done, total, rejected) = totals(project);
    let summary = progress_summary(done, total, rejected);
    let ratio = done as f32 / total.max(1) as f32;
    let mut out = col()
        .gap(px(8.))
        .child(line("Progress", 12., 16., p.p.ink).font_weight(FontWeight::SEMIBOLD))
        .child(
            row()
                .child(
                    line(format!("{:.0}%", ratio * 100.), 24., 30., p.p.ink)
                        .font_weight(FontWeight::BLACK),
                )
                .items_end()
                .child(p.help(summary)),
        )
        .child(
            div()
                .mt(px(2.))
                .w_full()
                .h(px(4.))
                .mb(px(6.))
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
// These are container breakpoints. The sidebar can take 0, 64 or 256px.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Layout {
    Phone,
    #[default]
    Stacked,
    Columns,
}

fn layout(width: gpui::Pixels) -> Layout {
    if width < px(768.) {
        Layout::Phone
    } else if width < px(1024.) {
        Layout::Stacked
    } else {
        Layout::Columns
    }
}

#[test]
fn project_layout_uses_the_space_inside_the_sidebar() {
    assert_eq!(layout(px(767.)), Layout::Phone);
    assert_eq!(layout(px(768.)), Layout::Stacked);
    assert_eq!(layout(px(1023.)), Layout::Stacked);
    assert_eq!(layout(px(1024.)), Layout::Columns);
}

use gpui::{Focusable, KeyDownEvent, Window};
use ui::{
    editor::{Editor, EditorEvent, Inline, Mode},
    picker::Picker,
};

pub(super) struct ProjectMenu {
    key: &'static str,
    search: gpui::Entity<Editor>,
    picker: Picker,
    values: Vec<String>,
    scroll: gpui::ScrollHandle,
    trigger: gpui::FocusHandle,
    version: i64,
}

fn member_name(member: &Value) -> &str {
    match s(&member["name"]) {
        "" => s(&member["email"]),
        name => name,
    }
}
fn property_options(key: &str, members: &[Value]) -> Vec<(String, String)> {
    if key == "lead" {
        return std::iter::once((String::new(), "No lead".into()))
            .chain(
                members
                    .iter()
                    .map(|m| (s(&m["userId"]).into(), member_name(m).into())),
            )
            .collect();
    }
    (if key == "status" { STATUS } else { PRIORITY })
        .iter()
        .map(|v| (v.to_string(), label(v)))
        .collect()
}
fn project_value<'a>(project: &'a Value, key: &str) -> &'a str {
    if key == "lead" {
        s(&project[key]["userId"])
    } else {
        s(&project[key])
    }
}
fn open_property(p: &mut Page, key: &'static str, w: &mut Window, cx: &mut Ctx<Page>) {
    if p.busy {
        return;
    }
    p.choices.remove("calendar");
    let project = &p.data["detail"]["project"];
    let current = project_value(project, key);
    let (values, items): (Vec<_>, Vec<_>) =
        property_options(key, list(&p.data["roster"]["members"]))
            .into_iter()
            .unzip();
    let mut picker = Picker::default();
    picker.items = items;
    picker.selected = values
        .iter()
        .position(|id| id == current)
        .unwrap_or(usize::MAX);
    picker.show();
    let search = cx.new(|cx| {
        let placeholder = match key {
            "status" => "Search statuses",
            "priority" => "Search priorities",
            _ => "Search members",
        };
        let mut e = Editor::new(Mode::Field, placeholder, p.p, cx);
        e.placeholder = Some(placeholder);
        e.unframed();
        e.inline = Some(Inline {
            size: 12.,
            weight: FontWeight::NORMAL,
            line: 16.,
            height: 16.,
        });
        e
    });
    cx.subscribe(&search, |p, field, event, cx| {
        if matches!(event, EditorEvent::Changed)
            && let Some(m) = p.project_menu.as_mut()
            && m.search == field
        {
            m.picker.query = field.read(cx).value().into();
            m.picker.active = (!m.picker.rows().is_empty()).then_some(0);
            m.scroll.scroll_to_item(0);
            cx.notify();
        }
    })
    .detach();
    w.focus(&search.focus_handle(cx), cx);
    let scroll = gpui::ScrollHandle::new();
    if let Some(pos) = picker.active {
        scroll.scroll_to_item(pos)
    }
    p.project_menu = Some(ProjectMenu {
        key,
        search,
        picker,
        values,
        scroll,
        trigger: p.issue_handles[key].clone(),
        version: project["version"].as_i64().unwrap_or_default(),
    });
    cx.notify();
}

fn property_patch(key: &str, value: &str, version: i64) -> Value {
    let field = if key == "lead" { "leadUserId" } else { key };
    json!({(field):value,"version":version})
}
pub(super) fn save_property(
    p: &mut Page,
    key: &str,
    value: &str,
    version: i64,
    cx: &mut Ctx<Page>,
) {
    if project_value(&p.data["detail"]["project"], key) == value {
        return;
    }
    let fields = property_patch(key, value, version);
    p.run(
        request!(
            r::patch_teams_team_projects_id(&p.segment(2), &p.segment(4), &Default::default())
                .json(&fields)
        ),
        |p, _, _| p.reload_team(),
        cx,
    );
}
fn close_property(p: &mut Page, pick: Option<usize>, w: &mut Window, cx: &mut Ctx<Page>) {
    if let Some(m) = p.project_menu.take() {
        w.focus(&m.trigger, cx);
        if let Some(i) = pick
            && let Some(id) = m.values.get(i)
        {
            save_property(p, m.key, id, m.version, cx)
        }
        cx.notify()
    }
}

pub(super) fn property_mark(p: &Page, key: &str, value: &str, cx: &Ctx<Page>) -> View {
    match key {
        "status" => div().child(status_mark(p, value)),
        "priority" => priority_mark(p, value),
        _ => div().when_some(
            list(&p.data["roster"]["members"])
                .iter()
                .find(|m| m["userId"] == value),
            |d, m| d.child(p.avatar(m, 16., cx)),
        ),
    }
}

fn property_menu(p: &mut Page, project: &Value, key: &'static str, cx: &mut Ctx<Page>) -> View {
    let focus = p
        .issue_handles
        .entry(key.into())
        .or_insert_with(|| cx.focus_handle().tab_stop(true))
        .clone();
    let value = project_value(project, key);
    let name = match key {
        "lead" if value.is_empty() => "No lead".into(),
        "lead" => member_name(&project["lead"]).to_owned(),
        _ => label(value),
    };
    let open = p.project_menu.as_ref().is_some_and(|m| m.key == key);
    let hover = if p.dark { 0x27272a } else { 0xf3f4f6 };
    let ring = p.p.ring;
    let trigger = row()
        .id(key)
        .track_focus(&focus)
        .role(Role::ComboBox)
        .aria_label(label(key))
        .aria_expanded(open)
        .flex_nowrap()
        .when(key == "lead", |d| {
            d.max_w(px(if p.small { 232. } else { 320. }))
        })
        .h(px(28.))
        .px(px(6.))
        .mx(px(-6.))
        .rounded(px(6.))
        .cursor_pointer()
        .focus_visible(move |d| d.shadow(ui::theme::ring(ring, 2.)))
        .hover(move |d| d.bg(rgb(hover)))
        .when(!value.is_empty(), |d| {
            d.child(property_mark(p, key, value, cx))
        })
        .child(line(name, 12., 16., p.p.button).min_w_0().truncate())
        .on_click(cx.listener(move |p, _, w, cx| {
            if open {
                close_property(p, None, w, cx)
            } else {
                open_property(p, key, w, cx)
            }
        }))
        .on_key_down(cx.listener(move |p, e: &KeyDownEvent, w, cx| {
            if !open && matches!(e.keystroke.key.as_str(), "up" | "down" | "space" | "enter") {
                open_property(p, key, w, cx);
                cx.stop_propagation()
            }
        }));
    let root = col().flex_none().items_start().child(trigger);
    let Some(m) = p.project_menu.as_ref().filter(|m| m.key == key) else {
        return root;
    };
    let mut options = div()
        .id("options")
        .role(Role::ListBox)
        .aria_label(label(key))
        .max_h(px(256.))
        .overflow_y_scroll()
        .track_scroll(&m.scroll);
    let rows = m.picker.rows();
    if rows.is_empty() {
        options = options.child(p.help("No match").px(px(8.)).py(px(6.)))
    }
    for (pos, (i, name)) in rows.into_iter().enumerate() {
        let selected = i == m.picker.selected;
        let active = m.picker.active == Some(pos);
        options = options.child(
            row()
                .id(("option", i))
                .role(Role::ListBoxOption)
                .aria_selected(selected)
                .cursor_pointer()
                .flex_nowrap()
                .px(px(8.))
                .h(px(32.))
                .rounded(px(6.))
                .when(active, |d| d.bg(rgb(hover)))
                .on_mouse_move(cx.listener(move |p, _, _, cx| {
                    if let Some(m) = p.project_menu.as_mut()
                        && m.picker.active != Some(pos)
                    {
                        m.picker.active = Some(pos);
                        cx.notify()
                    }
                }))
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |p, _, w, cx| {
                        close_property(p, Some(i), w, cx);
                        cx.stop_propagation()
                    }),
                )
                .child(
                    div()
                        .size(px(16.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(property_mark(p, key, &m.values[i], cx)),
                )
                .child(
                    line(name.to_owned(), 12., 16., p.p.button)
                        .font_weight(if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .flex_1()
                        .truncate(),
                )
                .when(selected, |d| {
                    d.child(ui::icons::icon(
                        r#"<path stroke-width="2.5" d="m5 13 4 4L19 7"/>"#,
                        14.,
                        p.p.ink,
                    ))
                }),
        );
    }
    let popup = col()
        .id("project-options")
        .occlude()
        .w(px(288.))
        .gap(px(4.))
        .p(px(4.))
        .mt(px(36.))
        .ml(px(-6.))
        .bg(rgb(p.p.stage))
        .border_1()
        .border_color(rgb(p.p.line))
        .rounded(px(12.))
        .shadow(ui::theme::shadow_lg())
        .on_mouse_down_out(cx.listener(|p, _, _, cx| {
            p.project_menu = None;
            cx.notify()
        }))
        .child(
            div()
                .h(px(32.))
                .border_1()
                .border_color(rgb(p.p.muted))
                .bg(rgb(p.p.hover))
                .rounded(px(6.))
                .px(px(8.))
                .py(px(7.))
                .child(m.search.clone()),
        )
        .child(options)
        .capture_key_down(cx.listener(|p, e: &KeyDownEvent, w, cx| {
            let Some(m) = p.project_menu.as_mut() else {
                return;
            };
            let key = e.keystroke.key.as_str();
            match key {
                "escape" | "tab" => close_property(p, None, w, cx),
                "up" | "down" => {
                    m.picker.key(key, std::time::Instant::now());
                    if let Some(pos) = m.picker.active {
                        m.scroll.scroll_to_item(pos)
                    }
                    cx.notify()
                }
                "enter" => {
                    if let Some((i, _)) = m
                        .picker
                        .active
                        .and_then(|pos| m.picker.rows().get(pos).copied())
                    {
                        close_property(p, Some(i), w, cx)
                    }
                }
                _ => return,
            }
            if key != "tab" {
                cx.stop_propagation()
            }
        }));
    root.child(gpui::deferred(
        gpui::anchored()
            .snap_to_window_with_margin(px(8.))
            .child(popup),
    ))
}

#[test]
fn inline_project_edits_only_patch_the_displayed_version_and_one_property() {
    let members = json!([{"userId":"x","name":"","email":"x@example.org"}]);
    assert_eq!(
        property_options("lead", list(&members)),
        vec![
            ("".into(), "No lead".into()),
            ("x".into(), "x@example.org".into())
        ]
    );
    assert_eq!(
        property_options("status", &[]).last().unwrap().0,
        "archived"
    );
    assert_eq!(
        property_options("priority", &[]).last().unwrap().1,
        "No priority"
    );
    assert_eq!(project_value(&example(), "lead"), "u0");
    assert_eq!(project_value(&example(), "status"), "ongoing");
    assert_eq!(
        property_patch("lead", "", 7),
        json!({"leadUserId":"","version":7})
    );
    assert_eq!(
        property_patch("startDate", "2027-01-01", 9),
        json!({"startDate":"2027-01-01","version":9})
    );
}
fn project_header(p: &mut Page, project: &Value, issues: bool, cx: &mut Ctx<Page>) -> View {
    let phone = p.small || p.project_layout == Layout::Phone;
    let url = format!("/teams/{}/projects", p.segment(2));
    let base = format!("{}/{}", url, s(&project["id"]));
    let mut tabs = row()
        .when(phone, |d| d.w_full())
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
                .when(phone, |d| d.flex_1().justify_center())
                .px(px(18.5))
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
    let archived = project["status"] == "archived";
    let version = project["version"].as_i64().unwrap_or_default();
    let actions = row()
        .flex_nowrap()
        .gap(px(4.))
        .child(
            header_action(
                p,
                "Edit name, description, icon",
                PENCIL,
                "project-head",
                cx,
                |p, _| p.set_mode("edit"),
            )
            .size(px(32.)),
        )
        .child(
            header_action(
                p,
                if archived {
                    "Unarchive project"
                } else {
                    "Archive project"
                },
                r#"<path stroke-width="1.8" d="M3 4H21V8H3ZM5 8V20H19V8M9 12H15"/>"#,
                "project-head",
                cx,
                move |p, cx| toggle_archive(p, archived, version, cx),
            )
            .size(px(32.)),
        )
        .child(
            header_action(p, "Delete project", TRASH, "project-head", cx, |p, _| {
                p.set_mode("delete")
            })
            .size(px(32.)),
        );
    let props=row().gap_x(px(if phone{12.}else{16.})).gap_y(px(4.)).mt(px(8.))
        .child(property_menu(p,project,"status",cx))
        .child(property_menu(p,project,"priority",cx))
        .child(property_menu(p,project,"lead",cx))
        .child(row().flex_nowrap().gap(px(6.)).h(px(28.))
            .child(ui::icons::icon(r#"<path stroke-width="1.75" d="M3 7q0-2 2-2h14q2 0 2 2v11q0 2-2 2H5q-2 0-2-2zM3 10h18M8 3v4m8-4v4"/>"#,14.,p.p.muted))
            .child(project_day(p,"startDate","Start date",project,cx))
            .child(ui::icons::icon(r#"<path stroke-width="2" d="M13.5 4.5 21 12l-7.5 7.5M21 12H3"/>"#,12.,p.p.muted))
            .child(project_day(p,"targetDate","Target date",project,cx)));
    let heading = col()
        .min_w_0()
        .flex_1()
        .child(
            control(p, "all-projects", "Projects", cx, move |p, cx| {
                p.go(&url, cx)
            })
            .self_start()
            .mb(px(4.))
            .child(p.help("Projects")),
        )
        .child(
            row()
                .flex_nowrap()
                .gap(px(10.))
                .child(project_icon(p, project, if phone { 16. } else { 20. }))
                .child(
                    line(
                        s(&project["name"]).to_owned(),
                        if phone { 18. } else { 24. },
                        if phone { 22.5 } else { 30. },
                        p.p.button,
                    )
                    .font_weight(FontWeight::BLACK)
                    .min_w_0()
                    .truncate(),
                ),
        )
        .child(props);
    let mut head = row()
        .items_start()
        .group("project-head")
        .gap(px(16.))
        .flex_nowrap()
        .child(heading)
        .child(actions.flex_none());
    if phone {
        col().gap(px(24.)).child(head).child(tabs)
    } else {
        head = head.child(tabs.flex_none());
        head
    }
}
struct ProjectGroup<'a> {
    name: &'a str,
    owners: Vec<&'a Value>,
    mine: Vec<&'a Value>,
}
fn project_groups<'a>(workspaces: &'a [Value], me: &str) -> Vec<ProjectGroup<'a>> {
    let mut groups = std::collections::BTreeMap::new();
    for w in workspaces {
        let key = ["teamWorkspaceId", "sharedName", "workspaceId"]
            .into_iter()
            .map(|k| s(&w[k]))
            .find(|v| !v.is_empty());
        let Some(key) = key else { continue };
        let group = groups.entry(key).or_insert_with(|| ProjectGroup {
            name: match s(&w["sharedName"]) {
                "" => s(&w["name"]),
                value => value,
            },
            owners: vec![],
            mine: vec![],
        });
        let owner = &w["owner"];
        if owner.is_object() && !group.owners.iter().any(|o| o["userId"] == owner["userId"]) {
            group.owners.push(owner)
        }
        if !me.is_empty() && owner["userId"] == me && !s(&w["workspaceId"]).is_empty() {
            group.mine.push(w)
        }
    }
    let mut groups = groups.into_values().collect::<Vec<_>>();
    groups.sort_by_cached_key(|g| g.name.to_lowercase());
    groups
}
#[test]
fn team_project_groups_fold_forks_and_only_offer_my_removal() {
    let rows = json!([{"workspaceId":"1","name":"fork","teamWorkspaceId":"t","sharedName":"Lab","owner":{"userId":"mine"}},{"workspaceId":"2","name":"Lab","teamWorkspaceId":"t","owner":{"userId":"mine"}},{"workspaceId":"3","name":"Lab","teamWorkspaceId":"t","owner":{"userId":"other"}},{"workspaceId":"4","name":"Archive"},{"name":"incomplete"}]);
    let groups = project_groups(list(&rows), "mine");
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].name, "Archive");
    assert!(groups[0].mine.is_empty());
    assert_eq!(groups[1].name, "Lab");
    assert_eq!(groups[1].owners.len(), 2);
    assert_eq!(groups[1].mine.len(), 2);
    assert!(project_groups(list(&rows), "")[1].mine.is_empty());
}
fn project_workspaces(p: &Page, rows: &[Value], cx: &Ctx<Page>) -> View {
    let groups = project_groups(rows, my_member(&p.data));
    let mut section = col().child(section_title(p, "Working on it", groups.len()).mb(px(10.)));
    for (index, g) in groups.into_iter().enumerate() {
        let mut item = row()
            .id(("project-space", index))
            .h(px(32.))
            .flex_nowrap()
            .gap(px(10.))
            .group("project-space")
            .child(ui::icons::icon(ui::icons::WORKSPACE_ICON, 14., p.p.muted))
            .child(
                line(g.name.to_owned(), 13., 18., p.p.ink)
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            );
        for w in g.mine {
            let id = s(&w["workspaceId"]).to_owned();
            item = item.child(header_action(
                p,
                &format!("Take {} off the project", s(&w["name"])),
                r#"<path stroke-width="2.5" d="M6 18L18 6M6 6L18 18"/>"#,
                "project-space",
                cx,
                move |p, cx| {
                    p.run(
                        request!(r::delete_teams_team_projects_id_workspaces_workspace(
                            &p.segment(2),
                            &p.segment(4),
                            &id
                        )),
                        Page::saved,
                        cx,
                    )
                },
            ));
        }
        let mut owners = row().gap_0();
        for (n, owner) in g.owners.into_iter().enumerate() {
            owners = owners.child(
                div()
                    .id(("owner", n))
                    .ml(px(-4.))
                    .child(p.avatar(owner, 16., cx)),
            );
        }
        section = section.child(item.child(owners));
    }
    section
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
    if !roster(p, cx) {
        return p.wait(cx);
    }
    let project = &data["project"];
    let version = project["version"].as_i64().unwrap_or_default();
    let tab = p.query("tab") == "issues";
    let phone = p.small || p.project_layout == Layout::Phone;
    let header = project_header(p, project, tab, cx).pb(px(if tab || phone { 0. } else { 12. }));

    let mut b = col().gap(px(16.));
    if p.mode == "delete" {
        use ui::confirmation::{Confirmation, Variant};
        use ui::forms::Action;
        let prompt = Confirmation::new(Variant::Danger, "Delete project", p.p, p.tight);
        let footer = prompt
            .footer()
            .child(p.choose("Cancel", "", cx))
            .when(project["status"] != "archived", |d| {
                d.child(p.action(
                    Action::Cancel,
                    false,
                    "Archive instead",
                    cx,
                    move |p, _, cx| {
                        p.set_mode("");
                        toggle_archive(p, false, version, cx)
                    },
                ))
            })
            .child(
                Action::Danger
                    .render(
                        "submit-form",
                        "Delete project",
                        p.p,
                        p.busy,
                        cx.listener(move |p, _, _, cx| {
                            cx.stop_propagation();
                            if p.mode == "delete" && !p.busy {
                                p.run(
                                    request!(
                                        r::delete_teams_team_projects_id(
                                            &p.segment(2),
                                            &p.segment(4)
                                        )
                                        .query("version", version)
                                    ),
                                    |p, _, cx| {
                                        p.go(&format!("/teams/{}/projects", p.segment(2)), cx)
                                    },
                                    cx,
                                );
                                cx.notify()
                            }
                        }),
                    )
                    .debug_selector(|| "confirmation-submit".into()),
            );
        p.question.set(Some((
            "Delete project",
            prompt.render(
                delete_message(project),
                footer,
                cx.listener(|p, _, _, cx| super::account_delete::dismiss(p, cx)),
            ),
        )));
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
        let edit_version = p
            .choices
            .entry("edit-version".into())
            .or_insert_with(|| version.to_string())
            .parse::<i64>()
            .unwrap_or(version);
        b = b.child(properties(p, project, None, cx));
        let footer = form_footer(p, cx).child(p.project_action("Save", cx, move |p, cx| {
            if p.required("name", cx).is_none() {
                return;
            }
            let mut fields = patch(p, cx, &p.data["detail"]["project"]);
            fields["version"] = json!(edit_version);
            p.run(
                request!(
                    r::patch_teams_team_projects_id(&team, &id, &Default::default()).json(&fields)
                ),
                Page::saved,
                cx,
            )
        }));
        return large_dialog(p, "Edit project", b, footer, cx);
    } else if p.mode == "issue" {
        let form = issue_form(p, json!({"projectId":id}), cx);
        if p.team_dialog.get().is_none() {
            return dialog(p, "New issue", form, cx);
        }
        return form;
    } else if tab {
        b = issues(p, &data, cx).when(phone, |d| d.mt(px(-10.)));
    } else {
        let left = col()
            .gap(px(10.))
            .min_w_0()
            .when(!s(&project["summary"]).is_empty(), |d| {
                d.child(line(
                    s(&project["summary"]).to_owned(),
                    15.,
                    24.,
                    p.p.button,
                ))
            })
            .when(!s(&project["description"]).is_empty(), |d| {
                d.child(document(p, &project["description"], cx))
            })
            .when(
                s(&project["summary"]).is_empty() && s(&project["description"]).is_empty(),
                |d| d.child(secondary(p, "+ Add a summary and description", "edit", cx)),
            )
            .child(milestones(p, &data, cx).mt(px(22.)));
        b = b
            .child(progress(p, project, cx))
            .child(project_workspaces(p, list(&data["workspaces"]), cx).mt(px(18.)));
        if p.mode == "workspace" {
            let Some(spaces) = shared_choices(p, &data, false, cx) else {
                return p.wait(cx);
            };
            b = col().gap(px(12.));
            if spaces.is_empty() {
                b=b.child(p.help("Only workspaces shared with the team with their tasks visible can join this project.")).child(p.link("Share a workspace with the team",format!("/teams/{team}/settings?tab=workspaces"),cx));
            } else {
                b = b.child(
                    p.help("Its agent's work on this project shows here for the whole team."),
                );
            }
            for w in spaces {
                let wid = s(&w["id"]).to_owned();
                let name = s(&w["name"]);
                let shared = s(&w["sharedName"]);
                b = b.child(
                    control(p, format!("candidate-{wid}"), name, cx, move |p, cx| {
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
                    })
                    .w_full()
                    .h(px(36.))
                    .px(px(8.))
                    .child(ui::icons::icon(ui::icons::WORKSPACE_ICON, 14., p.p.muted))
                    .child(line(name.to_owned(), 13., 18., p.p.ink).flex_1().truncate())
                    .when(!shared.is_empty() && shared != name, |d| {
                        d.child(p.help(format!("in {shared}")))
                    }),
                )
            }
            b = b.child(p.choose("Close", "", cx));
            return dialog(p, "Add my workspace", b, cx);
        } else {
            b = b.child(secondary(p, "+ Add my workspace", "workspace", cx).mt(px(-16.)))
        }
        b = b.child(links(p, &data, false, cx).mt(px(16.)));
        let stacked = p.project_layout != Layout::Columns;
        b = col().gap(px(36.)).child(
            div()
                .flex()
                .items_start()
                .gap(px(40.))
                .when(stacked, |d| d.flex_col())
                .child(
                    left.when(!stacked, |d| d.flex_1())
                        .when(stacked, |d| d.w_full()),
                )
                .child(
                    b.when(!stacked, |d| d.w(px(320.)))
                        .when(stacked, |d| d.w_full()),
                ),
        );
    }
    project_page(p, header, b, cx)
}

pub(super) fn project_page(p: &Page, header: View, b: View, cx: &Ctx<Page>) -> View {
    let page = cx.weak_entity();
    p.with_header(header, b)
        .on_children_prepainted(move |children, _, cx| {
            if let Some(scroll) = children.first() {
                let next = layout(scroll.size.width);
                let _ = page.update(cx, |p, cx| {
                    if p.project_layout != next {
                        p.project_layout = next;
                        cx.notify();
                    }
                });
            }
        })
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
    let project_team = team.clone();
    let projects = p.read(
        "possible-projects",
        json!({"projects":[example()]}),
        move |api, account| projects(api, account, project_team),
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
        move |api, account| load_all(api, account, team, project),
        cx,
    )?;
    let mut b = row().gap(px(16.)).items_start();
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
        b = b.child(
            col()
                .gap(px(6.))
                .min_w_0()
                .when_else(
                    key == "projectId" && (p.compact || source["id"].is_string()),
                    |d| d.w_full(),
                    |d| d.flex_1(),
                )
                .child(form_label(
                    p,
                    if key == "parentId" { "Parent" } else { label },
                ))
                .child(form_choice(p, key, current, options, cx)),
        );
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
    if me.is_empty() {
        return vec![];
    }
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
    if !roster(p, cx) {
        return None;
    }
    let spaces=p.read("shares",json!({"workspaces":[{"name":"Studio","id":"studio","owner":{"userId":"u0"},"tasks":true}]}),request!(r::get_teams_team_id_workspaces(&p.segment(2))),cx)?;
    Some(candidates(&spaces, project, my_member(&p.data), work))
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
        "left" if board => {
            let prev = lengths[..lane].iter().rfind(|n| **n > 0)?;
            Some(offset - prev + row.min(prev - 1))
        }
        "right" if board => {
            let next = lengths[lane + 1..].iter().find(|n| **n > 0)?;
            Some(offset + lengths[lane] + row.min(next - 1))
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
        (1, 0, true, "right", Some(4)),
        (3, 1, true, "left", Some(3)),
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
