// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Minimap, task panel and browser interaction tests.
use super::*;

#[test]
#[ignore = "manual timing with Linux platform fonts and headless GPUI"]
fn minimap_scroll_3000() {
    use std::time::Instant;
    let mut cx = ui::headless::context();
    let key = Key::from_path(ROUTE).unwrap();
    let mut desktop = Desktop::new(ROUTE.into(), true, false);
    let mut t = Thread::default();
    for i in 0..3000 {
        t.append(crate::records::message(client::routes::Message {
            id: Some(i.to_string()),
            sender: Some(if i % 2 == 0 { "human" } else { "agent" }.into()),
            text: Some(if i % 2 == 0 {
                format!("Check **sample {i}** and report its clock offset.")
            } else {
                format!(
                    "The offset for {i} is under one second.\n\n```rust\nlet sample = {i};\n```"
                )
            }),
            ..Default::default()
        }));
    }
    t.chat.fold(&t.messages);
    assert_eq!(t.chat.map.rows.len(), 1500);
    desktop.threads.insert(key.clone(), t);
    let window = cx
        .open_window(size(px(1320.), px(800.)), |_, cx| cx.new(|_| desktop))
        .unwrap();
    cx.run_until_parked();
    let mut timings = Vec::new();
    let mut changes = 0;
    cx.update_window(window.into(), |view, w, cx| {
        let app = view.downcast::<Desktop>().ok().unwrap();
        for _ in 0..3 {
            w.draw(cx).clear(cx);
        }
        let mut previous = 1499;
        for frame in 0..240 {
            let now = Instant::now();
            app.update(cx, |d, cx| {
                let t = d.threads.get_mut(&key).unwrap();
                if frame % 60 == 0 {
                    t.chat.map.jump(&t.list, 1 + frame * 12, true);
                } else {
                    t.list.scroll_by(px(48.));
                }
                cx.notify()
            });
            w.draw(cx).clear(cx);
            timings.push(now.elapsed());
            let t = &app.read(cx).threads[&key];
            let pos = t.chat.map.position(&t.list);
            assert!(pos.shown);
            assert_eq!(t.chat.map.focus.len(), 13);
            changes += usize::from(pos.active != previous);
            previous = pos.active;
        }
    })
    .unwrap();
    assert!(changes > 20);
    timings.sort();
    println!(
        "3000 messages, 240 scroll-to-draw samples, {changes} active changes, median {:?}, p95 {:?}, max {:?}",
        timings[119], timings[227], timings[239]
    );
}

#[gpui::test]
fn minimap_jumps_and_resumes_on_a_narrow_thread(cx: &mut TestAppContext) {
    let key = Key::from_path(ROUTE).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(ROUTE.into(), true, false));
    cx.simulate_resize(size(px(420.), px(820.)));
    let dot = cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        for _ in 0..3 {
            w.draw(cx).clear(cx);
        }
        let t = &app.read(cx).threads[&key];
        let area = t.list.viewport_bounds();
        assert_eq!(t.chat.map.focus.len(), 6);
        assert_eq!(t.chat.map.position(&t.list).active, 5);
        assert_eq!(area.right(), px(396.));
        gpui::point(area.right() + px(8.), area.center().y - px(50.))
    });
    cx.simulate_mouse_move(dot, None, Default::default());
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert_eq!(app.read(cx).threads[&key].chat.map.hovered, Some(1));
    });
    cx.simulate_click(dot, Default::default());
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let t = &app.read(cx).threads[&key];
        assert!(t.chat.map.paused && !t.list.is_following_tail());
        assert!(t.chat.map.position(&t.list).active < 5);
    });
    cx.simulate_click(gpui::point(dot.x, dot.y - px(25.)), Default::default());
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let t = &app.read(cx).threads[&key];
        assert!(!t.chat.map.paused && t.list.is_following_tail());
    });
}

