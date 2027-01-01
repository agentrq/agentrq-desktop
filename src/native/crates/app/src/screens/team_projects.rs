// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV006 · Search projects and edit project and issue properties.
use super::account::*;
use gpui::{Focusable, FontWeight, KeyDownEvent, Role, div, rgb};
use ui::icons::icon;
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
        &[("title", "Title"), ("dueDate", "Due date")][..]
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
const GROUPS: &[(&str, &str)] = &[
    ("ongoing", "Ongoing"),
    ("blocked", "Blocked"),
    ("notstarted", "Not started"),
    ("backlog", "Backlog"),
    ("completed", "Completed"),
    ("rejected", "Rejected"),
    ("archived", "Archived"),
];

fn matches_project(project: &Value, filter: &str, words: &str) -> bool {
    let visible = match s(&project["status"]) {
        "archived" => filter == "archived",
        "completed" | "rejected" => filter == "all",
        _ => filter != "archived",
    };
    visible && (words.is_empty() || s(&project["name"]).to_lowercase().contains(words))
}

fn cap(caps: &Value) -> Option<String> {
    for (limit, count, kind, action) in [
        (
            "maxProjects",
            "projectCount",
            "",
            "Archived projects count too. Delete one the team no longer needs, or ask your server’s admin to raise the limit.",
        ),
        (
            "maxActiveProjects",
            "activeProjectCount",
            "active ",
            "Complete or archive one first, or ask your server’s admin to raise the limit.",
        ),
    ] {
        let n = caps[limit].as_u64().unwrap_or_default();
        if n > 0 && caps[count].as_u64().unwrap_or_default() >= n {
            let plural = if n == 1 { "" } else { "s" };
            return Some(format!(
                "This team has reached its limit of {n} {kind}project{plural}. {action}"
            ));
        }
    }
    None
}

async fn projects(api: Api, account: String, team: String) -> client::api::Result<Value> {
    let statuses = GROUPS
        .iter()
        .map(|(key, _)| *key)
        .collect::<Vec<_>>()
        .join(",");
    let mut result = json!({"projects":[]});
    let mut seen = std::collections::HashSet::new();
    loop {
        let cursor = s(&result["nextCursor"]);
        if !seen.insert(cursor.to_owned()) {
            return Err(Error::Invalid("repeated project cursor"));
        }
        let request = r::get_teams_team_projects(&team)
            .query("status", &statuses)
            .query("limit", 50)
            .query("cursor", cursor);
        let request = if account.is_empty() {
            request
        } else {
            request.account(&account)
        };
        let next = serde_json::to_value(request.send(&api).await?)?;
        if next["caps"].is_object() {
            result["caps"] = next["caps"].clone();
        }
        append(&mut result, "projects", next);
        if s(&result["nextCursor"]).is_empty() {
            return Ok(result);
        }
    }
}

