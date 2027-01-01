// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV012 · Team reports have a workspace scope and no personal latency.
use super::*;
fn scoped_path(team: &str, page: &str, ws: &str) -> String {
    let mut path = format!("/teams/{team}/{page}");
    if !ws.is_empty() {
        path.push_str(&format!("?workspace={}", encode(ws)))
    }
    path
}
pub(super) fn header(t: &Desktop, page: &'static str, p: Palette, small: bool, cx: &Cx) -> Div {
    let team = segment(&t.path, "teams");
    let ws = decode(query(&t.path, "workspace"));
    let path = |page: &str| scoped_path(&team, page, &ws);
    let back = path("tasks/active");
    let mut title = column()
        .gap(px(2.))
        .flex_1()
        .min_w_0()
        .child(if ws.is_empty() {
            heading(page, small, p).line_height(px(32.))
        } else {
            row()
                .gap(px(6.))
                .child(
                    button("workspace-tasks", "Back to tasks", p, cx, move |t, _, _| {
                        t.visit(back.clone())
                    })
                    .min_w_0()
                    .child(heading(ws.clone(), small, p).opacity(0.5)),
                )
                .child(
                    heading("/", small, p)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(p.rail)),
                )
                .child(
                    heading(page, small, p)
                        .line_height(px(32.))
                        .text_color(rgb(p.muted)),
                )
        });
    if page == "Skills" {
        title = title.child(hint(
            if ws.is_empty() {
                "Each team workspace owns its own skills."
            } else {
                "The skills it owns, which every teammate can change."
            },
            p,
        ))
    } else if ws.is_empty() {
        title = title.child(hint("All workspaces", p))
    }
    let mut tabs = bar(p);
    for (view, svg) in task_list::VIEWS {
        if view == "pending" || view == "kanban" && t.work.stack {
            continue;
        }
        let to = if view == "kanban" {
            path("kanban")
        } else {
            path(&format!("tasks/{view}"))
        };
        tabs = tabs.child(
            button(
                view,
                if view == "kanban" {
                    "Kanban board"
                } else {
                    label(view)
                },
                p,
                cx,
                move |t, _, _| {
                    t.work.set("filters", "false");
                    t.visit(to.clone())
                },
            )
            .w(px(30.))
            .h(px(28.))
            .justify_center()
            .child(icon(svg, 14., p.quiet)),
        );
    }
    let control = |id: &'static str, svg: &'static str, to: String| {
        button(id, id, p, cx, move |t, _, _| t.visit(to.clone()))
            .size(px(32.))
            .bg(rgb(p.stage))
            .rounded(px(8.))
            .justify_center()
            .border_1()
            .border_color(rgb(p.line))
            .shadow(ui::theme::shadow_sm())
            .when(page == id, |d| {
                d.bg(rgb(if t.dark { p.line } else { 0xf3f4f6 }))
                    .border_color(rgb(p.accent))
            })
            .child(icon(svg, 14., if page == id { p.ink } else { p.quiet }))
    };
    let mut tools = row().gap(px(if small { 4. } else { 8. }));
    let mut tabs = Some(tabs);
    if small {
        tools = tools
            .child(
                button("search", "Search tasks", p, cx, |t, _, _| {
                    t.popup = Some(Popup::Find)
                })
                .size(px(32.))
                .bg(rgb(p.stage))
                .rounded(px(8.))
                .justify_center()
                .border_1()
                .border_color(rgb(p.line))
                .child(icon(SEARCH, 14., p.quiet)),
            )
            .child(
                button("filters", "Filters", p, cx, |t, _, _| {
                    t.work
                        .set("filters", (!t.work.enabled("filters", false)).to_string())
                })
                .size(px(32.))
                .bg(rgb(p.stage))
                .rounded(px(8.))
                .justify_center()
                .border_1()
                .border_color(rgb(p.line))
                .child(icon(ui::icons::FILTERS, 14., p.quiet)),
            );
    } else {
        tools = tools.children(tabs.take())
    }
    tools = tools.child(control(
        "Analytics",
        workspace_detail::STATS,
        path("analytics"),
    ));
    if !ws.is_empty() {
        tools = tools.child(control("Skills", workspace_detail::SKILLS, path("skills")));
        let workspace = ws.trim().to_lowercase();
        if let Some(group) = t.work.data.as_ref().and_then(|data| {
            list(data, "groups").iter().find(|g| {
                g[1].as_str()
                    .is_some_and(|name| name.to_lowercase() == workspace)
            })
        }) && let Some(id) = group[0].as_str()
        {
            tools = tools.child(control(
                "Workspace Settings",
                workspace_settings::TABS[0].2,
                format!("/teams/{team}/team-workspaces/{id}/settings"),
            ));
        }
    }
    column()
        .gap(px(8.))
        .flex_none()
        .child(row().items_start().gap(px(16.)).child(title).child(tools))
        .when(small && t.work.enabled("filters", false), |d| {
            d.children(tabs)
        })
}
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    let team = segment(&t.path, "teams");
    let ws = decode(query(&t.path, "workspace"));
    let header = header(t, "Analytics", p, small, cx).mb(px(32.));
    analytics::report(
        t,
        p,
        small,
        cx,
        header,
        false,
        true,
        move |api, range| async move {
            let mut stats = r::get_teams_team_id_analytics(&team);
            if !ws.is_empty() {
                stats = stats.query("workspace", &ws)
            }
            for (k, v) in range.params() {
                stats = stats.query(k, v)
            }
            let mut data = json!(stats.send(&api).await?);
            if !ws.is_empty()
                && let Ok(rows) = r::get_teams_team_id_workspaces(&team).send(&api).await
            {
                data["groups"] = json!(skills::groups(&json!(rows)));
            }
            Ok(data)
        },
    )
}
#[test]
fn team_workspace_scope() {
    assert_eq!(scoped_path("t", "analytics", ""), "/teams/t/analytics");
    assert_eq!(
        scoped_path("t", "tasks/active", "A & B"),
        "/teams/t/tasks/active?workspace=A%20%26%20B"
    );
    let path = "/teams/t/analytics?workspace=north";
    assert_eq!(segment(path, "teams"), "t");
    assert_eq!(query(path, "workspace"), "north")
}
