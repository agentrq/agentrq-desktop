// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Workspace groups use separate destinations for the parent and each task.
use super::*;
use ui::rows::{MemberRow, WorkspaceRow};
use ui::tooltip::{Hint, Side};
const STATUS_LINKS: [(&str, &str, &str); 5] = [
    (
        "Scheduled",
        "/tasks/scheduled",
        r#"<path d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z"/>"#,
    ),
    (
        "Pending on Me",
        "/tasks/pending",
        r#"<path d="M10 9v6m4-6v6m7-3a9 9 0 11-18 0 9 9 0 0118 0z"/>"#,
    ),
    (
        "Not Started",
        "/tasks/notstarted",
        r#"<path d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2"/>"#,
    ),
    (
        "Ongoing",
        "/tasks/ongoing",
        r#"<path d="M13 10V3L4 14h7v7l9-11h-7z"/>"#,
    ),
    (
        "Completed",
        "/tasks/completed",
        r#"<path d="M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z"/>"#,
    ),
];
const TEAM: &str = r#"<path d="M18 18.72a9.094 9.094 0 003.741-.479 3 3 0 00-4.682-2.72m.94 3.198l.001.031c0 .225-.012.447-.037.666A11.944 11.944 0 0112 21c-2.17 0-4.207-.576-5.963-1.584A6.062 6.062 0 016 18.719m12 0a5.971 5.971 0 00-.941-3.197m0 0A5.995 5.995 0 0012 12.75a5.995 5.995 0 00-5.058 2.772m0 0a3 3 0 00-4.681 2.72 8.986 8.986 0 003.74.477m.94-3.197a5.971 5.971 0 00-.94 3.197M15 6.75a3 3 0 11-6 0 3 3 0 016 0zm6 3a2.25 2.25 0 11-4.5 0 2.25 2.25 0 014.5 0zm-13.5 0a2.25 2.25 0 11-4.5 0 2.25 2.25 0 014.5 0z"/>"#;
pub(super) const LOCK: &str = r#"<path d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z"/>"#;
const TEAM_TIP: &str = "Teams is only available in the AgentRQ Pro edition";
const DOWN: &str = r#"<path stroke-width="2" d="M6 9l6 6 6-6"/>"#;
const EVENTS: &str = r#"<path stroke-linecap="round" stroke-linejoin="round" d="M9.348 14.651a3.75 3.75 0 010-5.303m5.304-.002a3.75 3.75 0 010 5.304m-7.425 2.122a6.75 6.75 0 010-9.546m9.546.001a6.75 6.75 0 010 9.545m-11.667 2.121a9.75 9.75 0 010-13.788m13.788.001a9.75 9.75 0 010 13.787M12 12h.008v.008H12V12z" />"#;
const FLOW: &str = ui::icons::WORKFLOW;
use ui::icons::MACHINE_ICON as MACHINE;
pub(super) fn sidebar_name(raw: &str) -> String {
    raw.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase()
}

pub(super) fn dot(space: &Space, activity: Tone, p: Palette) -> (u32, &'static str) {
    let dark = p.stage == theme::DARK.stage;
    match activity {
        _ if space.asking => (0xfdc700, "Waiting for you in its terminal"),
        Tone::Pending => (0xfdc700, "Waiting on you"),
        Tone::Blocked => (0xfb2c36, "Blocked"),
        Tone::Stalled | Tone::Ongoing if !space.connected => (0xfb2c36, "Task ongoing"),
        Tone::Ongoing | Tone::Stalled => (0x00c950, "Task ongoing"),
        _ if space.connected => (if dark { 0x05df72 } else { 0x00c950 }, "Agent Online"),
        _ => (if dark { 0x52525c } else { p.rail }, "Agent Offline"),
    }
}

pub(super) fn short_name(space: &Space, parent: &Space) -> String {
    let name = sidebar_name(&space.name);
    let prefix = sidebar_name(&parent.name);
    if prefix.is_empty() {
        return name;
    }
    name.strip_prefix(&format!("{prefix}-"))
        .filter(|s| !s.is_empty())
        .unwrap_or(&name)
        .to_owned()
}

fn hits(spaces: &[Space], query: &str) -> Vec<(usize, bool, bool)> {
    let q = query.trim().to_lowercase();
    let mut ranked = Vec::new();
    let mut by_id = HashMap::new();
    for (i, space) in spaces.iter().enumerate() {
        by_id.insert(space.id.as_str(), i);
        let name = space.name.to_lowercase();
        let rank = if q.is_empty() || name == q {
            0
        } else if name.starts_with(&q) {
            1
        } else if name.contains(&q) {
            2
        } else if q.len() == 11 && space.id.eq_ignore_ascii_case(&q) {
            3
        } else {
            continue;
        };
        let supervisor = space.name == "supervisor" && space.parent.is_empty();
        ranked.push((rank, !supervisor, natural_name(&space.name), i));
    }
    ranked.sort_unstable();
    let mut groups = Vec::<(usize, bool, Vec<usize>)>::new();
    let mut group_index = HashMap::new();
    for (_, _, _, i) in ranked {
        let parent = by_id.get(spaces[i].parent.as_str()).copied().unwrap_or(i);
        let index = *group_index.entry(parent).or_insert_with(|| {
            groups.push((parent, false, Vec::new()));
            groups.len() - 1
        });
        if i == parent {
            groups[index].1 = true
        } else {
            groups[index].2.push(i);
        }
    }
    groups
        .into_iter()
        .flat_map(|(i, hit, forks)| {
            std::iter::once((i, false, hit)).chain(forks.into_iter().map(|f| (f, true, true)))
        })
        .take(10)
        .collect()
}
#[test]
fn switcher_uses_store_order_to_break_ties() {
    let spaces = ["App 10", "App 2", "supervisor", "App"].map(|name| Space {
        id: name.into(),
        name: name.into(),
        ..Default::default()
    });
    let indices = |q| {
        hits(&spaces, q)
            .into_iter()
            .map(|row| row.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(indices(""), [2, 3, 1, 0]);
    assert_eq!(indices("app"), [3, 1, 0]);
}

#[test]
fn nested_results_keep_the_parent_and_rank_exact_names() {
    let mut spaces = vec![
        Space {
            id: "12345678901".into(),
            name: "Sky".into(),
            ..Default::default()
        },
        Space {
            id: "2".into(),
            name: "Sky-north".into(),
            parent: "12345678901".into(),
            ..Default::default()
        },
        Space {
            id: "3".into(),
            name: "North".into(),
            ..Default::default()
        },
    ];
    assert_eq!(short_name(&spaces[1], &spaces[0]), "north");
    assert_eq!(
        hits(&spaces, " NORTH "),
        vec![(2, false, true), (0, false, false), (1, true, true)]
    );
    assert_eq!(hits(&spaces, "12345678901"), vec![(0, false, true)]);
    assert!(hits(&spaces, "123").is_empty());
    spaces.extend((4..20).map(|n| Space {
        id: n.to_string(),
        ..Default::default()
    }));
    assert_eq!(hits(&spaces, "").len(), 10);
    let p = theme::LIGHT;
    assert_eq!(dot(&spaces[0], Tone::Idle, p).1, "Agent Offline");
    assert_eq!(dot(&spaces[0], Tone::Ongoing, p).0, 0xfb2c36);
    spaces[0].asking = true;
    assert_eq!(
        dot(&spaces[0], Tone::Blocked, p).1,
        "Waiting for you in its terminal"
    );
}

fn workspace_results(
    board: &Board,
    query: &str,
    current: Option<&str>,
    p: Palette,
    new: bool,
) -> (Vec<ui::overlay::WorkspaceResult>, Vec<String>) {
    hits(&board.spaces, query)
        .into_iter()
        .map(|(idx, nested, matched)| {
            let w = &board.spaces[idx];
            let label = if nested {
                short_name(w, board.space(&w.parent).unwrap())
            } else {
                w.name.clone()
            };
            let activity = w
                .overview
                .as_ref()
                .and_then(|v| v.activity)
                .unwrap_or(Tone::Idle);
            let row = ui::overlay::WorkspaceResult {
                label,
                matched,
                nested,
                parent: (!nested && !w.parent.is_empty()).then(|| {
                    if w.parent_name.is_empty() {
                        "fork".into()
                    } else {
                        w.parent_name.clone()
                    }
                }),
                current: !new && current == Some(&w.id),
                dot: dot(w, activity, p),
                running: !w.asking && matches!(activity, Tone::Ongoing | Tone::Stalled),
            };
            let path = if new {
                work::new_task(&w.id, &w.parent)
            } else {
                format!("/workspaces/{}", w.id)
            };
            (row, path)
        })
        .unzip()
}

pub(super) fn populate(
    desktop: &Desktop,
    query: &str,
    new: bool,
    p: Palette,
    menu: &mut ui::overlay::Overlay,
    paths: &mut Vec<String>,
    cx: &mut Context<ui::overlay::Overlay>,
) {
    let current = router::resolve(&desktop.path).workspace;
    let (rows, destinations) = workspace_results(&desktop.board, query, current.as_deref(), p, new);
    *paths = destinations;
    menu.workspace_results(rows, desktop.board.spaces.len(), query, cx);
}

#[test]
fn switcher_keeps_context_and_destinations_together() {
    let mut board = Board::default();
    board.spaces = vec![
        Space {
            id: "p".into(),
            name: "North".into(),
            ..Default::default()
        },
        Space {
            id: "f".into(),
            name: "North-Sky".into(),
            parent: "p".into(),
            overview: Some(Overview {
                activity: Some(Tone::Ongoing),
                ..Default::default()
            }),
            ..Default::default()
        },
        Space {
            id: "o".into(),
            name: "West-Sea".into(),
            parent: "w".into(),
            parent_name: "West".into(),
            ..Default::default()
        },
    ];
    let (rows, paths) = workspace_results(&board, "sky", Some("p"), theme::LIGHT, false);
    assert_eq!(paths, ["/workspaces/p", "/workspaces/f"]);
    assert!(rows[0].current && !rows[0].matched && !rows[0].nested);
    assert!(rows[1].nested && rows[1].matched && rows[1].running);
    assert_eq!(rows[1].label, "sky");
    assert_eq!(rows[1].dot.0, 0xfb2c36);
    board.spaces[1].asking = true;
    let (rows, paths) = workspace_results(&board, "", Some("p"), theme::DARK, true);
    assert!(rows.iter().all(|r| !r.current && !r.running));
    assert_eq!(rows[1].dot.0, 0xfdc700);
    assert_eq!(paths[0], "/workspaces/p/tasks/new");
    assert_eq!(paths[1], "/workspaces/p/tasks/new?fork=f");
    assert_eq!(rows[2].parent.as_deref(), Some("West"));
    board.spaces[2].parent_name.clear();
    let (rows, _) = workspace_results(&board, "Sea", None, theme::DARK, false);
    assert_eq!(rows[0].parent.as_deref(), Some("fork"));
}

#[gpui::test]
fn switcher_enter_selects_the_filtered_fork(cx: &mut gpui::TestAppContext) {
    // An online fork redirects to the parent. Use the offline fork so the
    // destination distinguishes it from the context row above it.
    for (key, destination) in [
        ("w", "/workspaces/w2"),
        ("n", "/workspaces/w0/tasks/new?fork=w2"),
    ] {
        let (app, win) =
            cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
        win.simulate_resize(gpui::size(px(420.), px(860.)));
        win.update(|w, cx| {
            w.draw(cx).clear(cx);
            let focus = app.read(cx).focus.clone().unwrap();
            w.focus(&focus, cx);
            w.draw(cx).clear(cx);
        });
        win.simulate_keystrokes(key);
        win.update(|w, cx| {
            w.draw(cx).clear(cx);
            let picker = app.read(cx).commands.as_ref().unwrap().read(cx);
            assert!(picker.search_field().unwrap().read(cx).inline.is_some());
        });
        win.simulate_input("east");
        win.update(|w, cx| {
            w.draw(cx).clear(cx);
            let picker = app.read(cx).commands.as_ref().unwrap().read(cx);
            assert_eq!(picker.search_field().unwrap().read(cx).value(), "east");
        });
        win.simulate_keystrokes("enter");
        win.update(|_, cx| {
            assert!(app.read(cx).commands.is_none());
            assert_eq!(app.read(cx).path, destination);
        });
    }
}

pub(super) fn family<'a>(spaces: &'a [Space], id: &str) -> Vec<&'a Space> {
    let Some(current) = spaces.iter().find(|s| s.id == id) else {
        return vec![];
    };
    let root = spaces
        .iter()
        .find(|s| s.id == current.parent)
        .unwrap_or(current);
    let mut result = vec![root];
    result.extend(spaces.iter().filter(|w| w.parent == root.id));
    result[1..].sort_by_cached_key(|w| natural_name(&w.name));
    result
}

