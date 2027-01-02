// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V032 · Keep each task's owning workspace when displaying a whole fork family.
use super::*;
#[path = "workspace_detail/launcher.rs"]
mod launcher;
use launcher::launcher;
pub(super) use ui::icons::ANALYTICS as STATS;
use ui::icons::SETTINGS;
pub(super) use ui::icons::{SKILLS, TERMINAL};
use ui::tooltip::{Hint, Side};
pub(super) fn active(path: &str) -> &str {
    if query(path, "scheduled") == "true" {
        "scheduled"
    } else {
        match query(path, "filter") {
            s @ ("notstarted" | "pending" | "ongoing" | "completed" | "scheduled") => s,
            _ => "active",
        }
    }
}
pub(in crate::shell) fn listed_as<'a>(status: &'a str, schedule: &str) -> &'a str {
    match status {
        "paused" if schedule.is_empty() => "notstarted",
        "paused" => "cron",
        _ => status,
    }
}
#[test]
fn scheduled_groups_keep_paused_tasks_and_custom_times() {
    assert_eq!(listed_as("paused", ""), "notstarted");
    assert_eq!(listed_as("paused", "0 * * * *"), "cron");
    assert_eq!(listed_as("ongoing", ""), "ongoing");
}
fn sections(filter: &str) -> &'static [(&'static str, &'static str)] {
    match filter {
        "pending" => &[("pending", "pending")],
        "notstarted" => &[("notstarted", "notstarted")],
        "scheduled" => &[("cron", "cron")],
        "completed" => &[("completed", "completed,rejected")],
        "ongoing" => &[("ongoing", "ongoing,blocked")],
        _ => &[
            ("ongoing", "ongoing,blocked"),
            ("notstarted", "notstarted"),
            ("cron", "cron"),
            ("recent", "completed,rejected"),
        ],
    }
}
async fn read(
    api: Api,
    id: String,
    team: String,
    filter: String,
    limit: usize,
) -> ApiResult<Value> {
    if !team.is_empty() {
        let tasks = r::get_teams_team_id_tasks(&team).send(&api).await?;
        return Ok(json!({"tasks":tasks.tasks}));
    }
    let ws = r::get_workspaces_id(&id)
        .send(&api)
        .await?
        .workspace
        .unwrap_or_default();
    let parent = ws
        .fork_of_id
        .as_ref()
        .filter(|v| !v.is_empty())
        .unwrap_or(&id);
    let mut tasks = Vec::new();
    for (group, status) in sections(&filter) {
        let request = r::get_workspaces_id_tasks(parent)
            .query("withForks", true)
            .query("limit", if *group == "recent" { 10 } else { limit });
        let request = if *status == "pending" {
            request.query("filter", "pending_approval")
        } else {
            request.query("status", status)
        };
        tasks.extend(request.send(&api).await?.tasks.unwrap_or_default());
    }
    // A task can change lanes between the reads above. Render the last
    // version once, so two rows never share focus or an accessibility id.
    let mut seen = std::collections::HashSet::new();
    tasks.reverse();
    tasks.retain(|t| seen.insert((t.workspace_id.clone(), t.id.clone())));
    tasks.reverse();
    let session = r::get_workspaces_id_session(&id)
        .send(&api)
        .await
        .ok()
        .and_then(|s| s.session);
    let machines = if ws.agent_connected != Some(true) {
        r::get_machines()
            .send(&api)
            .await
            .ok()
            .and_then(|m| m.machines)
    } else {
        None
    };
    Ok(json!({"workspace":ws,"tasks":tasks,"session":session,"machines":machines}))
}
// Only invalidate a workspace feed when a list field changes, not for each
// conversation token on the live stream.
fn stamp(board: &Board, id: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    let root = board
        .space(id)
        .filter(|w| !w.parent.is_empty())
        .map_or(id, |w| w.parent.as_str());
    let spaces = board
        .spaces
        .iter()
        .filter(|w| w.id == root || w.parent == root)
        .map(|w| {
            (&w.id, &w.name, w.connected, w.queued).hash(&mut h);
            w.id.as_str()
        })
        .collect::<HashSet<_>>();
    for v in &board.tasks {
        if spaces.contains(v.key.space.as_str()) {
            (
                &v.key,
                &v.title,
                &v.status,
                v.pending,
                v.order.to_bits(),
                v.human,
                v.yolo,
                (v.last_word, v.asks, &v.agent, v.updated),
                v.permission
                    .as_ref()
                    .map(|q| (&q.message, &q.request, &q.input)),
            )
                .hash(&mut h)
        }
    }
    h.finish()
}
fn task_path(team: &str, key: &Key, status: &str, path: &str) -> String {
    let mut to = if status == "cron" && !team.is_empty() {
        format!("{team}/tasks/scheduled/{}/{}", key.space, key.id)
    } else {
        format!("{team}/workspaces/{}/tasks/{}", key.space, key.id)
    };
    if status == "cron" {
        to.push_str("/instances");
    }
    if let Some((_, query)) = path.split_once('?') {
        to.push('?');
        to.push_str(query);
    }
    to
}