#[gpui::test]
fn panel_task_padding_follows_the_card_inside_a_desktop_window(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new("/tasks/active/w0/t0".into(), true, false);
        d.titlebar.mac = true;
        d.panel = true;
        d
    });
    cx.simulate_resize(size(px(1056.), px(720.)));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let card = cx.debug_bounds("content-card").unwrap();
    let title = cx.debug_bounds("task-title").unwrap();
    let composer = cx.debug_bounds("task-composer").unwrap();
    assert_eq!(title.left(), card.left() + px(33.));
    assert!((title.center().y - px(67.)).abs() <= px(1.));
    assert_eq!(composer.left(), card.left() + px(5.));
    assert_eq!(composer.right(), card.right() - px(5.));
    assert_eq!((composer.top(), composer.bottom()), (px(595.), px(679.)));
}

#[gpui::test]
fn panel_emoji_menu_tracks_its_trigger(cx: &mut TestAppContext) {
    let (app, cx) =
        cx.add_window_view(|_, _| Desktop::new("/tasks/active/w0/t0".into(), true, false));
    cx.simulate_resize(size(px(1280.), px(860.)));
    for (label, gap, width) in [("Emoji", 8., 278.), ("React", 4., 248.)] {
        click_task_button(cx, label);
        let button = cx.debug_bounds(label).unwrap();
        let menu = cx.debug_bounds("emoji-menu").unwrap();
        assert_eq!(menu.left(), button.left());
        assert_eq!(menu.bottom(), button.top() - px(gap));
        assert_eq!(menu.size.width, px(width));
        assert_eq!(cx.debug_bounds("All emoji").is_some(), label == "Emoji");
        cx.simulate_keystrokes("escape");
        cx.update(|_, cx| assert!(app.read(cx).popup.is_none()));
    }
}

#[gpui::test]
fn panel_slash_does_not_steal_global_find(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    cx.simulate_keystrokes("/");
    cx.update(|_, cx| assert!(app.read(cx).popup.is_none()));
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-k"
    } else {
        "ctrl-k"
    });
    cx.update(|_, cx| assert!(app.read(cx).commands.is_some()));
}