#[test]
fn family_tab_order() {
    let mut board = Board::default();
    assert!(family(&board.spaces, "none").is_empty());
    for (id, parent) in [("z", "a"), ("b", "a"), ("a", ""), ("x", "missing")] {
        board.spaces.push(Space {
            id: id.into(),
            name: id.into(),
            parent: parent.into(),
            ..Default::default()
        });
    }
    assert_eq!(
        family(&board.spaces, "z")
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "b", "z"]
    );
    assert_eq!(family(&board.spaces, "x").len(), 1);
}

fn member_path(w: &Space, task: Option<&Task>) -> String {
    if let Some(t) = task {
        return format!("/workspaces/{}/tasks/{}", w.id, t.key.id);
    }
    let id = if w.connected && !w.parent.is_empty() {
        &w.parent
    } else {
        &w.id
    };
    format!("/workspaces/{id}")
}

#[std::prelude::v1::test]
fn fork_links_choose_the_task_or_the_available_workspace() {
    assert_eq!(sidebar_name(" --North / Field_2 "), "north-field-2");
    let mut w = Space {
        id: "fork".into(),
        parent: "parent".into(),
        ..Default::default()
    };
    let mut t = Task::default();
    t.key.id = "task".into();
    assert_eq!(member_path(&w, None), "/workspaces/fork");
    w.connected = true;
    assert_eq!(member_path(&w, None), "/workspaces/parent");
    assert_eq!(member_path(&w, Some(&t)), "/workspaces/fork/tasks/task");
}

const TIMELINE: &str = r#"<path transform="scale(1.5)" stroke-width="1" d="M3 1.5H8A1.5 1.5 0 0 1 8 4.5H3A1.5 1.5 0 0 1 3 1.5Z M7 6.5H13A1.5 1.5 0 0 1 13 9.5H7A1.5 1.5 0 0 1 7 6.5Z M5 11.5H9A1.5 1.5 0 0 1 9 14.5H5A1.5 1.5 0 0 1 5 11.5Z"/>"#;

pub(super) fn project_section(path: &str) -> bool {
    path.starts_with('/')
        && matches!(
            path.split(['/', '?', '#']).nth(1),
            Some("projects" | "issues")
        )
}

fn section(path: &str, target: &str) -> bool {
    let workspace = screens::account::query(path, "workspace");
    let path = path
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .trim_end_matches('/');
    let within =
        |base: &str| path == base || path.strip_prefix(base).is_some_and(|v| v.starts_with('/'));
    if let Some(prefix) = target.strip_suffix("/tasks/active") {
        if !prefix.is_empty() {
            return workspace.is_empty()
                && (within(&format!("{prefix}/tasks")) || within(&format!("{prefix}/kanban")));
        }
        return path == target || within(&format!("{prefix}/kanban"));
    }
    if let Some(prefix) = target.strip_suffix("/projects") {
        return path.strip_prefix(prefix).is_some_and(project_section);
    }
    if target.starts_with("/tasks/") {
        return path == target;
    }
    within(target)
}

#[std::prelude::v1::test]
fn selected_section_tracks_descendants_without_matching_similar_ids() {
    for (path, root) in [
        ("/workflows/wf", "/workflows"),
        ("/kanban/chat/w/t", "/tasks/active"),
        ("/teams/a/projects/p1", "/teams/a/projects"),
        ("/teams/a/issues/SKY-2?tab=history", "/teams/a/projects"),
        ("/teams/a/tasks/completed/w/t", "/teams/a/tasks/active"),
        ("/teams/a/kanban", "/teams/a/tasks/active"),
        ("/tasks/active?filter=x", "/tasks/active"),
        ("/events/hooks/new", "/events"),
        ("/machines/m", "/machines"),
        ("/pano/d/chat/w/t", "/pano"),
        ("/teams/a/pano/d", "/teams/a/pano"),
        ("/workspaces/a/settings/skills/a#edit", "/workspaces/a"),
        ("/workspaces/a/board/chat/t", "/workspaces/a"),
    ] {
        assert!(section(path, root), "{path}");
    }
    assert!(!section("/workspaces/ab/settings", "/workspaces/a"));
    assert!(!section("/workflowsettings", "/workflows"));
    assert!(!section("/teams/b/kanban", "/teams/a/tasks/active"));
    assert!(!section("/teams/ab/issues/x", "/teams/a/projects"));
    assert!(!section(
        "/teams/a/tasks/active?workspace=Sky",
        "/teams/a/tasks/active"
    ));
    assert!(!section("/tasks/active/w/t", "/tasks/active"));
}

fn workspace_icon(space: &Space, fork: bool, size: f32, p: Palette) -> Div {
    let name = if space.agent_client.is_empty() {
        space.agents.first().map_or("", |a| a.name.as_str())
    } else {
        &space.agent_client
    };
    if name.is_empty() {
        div().size(px(size)).child(icon(
            if fork { icons::FORK } else { VIEWS_ICON },
            size,
            p.muted,
        ))
    } else {
        ui::agent_logo(name, size, p, false, !space.connected, p.stage)
    }
}
fn pro_projects(linked: Option<&[String]>) -> bool {
    linked.is_some_and(|entries| !entries.iter().any(|v| v == "projects"))
}
#[std::prelude::v1::test]
fn project_note_only_on_servers_known_to_lack_projects() {
    assert!(!pro_projects(None));
    assert!(!pro_projects(Some(&["projects".into()])));
    assert!(pro_projects(Some(&["teams".into()])));
    assert!(pro_projects(Some(&[])));
}
pub(super) fn shared_name(w: &client::routes::TeamWorkspace) -> &str {
    w.shared_name
        .as_deref()
        .filter(|s| !s.is_empty())
        .or(w.name.as_deref())
        .unwrap_or_default()
        .trim()
}

pub(super) fn workspace_query(name: &str) -> String {
    if name.is_empty() {
        return String::new();
    }
    format!(
        "?{}",
        url::form_urlencoded::Serializer::new(String::new())
            .append_pair("workspace", name)
            .finish()
    )
}

