// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Form selectors, issue relationships and filter menus.

use super::*;

pub(in crate::screens) struct PropertyField {
    options: Vec<(String, String)>,
    dark: bool,
    field: gpui::Entity<ui::forms::Select>,
}
pub(in crate::screens) fn form_choice(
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

pub(super) fn filter_choice(
    p: &Page,
    key: &'static str,
    options: Vec<(String, String)>,
    cx: &Ctx<Page>,
) -> View {
    choice(p, key, "", options, cx)
}
pub(in crate::screens) fn choice(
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
pub(super) fn issue_choices(p: &mut Page, source: &Value, cx: &mut Ctx<Page>) -> Option<View> {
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