#[gpui::test]
fn panel_tracks_card_edges(cx: &mut TestAppContext) {
    let (events, _inbox) = system::channel();
    cx.update(|cx| cx.set_global(events));
    for dark in [false, true] {
        for (path, mac, width, attachment, top, bottom) in [
            (ROUTE, true, 1280., false, 40., 704.),
            ("/tasks/active", true, 1280., false, 40., 704.),
            (ROUTE, false, 1280., true, 40., 704.),
            (ROUTE, false, 420., true, 24., 679.),
            (ROUTE, true, 420., true, 40., 679.),
            (ROUTE, true, 1280., true, 40., 704.),
            ("/pano/chat/w3/t3", true, 1680., false, 40., 704.),
            ("/pano/chat/w3/t3", false, 1680., false, 40., 704.),
            (ROUTE, false, 900., false, 24., 679.),
            (ROUTE, false, 420., false, 24., 679.),
            (ROUTE, true, 420., false, 40., 679.),
        ] {
            let (app, view) = cx.add_window_view(|_, _| {
                let mut desktop = Desktop::new(path.into(), true, dark);
                desktop.titlebar.mac = mac;
                desktop.panel = true;
                if attachment {
                    desktop.present_file(crate::attachment::open(
                        "note.txt".into(),
                        "text/plain",
                        b"Preview".to_vec(),
                    ));
                    assert!(desktop.preview.is_some());
                }
                desktop
            });
            view.simulate_resize(size(px(width), px(720.)));
            let edges = |b: gpui::Bounds<gpui::Pixels>| (b.top(), b.bottom());
            view.update(|w, cx| {
                cx.set_reduce_motion(true);
                w.draw(cx).clear(cx);
                w.draw(cx).clear(cx);
            });
            let content = edges(view.debug_bounds("content-card").unwrap());
            assert_eq!(content, (px(top), px(bottom)), "{path} at {width}");
            if path.starts_with("/pano") {
                let chat = view.debug_bounds("pano-chat-card").unwrap();
                let board = view.debug_bounds("content-card").unwrap();
                let browser = view.debug_bounds("guest-card").unwrap();
                assert_eq!(edges(chat), content);
                let composer = view.debug_bounds("task-composer").unwrap();
                assert_eq!(composer.bottom(), chat.bottom() - px(25.));
                assert_eq!(composer.left(), chat.left() + px(21.));
                assert_eq!(chat.size.width, px(464.));
                assert_eq!(board.size.width, px(464.));
                assert_eq!(board.left(), chat.right() + px(16.));
                assert_eq!(browser.left(), board.right() + px(16.));
                assert_eq!(
                    view.debug_bounds("chat-grip").unwrap().center().y,
                    view.debug_bounds("panel-grip").unwrap().center().y
                );
            }
            for full in [false, true, false] {
                view.update(|w, cx| {
                    let panel = app.read(cx).guest.clone().unwrap();
                    panel.update(cx, |panel, cx| {
                        panel.full = full;
                        cx.notify();
                    });
                    w.draw(cx).clear(cx);
                });
                let browser = view.debug_bounds("guest-card").unwrap();
                let divider = view.debug_bounds("panel-divider");
                assert_eq!(browser.right(), px(width - 16.));
                assert_eq!(browser.size.height, px(bottom - top));
                assert_eq!(divider.is_none(), full);
                assert_eq!(view.debug_bounds("content-card").is_none(), full);
                if full {
                    assert_eq!(browser.left(), px(if width < 1024. { 0. } else { 256. }));
                } else {
                    let page = view.debug_bounds("content-card").unwrap();
                    assert_eq!(edges(page), edges(browser));
                    let divider = divider.unwrap();
                    assert_eq!(divider.left(), page.right());
                    assert_eq!(divider.right(), browser.left());
                    assert_eq!(divider.size.width, px(16.));
                    assert_eq!(
                        view.debug_bounds("panel-grip").unwrap().center(),
                        divider.center()
                    );
                }
                assert_eq!(
                    edges(browser),
                    content,
                    "{path} at {width}, full={full}, dark={dark}, attachment={attachment}"
                );
            }
            if attachment {
                // HTML replaces both columns with a single full-window document.
                view.update(|w, cx| {
                    app.update(cx, |desktop, cx| {
                        desktop.present_file(crate::attachment::open(
                            "note.html".into(),
                            "text/html",
                            b"Preview".to_vec(),
                        ));
                        cx.notify();
                    });
                    w.draw(cx).clear(cx);
                });
                let file = view.debug_bounds("guest-card").unwrap();
                assert_eq!((file.left(), file.right()), (px(0.), px(width)));
                assert!(view.debug_bounds("panel-divider").is_none());
                assert!(view.debug_bounds("content-card").is_none());
                assert_eq!(
                    edges(view.debug_bounds("guest-card").unwrap()),
                    (px(if mac { 40. } else { 24. }), px(720.))
                );
            }
        }
    }
}