fn terminal(data: &Value) -> Option<String> {
    data["session"]["id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|s| format!("/sessions/{s}"))
}

impl Desktop {
    pub(in crate::shell) fn session_options(&self, compact: bool, p: Palette, cx: &Cx) -> Div {
        let id = segment(&self.path, "workspaces");
        let p = p.on(theme::Interaction::Row);
        let mut menu = column().flex_none();
        if self
            .work
            .data
            .as_ref()
            .is_some_and(|data| data["workspace"]["archivedAt"].is_string())
        {
            return menu;
        }
        if compact {
            for (label, to) in [
                ("Open terminal", self.work.data.as_ref().and_then(terminal)),
                ("Settings", Some(format!("/workspaces/{id}/settings"))),
            ] {
                if let Some(to) = to {
                    menu = menu.child(
                        button(label, label, p, cx, move |t, _, _| {
                            t.dismiss();
                            t.visit(to.clone())
                        })
                        .role(Role::MenuItem)
                        .p(px(8.))
                        .child(caption(label, p)),
                    );
                }
            }
        }
        let Some(space) = self.board.space(&id).filter(|s| s.connected) else {
            return menu;
        };
        for a in space.agents.iter().filter(|a| a.modes.len() > 1) {
            menu = menu.child(caps(&a.name, p.muted).p(px(8.)));
            for (mode, name) in &a.modes {
                let active = mode == &a.mode;
                let (ws, agent, mode) = (id.clone(), a.id.clone(), mode.clone());
                let note = a.mode_notes.get(&mode).filter(|s| !s.is_empty()).cloned();
                let label = format!("{} · {name}", a.name);
                menu = menu.child(
                    button(
                        SharedString::from(format!("mode-{agent}-{mode}")),
                        label,
                        p,
                        cx,
                        move |t, _, cx| {
                            t.dismiss();
                            if active
                                || !t.board.space(&ws).is_some_and(|s| {
                                    s.connected
                                        && s.current(&agent).is_some_and(|a| {
                                            a.mode != mode
                                                && a.modes.len() > 1
                                                && a.modes.iter().any(|m| m.0 == mode)
                                        })
                                })
                            {
                                return;
                            }
                            let body = r::PostWorkspacesIdAgentModeBody {
                                agent: Some(agent.clone()),
                                mode: Some(mode.clone()),
                                ..Default::default()
                            };
                            t.save(
                                call!(r::post_workspaces_id_agent_mode(&ws, &body)),
                                |_, _, _| {},
                                cx,
                            )
                        },
                    )
                    .role(Role::MenuItem)
                    .aria_selected(active)
                    .when_some(note.clone(), |d, n| d.aria_description(n))
                    .p(px(8.))
                    .gap(px(8.))
                    .items_start()
                    .child(div().flex_none().size(px(16.)).when(active, |d| {
                        d.child(icon(
                            r#"<path stroke-width="2.5" d="m5 12 4 4L19 6"/>"#,
                            16.,
                            p.accent,
                        ))
                    }))
                    .child(
                        column()
                            .min_w_0()
                            .flex_1()
                            .gap(px(2.))
                            .child(caption(name.clone(), p))
                            .when_some(note, |d, n| d.child(hint(n, p))),
                    ),
                );
            }
        }
        menu
    }
}

pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, width: f32, cx: &mut Cx) -> Div {
    let id = segment(&t.path, "workspaces");
    let team = segment(&t.path, "teams");
    let filter = active(&t.path).to_owned();
    if team.is_empty() && !t.demo && !t.work.saving && !t.work.loading && t.work.error.is_empty() {
        let current = stamp(&t.board, &id).to_string();
        if t.work.get("stamp") != current {
            t.work.set("stamp", current);
            t.work.refresh()
        }
    }
    let limit = t.work.get("limit").parse::<usize>().unwrap_or(10);
    let (i, s, f) = (id.clone(), team.clone(), filter.clone());
    let demo = json!({"machines":[{"id":"m0","name":"Station","online":true,"enabled":true}]});
    let demo = t
        .work
        .data
        .as_ref()
        .filter(|_| t.demo)
        .cloned()
        .unwrap_or(demo);
    let Some(data) = t.load(demo, move |api| read(api, i, s, f, limit), cx) else {
        return t.workspace_pending(p);
    };
    let ws = &data["workspace"];
    let owned = t.board.space(&id).cloned();
    let space = owned.as_ref();
    let parent = ws["forkOfId"]
        .as_str()
        .unwrap_or_else(|| space.map_or("", |s| s.parent.as_str()));
    let root = if parent.is_empty() { &id } else { parent };
    let connected = space.map_or(ws["agentConnected"] == true, |s| s.connected);
    if connected && !parent.is_empty() && team.is_empty() {
        let redirect = format!("/workspaces/{parent}");
        let current = t.path.clone();
        let desktop = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = desktop.update(cx, |t, cx| {
                if t.path == current {
                    t.path = redirect;
                    t.route_changed();
                    t.dismiss();
                    cx.notify()
                }
            });
        });
        return ui::loading::pending(&t.path, p);
    }
    let asking = team.is_empty() && space.map_or(ws["agentAsking"] == true, |s| s.asking);
    let question = asking && !t.work.task_question(&id);
    t.watch_terminal(&id, false, question, team.is_empty() && !connected, cx);
    let name = ws["name"]
        .as_str()
        .unwrap_or_else(|| space.map_or(id.as_str(), |s| s.name.as_str()));
    let archived = ws["archivedAt"].is_string();
    let readonly = !team.is_empty() || archived;
    let prefix = if team.is_empty() {
        String::new()
    } else {
        format!("/teams/{team}")
    };
    let home = format!("{prefix}/workspaces/{root}");
    let (dot_color, status) = if let Some(space) = space {
        let tone = space
            .overview
            .as_ref()
            .and_then(|v| v.activity)
            .unwrap_or(Tone::Idle);
        sidebar::dot(space, tone, p)
    } else if asking {
        (p.pending, "Waiting for you in its terminal")
    } else if connected {
        (0x00c950, "Agent Online")
    } else {
        (p.muted, "Agent Offline")
    };
    // Explicit line breaks are part of the name. Keep both lines inside
    // the card, and centre the dot and Parent on the whole name.
    let (workspace_name, row_height) = match name.split_once('\n') {
        Some((first, rest)) if !first.trim().is_empty() && !rest.trim().is_empty() => (
            column()
                .min_w_0()
                .child(heading(sidebar::sidebar_name(first), true, p))
                .child(heading(sidebar::sidebar_name(rest), true, p)),
            45.,
        ),
        _ => (heading(sidebar::sidebar_name(name), small, p), 32.),
    };
    let mut title = row()
        .gap(px(12.))
        .min_w_0()
        .when(!small, |d| d.flex_1())
        .when(small, |d| d.min_h(px(row_height)))
        .child(
            div()
                .flex_none()
                .size(px(if small { 8. } else { 10. }))
                .rounded_full()
                .when(dot_color == 0xfdc700, |d| {
                    d.shadow(vec![
                        gpui::BoxShadow::new(px(0.), px(0.), rgba(0xfacc1566).into())
                            .blur_radius(px(4.)),
                    ])
                })
                .id("workspace-status")
                .debug_selector(|| "page-dot".into())
                .role(Role::Status)
                .aria_label(status)
                .hint(status, Side::Bottom, p)
                .bg(rgb(dot_color)),
        )
        .child(workspace_name.debug_selector(|| "workspace-name".into()));
    if !parent.is_empty() {
        title = title.child(link("Parent", &home, p, cx))
    }
    let mut tabs = bar(p)
        .id("workspace-tabs")
        .debug_selector(|| "page-tabs".into())
        .role(Role::TabList)
        .aria_label("Task views");
    let board = !t.work.stack && team.is_empty();
    let count = task_list::VIEWS.len() - usize::from(!board) - usize::from(!team.is_empty());
    for (index, (view, svg)) in task_list::VIEWS
        .into_iter()
        .filter(|(v, _)| (*v != "kanban" || board) && (*v != "pending" || team.is_empty()))
        .enumerate()
    {
        let to = if view == "kanban" {
            format!("{home}/board")
        } else {
            format!("{home}?filter={view}")
        };
        let tip = if view == "kanban" {
            "Kanban board"
        } else {
            label(view)
        };
        tabs = tabs.child(
            button(view, tip, p, cx, move |t, _, _| {
                t.work.set("filters", "false");
                t.pick_task_view(view, to.clone())
            })
            .role(Role::Tab)
            .aria_selected(view == filter)
            .on_key_down(ui::rows::tab_arrows(index, count))
            .hint(tip, Side::Bottom, p)
            .w(px(30.))
            .h(px(28.))
            .justify_center()
            .when(view == filter, |d| {
                d.bg(rgb(if t.dark { p.rail } else { p.stage }))
                    .shadow(ui::theme::shadow_sm())
            })
            .child(icon(svg, 14., if view == filter { p.ink } else { p.quiet })),
        );
    }
    let mut tools = row()
        .gap(px(8.))
        .when(width - if t.collapsed { 82. } else { 274. } >= 1024., |d| {
            d.child(workspace_settings::search_hint(p))
        });
    if !small {
        tools = tools.child(tabs.mr(px(8.)))
    } else {
        let mut mobile = row().gap(px(4.)).relative();
        let expanded = t.work.enabled("filters", false);
        for (label, svg) in [("Search tasks", SEARCH), ("Filters", ui::icons::FILTERS)] {
            mobile = mobile.child(
                button(label, label, p, cx, move |t, _, _| {
                    if label == "Filters" {
                        t.work
                            .set("filters", (!t.work.enabled("filters", false)).to_string())
                    } else {
                        t.popup = Some(Popup::Find)
                    }
                })
                .size(px(32.))
                .justify_center()
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(if t.dark { p.line } else { 0xf3f4f6 }))
                .bg(rgb(p.stage))
                .shadow(theme::shadow_sm())
                .when(!expanded, |d| d.tooltip(ui::tooltip::title(label)))
                .when(label == "Filters", |d| {
                    d.opener(
                        expanded,
                        cx.listener(|t, _, _, cx| {
                            t.work.set("filters", "false");
                            cx.notify()
                        }),
                    )
                })
                .when(label == "Filters" && expanded, |d| {
                    d.border_color(rgb(p.accent))
                        .bg(rgb(if t.dark { p.line } else { 0xf3f4f6 }))
                })
                .child(icon(
                    svg,
                    14.,
                    if label == "Filters" && expanded {
                        p.accent
                    } else {
                        p.quiet
                    },
                )),
            );
        }
        if expanded {
            mobile = mobile.child(
                ui::Layer::Popup.wrap(
                    tabs.id("workspace-filters")
                        .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                            t.work.set("filters", "false");
                            cx.notify()
                        }))
                        .absolute()
                        .top(px(40.))
                        .left_0()
                        .occlude()
                        .shadow(theme::shadow_2xl())
                        .border_color(rgb(if t.dark { p.rail } else { p.ink })),
                ),
            );
        }
        tools = tools.child(mobile);
    }
    if team.is_empty() {
        let session = terminal(&data);
        let agents = space
            .filter(|_| connected && !readonly)
            .map_or(&[][..], |s| &s.agents);
        let modes = agents
            .iter()
            .filter(|a| a.modes.len() > 1)
            .map(|a| {
                let current = a
                    .modes
                    .iter()
                    .find(|m| m.0 == a.mode)
                    .map_or(&a.mode, |m| &m.1);
                format!("{} · {current}", a.name)
            })
            .collect::<Vec<_>>()
            .join(", ");
        // Keep the title and view tabs at their original width on tight layouts.
        let compact = !readonly
            && (session.is_some() || !modes.is_empty())
            && (t.guest.is_some() || width - if t.collapsed { 82. } else { 274. } < 800.);
        let tool = |d: Stateful<Div>, svg| {
            d.size(px(32.))
                .justify_center()
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(if t.dark { p.line } else { 0xf3f4f6 }))
                .bg(rgb(p.stage))
                .shadow(theme::shadow_sm())
                .child(icon(svg, 14., p.quiet))
        };
        if !compact && let Some(to) = session {
            tools = tools.child(tool(
                button("terminal", "Open terminal", p, cx, move |t, _, _| {
                    t.visit(to.clone())
                })
                .tooltip(ui::tooltip::title("Open terminal")),
                TERMINAL,
            ));
        }
        if compact || !modes.is_empty() {
            let (label, svg) = if compact {
                (
                    "Workspace actions",
                    r#"<path stroke-width="3.5" d="M5 12h.01M12 12h.01M19 12h.01"/>"#,
                )
            } else {
                (
                    "Agent mode",
                    r#"<path stroke-width="1.8" d="M4 7h5m4 0h7M4 17h9m4 0h3"/><circle stroke-width="1.8" cx="11" cy="7" r="2"/><circle stroke-width="1.8" cx="15" cy="17" r="2"/>"#,
                )
            };
            let tip = if modes.is_empty() {
                label.to_owned()
            } else {
                format!("{label} · {modes}")
            };
            let anchor = Rc::new(std::cell::Cell::new(gpui::Point::default()));
            let point = anchor.clone();
            tools = tools.child(tool(
                button(label, label, p, cx, move |t, _, _| {
                    t.popup = Some(Popup::SessionActions(point.get(), compact));
                })
                .opener(
                    matches!(t.popup, Some(Popup::SessionActions(..))),
                    cx.listener(Desktop::close_menu),
                )
                .aria_description(tip.clone())
                .tooltip(ui::tooltip::title(tip))
                .relative()
                .child(
                    gpui::canvas(
                        move |bounds, _, _| anchor.set(bounds.bottom_right()),
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                ),
                svg,
            ));
        }
        for (label, svg, to) in [
            ("Analytics", STATS, format!("{home}/analytics")),
            (
                "Skills",
                SKILLS,
                format!("/workspaces/{id}/settings?tab=skills"),
            ),
            (
                "Start an agent",
                TERMINAL,
                format!("/workspaces/{id}?start=agent"),
            ),
            ("Settings", SETTINGS, format!("/workspaces/{id}/settings")),
        ] {
            if compact && label == "Settings"
                || readonly && label != "Analytics"
                || label == "Start an agent" && (!small || connected)
            {
                continue;
            }
            tools = tools.child(tool(
                button(label, label, p, cx, move |t, _, _| t.visit(to.clone()))
                    .tooltip(ui::tooltip::title(label)),
                svg,
            ))
        }
    }
    if !readonly {
        tools = tools.child(div().h(px(16.)).w(px(1.)).bg(rgb(p.line)));
        let new = new_task(&id, parent);
        tools = tools.child(
            button(
                "new",
                "New task",
                Palette { line: p.ink, ..p },
                cx,
                move |t, _, _| t.visit(new.clone()),
            )
            .tooltip(ui::tooltip::title("New Task"))
            .gap(px(8.))
            .h(px(32.))
            .w(px(if small { 38. } else { 107. }))
            .rounded(px(4.))
            .shadow(theme::shadow_sm())
            .justify_center()
            .bg(rgb(p.ink))
            .child(icon(ui::icons::ADD, 14., p.stage))
            .when(!small, |d| {
                d.child(ui::rows::tracked(
                    "NEW TASK",
                    10.,
                    1.,
                    p.stage,
                    FontWeight::BOLD,
                ))
            }),
        );
    }
    let mut page = column()
        .size_full()
        .p(px(if small { 24. } else { 16. }))
        .pt(crate::screens::page_top(row_height))
        .gap(px(16.))
        .child(
            div()
                .flex()
                .flex_none()
                .when(small, |d| d.flex_col())
                .when(!small, |d| d.items_center())
                .gap(px(12.))
                .mb(px(16.))
                .child(title)
                .child(tools),
        );
    let dark = t.dark;
    let archive_banner = move || {
        row()
            .h(px(40.))
            .flex_none()
            .mx(px(-16.))
            .justify_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(rgb(if dark { 0x543800 } else { 0xfee685 }))
            .bg(rgb(if dark { 0x22190a } else { 0xfffbeb }))
            .child(icon(
                sidebar::LOCK,
                14.,
                if dark { 0xfe9a00 } else { 0xe17100 },
            ))
            .child(
                text(
                    "Archived Workspace • Read Only",
                    10.,
                    15.,
                    if dark { 0xfe9a00 } else { 0x7b3306 },
                )
                .font_weight(FontWeight::SEMIBOLD),
            )
    };
    if archived && small {
        page = page.child(archive_banner().mb(px(-16.)));
    }
    let offline = !readonly && !connected;
    let start = small && offline && query(&t.path, "start") == "agent";
    let fork_page = !parent.is_empty() && !readonly;
    let split = archived && !small
        || fork_page
        || !small && !readonly && (!connected || list(&data, "tasks").is_empty() && !t.demo);
    if start {
        let to = home.clone();
        return page.child(
            scroll("start-agent")
                .gap(px(16.))
                .child(
                    button("back", "Back to tasks", p, cx, move |t, _, _| {
                        t.visit(to.clone())
                    })
                    .child(caption("‹ Back to tasks", p)),
                )
                .child(launcher(t, &id, &data, p, cx)),
        );
    }
    if question {
        page = page.child(
            t.question_row(
                &crate::conversation::agent_name(t.board.space(&id), &t.registry, "claude-code"),
                None,
                small,
                p,
                cx,
            )
            .mx(px(if small { -24. } else { -16. }))
            .mb(px(-16.))
            .px(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(rgb(if t.dark { 0x733e0a } else { 0xfff085 }))
            .bg(if t.dark {
                rgba(0x4320044d)
            } else {
                rgba(0xfefce8ff)
            }),
        );
    }
    if !connected && !question {
        page = page.children(terminal_text::last_screen(t, p, cx));
    }
    let wide = !small && !split;
    let mut feed = scroll(&t.path)
        .mx(px(-8.))
        .debug_selector(|| "workspace-feed".into())
        .track_scroll(t.scrolls.entry(t.path.clone()).or_default())
        .gap(px(16.));

    let mut tasks: Vec<Task> = list(&data, "tasks")
        .iter()
        .filter_map(|v| serde_json::from_value(v.clone()).ok())
        .filter_map(crate::records::summary)
        .collect();
    if t.demo {
        tasks = t.board.tasks.clone()
    }
    if !team.is_empty() {
        tasks.retain(|v| {
            v.key.space == root
                || t.board
                    .space(&v.key.space)
                    .is_some_and(|w| w.parent == root)
        })
    }
    let groups = task_list::sections(
        &tasks,
        &t.board.spaces,
        &filter,
        0..tasks.len(),
        true,
        !team.is_empty(),
        chrono::Utc::now(),
    );
    let more = sections(&filter).iter().any(|&(id, allowed)| {
        id != "recent"
            && tasks
                .iter()
                .filter(|v| {
                    if id == "pending" {
                        v.pending
                    } else {
                        allowed
                            .split(',')
                            .any(|s| s == listed_as(&v.status, &v.schedule))
                    }
                })
                .count()
                >= limit
    });
    if groups.is_empty() && !t.work.loading {
        feed = feed.child(
            text(
                if t.connection.offline {
                    "Server is offline."
                } else {
                    task_list::empty_label(&filter)
                },
                12.,
                16.,
                p.quiet,
            )
            .text_center()
            .py(px(64.)),
        );
    }
    let forks = t.board.spaces.iter().any(|s| s.parent == *root);
    for g in groups {
        let status = g.id;
        let group: Vec<_> = g.rows.iter().map(|&i| &tasks[i]).collect();
        let folded = t.connection.drafts.section_folded(status);
        let mut section = column().flex_shrink_0().child(task_list::section_heading(
            status,
            g.title,
            group.len(),
            folded,
            p,
            cx,
        ));
        if folded {
            feed = feed.child(section);
            continue;
        }
        let visible = t
            .sections
            .rows(format!("workspace-{status}"), group.len(), 32., 0.);
        section = section.child(visible.render(|index| {
            let task = group[index];
            let mut section = column();
            let key = task.key.clone();
            let space = t.board.space(&key.space);
            let path = task_path(
                &prefix,
                &key,
                listed_as(&task.status, &task.schedule),
                &t.path,
            );
            let open = small && t.work.get("row") == key.id;
            let review = path.clone();
            let more = key.id.clone();
            let swipe_id = more.clone();
            let keyboard = key.clone();

            let actions = || {
                let queue = if status == "notstarted" && task.status == "notstarted" {
                    group
                        .iter()
                        .copied()
                        .filter(|v| v.key.space == task.key.space)
                        .collect()
                } else {
                    Vec::new()
                };
                let spin = matches!(task.status.as_str(), "notstarted" | "blocked")
                    && t.board
                        .space(&key.space)
                        .is_some_and(|s| s.parent.is_empty());
                task_list::row_actions(task, &queue, spin, open, "workspace-task", p, cx)
            };
            let picked = (*task).clone();
            section = section.child(
                row()
                    .id(format!("task-{more}"))
                    .relative()
                    .group("workspace-task")
                    .when(open, |d| {
                        d.on_mouse_down_out(cx.listener(|t, _, _, cx| {
                            t.work.close_row();
                            cx.notify()
                        }))
                    })
                    .min_h(px(32.))
                    .gap(px(8.))
                    .child(
                        button(
                            path.clone(),
                            task.title.clone(),
                            p.on(theme::Interaction::TaskRow),
                            cx,
                            move |t, _, _| {
                                if open {
                                    t.work.close_row();
                                } else {
                                    t.visit(path.clone());
                                }
                            },
                        )
                        .relative()
                        .when(small && !readonly, |d| {
                            d.on_scroll(cx.listener(move |t, e: &gpui::ScrollEvent, _, cx| {
                                let delta = e.delta.pixel_delta(px(16.));
                                if delta.x.abs() > px(8.) && delta.x.abs() > delta.y.abs() {
                                    t.work
                                        .set("row", if delta.x < px(0.) { &swipe_id } else { "" });
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }))
                        })
                        .when(!readonly, |d| {
                            d.on_key_down(cx.listener(move |t, e: &gpui::KeyDownEvent, _, cx| {
                                if e.keystroke.key == "f10"
                                    && e.keystroke.modifiers
                                        == (gpui::Modifiers {
                                            shift: true,
                                            ..Default::default()
                                        })
                                {
                                    t.selected = keyboard.clone();
                                    t.picked = t.board.task(&keyboard).cloned();
                                    t.popup = Some(Popup::Task);
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }))
                            .on_mouse_down(
                                gpui::MouseButton::Right,
                                cx.listener(move |t, e: &gpui::MouseDownEvent, _, cx| {
                                    t.selected = picked.key.clone();
                                    t.picked = Some(picked.clone());
                                    t.popup = Some(Popup::TaskContext(e.position));
                                    cx.notify()
                                }),
                            )
                        })
                        .min_w_0()
                        .flex_1()
                        .when(open, |d| {
                            d.h(px(48.)).justify_end().pr(px(36.)).child(actions())
                        })
                        .when(!open, |d| {
                            d.child(task_list::task_line(
                                t,
                                task,
                                space,
                                small,
                                !wide,
                                forks,
                                (!small && !readonly).then(actions),
                                p,
                            ))
                        }),
                    )
                    .when(!readonly && small, |d| {
                        d.child(
                            button("more", "Task actions", p, cx, move |t, _, cx| {
                                cx.stop_propagation();
                                t.work.set("delete", "");
                                t.work.set("row", if open { "" } else { &more })
                            })
                            .occlude()
                            .absolute()
                            .right(px(8.))
                            .bg(rgb(p.stage))
                            .p(px(5.))
                            .opener(
                                open,
                                cx.listener(|t, _, _, cx| {
                                    t.work.close_row();
                                    cx.notify()
                                }),
                            )
                            .opacity(if open { 1. } else { 0. })
                            .group_hover("workspace-task", |d| d.opacity(1.))
                            .focus_visible(|d| d.opacity(1.))
                            .child("⋯"),
                        )
                    }),
            );
            if filter == "pending"
                && !t.connection.offline
                && !readonly
                && t.board.space(&task.key.space).is_some_and(|w| w.connected)
            {
                section = section.child(task_list::answer_row(task, review, p, cx).mx(px(8.)));
            }

            section.into_any_element()
        }));
        feed = feed.child(section)
    }
    if more && team.is_empty() && !t.demo {
        feed = feed.child(chip("Load More", false, p, cx, move |t, _, _| {
            t.work.set("limit", (limit + 10).to_string());
            t.work.refresh()
        }));
    }
    if !split {
        return page.child(feed);
    }
    // A read-only workspace may show offline instructions, never launch controls.
    let instructions = archived
        && !connected
        && !list(&data, "machines").is_empty()
        && list(&data, "machines").iter().all(|m| m["online"] != true);
    let side = if offline || instructions {
        launcher(t, &id, &data, p, cx)
    } else if archived || !tasks.is_empty() {
        column().items_center().gap(px(8.))
            .child(text("Select a task",20.,28.,p.button).font_weight(FontWeight::BLACK))
            .child(text("Choose a task from the list to view its details, conversation history, and take actions.",14.,22.75,p.quiet)
                .max_w(px(420.)).text_center().whitespace_normal().font_weight(FontWeight::MEDIUM))
    } else {
        let to = new_task(&id, parent);
        column()
            .items_center()
            .gap(px(12.))
            .child(heading("No tasks yet", true, p))
            .child(hint(
                "Agent is connected and ready. Create your first task to see the agent in action.",
                p,
            ))
            .child(chip("Create First Task", true, p, cx, move |t, _, _| {
                t.visit(to.clone())
            }))
    };
    if fork_page {
        return page.child(
            scroll("fork-agent")
                .p(px(if small { 8. } else { 32. }))
                .child(side),
        );
    }
    page.child(
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(px(16.))
            .child(
                column()
                    .w(px(368.))
                    .flex_none()
                    .border_r_1()
                    .border_color(rgb(p.line))
                    .pr(px(16.))
                    .when(archived, |d| d.child(archive_banner()))
                    .child(feed),
            )
            .child(
                scroll("agent-pane")
                    .mt(px(16.))
                    .p(px(32.))
                    .bg(if t.dark {
                        rgba(0x18181b80)
                    } else {
                        rgb(0xf9fafb)
                    })
                    .border_dashed()
                    .border_1()
                    .border_color(rgb(p.line))
                    .rounded(px(4.))
                    .child(div().flex_1())
                    .child(side)
                    .child(div().flex_1()),
            ),
    )
}
#[test]
fn fork_destinations_and_filters() {
    assert_eq!(new_task("f", "p"), "/workspaces/p/tasks/new?fork=f");
    assert_eq!(new_task("p", ""), "/workspaces/p/tasks/new");
    assert_eq!(active("/workspaces/p?scheduled=true"), "scheduled");
    assert_eq!(active("/workspaces/p?filter=ongoing"), "ongoing");
    assert_eq!(sections(active("/workspaces/p?filter=unknown")).len(), 4);
    assert_eq!(fork_name("Sky Lab", &Board::default()), "sky-lab-fork001");
}

#[test]
fn live_workspace_scope() {
    let mut b = Board::demo();
    let start = stamp(&b, "w0");
    b.tasks.push(Task {
        key: Key {
            space: "other".into(),
            id: "x".into(),
        },
        ..Default::default()
    });
    assert_eq!(stamp(&b, "w0"), start);
    b.tasks[0].status = "completed".into();
    assert_ne!(stamp(&b, "w0"), start);
    assert_eq!(stamp(&b, "w1"), stamp(&b, "w0"))
}

#[test]
fn schedule_links_preserve_filters() {
    let k = Key {
        space: "f".into(),
        id: "x".into(),
    };
    assert_eq!(
        task_path("", &k, "cron", "/workspaces/p?filter=scheduled"),
        "/workspaces/f/tasks/x/instances?filter=scheduled"
    );
    assert_eq!(
        task_path("/teams/t", &k, "cron", ""),
        "/teams/t/tasks/scheduled/f/x/instances"
    );
    assert_eq!(task_path("", &k, "ongoing", ""), "/workspaces/f/tasks/x");
}

#[test]
fn workspace_only_request_must_match_the_loaded_task_and_fork() {
    let mut page = Pages::default();
    let mut key = Key {
        space: "fork".into(),
        id: "item".into(),
    };
    assert!(page.pending_feed_task(&key).is_none());
    page.data = Some(
        json!({"tasks":[{"id":"item","workspaceId":"fork","status":"ongoing",
        "messages":[{"id":"m","metadata":{"status":"pending","type":"permission_request","requestId":"req"}}]}]}),
    );
    assert_eq!(
        page.pending_feed_task(&key)
            .unwrap()
            .permission
            .unwrap()
            .request,
        "req"
    );
    page.loading = true;
    assert!(page.pending_feed_task(&key).is_none());
    page.loading = false;
    key.space = "parent".into();
    assert!(page.pending_feed_task(&key).is_none());
}

#[gpui::test]
fn fork_name_and_dot_stay_together(cx: &mut gpui::TestAppContext) {
    for (name, archived) in [
        ("A very long workspace name ".repeat(12), false),
        ("Night sky\nObservatory".to_owned(), false),
        ("Archived".to_owned(), true),
    ] {
        for width in [1280., 420.] {
            let (_, view) = cx.add_window_view(|_, _| {
                let mut d = Desktop::new("/workspaces/w2".into(), true, false);
                d.titlebar.mac = true;
                d.work.route = d.path.clone();
                d.work.data = Some(json!({"workspace":{"name":name,"archivedAt":archived.then_some("2026-12-01")}}));
                d
            });
            view.simulate_resize(gpui::size(px(width), px(720.)));
            view.update(|w, cx| {
                cx.set_reduce_motion(true);
                w.draw(cx).clear(cx);
            });
            let title = view.debug_bounds("workspace-name").unwrap();
            let dot = view.debug_bounds("page-dot").unwrap();
            let parent = view.debug_bounds("Parent").unwrap();
            assert_eq!(title.size.height > px(32.), name.contains('\n'));
            assert!(dot.right() <= title.left() && title.right() <= parent.left());
            assert!(title.size.width > px(0.) && parent.right() <= px(width));
            for b in [dot, parent] {
                assert!((b.center().y - title.center().y).abs() <= px(0.5));
            }
            if width > 768. {
                let arrow = view.debug_bounds("collapse-sidebar").unwrap();
                assert!((arrow.center().y - title.center().y).abs() <= px(0.5));
            } else {
                assert!(view.debug_bounds("sidebar-brand").is_none());
            }
        }
    }
}