#[cfg(test)]
thread_local! {
    static WORKSPACE_DRAWS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[gpui::test]
fn workspace_layout_survives_other_pane_draws(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    cx.update(|w, cx| {
        for _ in 0..3 {
            w.draw(cx).clear(cx);
        }
        WORKSPACE_DRAWS.set(0);
        app.update(cx, |_, cx| cx.notify());
        w.draw(cx).clear(cx);
        assert_eq!(WORKSPACE_DRAWS.get(), 0);
        app.update(cx, |d, cx| {
            d.families.invalidate();
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert!(WORKSPACE_DRAWS.get() > 0);
        w.draw(cx).clear(cx);
        WORKSPACE_DRAWS.set(0);
        app.update(cx, |d, cx| {
            d.dark = !d.dark;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert!(WORKSPACE_DRAWS.get() > 0);
    });
}

// One view for the workspace section. GPUI reuses layout, paint and input
// handlers while its bounds stay fixed and another pane scrolls or edits.
// Render normally on a data or style change to measure the new extent.
struct WorkspaceList {
    desktop: gpui::WeakEntity<Desktop>,
    layout: Option<(WorkspaceStyle, f32)>,
}

#[derive(PartialEq)]
struct WorkspaceStyle {
    selected: String,
    dark: bool,
    contrast: bool,
    scale: gpui::Pixels,
    phone: bool,
    projects: bool,
}

impl Render for WorkspaceList {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.desktop
            .update(cx, |d, cx| {
                let (list, height) = d.workspace_rows(w, cx);
                self.layout = d.folding.is_empty().then(|| (d.workspace_style(w), height));
                list
            })
            .unwrap_or_else(|_| div())
    }
}

impl Desktop {
    fn workspace_style(&self, w: &Window) -> WorkspaceStyle {
        WorkspaceStyle {
            selected: self
                .path
                .strip_prefix("/workspaces/")
                .unwrap_or_default()
                .to_owned(),
            dark: self.dark,
            contrast: self.contrast,
            scale: px(1.),
            phone: w.viewport_size().width < px(768.),
            projects: pro_projects(self.connection.linked_addons.as_deref()),
        }
    }
}

impl Desktop {
    pub(super) fn has_addon(&self, name: &str) -> bool {
        self.connection.addons.iter().any(|a| a == name)
    }
    pub(super) fn team_page_enabled(&self) -> bool {
        let team = self.team();
        if team.is_empty() {
            return !matches!(
                self.path.split(['?', '#']).next(),
                Some("/team/new" | "/invitations")
            ) || self.has_addon("teams");
        }
        self.has_addon("teams")
            && (!project_section(&self.path[team.len()..]) || self.has_addon("projects"))
    }
    pub(super) fn next_team(&self) -> Option<&(String, String)> {
        let teams = &self.connection.teams;
        let id = self
            .team()
            .strip_prefix("/teams/")
            .unwrap_or(&self.connection.last_team);
        teams
            .iter()
            .find(|(key, _)| key == id)
            .or_else(|| teams.first())
    }
    pub(super) fn remember_mode(&mut self) {
        if !self.team_page_enabled()
            || matches!(
                router::resolve(&self.path).main,
                "V002" | "V015" | "V016" | "AV009" | "V019"
            )
        {
            return;
        }
        let id = self.team().trim_start_matches("/teams/").to_owned();
        self.connection.last_pages.insert(id, self.path.clone());
    }
    pub(super) fn team_name_control(
        &self,
        sidebar: bool,
        name: &str,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let id = self.team().trim_start_matches("/teams/");
        if let Some((team, side, editor)) = &self.connection.team_name_field
            && *side == sidebar
            && id == team
        {
            return div()
                .min_w_0()
                .w(px(155.))
                .px(px(4.))
                .border_1()
                .border_color(rgb(p.ink))
                .rounded(px(4.))
                .child(editor.clone())
                .capture_key_down(cx.listener(|t, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" {
                        t.connection.team_name_field = None;
                        w.blur(cx);
                        cx.stop_propagation();
                        cx.notify();
                    }
                }));
        }
        let text = text(
            name.to_owned(),
            11.,
            16.5,
            if self.dark { p.accent } else { p.ink },
        )
        .truncate()
        .font_weight(FontWeight::SEMIBOLD);
        let Some(&version) = self.connection.team_versions.get(id) else {
            return text;
        };
        let before = name.to_owned();
        let key = id.to_owned();
        div().min_w_0().child(
            button(
                if sidebar {
                    "sidebar-team-name"
                } else {
                    "bar-team-name"
                },
                format!("Rename {name}"),
                p,
                cx,
                move |t, w, cx| {
                    use gpui::Focusable;
                    use ui::editor::{Editor, EditorEvent, Inline, Mode};
                    let field = cx.new(|cx| {
                        let mut editor = Editor::new(Mode::Field, "Team name", p, cx);
                        editor.inline = Some(Inline {
                            size: 11.,
                            line: 16.,
                            height: 20.,
                            weight: FontWeight::SEMIBOLD,
                        });
                        editor.set_value(&before, cx);
                        editor.select_all(cx);
                        editor
                    });
                    let handle = field.focus_handle(cx);
                    let token = field.entity_id();
                    cx.on_blur(&handle, w, move |t, _, cx| {
                        if t.connection
                            .team_name_field
                            .as_ref()
                            .is_some_and(|(_, _, editor)| editor.entity_id() == token)
                        {
                            t.connection.team_name_field = None;
                            cx.notify();
                        }
                    })
                    .detach();
                    let original = before.clone();
                    let team = key.clone();
                    cx.subscribe(&field, move |t, _, event, cx| {
                        let EditorEvent::Submit(value) = event else {
                            return;
                        };
                        if !t
                            .connection
                            .team_name_field
                            .as_ref()
                            .is_some_and(|(_, _, e)| e.entity_id() == token)
                        {
                            return;
                        }
                        let name = value.trim().to_owned();
                        if name.chars().count() > 128 {
                            t.toast = Some("Use up to 128 characters for the team name.".into());
                            cx.notify();
                            return;
                        }
                        t.connection.team_name_field = None;
                        cx.notify();
                        if name.is_empty() || name == original {
                            return;
                        }
                        let id = team.clone();
                        boards::run(
                            t.profile.clone(),
                            cx,
                            move |api| async move {
                                client::routes::patch_teams_team_id(
                                    &id,
                                    &client::routes::TeamNameRequest {
                                        name: Some(name),
                                        version: Some(version),
                                        ..Default::default()
                                    },
                                )
                                .send(&api)
                                .await
                            },
                            move |t, res, cx| {
                                t.dispatch(Command::Teams);
                                t.toast = Some(match res {
                                    Ok(_) => "Team renamed".into(),
                                    Err(e) => e.to_string(),
                                });
                                cx.notify()
                            },
                        );
                    })
                    .detach();
                    t.connection.team_name_field = Some((key.clone(), sidebar, field));
                    w.focus(&handle, cx);
                },
            )
            .min_w_0()
            .max_w_full()
            .child(text),
        )
    }
    fn open_team_menu(&mut self, cx: &mut Context<Self>) {
        self.popup = Some(Popup::More);
        if self.demo || !self.connection.signed {
            return;
        }
        let user = self.connection.user.clone();
        boards::run(
            self.profile.clone(),
            cx,
            move |api| async move { client::routes::get_invitations().send(&api).await },
            move |t, reply, cx| {
                if t.popup == Some(Popup::More)
                    && t.connection.user == user
                    && let Ok(data) = reply
                {
                    t.connection.pending_invitations =
                        Some(data.invitations.unwrap_or_default().len());
                    cx.notify();
                }
            },
        );
    }
    pub(super) fn team_switcher(
        &self,
        panel: Stateful<Div>,
        chrome: gpui::Pixels,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let folded = self.collapsed && !self.menu;
        let width = px(if self.menu { 264. } else { 240. });
        let edge = if self.dark { p.line } else { 0xf3f4f6 };
        let mut panel = panel
            .role(Role::Menu)
            .p(px(4.))
            .gap_0()
            .rounded(px(12.))
            .shadow(theme::shadow_lg())
            .border_color(rgb(edge))
            .on_key_down(cx.listener(|t, e: &KeyDownEvent, w, cx| {
                if matches!(e.keystroke.key.as_str(), "up" | "down") {
                    t.navigation.step(e.keystroke.key == "up", w, cx);
                    cx.stop_propagation();
                }
            }));
        let check = |selected| {
            div().size(px(14.)).flex_none().when(selected, |d| {
                d.child(icon(
                    r#"<path stroke-width="2.5" d="M5 13l4 4L19 7"/>"#,
                    14.,
                    p.ink,
                ))
            })
        };
        let rule = || div().mx(px(4.)).my(px(4.)).h(px(1.)).bg(rgb(edge));
        if !self.connection.teams.is_empty() {
            panel = panel.child(
                text("Your teams", 10., 15., p.muted)
                    .font_weight(FontWeight::MEDIUM)
                    .px(px(8.))
                    .pt(px(6.))
                    .pb(px(4.)),
            );
            for (id, name) in &self.connection.teams {
                let selected = self.team().strip_prefix("/teams/") == Some(id.as_str());
                let key = id.clone();
                panel = panel.child(
                    button(
                        format!("switch-team-{id}"),
                        name.clone(),
                        p,
                        cx,
                        move |t, _, cx| t.choose_team(key.clone(), cx),
                    )
                    .role(Role::MenuItem)
                    .aria_selected(selected)
                    .flex_none()
                    .h(px(28.))
                    .px(px(8.))
                    .gap(px(8.))
                    .child(check(selected))
                    .child(
                        text(name.clone(), 12., 16., p.ink)
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .when_some(
                        self.connection.team_sizes.get(id).filter(|n| **n > 0),
                        |d, count| {
                            d.child(text(
                                format!(
                                    "{count} {}",
                                    if *count == 1 { "member" } else { "members" }
                                ),
                                10.,
                                15.,
                                p.muted,
                            ))
                        },
                    ),
                );
            }
            panel = panel.child(rule());
        }
        let link = |name: &'static str, path: String, svg: &'static str| {
            let label = match (name, self.connection.pending_invitations) {
                ("Invitations", Some(n)) => format!("Invitations ({n})"),
                _ => name.to_owned(),
            };
            button(path.clone(), name, p, cx, move |t, _, _| {
                t.visit(path.clone())
            })
            .role(Role::MenuItem)
            .flex_none()
            .h(px(28.))
            .px(px(8.))
            .gap(px(8.))
            .when_else(
                svg.is_empty(),
                |d| d.child(check(self.team().is_empty())),
                |d| d.child(icon(svg, 14., p.button)),
            )
            .child(text(label, 12., 16., p.button))
        };
        panel=panel.child(link("Create team","/team/new".into(),ui::icons::ADD))
            .child(link("Invitations","/invitations".into(),r#"<path stroke-width="2" d="M3 8l9 6 9-6M5 5h14a2 2 0 012 2v10a2 2 0 01-2 2H5a2 2 0 01-2-2V7a2 2 0 012-2z"/>"#));
        if let Some((id, _)) = self.next_team() {
            panel = panel.child(link(
                "Manage team",
                format!("/teams/{id}/settings"),
                ui::icons::SETTINGS,
            ));
        }
        if folded {
            panel = panel
                .child(rule())
                .child(link("Me", self.switch_target(""), ""));
        }
        div()
            .absolute()
            .left(px(if folded { 64. } else { 8. }))
            .top(chrome + px(if folded { 68. } else { 109. }))
            .bottom(px(8.))
            .child(ui::overlay::menu(panel, width))
    }
    pub(super) fn choose_team(&mut self, id: String, cx: &mut Context<Self>) {
        self.dismiss();
        if self.team().strip_prefix("/teams/") == Some(id.as_str()) {
            return;
        }
        let on_workspace = self.path.starts_with("/workspaces/")
            || !screens::account::query(&self.path, "workspace").is_empty();
        if !on_workspace
            || self.demo
            || self.connection.shares.contains_key(&id)
            || !self.connection.signed
        {
            self.visit(self.switch_target(&id));
            return;
        }
        self.request += 1;
        let request = self.request;
        let team = id.clone();
        boards::run(
            self.profile.clone(),
            cx,
            move |api| async move {
                client::routes::get_teams_team_id_workspaces(&team)
                    .send(&api)
                    .await
            },
            move |t, result, cx| {
                if request != t.request {
                    return;
                }
                if let Ok(answer) = result {
                    t.connection
                        .shares
                        .insert(id.clone(), answer.workspaces.unwrap_or_default());
                }
                t.visit(t.switch_target(&id));
                cx.notify()
            },
        );
    }
    pub(super) fn switch_target(&self, id: &str) -> String {
        let team = self.team();
        let path = self.path[team.len()..]
            .split(['?', '#'])
            .next()
            .unwrap_or_default();
        let prefix = if id.is_empty() {
            String::new()
        } else {
            format!("/teams/{id}")
        };
        match path.split('/').nth(1) {
            Some("pano") => return format!("{prefix}/pano"),
            Some("kanban") => return format!("{prefix}/kanban"),
            _ if !id.is_empty() && project_section(path) && self.has_addon("projects") => {
                return format!("{prefix}/projects");
            }
            _ => {}
        }
        let ws = path
            .strip_prefix("/workspaces/")
            .and_then(|rest| self.board.space(rest.split('/').next()?));
        let name = if team.is_empty() {
            ws.map(|s| s.name.clone()).unwrap_or_default()
        } else {
            screens::account::query(&self.path, "workspace")
        };
        if id.is_empty() {
            if let Some(w) = ws.or_else(|| {
                self.board.spaces.iter().find(|w| {
                    !name.is_empty()
                        && w.parent.is_empty()
                        && !self.board.archived.contains(&w.id)
                        && w.name.trim().to_lowercase() == name.trim().to_lowercase()
                })
            }) {
                return format!("/workspaces/{}", w.id);
            }
        } else if !name.is_empty()
            && let Some(w) = self
                .connection
                .shares
                .get(id)
                .into_iter()
                .flatten()
                .find(|w| shared_name(w).to_lowercase() == name.trim().to_lowercase())
        {
            return format!("{prefix}/tasks/active{}", workspace_query(shared_name(w)));
        }
        if name.is_empty() && path.starts_with("/tasks/") {
            return format!("{prefix}{path}");
        }
        self.connection
            .last_pages
            .get(id)
            .cloned()
            .unwrap_or_else(|| format!("{prefix}/tasks/active"))
    }
    pub(super) fn team_shares(&self) -> &[client::routes::TeamWorkspace] {
        self.connection
            .shares
            .get(self.team().trim_start_matches("/teams/"))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    fn shared_workspaces(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut groups = std::collections::BTreeMap::new();
        for share in self.team_shares() {
            groups
                .entry(shared_name(share).to_lowercase())
                .or_insert_with(Vec::new)
                .push(share);
        }
        let mut nav = column().gap(px(1.));
        if groups.is_empty()
            && (self.demo
                || self
                    .connection
                    .shares
                    .contains_key(self.team().trim_start_matches("/teams/")))
        {
            return nav.child(text("Nothing shared yet.", 11., 16., p.muted).px(px(8.)));
        }
        let selected = screens::account::query(&self.path, "workspace");
        for (_, shares) in groups {
            let name = shared_name(shares[0]);
            let suffix = workspace_query(name);
            let base = format!("{}/tasks/active", self.team());
            let path = format!("{base}{suffix}");
            let settings = shares
                .iter()
                .find_map(|s| s.team_workspace_id.as_ref())
                .map(|id| format!("{}/team-workspaces/{id}/settings", self.team()));
            let mut current = vec![];
            let mut owners = HashSet::new();
            let mut avatars = row();
            for share in &shares {
                let owner = share.owner.as_ref();
                let label = owner
                    .and_then(|o| {
                        o.name
                            .as_deref()
                            .filter(|n| !n.is_empty())
                            .or(o.additional.get("email").and_then(|v| v.as_str()))
                    })
                    .unwrap_or_default();
                if let Some(o) = owner
                    && owners.insert(&o.user_id)
                    && owners.len() <= 3
                {
                    avatars = avatars.child(
                        div().id(("group-owner", owners.len())).ml(px(-4.)).child(
                            ui::rows::avatar(
                                label,
                                p,
                                16.,
                                o.picture.as_deref().and_then(|url| self.picture(url)),
                            )
                            .tooltip(ui::tooltip::title(label.to_owned())),
                        ),
                    );
                }
                if let Some(task) = self
                    .search_tasks()
                    .iter()
                    .filter(|t| {
                        Some(&t.key.space) == share.id.as_ref()
                            && matches!(t.status.as_str(), "ongoing" | "blocked")
                            && (!self.demo || matches!(t.key.id.as_str(), "t0" | "t1"))
                    })
                    .min_by_key(|t| t.status != "ongoing")
                {
                    current.push((label, task))
                }
            }
            if owners.len() > 3 {
                avatars = avatars.child(text(format!("+{}", owners.len() - 3), 9., 12., p.muted));
            }
            let folded = self.folded.contains(&path);
            let fold_key = path.clone();
            let heading = WorkspaceRow {
                name,
                working: current
                    .iter()
                    .filter(|(_, t)| t.status == "ongoing")
                    .count(),
                total: shares.len(),
                queued: 0,
                open: (selected == name && router::resolve(&self.path).main != "V026")
                    || settings
                        .as_ref()
                        .is_some_and(|target| section(&self.path, target)),
            }
            .render(
                path.clone(),
                p,
                icon(VIEWS_ICON, 12., p.muted),
                cx.listener(move |this, _, _, cx| {
                    this.visit(path.clone());
                    cx.notify()
                }),
            )
            .flex_1()
            .min_w_0()
            .child(avatars);
            nav = nav.child(
                row()
                    .group("team-share")
                    .pr(px(8.))
                    .child(heading)
                    .when_some(settings, |d, url| {
                        d.child(
                            button(
                                url.clone(),
                                format!("{name} settings"),
                                p,
                                cx,
                                move |t, _, _| t.visit(url.clone()),
                            )
                            .tooltip(ui::tooltip::title("Settings"))
                            .when(!self.menu, |d| {
                                d.opacity(0.).group_hover("team-share", |d| d.opacity(1.))
                            })
                            .focus_visible(|d| d.opacity(1.))
                            .child(icon(icons::SETTINGS, 14., p.quiet)),
                        )
                    })
                    .when(!current.is_empty(), |d| {
                        d.child(
                            button(
                                format!("fold-{fold_key}"),
                                format!("Toggle {name}"),
                                p,
                                cx,
                                move |t, _, _| {
                                    if !t.folded.remove(&fold_key) {
                                        t.folded.insert(fold_key.clone());
                                    }
                                },
                            )
                            .aria_expanded(!folded)
                            .tooltip(ui::tooltip::title(if folded {
                                "Show tasks"
                            } else {
                                "Hide tasks"
                            }))
                            .child(icon(
                                if folded { BACK } else { DOWN },
                                14.,
                                p.quiet,
                            )),
                        )
                    }),
            );
            if folded {
                continue;
            }
            for (i, (owner, task)) in current.iter().enumerate() {
                let dest = task.key.path(&base);
                let open = section(&self.path, &dest);
                let path = format!("{dest}{suffix}");
                nav = nav.child(
                    MemberRow {
                        name: owner,
                        task: &task.title,
                        tone: task.tone(),
                        queued: 0,
                        first: i == 0,
                        last: i + 1 == current.len(),
                        open,
                    }
                    .render(
                        path.clone(),
                        p,
                        ui::rows::avatar(owner, p, 16., self.picture(&task.owner_picture)),
                        icons::mark(task.tone(), p, 0, false),
                        cx.listener(move |t, _, _, cx| {
                            t.visit(path.clone());
                            cx.notify()
                        }),
                    ),
                );
            }
        }
        nav
    }
    fn workspace_rows(&mut self, window: &Window, cx: &Context<Self>) -> (Div, f32) {
        #[cfg(test)]
        WORKSPACE_DRAWS.set(WORKSPACE_DRAWS.get() + 1);
        let p = theme::palette(self.dark);
        let phone = window.viewport_size().width < px(768.);
        let scroll = self.scrolls.entry("navigation".into()).or_default();
        let top = -ui::scale::units(scroll.offset().y);
        // Cached lists render during prepaint with the navigation clip in
        // place. During initial layout the mask defaults to the viewport.
        let bottom = top + ui::scale::units(window.content_mask().bounds.size.height);
        let pro = pro_projects(self.connection.linked_addons.as_deref());
        // Overview, three links, optional Projects and the workspace heading.
        let start_y = 40. + (if pro { 4. } else { 3. }) * 30. + 36.;
        let mut y = start_y;
        let mut skipped = 0.;
        let mut nav = column().flex_none().w_full();
        let groups = self.families.groups(&self.board);
        for group in groups {
            let (parent, current, tone) = self.board.member(group[0]);
            let folded = self.folded.contains(&parent.id);
            let target = f32::from(!folded);
            let reveal = if let Some(tween) = self.folding.get_mut(&parent.id) {
                let value = tween.advance(target, ui::motion::FADE, window, cx);
                if value == target {
                    self.folding.remove(&parent.id);
                }
                value
            } else {
                target
            };
            let height = if group.len() > 1 { 38. } else { 28. };
            let active = current.filter(|t| matches!(t.status.as_str(), "ongoing" | "blocked"));
            let nested_task = active.is_some_and(|task| {
                section(
                    &self.path,
                    &format!("/workspaces/{}/tasks/{}", parent.id, task.key.id),
                )
            });
            y += height;
            if y < top - 48. || y - height > bottom {
                skipped += height;
            } else {
                let path = format!("/workspaces/{}", parent.id);
                let name = sidebar_name(&parent.name);
                let id = parent.id.clone();
                let activity = parent
                    .overview
                    .as_ref()
                    .and_then(|o| o.activity)
                    .unwrap_or(tone);
                let (dot, status) = dot(parent, activity, p);
                let leader = div()
                    .relative()
                    .size(px(12.))
                    .child(workspace_icon(parent, false, 12., p))
                    .child(
                        div()
                            .absolute()
                            .bottom(px(-8.))
                            .right(px(-8.))
                            .size(px(10.))
                            .rounded_full()
                            .border_2()
                            .border_color(rgb(if self.dark {
                                0x09090b
                            } else if phone {
                                0xffffff
                            } else {
                                0xf4f4f5
                            }))
                            .bg(rgb(dot))
                            .id(format!("dot-{id}"))
                            .role(Role::Status)
                            .aria_label(status)
                            .tooltip(ui::tooltip::title(status)),
                    );
                let header = WorkspaceRow {
                    name: &name,
                    working: group
                        .iter()
                        .filter(|&&m| self.board.member(m).2 == Tone::Ongoing)
                        .count(),
                    total: group.len(),
                    queued: 0,
                    open: section(&self.path, &path) && !nested_task,
                }
                .render(
                    path.clone(),
                    p,
                    leader,
                    cx.listener(move |this, _, _, cx| {
                        this.visit(path.clone());
                        cx.notify()
                    }),
                )
                .when(parent.asking, |d| {
                    d.aria_label(format!("{name}, Waiting for you in its terminal"))
                })
                .when(parent.queued > 0, |d| {
                    d.child(
                        ui::rows::badge(parent.queued, p)
                            .id(format!("queued-{id}"))
                            .aria_label(format!("{} queued for the agent", parent.queued))
                            .tooltip(ui::tooltip::title(format!(
                                "{} queued for the agent",
                                parent.queued
                            )))
                            .when(phone, |d| d.mr(px(20.)))
                            .when(!phone, |d| {
                                d.group_hover("workspace-row", |s| s.opacity(0.))
                            }),
                    )
                })
                .when(group.len() > 1, |d| {
                    d.child(
                        button(
                            format!("fold-{id}"),
                            "Toggle forks",
                            p,
                            cx,
                            move |t, _, cx| {
                                t.folding
                                    .entry(id.clone())
                                    .or_insert_with(|| ui::motion::Tween::new(f32::from(!folded)));
                                if !t.folded.remove(&id) {
                                    t.folded.insert(id.clone());
                                }
                                cx.stop_propagation()
                            },
                        )
                        .tooltip(ui::tooltip::title(if folded {
                            "Show forks"
                        } else {
                            "Hide forks"
                        }))
                        .size(px(18.))
                        .justify_center()
                        .flex_none()
                        .child(icon(
                            if folded {
                                r#"<path stroke-width="2" d="M9 5l7 7-7 7"/>"#
                            } else {
                                r#"<path stroke-width="2.5" d="m19 9-7 7-7-7"/>"#
                            },
                            12.,
                            p.muted,
                        )),
                    )
                });
                nav = nav
                    .when(skipped > 0., |d| d.child(div().h(px(skipped)).flex_none()))
                    .child(Self::workspace_row(
                        header,
                        parent,
                        Some(if group.len() > 1 { 26. } else { 4. }),
                        phone,
                        p,
                        cx,
                    ));
                skipped = 0.;
            }

            let start = usize::from(active.is_none());
            let end = if reveal > 0. { group.len() } else { 1 };
            let children = &group[start..end];
            for (i, &member) in children.iter().enumerate() {
                let fraction = if start + i == 0 { 1. } else { reveal };
                let full = if i == 0 { 30. } else { 29. };
                let height = full * fraction;
                y += height;
                if y < top - 48. || y - height > bottom {
                    skipped += height;
                    continue;
                }
                if skipped > 0. {
                    nav = nav.child(div().h(px(skipped)).flex_none());
                    skipped = 0.;
                }
                let (w, task, tone) = self.board.member(member);
                let path = member_path(w, task);
                let fork = w.id != parent.id;
                let label = short_name(w, parent);
                let member = MemberRow {
                    name: &label,
                    task: task.map_or("", |t| &t.title),
                    tone,
                    queued: if fork { w.queued } else { 0 },
                    first: i == 0,
                    last: i + 1 == children.len(),
                    open: if fork {
                        section(&self.path, &format!("/workspaces/{}", w.id))
                    } else {
                        nested_task
                    },
                }
                .render(
                    format!("member-{}", w.id),
                    p,
                    workspace_icon(w, fork, 10., p),
                    div()
                        .flex_none()
                        .when(fork && phone, |d| d.mr(px(20.)))
                        .when(fork && !phone, |d| {
                            d.group_hover("workspace-row", |s| s.opacity(0.))
                        })
                        .child(match tone {
                            Tone::Ongoing => ui::motion::spin(icons::mark(tone, p, 0, false)),
                            Tone::Stalled => {
                                ui::motion::pulse(icons::mark(tone, p, 0, false), 2000, 0.5)
                            }
                            _ => icons::mark(tone, p, 0, false).into(),
                        }),
                    cx.listener(move |t, _, _, cx| {
                        t.visit(path.clone());
                        cx.notify()
                    }),
                )
                .when(w.asking, |d| {
                    d.child(
                        div()
                            .absolute()
                            .id(format!("asking-{}", w.id))
                            .role(Role::Status)
                            .aria_label(format!(
                                "{label}, {}, Waiting for you in its terminal",
                                task.map_or("", |t| &t.title)
                            )),
                    )
                })
                .mt(px(0.));
                let member = Self::workspace_row(member, w, fork.then_some(4.), phone, p, cx);
                let member = member.mt(px(if i == 0 { 2. } else { 1. }));
                nav = nav.child(if fraction == 1. {
                    member
                } else {
                    div()
                        .flex_none()
                        .h(ui::motion::height(px(full), fraction))
                        .overflow_hidden()
                        .opacity(fraction)
                        .child(member)
                });
            }
            skipped += 6.;
            y += 6.;
        }
        if skipped > 0. {
            nav = nav.child(div().h(px(skipped)).flex_none());
        }
        (nav, y - start_y)
    }

    pub(super) fn sidebar(
        &mut self,
        p: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let closed = !self.banners.pages.is_empty();
        let folded = self.collapsed && !self.menu;
        let team_mode = !self.team().is_empty() && self.has_addon("teams");
        let team_projects = team_mode && self.team_page_enabled() && self.has_addon("projects");
        let linked = self.connection.linked_addons.as_deref();
        let pro = !team_mode && pro_projects(linked);
        let pro_team =
            !self.has_addon("teams") && linked.is_some_and(|l| !l.iter().any(|a| a == "teams"));
        let tips = folded && window.viewport_size().width >= px(1024.);
        let workspaces =
            (!closed && !folded && !team_mode && !self.board.spaces.is_empty()).then(|| {
                let desktop = cx.weak_entity();
                let view = window.use_keyed_state("workspace-list", cx, |_, _| WorkspaceList {
                    desktop,
                    layout: None,
                });
                let cached = view.read(cx).layout.as_ref().and_then(|(key, height)| {
                    // Rebuild the accessibility tree when assistive technology is active.
                    (!window.is_a11y_active()
                        && self.folding.is_empty()
                        && self.families.is_current(&self.board)
                        && *key == self.workspace_style(window))
                    .then_some(*height)
                });
                if let Some(height) = cached {
                    view.cached(
                        gpui::StyleRefinement::default()
                            .w_full()
                            .h(px(height))
                            .flex_none(),
                    )
                    .into_any_element()
                } else {
                    view.into_any_element()
                }
            });
        let projects = || {
            let active = self.popup == Some(Popup::Projects);
            let bounds = self.pro_row.clone();
            div()
                .flex_none()
                .mt(px(2.))
                .on_children_prepainted(move |rows, _, _| {
                    if let Some(row) = rows.first() {
                        bounds.set(*row);
                    }
                })
                .child(
                    button(
                        "projects-pro",
                        "Projects",
                        p.selectable(active, theme::Interaction::Navigation),
                        cx,
                        |t, w, _| {
                            t.pro_size = w.viewport_size();
                            t.popup = if t.popup == Some(Popup::Projects) {
                                None
                            } else {
                                Some(Popup::Projects)
                            };
                        },
                    )
                    .debug_selector(|| "projects-pro".into())
                    .aria_expanded(active)
                    .h(px(28.))
                    .px(px(8.))
                    .gap(px(10.))
                    .when(active, |d| {
                        d.bg(rgb(p.selected_fill())).text_color(rgb(p.accent))
                    })
                    .child(icon(TIMELINE, 16., if active { p.accent } else { p.quiet }))
                    .when(!folded, |d| {
                        d.child("Projects").child(fill()).child(
                            text("Pro", 9., 14., p.quiet)
                                .font_weight(FontWeight::SEMIBOLD)
                                .rounded(px(4.))
                                .border_1()
                                .border_color(rgb(if self.dark { p.idle } else { p.rail }))
                                .px(px(4.)),
                        )
                    })
                    .when(folded, |d| d.justify_center())
                    .when(tips, |d| d.hint("Projects", Side::Right, p)),
                )
        };
        let tasks_home = self.tasks_home(window.viewport_size().width >= px(1024.));
        let link = |name: &'static str, path: &str, svg: &'static str| {
            let active = section(&self.path, path);
            let path = if path == "/tasks/active" && name == "Tasks" {
                tasks_home.to_owned()
            } else {
                path.to_owned()
            };
            button(
                format!("nav{path}"),
                name,
                p.on(if active {
                    theme::Interaction::Selected
                } else {
                    theme::Interaction::Navigation
                }),
                cx,
                move |t, _, _| t.visit(path.clone()),
            )
            .aria_selected(active)
            .gap(px(10.))
            .px(px(8.))
            .h(px(28.))
            .mt(px(2.))
            .when(active, |d| {
                d.bg(rgb(p.selected_fill())).text_color(rgb(p.accent))
            })
            .child(icon(svg, 16., if active { p.accent } else { p.quiet }))
            .when(!folded, |d| d.child(name))
            .flex_none()
            .when(folded, |d| d.justify_center())
            .when(tips, |d| d.hint(name, Side::Right, p))
        };
        let project_path = format!("{}/projects", self.team());
        let project_link = || link("Projects", &project_path, TIMELINE);
        let team_press = move |t: &mut Desktop, w: &mut Window, cx: &mut Context<Desktop>| {
            t.pro_size = w.viewport_size();
            let popup = if pro_team {
                Popup::ProTeam
            } else {
                Popup::More
            };
            if t.popup == Some(popup) {
                t.popup = None;
            } else if popup == Popup::More {
                t.open_team_menu(cx);
            } else {
                t.popup = Some(popup);
            }
        };
        if folded {
            let mut nav = column()
                .id("folded-nav")
                .role(Role::Navigation)
                .aria_label("Workspace navigation")
                .flex_1()
                .min_h_0()
                .mt(px(24.))
                .overflow_y_scroll();
            if !closed && team_mode {
                nav = nav
                    .child(link("Pano", &format!("{}/pano", self.team()), PANO).mt_0())
                    .child(link(
                        "Tasks",
                        &format!("{}/tasks/active", self.team()),
                        TASKS,
                    ))
                    .when(team_projects, |d| d.child(project_link()));
            } else if !closed {
                nav = nav
                    .child(
                        button(
                            "unfold",
                            "Workspaces",
                            p.on(theme::Interaction::Navigation),
                            cx,
                            |t, _, _| t.collapsed = false,
                        )
                        .flex_none()
                        .h(px(28.))
                        .justify_center()
                        .child(icon(VIEWS_ICON, 16., p.quiet))
                        .when(tips, |d| d.hint("Workspaces", Side::Right, p)),
                    )
                    .child(link("Pano", "/pano", PANO))
                    .when(pro, |d| d.child(projects()))
                    .child(link("Tasks", "/tasks/active", TASKS))
                    .child(link("Analytics", "/analytics", STATS));
                for (name, path, svg) in STATUS_LINKS {
                    nav = nav.child(link(name, path, svg));
                }
                nav = nav
                    .child(
                        div()
                            .flex_none()
                            .mt(px(16.))
                            .h(px(17.))
                            .border_t_1()
                            .border_color(rgb(if self.dark { p.idle } else { p.line }))
                            .opacity(0.5),
                    )
                    .child(link("Events", "/events", EVENTS))
                    .child(link("Workflows", "/workflows", FLOW))
                    .child(link("Machines", "/machines", MACHINE));
            }
            return column()
                .w(px(64.))
                .h_full()
                .flex_none()
                .p(px(16.))
                .text_color(rgb(p.quiet))
                .child(row().justify_center().flex_none().h(px(40.)).child(icon(
                    LOGO,
                    24.,
                    if self.dark { p.button } else { 0x364153 },
                )))
                .child(
                    button("expand", "Expand sidebar", p, cx, |t, _, _| {
                        t.collapsed = false
                    })
                    .debug_selector(|| "expand-sidebar".into())
                    .mt(px(8.))
                    .mb(px(5.))
                    .flex_none()
                    .size(px(32.))
                    .justify_center()
                    .tooltip(ui::tooltip::title("Expand sidebar"))
                    .child(icon(
                        r#"<path stroke-width="2" d="m9 6 6 6-6 6"/>"#,
                        16.,
                        p.quiet,
                    )),
                )
                .when(!closed && (self.has_addon("teams") || pro_team), |d| {
                    d.child(
                        button(
                            "teams",
                            if pro_team {
                                "Team".to_string()
                            } else if team_mode {
                                format!("Team: {}", self.next_team().map_or("", |t| t.1.as_str()))
                            } else {
                                "Me".into()
                            },
                            p.on(theme::Interaction::Navigation),
                            cx,
                            team_press,
                        )
                        .aria_expanded(matches!(self.popup, Some(Popup::More | Popup::ProTeam)))
                        .relative()
                        .mt(px(12.))
                        .flex_none()
                        .h(px(28.))
                        .justify_center()
                        .when(team_mode, |d| d.bg(rgb(p.ink)))
                        .child(icon(TEAM, 16., if team_mode { p.stage } else { p.quiet }))
                        .when(pro_team, |d| {
                            d.hint(TEAM_TIP, Side::Right, p).child(
                                div()
                                    .absolute()
                                    .bottom(px(2.))
                                    .right_0()
                                    .child(icon(LOCK, 10., p.quiet)),
                            )
                        }),
                    )
                })
                .child(nav)
                .child(self.sidebar_footer(true, tips, p, cx));
        }
        let group = |s| {
            row()
                .px(px(8.))
                .h(px(28.))
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .child(s)
        };
        let compact = self.menu;
        let brand = row()
            .when(compact, |d| d.w_full().justify_center().pl(px(4.)))
            .h(px(40.))
            .gap(px(14.))
            .text_color(rgb(p.button))
            .child(icon(LOGO, 24., p.button))
            .child(text("AgentRQ", 14., 20., p.button).font_weight(FontWeight::BOLD))
            .when(!compact, |d| {
                d.child(fill()).child(
                    button("collapse", "Collapse sidebar", p, cx, |t, w, _| {
                        if w.viewport_size().width < px(768.) {
                            t.menu = false
                        } else {
                            t.collapsed = true
                        }
                    })
                    .debug_selector(|| "collapse-sidebar".into())
                    .tooltip(ui::tooltip::title("Collapse sidebar"))
                    .child(icon(BACK, 16., p.quiet)),
                )
            });
        if closed {
            return column()
                .w(px(if compact { 280. } else { 256. }))
                .h_full()
                .flex_none()
                .p(px(16.))
                .text_color(rgb(p.quiet))
                .child(brand)
                .child(fill())
                .child(self.sidebar_footer(false, false, p, cx));
        }
        let selected = if self.dark { p.rail } else { p.stage };
        let team_name = self
            .next_team()
            .map_or_else(|| "Team".into(), |(_, name)| format!("Team: {name}"));
        let account = bar(p)
            .mt(px(17.))
            .bg(rgb(if self.dark { p.line } else { 0xe9ebee }))
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(11.))
            .child(
                button("me", "Me", p, cx, |t, _, _| {
                    if !t.team().is_empty() {
                        t.visit(t.switch_target(""))
                    }
                })
                .px(px(12.))
                .h_full()
                .when(self.team().is_empty(), |d| {
                    d.bg(rgb(selected))
                        .text_color(rgb(p.accent))
                        .shadow(ui::theme::shadow_sm())
                })
                .child("Me"),
            )
            .when(team_mode, |d| {
                let name = self.next_team().map_or("", |t| t.1.as_str());
                d.child(
                    row()
                        .gap(px(4.))
                        .px(px(8.))
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .rounded(px(6.))
                        .bg(rgb(selected))
                        .shadow(ui::theme::shadow_sm())
                        .text_color(rgb(p.accent))
                        .child("Team:")
                        .child(self.team_name_control(true, name, p, cx)),
                )
            })
            .when(!team_mode, |d| {
                d.child(
                    button("team", "Team", p, cx, |t, _, cx| {
                        if !t.team().is_empty() {
                            t.open_team_menu(cx);
                        } else if let Some((id, _)) = t.next_team() {
                            t.choose_team(id.clone(), cx)
                        } else {
                            t.visit("/team/new".into())
                        }
                    })
                    .px(px(8.))
                    .h_full()
                    .when(!self.team().is_empty(), |d| {
                        d.bg(rgb(selected)).text_color(rgb(p.accent))
                    })
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(team_name),
                )
            })
            .child(
                button("teams", "Teams menu", p, cx, |t, _, cx| {
                    t.open_team_menu(cx)
                })
                .aria_expanded(self.popup == Some(Popup::More))
                .px(px(4.))
                .child(icon(
                    if self.popup == Some(Popup::More) {
                        r#"<path stroke-width="2.5" d="m5 15 7-7 7 7"/>"#
                    } else {
                        DOWN
                    },
                    12.,
                    p.quiet,
                )),
            );
        let scroll = self.scrolls.entry("navigation".into()).or_default();
        let mut nav = div()
            .id("navigation")
            .role(Role::Navigation)
            .aria_label("Workspace navigation")
            .track_scroll(scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                group(if team_mode { "Team" } else { "Overview" })
                    .pt(px(3.))
                    .h(px(40.)),
            )
            .child(link("Pano", &format!("{}/pano", self.team()), PANO))
            .when(pro, |d| d.child(projects()))
            .child(link(
                "Tasks",
                &format!("{}/tasks/active", self.team()),
                TASKS,
            ))
            .when(team_projects, |d| d.child(project_link()))
            .when(!team_mode, |d| {
                d.child(link("Analytics", "/analytics", STATS))
            })
            .child(
                group("Workspaces")
                    .mt(px(if team_mode { 10. } else { 4. }))
                    .mb(px(if team_mode { 6. } else { 4. }))
                    .child(fill())
                    .when(!team_mode, |d| {
                        d.child(
                            button("add", "Add workspace", p, cx, |t, _, _| {
                                t.visit("/workspaces/new".into())
                            })
                            .tooltip(ui::tooltip::title("New workspace"))
                            .child(icon(
                                r#"<path stroke-width="2" d="M12 5v14M5 12h14"/>"#,
                                14.,
                                p.muted,
                            )),
                        )
                    }),
            );
        if team_mode {
            nav = nav.child(self.shared_workspaces(p, cx));
        }
        nav = nav.children(workspaces);
        if !team_mode && self.board.has_archived {
            nav = nav.child(self.archived_workspaces(p, cx));
        }
        nav = nav.when(!team_mode, |d| {
            d.child(group("Advanced").h(px(39.)).pt(px(3.)))
                .child(link("Events", "/events", EVENTS))
                .child(link("Workflows", "/workflows", FLOW))
                .child(link("Machines", "/machines", MACHINE))
        });
        column()
            .w(px(if compact { 280. } else { 256. }))
            .when(compact, |d| {
                d.bg(rgb(if self.dark { 0x09090b } else { 0xffffff }))
                    .shadow(theme::shadow_2xl())
            })
            .h_full()
            .flex_none()
            .p(px(16.))
            .text_color(rgb(p.quiet))
            .child(brand)
            .when(self.has_addon("teams"), |d| d.child(account))
            .when(pro_team, |d| {
                d.child(
                    bar(p)
                        .mt(px(17.))
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(
                            row()
                                .px(px(12.))
                                .h_full()
                                .rounded(px(6.))
                                .bg(rgb(selected))
                                .text_color(rgb(p.accent))
                                .shadow(theme::shadow_sm())
                                .child("Me"),
                        )
                        .child(
                            button("team-pro", "Team", p, cx, team_press)
                                .h_full()
                                .px(px(8.))
                                .flex_1()
                                .aria_expanded(self.popup == Some(Popup::ProTeam))
                                .hint(TEAM_TIP, Side::Right, p)
                                .child("Team")
                                .child(fill())
                                .child(icon(LOCK, 12., p.quiet)),
                        ),
                )
            })
            .child(nav)
            .child(self.sidebar_footer(false, false, p, cx))
    }
    fn sidebar_footer(&self, folded: bool, tips: bool, p: Palette, cx: &Context<Self>) -> Div {
        let muted = if self.dark { p.idle } else { p.muted };
        column().flex_none()
            .mt(px(16.)).gap(px(2.))
            .text_color(rgb(muted))
            .child(
                button("report", "Report an issue", p, cx, move |t,w,cx|t.open_report(p,w,cx))
                .px(px(8.))
                .gap(px(10.))
                .h(px(28.))
                .child(icon(
                    r#"<path stroke-width="1.5" d="M21 12a9 9 0 11-18 0 9 9 0 0118 0zM13.5 12a1.5 1.5 0 11-3 0 1.5 1.5 0 013 0z"/>"#,
                    16.,
                    muted,
                ))
                .when(folded,|d|d.justify_center()).when(tips, |d|d.hint("Report an issue",Side::Right,p)).when(!folded, |d|d.child("Report an issue")),
            )
            .child(
                button("guide", "Guidelines", p, cx, |_, _, cx| {
                    cx.open_url("https://agentrq.com/guidelines/")
                })
                .h(px(28.))
                .px(px(8.))
                .gap(px(10.))
                .child(icon(
                    r#"<path stroke-width="1.5" d="M12 6.042A8.967 8.967 0 006 3.75c-1.052 0-2.062.18-3 .512v14.25A8.987 8.987 0 016 18c2.305 0 4.408.867 6 2.292m0-14.25a8.966 8.966 0 016-2.292c1.052 0 2.062.18 3 .512v14.25A8.987 8.987 0 0018 18a8.967 8.967 0 00-6 2.292m0-14.25v14.25"/>"#,
                    16.,
                    muted,
                ))
                .when(folded,|d|d.justify_center()).when(tips,|d|d.hint("Guidelines",Side::Right,p)).when(!folded,|d|d.child("Guidelines")
                .child(fill())
                .child(
                    text(concat!("v", env!("CARGO_PKG_VERSION")), 10., 14., muted)
                        .font_family(ui::fonts::system_mono()),
                ),
            ))
            .child(
                div().when(!folded,|d|d.mt(px(6.))
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .pt(px(8.)))
                    .child(
                        button("account", "Account menu", p, cx, |t, _, _| {
                            t.popup = Some(Popup::Profile)
                        }).when(self.popup==Some(Popup::Profile),|d|d.bg(rgb(p.line)))
                        .px(px(8.))
                        .gap(px(10.))
                        .h(px(28.))
                        .child(
                            self.account_avatar(16.,p).border_1().border_color(rgb(if self.dark{p.rail}else{p.line}))
                                .bg(rgb(p.stage))
                                .shadow(ui::theme::shadow_sm()),
                        )
                        .when(folded,|d|d.justify_center()).when(!folded,|d|d.child(text(self.account.clone(), 12., 16., p.button))
                        .child(fill())
                        .child(icon(
                            r#"<path d="m8 9 4-4 4 4m-8 6 4 4 4-4"/>"#,
                            14.,
                            muted,
                        ))),
                    ),
            )
    }
}
use ui::icons::WORKSPACE_ICON as VIEWS_ICON;
const LOGO: &str = r#"<path stroke-width="2" d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16zM12 7l-3.5 8M12 7l3.5 8M9.5 12h5"/>"#;
const PANO: &str = r#"<path stroke-width="1.5" transform="rotate(-5 12 12)" d="M5 4h14a1 1 0 0 1 1 1v10l-5 5H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM20 15h-4a1 1 0 0 0-1 1v4"/>"#;
const TASKS: &str = r#"<path stroke-width="1.5" d="M4 5a1 1 0 011-1h3a1 1 0 011 1v14a1 1 0 01-1 1H5a1 1 0 01-1-1V5zM15 5a1 1 0 011-1h3a1 1 0 011 1v9a1 1 0 01-1 1h-3a1 1 0 01-1-1V5z"/>"#;
const STATS: &str = r#"<path stroke-width="1.5" d="M4 20V10m5.33 10V4m5.34 16v-7M20 20V8"/>"#;

#[std::prelude::v1::test]
fn mode_switch_uses_shared_sections_and_remembers_each_destination() {
    let mut app = Desktop::new("/settings".into(), true, false);
    app.visit("/teams/red/issues/SKY-4".into());
    assert_eq!(app.switch_target("blue"), "/teams/blue/projects");
    assert_eq!(app.switch_target(""), "/settings");
    assert_eq!(app.next_team().unwrap().0, "red");
    app.visit("/teams/blue/settings".into());
    assert_eq!(app.switch_target("red"), "/teams/red/issues/SKY-4");
    app.visit("/teams/blue/pano/doc".into());
    assert_eq!(app.switch_target("red"), "/teams/red/pano");
    app.visit("/teams/blue/tasks/completed?member=u1".into());
    assert_eq!(app.switch_target(""), "/tasks/completed");
    app.visit("/teams/blue/tasks/active?workspace=observatory".into());
    assert_eq!(
        app.switch_target("red"),
        "/teams/red/tasks/active?workspace=Observatory"
    );
    app.visit("/teams/blue/projects/a".into());
    assert!(app.team_page_enabled());
    app.connection.addons = vec!["teams".into()];
    assert!(!app.team_page_enabled());
    app.connection.addons = vec!["projects".into()];
    assert!(!app.team_page_enabled());
}

fn note_position(left: f32, top: f32, width: f32, viewport: f32) -> (f32, f32, f32) {
    if left + width + 256. <= viewport {
        (left + width + 8., top, 240.)
    } else {
        (left, top + 32., width)
    }
}
#[test]
fn project_note_position_and_exact_status_routes() {
    assert_eq!(note_position(16., 120., 224., 496.), (248., 120., 240.));
    assert_eq!(note_position(24., 110., 232., 420.), (24., 142., 232.));
    for (_, path, _) in STATUS_LINKS {
        assert!(section(&format!("{path}?page=2"), path));
        assert!(!section(&format!("{path}/w/t"), path));
    }
}
impl Desktop {
    pub(super) fn pro_note(
        &self,
        popup: Popup,
        scope: &FocusHandle,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let team = popup == Popup::ProTeam;
        let (x, y, width) = if team {
            if self.collapsed && !self.menu {
                (64., 113., 240.)
            } else if self.menu {
                (16., 109., 248.)
            } else {
                (8., 109., 240.)
            }
        } else {
            let b = self.pro_row.get();
            let inset = if self.titlebar.mac {
                px(40.)
            } else if self.show_menus(w, cx) {
                titlebar::menu_height()
            } else {
                px(0.)
            };
            note_position(
                ui::scale::units(b.left()),
                ui::scale::units(b.top() - inset),
                ui::scale::units(b.size.width),
                ui::scale::units(w.viewport_size().width),
            )
        };
        let (note, topic) = if team {
            (
                "Teams and Projects are part of AgentRQ Pro: share workspaces, Pano docs and skills with your team, and plan its work in projects and issues.",
                "teams%20and%20projects",
            )
        } else {
            (
                "Projects is part of AgentRQ Pro: plan your team's work in projects and issues.",
                "projects",
            )
        };
        column().absolute().inset_0().pl(px(x)).pt(px(y)).child(
      column().id("pro-note").role(Role::Dialog).aria_label(popup.title()).track_focus(scope).occlude()
        .w(px(width)).rounded(px(12.)).p(px(4.)).bg(rgb(p.stage)).border_1().border_color(rgb(if self.dark{0x343438}else{0xeaecf0}))
        .shadow(vec![gpui::BoxShadow::new(px(0.),px(12.),rgba(if self.dark{0x00000099}else{0x0000002e}).into()).blur_radius(px(16.)).spread_radius(px(-8.))])
        .on_mouse_down_out(cx.listener(move |t,e:&gpui::MouseDownEvent,_,cx|{
            if !team && t.pro_row.get().contains(&e.position){return;}
            t.popup=None;cx.notify();
        }))
        .child(text(note,12.,20.,if self.dark{0xd4d4d8}else{0x4a5565}).whitespace_normal().px(px(8.)).pt(px(6.)).pb(px(8.)))
        .child(button("pro-mail","Ask about AgentRQ Pro",p,cx,move|t,_,cx|{
            t.popup=None;
            cx.open_url(&format!("mailto:license@agentrq.com?subject=AgentRQ%20Pro%3A%20{topic}&body=Hi%20AgentRQ%20team%2C%0A%0AWe%20would%20like%20to%20use%20{topic}%20on%20our%20server.%20Please%20tell%20us%20about%20AgentRQ%20Pro.%0A%0AThanks!"))
        }).px(px(8.)).py(px(6.)).gap(px(8.)).font_weight(FontWeight::MEDIUM).text_color(rgb(p.ink)).child(icon(r#"<path stroke-width="2" d="M3 8l7.89 5.26a2 2 0 002.22 0L21 8M5 19h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z"/>"#,14.,p.ink)).child("Ask about AgentRQ Pro"))
    )
    }
}

#[derive(Default)]
pub(super) struct Archive {
    pub(super) open: bool,
    pub(super) read: Option<u64>,
    pub(super) restoring: Option<(u64, String)>,
    pub(super) rows: Option<Result<Vec<(String, String)>, ()>>,
}
impl Archive {
    pub(super) fn close(&mut self) {
        self.open = false;
        self.read = None;
        self.rows = None;
    }
}

impl Desktop {
    pub(super) fn load_archive(&mut self) {
        self.archive.open = true;
        if self.demo {
            self.archive.rows = Some(Ok(Vec::new()));
            return;
        }
        self.request += 1;
        self.archive.read = Some(self.request);
        self.dispatch(Command::Workspace(
            self.request,
            String::new(),
            workspace_menu::Request::Archived,
        ));
    }

    fn restore_workspace(&mut self, id: &str) {
        if self.archive.restoring.is_some() {
            return;
        }
        self.request += 1;
        self.archive.restoring = Some((self.request, id.to_owned()));
        self.dispatch(Command::Workspace(
            self.request,
            id.to_owned(),
            workspace_menu::Request::Restore,
        ));
    }

    fn archived_workspaces(&self, p: Palette, cx: &Context<Self>) -> Div {
        let open = self.archive.open;
        let arrow = if open {
            DOWN
        } else {
            r#"<path stroke-width="2.5" d="M9 5l7 7-7 7"/>"#
        };
        let mut body = column().flex_none().child(
            button(
                "archived-toggle",
                "Archived",
                p.on(theme::Interaction::Navigation),
                cx,
                |t, _, _| {
                    if t.archive.open {
                        t.archive.close();
                    } else {
                        t.load_archive();
                    }
                },
            )
            .aria_expanded(open)
            .gap(px(8.))
            .h(px(28.))
            .px(px(6.))
            .child(
                row()
                    .w(px(20.))
                    .justify_center()
                    .child(icon(arrow, 12., p.quiet)),
            )
            .child(text("Archived", 12., 16., p.quiet)),
        );
        if !open {
            return body;
        }
        let message = match &self.archive.rows {
            None => "Loading…",
            Some(Err(())) => "Could not load them.",
            Some(Ok(rows)) if rows.is_empty() => "None.",
            Some(Ok(rows)) => {
                for (id, name) in rows {
                    let path = format!("/workspaces/{id}");
                    let selected = section(&self.path, &path);
                    let key = id.clone();
                    let busy = self.archive.restoring.is_some();
                    body=body.child(row().group("archive-row").h(px(28.)).gap(px(4.)).pr(px(4.))
                        .child(button(format!("archive-{id}"),name.clone(),p,cx,move|t,_,_|t.visit(path.clone()))
                            .flex_1().min_w_0().gap(px(8.)).pl(px(6.)).h_full().aria_selected(selected)
                            .when(selected,|d|d.bg(rgb(p.selected_fill())))
                            .child(row().size(px(20.)).justify_center().rounded_full().border_1().border_color(rgb(p.line)).bg(rgb(p.stage)).child(icon(ui::icons::WORKSPACE_ICON,12.,p.muted)))
                            .child(text(sidebar_name(name),12.,16.,p.quiet).truncate()))
                        .child(button(format!("restore-{id}"),format!("Restore {name}"),p,cx,move|t,_,_|t.restore_workspace(&key))
                            .size(px(20.)).justify_center().tooltip(ui::tooltip::title("Restore"))
                            .when(!self.menu,|d|d.opacity(0.).group_hover("archive-row",|d|d.opacity(1.))).focus_visible(|d|d.opacity(1.))
                            .when(busy,|d|d.opacity(0.5).cursor_default())
                            .child(icon(r#"<path stroke-width="2" d="M3 10h10a5 5 0 015 5v2M3 10l5-5M3 10l5 5"/>"#,14.,p.muted))));
                }
                return body;
            }
        };
        body.child(text(message, 11., 16., p.muted).pl(px(34.)).py(px(4.)))
    }
}

#[test]
fn archive_ignores_late_lists_and_keeps_failed_restores_retryable() {
    use workspace_menu::Reply;
    let mut d = Desktop::new("/tasks".into(), false, false);
    d.load_archive();
    let first = d.request;
    d.archive.close();
    d.workspace_reply(first, Ok(Reply::Archived(vec![])));
    assert!(d.archive.rows.is_none());
    d.load_archive();
    d.workspace_reply(
        d.request,
        Ok(Reply::Archived(vec![("w".into(), "Sky".into())])),
    );
    d.restore_workspace("w");
    let serial = d.request;
    d.restore_workspace("w");
    assert_eq!(d.request, serial);
    d.workspace_reply(serial, Err(client::api::Error::Timeout));
    assert!(d.toast.is_some());
    assert!(d.archive.restoring.is_none());
    assert_eq!(d.archive.rows.as_ref().unwrap().as_ref().unwrap().len(), 1);
    d.restore_workspace("w");
    d.workspace_reply(d.request, Ok(Reply::Restored));
    assert_eq!(d.toast.as_deref(), Some("Restored Sky"));
    assert!(
        d.archive
            .rows
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .is_empty()
    );
    assert!(d.archive.read.is_some());
}
