// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Rank workspace matches and keep fork destinations together.
use super::*;

fn hits(spaces: &[Space], query: &str) -> Vec<(usize, bool, bool)> {
    let q = query.trim().to_lowercase();
    let mut ranked = Vec::new();
    let mut by_id = HashMap::with_capacity(spaces.len());
    for (i, space) in spaces.iter().enumerate() {
        by_id.insert(space.id.as_str(), i);
        let name = if q.is_empty() {
            String::new()
        } else {
            space.name.to_lowercase()
        };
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
                board
                    .space(&w.parent)
                    .map_or_else(|| w.name.clone(), |parent| short_name(w, parent))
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

pub(in crate::shell) fn populate(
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
