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
const FREQUENCIES: [(&str, &str); 7] = [
    ("*/15 * * * *", "Every 15 mins"),
    ("*/30 * * * *", "Every 30 mins"),
    ("0 * * * *", "Hourly"),
    ("0 0 * * *", "Daily"),
    ("0 0 * * 0", "Weekly"),
    ("0 0 1 * *", "Monthly"),
    ("", "Other"),
];
fn frequency(schedule: &str) -> usize {
    FREQUENCIES
        .iter()
        .position(|(expr, _)| *expr == schedule)
        .unwrap_or(FREQUENCIES.len() - 1)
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
    for (i, (expr, _)) in FREQUENCIES.iter().enumerate() {
        assert_eq!(frequency(expr), i)
    }
    assert_eq!(frequency("15 8 * * *"), 6);
    assert_eq!(listed_as("paused", ""), "notstarted");
    assert_eq!(listed_as("paused", "0 * * * *"), "cron");
    assert_eq!(listed_as("ongoing", ""), "ongoing");
}
fn feed_count(counts: &Value, status: &str, filter: &str, loaded: usize) -> usize {
    let key = match status {
        "cron" if filter == "scheduled" => return loaded,
        "cron" => "scheduled",
        "recent" => "completed",
        key => key,
    };
    counts[key]
        .as_u64()
        .and_then(|v| usize::try_from(v).ok())
        .unwrap_or(loaded)
}
#[test]
fn feed_counts_cover_unloaded_pages_and_keep_schedule_buckets_separate() {
    let counts = json!({"ongoing":5000,"scheduled":19,"completed":200,"pending":0});
    for (status, filter, loaded, total) in [
        ("ongoing", "active", 10, 5000),
        ("ongoing", "active", 20, 5000),
        ("recent", "active", 3, 200),
        ("cron", "active", 10, 19),
        ("cron", "scheduled", 4, 4),
        ("pending", "pending", 0, 0),
        ("notstarted", "active", 8, 8),
    ] {
        assert_eq!(feed_count(&counts, status, filter, loaded), total)
    }
    assert_eq!(feed_count(&Value::Null, "ongoing", "active", 10), 10);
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
    // A page contains at most ten more rows, while the heading covers the
    // whole family. A failed count must not hide an otherwise readable feed.
    let counts = r::get_workspaces_id_tasks_counts(parent)
        .query("withForks", true)
        .send(&api)
        .await
        .ok();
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
    Ok(json!({"workspace":ws,"tasks":tasks,"session":session,"machines":machines,"counts":counts}))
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
// Mouse exits can arrive after the next row's enter.
fn update_hover(current: &mut Option<String>, id: &str, inside: bool) -> bool {
    if inside {
        if current.as_deref() == Some(id) {
            return false;
        }
        *current = Some(id.to_owned());
    } else if current.as_deref() == Some(id) {
        *current = None;
    } else {
        return false;
    }
    true
}

#[test]
fn title_yields_space_only_to_the_hovered_row() {
    let mut current = None;
    assert!(update_hover(&mut current, "a", true));
    assert!(!update_hover(&mut current, "a", true));
    assert!(update_hover(&mut current, "b", true));
    assert!(!update_hover(&mut current, "a", false));
    assert_eq!(current.as_deref(), Some("b"));
    assert!(update_hover(&mut current, "b", false));
    assert!(current.is_none());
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
        return t.workspace_pending("Loading workspace context…", p);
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
        return hint("Loading workspace context…", p);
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
    let mut title = row()
        .gap(px(12.))
        .min_w_0()
        .flex_1()
        .child(
            div()
                .size(px(if small { 8. } else { 10. }))
                .rounded_full()
                .when(dot_color == 0xfdc700, |d| {
                    d.shadow(vec![
                        gpui::BoxShadow::new(px(0.), px(0.), rgba(0xfacc1566).into())
                            .blur_radius(px(4.)),
                    ])
                })
                .id("workspace-status")
                .role(Role::Status)
                .aria_label(status)
                .hint(status, Side::Bottom, p)
                .bg(rgb(dot_color)),
        )
        .child(heading(sidebar::sidebar_name(name), small, p));
    if !parent.is_empty() {
        title = title.child(link("Parent", &home, p, cx))
    }
    let mut tabs = bar(p)
        .id("workspace-tabs")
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
            if readonly && label != "Analytics"
                || label == "Start an agent" && (!small || connected)
            {
                continue;
            }
            tools = tools.child(
                button(label, label, p, cx, move |t, _, _| t.visit(to.clone()))
                    .size(px(32.))
                    .justify_center()
                    .rounded(px(8.))
                    .tooltip(ui::tooltip::title(label))
                    .border_1()
                    .border_color(rgb(if t.dark { p.line } else { 0xf3f4f6 }))
                    .bg(rgb(p.stage))
                    .shadow(ui::theme::shadow_sm())
                    .child(icon(svg, 14., p.quiet)),
            )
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
        .gap(px(16.))
        .child(
            div()
                .flex()
                .when(small, |d| d.flex_col())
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
    } else if let Some(sid) = data["session"]["id"].as_str().filter(|s| !s.is_empty()) {
        page = page.child(link("Open terminal", format!("/sessions/{sid}"), p, cx))
    }
    if connected
        && !readonly
        && team.is_empty()
        && let Some(space) = t.board.space(&id)
    {
        for a in space.agents.iter().filter(|a| a.modes.len() > 1) {
            let mut modes = actions().child(caption(format!("{} · Mode", a.name), p));
            for (mode, name) in &a.modes {
                let active = mode == &a.mode;
                let (ws, agent, mode) = (id.clone(), a.id.clone(), mode.clone());
                modes = modes.child(chip(name.clone(), active, p, cx, move |t, _, cx| {
                    if active
                        || !t.board.space(&ws).is_some_and(|s| {
                            s.connected
                                && s.current(&agent).is_some_and(|a| {
                                    a.modes.len() > 1 && a.modes.iter().any(|m| m.0 == mode)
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
                }))
            }
            page =
                page.child(modes.id(gpui::SharedString::from(format!("session-modes-{}", a.id))));
            if let Some(note) = a.mode_notes.get(&a.mode) {
                page = page.child(hint(note.clone(), p))
            }
        }
    }
    if !connected && !question {
        page = page.children(terminal_text::last_screen(t, p, cx));
    }
    let wide = !small && !split;
    let mut feed = scroll(&t.path)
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
    let details = list(&data, "tasks")
        .iter()
        .map(|item| (string(item, "id"), item))
        .collect::<HashMap<_, _>>();
    let detail = |task: &Task| {
        details
            .get(task.key.id.as_str())
            .copied()
            .unwrap_or(&Value::Null)
    };
    for &(status, allowed) in sections(&filter) {
        let mut group = tasks
            .iter()
            .filter(|task| {
                if status == "pending" {
                    task.pending
                } else {
                    allowed
                        .split(',')
                        .any(|s| listed_as(&task.status, string(detail(task), "cronSchedule")) == s)
                }
            })
            .collect::<Vec<_>>();
        match status {
            "recent" | "completed" => {
                group.sort_by(|a, b| {
                    string(detail(b), "updatedAt").cmp(string(detail(a), "updatedAt"))
                });
                if status == "recent" {
                    if group.is_empty() {
                        continue;
                    }
                    group.truncate(3);
                }
            }
            "ongoing" | "pending" => group.sort_by(|a, b| b.order.total_cmp(&a.order)),
            "notstarted" => group.sort_by(|a, b| a.order.total_cmp(&b.order)),
            "cron" if filter == "scheduled" => group.sort_by(|a, b| a.order.total_cmp(&b.order)),
            "cron" => group.sort_by_cached_key(|task| scheduled_task_instances::due(detail(task))),
            _ => {}
        }
        let total = group.len();
        let groups = if filter == "scheduled" && total > 0 {
            let mut buckets: [Vec<&Task>; 7] = Default::default();
            for task in group {
                buckets[frequency(string(detail(task), "cronSchedule"))].push(task);
            }
            buckets
                .into_iter()
                .enumerate()
                .filter(|(_, tasks)| !tasks.is_empty())
                .map(|(i, tasks)| (FREQUENCIES[i].1, tasks))
                .collect::<Vec<_>>()
        } else {
            let title = match status {
                "pending" => "Action Required",
                "recent" => "Recently Completed",
                _ => label(status),
            };
            vec![(title, group)]
        };
        let last = groups.len() - 1;
        for (number, (title, group)) in groups.into_iter().enumerate() {
            let count = feed_count(&data["counts"], status, &filter, group.len());
            let mut section = column().flex_shrink_0().child(
                row()
                    .id(format!("feed-heading-{status}-{number}"))
                    .role(Role::Heading)
                    .aria_level(3)
                    .aria_label(format!("{title}, {count}"))
                    .gap(px(12.))
                    .mb(px(if wide { 12. } else { 6. }))
                    .h(px(15.))
                    .relative()
                    .top(px(1.))
                    .child(ui::rows::tracked(
                        &title.to_uppercase(),
                        10.,
                        1.,
                        p.quiet,
                        FontWeight::SEMIBOLD,
                    ))
                    .child(badge(count, p)),
            );
            if group.is_empty() {
                section = section.child(
                    text(
                        format!("No {} tasks found.", title.to_lowercase()),
                        11.,
                        17.,
                        if t.dark { p.muted } else { p.quiet },
                    )
                    .font_weight(FontWeight::MEDIUM)
                    .relative()
                    .px(px(17.))
                    .pt(px(16.))
                    .pb(px(18.))
                    .child(ui::rows::dashed_outline(p.line, 12.)),
                )
            }
            let visible =
                t.sections
                    .rows(format!("workspace-{status}-{number}"), group.len(), 40., 0.);
            section = section.child(visible.render(|index| {
                let task = group[index];
                let mut section = column();
                let key = task.key.clone();
                let fork = t.board.space(&key.space).filter(|w| !w.parent.is_empty());
                let path = task_path(
                    &prefix,
                    &key,
                    listed_as(&task.status, &task.schedule),
                    &t.path,
                );
                let open = small && t.work.get("row") == key.id;
                let review = path.clone();
                let info = task.waiting_on > 0 || matches!(task.status.as_str(), "cron" | "paused");
                let two_lines = !wide && (info || fork.is_some());
                let more = key.id.clone();
                let swipe_id = more.clone();
                let keyboard = key.clone();
                let hovered = t.work.hovered_task.as_ref() == Some(&more);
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
                let fork_label = fork.map(|w| {
                    row()
                        .gap(px(4.))
                        .child(icon(icons::FORK, 10., p.quiet))
                        .child(hint(
                            w.name.rsplit('-').next().unwrap_or("").to_lowercase(),
                            p,
                        ))
                });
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
                        .when(!small && !readonly, |d| {
                            let id = more.clone();
                            d.on_hover(cx.listener(move |t, inside, _, cx| {
                                if update_hover(&mut t.work.hovered_task, &id, *inside) {
                                    cx.notify();
                                }
                            }))
                        })
                        .h(px(if two_lines {
                            if small { 48. } else { 50. }
                        } else {
                            40.
                        }))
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
                                        t.work.set(
                                            "row",
                                            if delta.x < px(0.) { &swipe_id } else { "" },
                                        );
                                        cx.stop_propagation();
                                        cx.notify();
                                    }
                                }))
                            })
                            .when(!readonly, |d| {
                                d.on_key_down(cx.listener(
                                    move |t, e: &gpui::KeyDownEvent, _, cx| {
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
                                    },
                                ))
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
                            .h_full()
                            .when(two_lines && !open, |d| d.relative().pb(px(16.)))
                            .when(open, |d| {
                                d.justify_end()
                                    .pr(px(28.))
                                    .gap(px(8.))
                                    .child(
                                        text(
                                            task_list::made_ago(task, true, chrono::Utc::now()),
                                            11.,
                                            16.,
                                            p.quiet,
                                        )
                                        .min_w_0()
                                        .truncate()
                                        .font(ui::theme::tabular(500)),
                                    )
                                    .child(actions())
                            })
                            .when(!open, |d| {
                                d.gap(px(if wide { 12. } else { 10. }))
                                    .child(task_list::status_dot(
                                        task,
                                        task.status == "ongoing"
                                            && !task.human
                                            && t.board.space(&key.space).is_some_and(|s| s.asking),
                                        t.dark,
                                        p,
                                    ))
                                    .when(!small && !split, |d| {
                                        d.child(
                                            div()
                                                .id("assignee")
                                                .tooltip(ui::tooltip::title(if task.human {
                                                    "Human"
                                                } else {
                                                    "Agent"
                                                }))
                                                .child(icon(
                                                    if task.human {
                                                        icons::PERSON
                                                    } else {
                                                        icons::AGENT
                                                    },
                                                    14.,
                                                    p.quiet,
                                                )),
                                        )
                                    })
                                    // Keep metadata and answer controls fixed. Only the title
                                    // gives way to the buttons, which stay in the tab order.
                                    .child(
                                        row()
                                            .relative()
                                            .flex_1()
                                            .min_w_0()
                                            .gap(px(if wide { 12. } else { 10. }))
                                            .child(
                                                ui::typography::Style::Task
                                                    .text(task.title.clone(), p)
                                                    .when(task.status == "completed", |d| {
                                                        d.text_color(rgb(if t.dark {
                                                            p.muted
                                                        } else {
                                                            p.quiet
                                                        }))
                                                    })
                                                    .when(task.status != "completed", |d| {
                                                        d.group_hover("workspace-task", move |d| {
                                                            d.text_color(rgb(p.accent))
                                                        })
                                                    })
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate(),
                                            )
                                            .when(!readonly && !small, |d| {
                                                d.child(
                                                    actions().when(!hovered, |bar| {
                                                        bar.absolute().right_0()
                                                    }),
                                                )
                                            }),
                                    )
                                    .when(wide && info, |d| d.child(task_list::row_info(task, p)))
                                    .when(wide || two_lines, |d| {
                                        if wide {
                                            d.children(fork_label)
                                        } else {
                                            d.child(
                                                row()
                                                    .absolute()
                                                    .left(px(16.))
                                                    .bottom(px(6.))
                                                    .right_0()
                                                    .h(px(16.))
                                                    .gap(px(8.))
                                                    .children(fork_label)
                                                    .when(info, |d| {
                                                        d.child(task_list::row_info(task, p))
                                                    }),
                                            )
                                        }
                                    })
                                    .child(if wide {
                                        let age =
                                            task_list::made_ago(task, false, chrono::Utc::now());
                                        row()
                                            .min_w(px(56.))
                                            .flex_none()
                                            .justify_end()
                                            .font(ui::theme::tabular(500))
                                            .child(ui::rows::tracked(
                                                &age,
                                                10.,
                                                0.5,
                                                p.quiet,
                                                FontWeight::MEDIUM,
                                            ))
                                    } else {
                                        text(
                                            task_list::made_ago(task, true, chrono::Utc::now()),
                                            11.,
                                            16.,
                                            p.quiet,
                                        )
                                        .flex_none()
                                        .font(ui::theme::tabular(500))
                                    })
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
                                .right_0()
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
                if status == "pending"
                    && !readonly
                    && (task.proposal || task.permission.is_some())
                    && t.board.space(&task.key.space).is_some_and(|w| w.connected)
                {
                    section = section.child(task_list::answer_row(task, review, p, cx));
                }

                section.into_any_element()
            }));
            if number == last && status != "recent" && total >= limit && team.is_empty() {
                section = section.child(chip("Load More", false, p, cx, move |t, _, _| {
                    t.work.set("limit", (limit + 10).to_string());
                    t.work.refresh()
                }))
            }
            feed = feed.child(section)
        }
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