#[gpui::test]
fn pages_start_at_one_height_below_the_title_bar(cx: &mut TestAppContext) {
    const SIDES: [&str; 2] = ["sidebar", "guest-card"];
    for (width, collapsed, zoom) in [
        (1280., false, 0),
        (1280., true, 0),
        (1280., false, 2),
        (900., true, 0),
        (420., true, 0),
    ] {
        for panel in [false, true] {
            let (app, view) = cx.add_window_view(|_, _| {
                let mut d = Desktop::new(ROUTE.into(), true, false);
                d.titlebar.mac = true;
                d.panel = panel;
                for _ in 0..zoom {
                    d.system_action(system::ActionId::ZoomIn);
                }
                d
            });
            view.simulate_resize(size(px(width), px(720.)));
            let mut first = None;
            for path in [
                ROUTE,
                "/tasks/active",
                "/workspaces/w0",
                "/analytics",
                "/pano",
                "/machines",
            ] {
                view.update(|w, cx| {
                    cx.set_reduce_motion(true);
                    app.update(cx, |d, cx| {
                        d.visit(path.into());
                        d.collapsed = collapsed;
                        d.sidebar_initialized = true;
                        cx.notify();
                    });
                    w.draw(cx).clear(cx);
                    w.draw(cx).clear(cx);
                    let d = app.read(cx);
                    if zoom == 0 {
                        assert_eq!(d.content_top(w, cx), gpui::px(40.));
                    }
                    assert_eq!(d.guest.is_some(), panel, "{path}");
                });
                let card = view.debug_bounds("content-card").unwrap();
                let bar = view.update(|w, cx| app.read(cx).content_top(w, cx));
                assert_eq!(card.top(), bar, "{path} at {width}");
                let tops = SIDES.map(|name| view.debug_bounds(name).map(|b| b.top()));
                assert_eq!(
                    tops[0].is_some(),
                    width >= 1024. || (width >= 768. && !panel)
                );
                assert_eq!(tops[1].is_some(), panel);
                for top in tops.into_iter().flatten() {
                    assert_eq!(top, card.top(), "{path} at {width}");
                }
                if width < 768. {
                    // The drawer hides the card, and starts at the same height.
                    view.update(|w, cx| {
                        app.update(cx, |d, cx| {
                            d.menu = true;
                            cx.notify();
                        });
                        w.draw(cx).clear(cx);
                    });
                }
                let logo = view.debug_bounds("sidebar-brand").map(|b| b.center().y);
                assert_eq!(logo.is_some(), width < 768. || tops[0].is_some());
                let now = (card.top(), tops, logo);
                assert_eq!(*first.get_or_insert(now), now, "{path} at {width}");
                view.update(|_, cx| app.update(cx, |d, _| d.menu = false));
            }
        }
    }
}