// Project and issue states share a hexagonal silhouette. Draw in the
// standard 24-unit icon space, with a one-pixel outline at 14 px.
fn status_mark(p: &Page, status: &str) -> gpui::Svg {
    let (shape, ink) = match status {
        "ongoing" => (r#"<path fill="black" d="M10 9v6l5-3z"/>"#, 0x00c950),
        "blocked" => (r#"<path stroke-width="3" d="M8 12h8"/>"#, 0xfb2c36),
        "notstarted" => ("", p.p.muted),
        "completed" => (
            r#"<path stroke-width="2.5" d="m7.5 12 3 3 6-6"/>"#,
            0x00c950,
        ),
        "archived" => (r#"<path d="M3 6h18M10 10h4"/>"#, p.p.muted),
        "rejected" => (
            r#"<path stroke-width="2.5" d="m9 9 6 6m0-6-6 6"/>"#,
            if p.dark { 0xcc2e39 } else { 0xff6467 },
        ),
        _ => {
            return icon(
                r#"<path stroke-width="1.75" d="M2.5 6v12l9.5 4 9.5-4V6"/>"#,
                14.,
                p.p.muted,
            );
        }
    };
    let frame = r#"<path stroke-width="1.75" d="m12 2 9.5 4v12L12 22l-9.5-4V6z"/>"#;
    if matches!(status, "blocked" | "completed") {
        let solid = r#"<path stroke-linejoin="round" stroke-width="1.75" fill="black" d="m12 2 9.5 4v12L12 22l-9.5-4V6z"/>"#;
        let mask = format!(
            r##"<mask id="project"><rect width="24" height="24" fill="white" stroke="none"/>{shape}</mask><g mask="url(#project)">{solid}</g>"##
        );
        return icon(&mask, 14., ink);
    }
    icon(&format!("{frame}{shape}"), 14., ink)
}

fn project_row(p: &Page, project: &Value, wide: bool, cx: &Ctx<Page>) -> View {
    let name = s(&project["name"]);
    let path = format!("/teams/{}/projects/{}", p.segment(2), s(&project["id"]));
    let open = path.clone();
    let progress = &project["progress"];
    let total = progress["total"].as_u64().unwrap_or_default();
    let done = progress["completed"].as_u64().unwrap_or_default();
    let fraction = done.min(total) as f32 / total.max(1) as f32;
    let count = project["working"]["total"].as_u64().unwrap_or_default();
    let lead = s(&project["lead"]["name"])
        .chars()
        .take(1)
        .collect::<String>();
    let hover = p.p.hover;
    let priority = match s(&project["priority"]) {
        "urgent" => "!",
        "high" => "▲",
        "medium" => "≡",
        "low" => "▼",
        _ => "–",
    };
    div().child(
        div()
            .id(path.clone())
            .role(Role::Button)
            .aria_label(name.to_owned())
            .focusable()
            .tab_stop(true)
            .flex()
            .items_center()
            .w_full()
            .min_w_0()
            .h(px(40.))
            .gap(px(12.))
            .rounded(px(6.))
            .cursor_pointer()
            .hover(move |d| d.bg(rgb(hover)))
            .focus_visible(move |d| d.bg(rgb(hover)))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .child(status_mark(p, s(&project["status"])).flex_none())
                    .child(
                        icon(
                            r#"<path d="m2 8 10-5 10 5-10 5zM2 12l10 5 10-5M2 16l10 5 10-5"/>"#,
                            14.,
                            p.p.quiet,
                        )
                        .flex_none(),
                    )
                    .child(
                        line(name.to_owned(), 13., 20., p.p.ink)
                            .font_weight(FontWeight::MEDIUM)
                            .min_w_0()
                            .truncate(),
                    ),
            )
            .when(wide, |d| {
                d.child(line(priority, 14., 18., p.p.quiet).text_center().w(px(56.)))
            })
            .child(
                p.help(lead)
                    .w(px(if wide { 40. } else { 24. }))
                    .text_center(),
            )
            .when(wide, |d| {
                d.child(
                    p.help(if count > 0 {
                        count.to_string()
                    } else {
                        String::new()
                    })
                    .w(px(64.)),
                )
                .child(
                    p.help(s(&project["targetDate"]).to_owned())
                        .w(px(96.))
                        .text_right(),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .w(px(if wide { 176. } else { 80. }))
                    .when(wide, |d| d.pl(px(12.)))
                    .child(
                        div()
                            .flex_1()
                            .id("completion")
                            .role(Role::ProgressIndicator)
                            .aria_label("Completed issues")
                            .aria_min_numeric_value(0.)
                            .aria_max_numeric_value(total as f64)
                            .aria_numeric_value(done as f64)
                            .h(px(4.))
                            .bg(rgb(p.p.line))
                            .rounded_full()
                            .child(
                                div()
                                    .w(gpui::relative(fraction))
                                    .h_full()
                                    .rounded_full()
                                    .bg(rgb(p.p.ink)),
                            ),
                    )
                    .child(
                        line(format!("{done} / {total}"), 11., 16., p.p.quiet)
                            .text_right()
                            .min_w(px(44.)),
                    ),
            )
            .on_key_down(cx.listener(move |p, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    p.go(&open, cx);
                    cx.stop_propagation();
                }
            }))
            .on_click(cx.listener(move |p, _, _, cx| p.go(&path, cx))),
    )
}

fn project_list(p: &mut Page, projects: &[Value], cx: &mut Ctx<Page>) -> View {
    let wide = !p.compact;
    let mut body = col();
    let header = div()
        .flex()
        .items_start()
        .gap(px(12.))
        .child(
            col()
                .flex_1()
                .min_w_0()
                .child(p.page_title("Projects"))
                .child(
                    p.help("What the team is building, and how far each has come.")
                        .mt(px(2.))
                        .truncate(),
                ),
        )
        .child(
            div()
                .id("new-project")
                .focusable()
                .tab_stop(true)
                .role(Role::Button)
                .aria_label("New project")
                .cursor_pointer()
                .h(px(32.))
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(if p.small { 8. } else { 10. }))
                .rounded(px(4.))
                .bg(rgb(p.p.ink))
                .shadow(ui::theme::shadow_sm())
                .child(icon(ui::icons::ADD, 16., p.p.stage))
                .when(!p.small, |d| {
                    d.child(ui::rows::tracked(
                        "NEW PROJECT",
                        10.,
                        1.,
                        p.p.stage,
                        FontWeight::BOLD,
                    ))
                })
                .on_click(cx.listener(|p, _, _, cx| {
                    p.set_mode("create");
                    cx.notify()
                })),
        );
    if projects.is_empty() {
        return p.with_header(header,body.items_center().py(px(64.)).gap(px(20.)).child(p.help("A project gathers the team’s milestones, links, workspaces and progress towards one goal.")).child(p.choose("New project","create",cx)));
    }
    let first = !p.fields.contains_key("q");
    let q = p.choices.get("q").cloned().unwrap_or_default();
    p.field("q", "Search", &q, cx);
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
                p.choices.insert("q".into(), e.read(cx).value().to_owned());
                cx.notify();
            }
        })
        .detach();
    }
    let words = p.value("q", cx).to_lowercase();
    let filter = p
        .choices
        .get("filter:projects")
        .map_or("active", String::as_str);
    let mut bar = div()
        .flex()
        .h(px(32.))
        .border_1()
        .border_color(rgb(p.p.line))
        .rounded(px(8.))
        .p(px(4.))
        .bg(rgb(if p.dark { 0x27272a } else { 0xf3f4f6 }));
    for (key, label) in [
        ("active", "Active"),
        ("all", "All"),
        ("archived", "Archived"),
    ] {
        let active = filter == key;
        bar = bar.child(
            div()
                .id(key)
                .role(Role::Button)
                .aria_label(label)
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .flex()
                .justify_center()
                .items_center()
                .w(px(if p.small {
                    56.
                } else if key == "all" {
                    56.
                } else if key == "archived" {
                    85.
                } else {
                    72.
                }))
                .rounded(px(6.))
                .when(active, |d| {
                    d.bg(rgb(p.p.stage)).shadow(ui::theme::shadow_sm())
                })
                .child(
                    line(label, 10., 15., if active { p.p.ink } else { p.p.quiet })
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.choices.insert("filter:projects".into(), key.into());
                    cx.notify()
                })),
        )
    }
    body = body.child(
        row().justify_between().mb(px(16.)).child(bar).child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .w(px(if wide { 224. } else { 144. }))
                .h(px(32.))
                .border_1()
                .border_color(rgb(p.p.line))
                .rounded(px(8.))
                .child(icon(ui::icons::SEARCH, 14., p.p.muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .relative()
                        .child(search.clone())
                        .when(search.read(cx).value().is_empty(), |d| {
                            d.child(
                                line("Search", 12., 16., p.p.muted)
                                    .absolute()
                                    .top(px(7.))
                                    .left(px(0.)),
                            )
                        }),
                ),
        ),
    );
    if wide {
        let caption = |label| line(label, 11., 16., p.p.muted);
        body = body.child(
            row()
                .gap(px(12.))
                .h(px(24.))
                .child(caption("Name").flex_1())
                .child(caption("Priority").w(px(56.)).text_center())
                .child(caption("Lead").w(px(40.)).text_center())
                .child(caption("Working").w(px(64.)).pl(px(4.)))
                .child(caption("Target").w(px(96.)).text_right())
                .child(caption("Progress").w(px(176.)).pl(px(12.))),
        );
    }
    let mut shown = 0;
    for &(key, label) in GROUPS {
        let group: Vec<_> = projects
            .iter()
            .filter(|pr| pr["status"] == key && matches_project(pr, filter, &words))
            .collect();
        if group.is_empty() {
            continue;
        }
        shown += group.len();
        body = body.child(
            row()
                .mt(px(12.))
                .h(px(32.))
                .child(status_mark(p, key))
                .child(line(label, 12., 16., p.p.ink).font_weight(FontWeight::SEMIBOLD))
                .child(p.help(group.len().to_string())),
        );
        for pr in group {
            body = body.child(project_row(p, pr, wide, cx))
        }
    }
    if shown == 0 {
        body = body.child(
            p.help(if !words.is_empty() {
                "No project matches."
            } else if filter == "archived" {
                "Nothing archived."
            } else {
                "Every project is done or archived."
            })
            .py(px(24.)),
        )
    }
    p.with_header(header, body)
        .capture_key_down(cx.listener(move |p, e: &KeyDownEvent, w, cx| {
            let focus = search.focus_handle(cx);
            let typing = focus.is_focused(w);
            match e.keystroke.key.as_str() {
                "escape" if typing && !search.read(cx).value().is_empty() => {
                    search.update(cx, |e, cx| e.set_value("", cx));
                    p.choices.remove("q");
                    cx.notify()
                }
                "escape" if typing => w.blur(cx),
                "escape" | "/" if !typing => w.focus(&focus, cx),
                "down" if shown > 0 && e.keystroke.modifiers == gpui::Modifiers::default() => {
                    w.focus_next(cx)
                }
                "up" if !typing => w.focus_prev(cx),
                "c" if !typing
                    && !e.keystroke.modifiers.control
                    && !e.keystroke.modifiers.platform =>
                {
                    p.set_mode("create");
                    cx.notify()
                }
                _ => return,
            }
            cx.stop_propagation();
        }))
}

pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let team = p.segment(2);
    let id = team.clone();
    let Some(data) = p.read(
        "projects",
        json!({"projects":[example()]}),
        move |api, account| projects(api, account, id),
        cx,
    ) else {
        return p.wait(cx);
    };
    let mut b = col().gap(px(16.));
    if p.mode == "create" {
        if let Some(reason) = cap(&data["caps"]) {
            return p.layout("Project limit reached", &reason, p.choose("Close", "", cx));
        }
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

        if s(&keys["issueKey"]).is_empty() {
            let Some(info) = p.read(
                "team",
                Value::Null,
                request!(r::get_teams_team_id(&team)),
                cx,
            ) else {
                return p.wait(cx);
            };
            let key = super::team_settings::suggest_key(s(&info["name"]));
            b = b
                .child(p.field("issueKey", "Your team’s issue key", &key, cx))
                .child(p.help("Three capital letters. Once set, the key cannot be changed."))
        }
        b = b.child(properties(p, &Value::Null, false, cx));
        b = b.child(row().child(p.choose("Cancel", "", cx)).child(p.button(
            "Create project",
            cx,
            |p, _, cx| {
                if p.required("name", cx).is_none() {
                    return;
                }
                let mut fields = patch(p, cx, &Value::Null);
                if p.fields.contains_key("issueKey") {
                    let key = p.value("issueKey", cx).to_ascii_uppercase();
                    if key.len() != 3 || !key.bytes().all(|b| b.is_ascii_uppercase()) {
                        p.error = "Use three capital letters for the issue key.".into();
                        return;
                    }
                    fields["issueKey"] = json!(key);
                }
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
        return project_list(p, list(&data["projects"]), cx);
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

#[test]
fn filters_search_and_limits() {
    for &(key, _) in GROUPS {
        let pr = json!({"name":"Ångström Project","status":key});
        assert_eq!(
            matches_project(&pr, "active", "ångström"),
            matches!(key, "ongoing" | "blocked" | "notstarted" | "backlog")
        );
        assert_eq!(matches_project(&pr, "all", "project"), key != "archived");
        assert_eq!(matches_project(&pr, "archived", ""), key == "archived");
        assert!(!matches_project(&pr, "all", "unrelated"));
    }
    assert!(cap(&json!({"maxProjects":0,"projectCount":7})).is_none());
    assert!(
        cap(&json!({"maxProjects":1,"projectCount":1}))
            .unwrap()
            .contains("1 project.")
    );
    assert!(
        cap(&json!({"maxActiveProjects":2,"activeProjectCount":3}))
            .unwrap()
            .contains("2 active projects.")
    );
}