#[gpui::test]
fn sidebar_arrow_is_level_with_page_titles(cx: &mut TestAppContext) {
    let (events, _inbox) = system::channel();
    cx.update(|cx| cx.set_global(events));
    const WORKSPACE: &[&str] = &[
        "workspace-name",
        "page-dot",
        "page-tabs",
        "New task",
        "Analytics",
    ];
    const LIST: &[&str] = &["page-heading", "task-tools", "New task"];
    const TASK: &[&str] = &["task-title", "Back", "Change Task Status"];
    const SECTION: &[&str] = &[
        "page-heading",
        "workspace-section",
        "New task",
        "Analytics",
        "page-dot",
        "Back to workspace",
    ];
    let mut failures = Vec::new();
    for (path, parts) in [
        ("/workspaces/w1", WORKSPACE),
        (
            "/workspaces/w2",
            &[
                "workspace-name",
                "page-dot",
                "page-tabs",
                "Parent",
                "New task",
                "Analytics",
            ],
        ),
        ("/workspaces/w0", WORKSPACE),
        ("/workspaces/w1?filter=pending", WORKSPACE),
        ("/workspaces/w1?filter=notstarted", WORKSPACE),
        ("/workspaces/w1?filter=ongoing", WORKSPACE),
        (
            "/teams/sky/tasks/active?workspace=Observatory",
            &["page-heading", "task-tools"],
        ),
        ("/workspaces/w1?filter=scheduled", WORKSPACE),
        ("/workspaces/w1?filter=completed", WORKSPACE),
        ("/tasks/active", LIST),
        ("/tasks/ongoing", LIST),
        ("/tasks/notstarted", LIST),
        ("/tasks/blocked", LIST),
        ("/tasks/pending", LIST),
        ("/tasks/scheduled", LIST),
        ("/tasks/completed", LIST),
        ("/tasks/rejected", LIST),
        ("/tasks/paused", &["page-heading"]),
        ("/workspaces/w1/tasks/t1", TASK),
        ("/tasks/active/w1/t1", TASK),
        ("/workspaces/w2/tasks/t2", TASK),
        (
            "/workspaces/w1/tasks/t1/instances",
            &["page-heading", "Back to tasks"],
        ),
        ("/kanban", &["page-heading", "page-tabs", "New task"]),
        (
            "/workspaces/w1/board",
            &[
                "page-heading",
                "page-dot",
                "page-tabs",
                "New task",
                "Analytics",
            ],
        ),
        ("/pano", &["page-heading"]),
        ("/pano/new", &["page-heading"]),
        ("/pano/d0", &["page-heading", "Edit"]),
        ("/pano/d0?edit=1", &["page-heading"]),
        ("/analytics", &["page-heading"]),
        ("/workspaces/w1/analytics", SECTION),
        ("/events", &["page-heading", "ops-create"]),
        (
            "/events/e0",
            &["page-heading", "ops-tabs", "edit-guidelines"],
        ),
        ("/events/hooks", &["page-heading", "ops-create"]),
        ("/events/hooks/new", &["page-heading", "hook-back"]),
        (
            "/events/hooks/r0",
            &["page-heading", "ops-tabs", "hook-back", "hook-switch"],
        ),
        ("/workflows", &["page-heading", "ops-create"]),
        ("/workflows/wf1", &["page-heading", "ops-tabs"]),
        ("/machines", &["page-heading", "ops-create"]),
        ("/machines/m0", &["page-heading", "machine-back"]),
        ("/sessions/s0", &["page-heading"]),
        ("/teams/sky/projects", &["page-heading", "create-project"]),
        (
            "/teams/sky/projects/p0",
            &["page-heading", "project-tabs", "projects-back"],
        ),
        ("/teams/sky/issues/i0", &["page-heading", "issue-back"]),
        ("/teams/sky/settings", &["page-heading"]),
        ("/teams/sky/team-workspaces/w1/settings", &["page-heading"]),
        ("/teams/sky/pano", &["page-heading"]),
        ("/teams/sky/pano/d0", &["page-heading"]),
        ("/teams/sky/tasks/active", &["page-heading", "task-tools"]),
        ("/teams/sky/tasks/active/w3/t3", TASK),
        (
            "/teams/sky/workspaces/w1",
            &["workspace-name", "page-dot", "page-tabs", "Parent"],
        ),
        ("/teams/sky/kanban", &["page-heading", "page-tabs"]),
        ("/teams/sky/skills", &["page-heading", "Analytics"]),
        ("/teams/sky/analytics", &["page-heading", "Analytics"]),
        ("/team/new", &["page-heading"]),
        ("/invitations", &["page-heading"]),
        ("/billing", &["page-heading"]),
        ("/settings", &["page-heading"]),
        ("/workspaces/w1/settings", SECTION),
        ("/workspaces/new", &["page-heading", "form-close"]),
        ("/workspaces/w1/tasks/new", &["page-heading", "form-close"]),
        (
            "/workspaces/w1/tasks/t1/edit",
            &["page-heading", "form-close"],
        ),
    ] {
        for (mac, width, collapsed, panel, scale, zoom) in [
            (true, 1280., false, false, 2., 0),
            (false, 1280., false, false, 1., 0),
            (true, 900., false, false, 2., 0),
            (false, 768., false, false, 1., 0),
            (true, 1280., true, false, 2., 0),
            (true, 1280., false, true, 2., 0),
            (true, 1600., false, false, 2., 2),
        ] {
            if width == 768.
                && !matches!(
                    path,
                    "/teams/sky/projects"
                        | "/teams/sky/projects/p0"
                        | "/teams/sky/issues/i0"
                        | "/teams/sky/analytics"
                        | "/teams/sky/pano"
                        | "/teams/sky/pano/d0"
                        | "/events/e0"
                        | "/workflows/wf1"
                )
            {
                continue;
            }
            let (_, view) = cx.add_window_view(|_, _| {
                let mut d = Desktop::new(path.into(), true, false);
                d.titlebar.mac = mac;
                d.panel = panel;
                d.collapsed = collapsed;
                d.sidebar_initialized = true;
                for _ in 0..zoom {
                    d.zoom.apply(system::ActionId::ZoomIn);
                }
                d
            });
            let window = view.update(|w, _| w.window_handle());
            view.simulate_window_scale_factor_change(window, scale);
            view.simulate_resize(size(gpui::px(width), gpui::px(720.)));
            view.update(|w, cx| {
                cx.set_reduce_motion(true);
                w.draw(cx).clear(cx);
                w.draw(cx).clear(cx);
            });
            if path == "/events/e0" && mac && width == 1280. && !panel && !collapsed {
                click_task_button(view, "edit-guidelines");
                assert!(view.debug_bounds("operation-modal").is_some());
            }
            let mut centre = |name| view.debug_bounds(name).map(|b| f32::from(b.center().y));
            let arrow = if collapsed {
                "sidebar-brand"
            } else {
                "collapse-sidebar"
            };
            let reference = centre(arrow).unwrap();
            if mac && zoom == 0 {
                assert!((reference - 67.5).abs() <= 0.5);
            }
            for name in parts.iter().copied().chain(["sidebar-brand"]) {
                let y = centre(name);
                // At the compact breakpoints the filters and tabs have
                // their own row below the title.
                let stacked = (width <= 900.
                    && (matches!(name, "ops-tabs" | "hook-switch")
                        || name == "task-tools" && path.starts_with("/teams/")))
                    || name == "project-tabs" && (width <= 900. || panel);
                if y.is_none_or(|y| {
                    if stacked {
                        y <= reference
                    } else {
                        (y - reference).abs() > 0.5
                    }
                }) {
                    failures.push(format!("{path} {name} {y:?} expected {reference} mac={mac} width={width} panel={panel} folded={collapsed} zoom={zoom}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[gpui::test]
fn event_and_workflow_tabs_follow_the_window_breakpoint(cx: &mut TestAppContext) {
    for path in ["/events/e0", "/workflows/wf1"] {
        for collapsed in [true, false] {
            let (_, win) = cx.add_window_view(|_, _| {
                let mut d = Desktop::new(path.into(), true, false);
                d.sidebar_initialized = true;
                d.collapsed = collapsed;
                d
            });
            for width in [1023., 1024.] {
                win.simulate_resize(size(px(width), px(720.)));
                win.update(|w, cx| {
                    cx.set_reduce_motion(true);
                    w.draw(cx).clear(cx);
                    w.draw(cx).clear(cx);
                });
                let title = win.debug_bounds("page-heading").unwrap();
                let tabs = win.debug_bounds("ops-tabs").unwrap();
                assert_eq!(
                    tabs.top() >= title.bottom(),
                    width < 1024.,
                    "{path} {width} {collapsed}"
                );
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn issue_header_leaves_room_for_the_identifier_and_title(cx: &mut TestAppContext) {
    let (_, win) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new("/teams/sky/issues/i0".into(), true, false);
        d.sidebar_initialized = true;
        d
    });
    for width in [768., 1100., 1400., 900.] {
        win.simulate_resize(size(px(width), px(720.)));
        win.update(|w, cx| {
            cx.set_reduce_motion(true);
            w.draw(cx).clear(cx);
            w.draw(cx).clear(cx);
        });
        let id = win.debug_bounds("issue-identifier").unwrap();
        let title = win.debug_bounds("page-heading").unwrap();
        let action = win
            .debug_bounds(if width >= 1400. {
                "Work on it in my workspace"
            } else {
                "Work on it"
            })
            .unwrap();
        assert!(
            id.right() < title.left() && title.size.width > px(60.),
            "{width} {id:?} {title:?}"
        );
        assert!((id.center().y - title.center().y).abs() <= px(1.));
        if width < 1024. {
            assert!(title.bottom() < action.top());
        } else {
            assert!((title.center().y - action.center().y).abs() <= px(1.));
        }
    }
}

#[gpui::test]
fn team_menu_opens_right_below_its_switch(cx: &mut TestAppContext) {
    let (events, _inbox) = system::channel();
    cx.update(|cx| cx.set_global(events));
    for mac in [true, false] {
        for width in [1280., 420.] {
            let (app, view) = cx.add_window_view(|_, _| {
                let mut d = Desktop::new("/tasks/active".into(), true, false);
                d.titlebar.mac = mac;
                d
            });
            view.simulate_resize(size(px(width), px(720.)));
            view.update(|w, cx| {
                cx.set_reduce_motion(true);
                w.draw(cx).clear(cx);
                app.update(cx, |d, cx| {
                    d.menu = width < 768.;
                    d.popup = Some(Popup::More);
                    cx.notify();
                });
                w.draw(cx).clear(cx);
            });
            let switch = view.debug_bounds("team-switch").unwrap();
            let menu = view.debug_bounds("team-menu").unwrap();
            assert_eq!(menu.top(), switch.bottom() + px(4.), "mac={mac} at {width}");
        }
    }
}

#[gpui::test]
fn panel_edges_follow_window_resize(cx: &mut TestAppContext) {
    let (events, _inbox) = system::channel();
    cx.update(|cx| cx.set_global(events));
    for dark in [false, true] {
        for mac in [false, true] {
            let (_, view) = cx.add_window_view(|_, _| {
                let mut desktop = Desktop::new(ROUTE.into(), true, dark);
                desktop.titlebar.mac = mac;
                desktop.panel = true;
                desktop
            });
            for (width, height) in [
                (1280., 860.),
                (1024., 720.),
                (1023., 720.),
                (420., 680.),
                (1280., 860.),
            ] {
                view.simulate_resize(size(px(width), px(height)));
                view.update(|w, cx| {
                    cx.set_reduce_motion(true);
                    w.draw(cx).clear(cx);
                    w.draw(cx).clear(cx);
                });
                let page = view.debug_bounds("content-card").unwrap();
                let panel = view.debug_bounds("guest-card").unwrap();
                let compact = width < 1024.;
                let top = if mac {
                    40.
                } else if compact {
                    24.
                } else {
                    40.
                };
                let bottom = height - if compact { 41. } else { 16. };
                for card in [page, panel] {
                    assert_eq!(
                        (card.top(), card.bottom()),
                        (px(top), px(bottom)),
                        "width={width} mac={mac} dark={dark}"
                    );
                }
                assert_eq!(panel.right(), px(width - 16.));
                assert_eq!(panel.left() - page.right(), px(16.));
            }
        }
    }
}

#[gpui::test]
fn return_opens_the_address_typed_in_the_panel(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new(ROUTE.into(), true, false);
        d.panel = true;
        d
    });
    cx.simulate_resize(size(px(1280.), px(720.)));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let field = cx.debug_bounds("panel-address").unwrap();
    cx.simulate_click(field.center(), Default::default());
    cx.simulate_input("localhost:3922/a");
    cx.simulate_keystrokes("enter");
    app.read_with(cx, |app, cx| {
        let panel = app.guest.as_ref().unwrap().read(cx);
        assert_eq!(panel.page(), "http://localhost:3922/a");
    });
}

#[gpui::test]
fn panel_divider_tracks_the_grab_point_and_preserves_the_address_field(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new(ROUTE.into(), true, false);
        d.titlebar.mac = true;
        d.panel = true;
        d
    });
    cx.simulate_resize(size(px(1280.), px(720.)));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
    });
    let divider = cx.debug_bounds("panel-divider").unwrap();
    let grip = cx.debug_bounds("panel-grip").unwrap();
    assert_eq!(divider.size, size(px(16.), px(648.)));
    assert_eq!(divider.top(), px(56.));
    assert_eq!(grip.size, size(px(4.), px(40.)));
    assert_eq!(grip.center(), divider.center());
    assert_eq!(
        divider.left(),
        cx.debug_bounds("content-card").unwrap().right()
    );
    let start = grip.center();
    cx.simulate_mouse_down(start, gpui::MouseButton::Left, Default::default());
    cx.update(|w, cx| w.draw(cx).clear(cx));
    for (dx, width, field_width) in [(64., 480., 222.), (260., 320., 62.)] {
        let pos = start + gpui::point(px(dx), px(0.));
        cx.simulate_mouse_move(pos, gpui::MouseButton::Left, Default::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let card = cx.debug_bounds("guest-card").unwrap();
        let field = cx.debug_bounds("panel-address").unwrap();
        assert_eq!(card.right(), px(1264.));
        assert_eq!(card.size.width, px(width - 16.));
        assert_eq!(field.left(), card.left() + px(105.));
        assert_eq!(field.top(), card.top() + px(7.));
        assert_eq!(field.size, size(px(field_width), px(28.)));
    }
    cx.simulate_mouse_up(
        start + gpui::point(px(260.), px(0.)),
        gpui::MouseButton::Left,
        Default::default(),
    );
    let position = cx.debug_bounds("panel-grip").unwrap().center();
    cx.simulate_event(gpui::MouseDownEvent {
        position,
        button: gpui::MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    cx.simulate_mouse_up(position, gpui::MouseButton::Left, Default::default());
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert_eq!(cx.debug_bounds("panel-grip").unwrap().center(), start);
    cx.simulate_resize(size(px(720.), px(720.)));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let compact = cx.debug_bounds("panel-divider").unwrap();
    assert_eq!(
        compact.left(),
        cx.debug_bounds("content-card").unwrap().right()
    );
    assert_eq!(
        compact.right(),
        cx.debug_bounds("guest-card").unwrap().left()
    );
}

#[gpui::test]
fn floating_menu_stays_clear_of_the_native_panel(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut desktop = Desktop::new(ROUTE.into(), true, false);
        desktop.panel = true;
        desktop
    });
    for (width, full, center) in [
        (1000., false, 240.),
        (420., false, 50.),
        (390., false, 195.),
        (1000., true, 500.),
    ] {
        cx.simulate_resize(size(px(width), px(670.)));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let guest = app.read(cx).guest.clone().unwrap();
            guest.update(cx, |p, cx| {
                p.full = full;
                cx.notify()
            });
            w.draw(cx).clear(cx);
        });
        let menu = cx.debug_bounds("floating-menu").unwrap();
        let panel = cx.debug_bounds("guest-panel").unwrap();
        assert!(menu.top() >= panel.bottom(), "{menu:?} overlaps {panel:?}");
        assert!((menu.center().x - px(center)).abs() <= px(1.));
        cx.simulate_click(menu.center(), Default::default());
        cx.update(|_, cx| {
            app.update(cx, |d, cx| {
                assert!(d.menu);
                d.menu = false;
                cx.notify();
            })
        });
    }
}

#[gpui::test]
fn preview_has_final_bounds_on_first_draw_and_disappears_on_close(cx: &mut TestAppContext) {
    let (events, _inbox) = system::channel();
    cx.update(|cx| cx.set_global(events));
    let (app, view) = cx.add_window_view(|_, _| Desktop::new(ROUTE.into(), true, false));
    view.simulate_resize(size(px(1280.), px(720.)));
    view.update(|w, cx| {
        cx.set_reduce_motion(false);
        w.draw(cx).clear(cx);
    });
    // Inspect the painted frame itself. A transparent animation wrapper can
    // leave the layout bounds unchanged while hiding the footer entirely.
    let footer = |w: &gpui::Window| {
        w.painted_quads().iter().any(|q| {
            q.background.as_solid() == Some(gpui::rgb(0x18181b).into())
                && q.bounds.size.width.0 == 1280. * w.scale_factor()
                && q.bounds.bottom().0 == 720. * w.scale_factor()
        })
    };
    for name in [
        "image.png",
        "note.md",
        "page.html",
        "file.pdf",
        "clip.mp3",
        "graph.dot",
        "note.txt",
        "raw.bin",
    ] {
        view.update(|w, cx| {
            app.update(cx, |d, cx| {
                d.present_file(crate::attachment::open(
                    name.into(),
                    "",
                    match name {
                        "graph.dot" => b"digraph { a -> b }".to_vec(),
                        "raw.bin" => vec![0, 1],
                        _ => b"preview".to_vec(),
                    },
                ));
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert!(
                footer(w),
                "{name} should be fully visible on the opening frame"
            );
        });
        view.update(|w, cx| {
            app.update(cx, |d, cx| {
                d.preview = None;
                d.close_guest(cx);
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert!(!footer(w), "{name} should disappear on the closing frame");
            assert!(
                w.painted_quads()
                    .iter()
                    .all(|q| q.bounds.size.width.0 < 1280. * w.scale_factor()
                        || q.background.as_solid() != Some(gpui::rgb(0).into()))
            );
        });
    }
}
