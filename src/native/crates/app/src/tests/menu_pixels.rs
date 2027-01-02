// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use gpui::{AppContext, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput};
use ui::rows::PaintedTargets;

#[cfg(feature = "menu-pixels")]
thread_local! {
    pub(crate) static CHECKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn draw(w: &mut Window, cx: &mut gpui::App) {
    cx.set_global(PaintedTargets::default());
    // Cached sidebar rows must also register their bounds on this frame.
    w.refresh();
    w.draw(cx).clear(cx);
}

fn target(cx: &gpui::App, name: &str) -> gpui::Bounds<gpui::Pixels> {
    let targets = &cx.global::<PaintedTargets>().bounds;
    targets
        .iter()
        .rev()
        .find(|(s, _)| s.as_ref() == name)
        .expect(name)
        .1
}

fn pointer(w: &mut Window, cx: &mut gpui::App, position: gpui::Point<gpui::Pixels>, click: bool) {
    w.dispatch_event(
        PlatformInput::MouseMove(MouseMoveEvent {
            position,
            ..Default::default()
        }),
        cx,
    );
    draw(w, cx);
    if click {
        let button = MouseButton::Left;
        w.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                position,
                button,
                click_count: 1,
                ..Default::default()
            }),
            cx,
        );
        w.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                position,
                button,
                click_count: 1,
                ..Default::default()
            }),
            cx,
        );
        draw(w, cx);
    }
}

fn luminance(rgb: &[u8]) -> f32 {
    let linear = |c: u8| {
        let s = f32::from(c) / 255.;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    linear(rgb[0]) * 0.2126 + linear(rgb[1]) * 0.7152 + linear(rgb[2]) * 0.0722
}

// Use the most frequent interior pixel as the background. Skip the icon,
// rounded corners and focus ring. Require ink across several columns so a
// single cursor, border or stray pixel cannot stand in for a readable label.
fn check(w: &mut Window, cx: &mut gpui::App, name: &str, state: &str, inset: u32, dark: bool) {
    draw(w, cx);
    let b = target(cx, name);
    let image = w.render_to_image().unwrap();
    let left = f32::from(b.left()) as u32;
    let top = f32::from(b.top()) as u32;
    let right = f32::from(b.right()) as u32;
    let bottom = f32::from(b.bottom()) as u32;
    let mut fills = std::collections::HashMap::new();
    for x in left + inset..right - 6 {
        for y in top + 4..bottom - 4 {
            *fills.entry(image.get_pixel(x, y)).or_insert(0) += 1;
        }
    }
    let bg = fills.into_iter().max_by_key(|(_, n)| *n).unwrap().0;
    let base = luminance(&bg.0) + 0.05;
    let mut columns = 0;
    for x in left + inset..right - 6 {
        for y in top + 4..bottom - 4 {
            let lum = luminance(&image.get_pixel(x, y).0) + 0.05;
            let ratio = base.max(lum) / base.min(lum);
            if ratio >= 4.5 {
                columns += 1;
                break;
            }
        }
    }
    assert!(
        columns >= 4,
        "{name} {state} dark={dark} on {bg:?}: {columns} columns reach 4.5:1"
    );
    if name == "explore" {
        // Sample the button face, not empty space in its row.
        assert_eq!(bg.0[..3], if dark { [255; 3] } else { [0; 3] });
    }
    if state == "hover" && matches!(name, "Work on it" | "Work on it in my workspace") {
        // PageActionButton uses gray-800 in light mode and zinc-100 in dark mode.
        let expected = if dark { [244, 244, 245] } else { [30, 41, 57] };
        assert_eq!(bg.0[..3], expected, "{name}");
    }
    if !dark && state == "hover" {
        // Pinned ContextMenu, WindowMenu, ProfileList and SettingsTabs.
        let fill = match name {
            "Fork workspace" | "Merge forks" | "Move Task" | "Copy URL" | "Add profile" => {
                Some([249, 250, 251])
            }
            "Input" | "Settings" | "Notifications" | "300k" | "New fork, Made with the task" => {
                Some([243, 244, 246])
            }
            "Danger Zone" => Some([254, 242, 242]),
            "Analytics" => Some([229, 231, 235]),
            _ => None,
        };
        if let Some(expected) = fill {
            assert_eq!(bg.0[..3], expected, "{name}");
        }
    }
    #[cfg(feature = "menu-pixels")]
    CHECKS.set(CHECKS.get() + 1);
}

#[cfg_attr(not(feature = "menu-pixels"), test)]
pub(crate) fn menu_labels_survive_hover_press_and_keyboard_focus() {
    let new_task = "/workspaces/w0/tasks/new";
    let project = "/teams/sample/projects/sample";
    let board = "/teams/sample/projects/sample?tab=issues&view=board";
    let settings = "/workspaces/w0/settings";
    let at = gpui::point(px(500.), px(350.));
    let home = "/tasks/active";
    // Route, opening control or shell popup, painted target and leading icon space.
    let cases = [
        ("/machines/m0#new-session", "Auto-compact", None, "300k", 8),
        ("/settings", "", None, "24h", 6),
        ("/settings", "", None, "Notifications", 40),
        ("/settings", "", None, "Danger Zone", 40),
        ("/teams/sample/projects", "", None, "Dashboard", 56),
        (
            "/teams/sky/tasks/active",
            "All members",
            None,
            "All members",
            34,
        ),
        (
            "/teams/sky/tasks/active",
            "All workspaces",
            None,
            "All workspaces",
            34,
        ),
        ("/workflows/wf1", "Choose an event…", None, "sky_clear", 8),
        ("/workspaces/w0", "Agent mode", None, "Codex · Read", 24),
        (
            "/workspaces/w0/settings?tab=git",
            "Repository",
            None,
            "GitHub · example/notes",
            32,
        ),
        (ROUTE, "", Some(Popup::Status(at, false)), "notstarted", 31),
        (board, "Move DES-12", None, "Move to Completed", 34),
        (board, "Any priority", None, "Medium", 24),
        (board, "Anyone", None, "Ola Chen", 24),
        (board, "Any milestone", None, "First release", 24),
        (home, "Observatory actions", None, "Fork workspace", 8),
        (home, "Observatory actions", None, "Merge forks", 8),
        (home, "File", None, "New Task", 8),
        (home, "Edit", None, "Undo", 8),
        (home, "View", None, "Reload", 8),
        (home, "Window", None, "Minimize", 8),
        // On macOS About belongs to the application menu.
        #[cfg(not(target_os = "macos"))]
        (home, "Help", None, "About", 8),
        (home, "More", None, "Copy URL", 38),
        (home, "More", None, "Reset zoom", 6),
        (home, "Kai Patel", None, "Add profile", 32),
        (home, "Account menu", None, "Settings", 26),
        (home, "Account menu", None, "Ola Chen", 42),
        (home, "Teams menu", None, "Manage team", 32),
        (home, "", Some(Popup::Task), "Open task", 6),
        (home, "", Some(Popup::TaskContext(at)), "Move Task", 8),
        (
            home,
            "",
            Some(Popup::Find),
            "Verify timestamps  ·  Observatory-west  ·  t3",
            48,
        ),
        (home, "", Some(Popup::Workspaces), "Observatory", 30),
        (home, "", Some(Popup::Filters), "Ongoing", 10),
        (home, "", Some(Popup::New), "Observatory", 32),
        (home, "", Some(Popup::Machines), "Station, Online", 40),
        (home, "", None, "Analytics", 35),
        (home, "", None, "Verify timestamps", 30),
        (new_task, "Default", None, "GPT-5 mini", 6),
        (new_task, "Default", None, "Write", 6),
        (new_task, "Default", None, "High", 6),
        (new_task, "", None, "Cancel", 8),
        (new_task, "Schedule", None, "Repeated", 8),
        (new_task, "Wait for", None, "Verify timestamps", 24),
        (new_task, "On completion", None, "Workflow", 8),
        (new_task, "Fork", None, "New fork, Made with the task", 28),
        (project, "Project status", None, "Completed", 32),
        (project, "Project priority", None, "Medium", 32),
        (project, "Project lead", None, "Ola Chen", 32),
        (settings, "", None, "Danger Zone", 40),
        (settings, "", None, "Input", 40),
    ];
    let mut cx = ui::headless::context();
    let window = cx
        .open_window(size(px(1280.), px(860.)), |_, cx| {
            cx.set_reduce_motion(true);
            cx.set_global(system::channel().0);
            cx.new(|_| Desktop::new(home.into(), true, false))
        })
        .unwrap();
    cx.simulate_window_scale_factor_change(window.into(), 1.);
    cx.run_until_parked();
    cx.update_window(window.into(), |v, w, cx| {
        let app = v.downcast::<Desktop>().ok().unwrap();
        for dark in [false, true] {
            for (path, opener, popup, name, inset) in cases {
                app.update(cx, |d, cx| {
                    *d = Desktop::new(path.into(), true, dark);
                    d.titlebar.mac = matches!(opener, "More" | "Kai Patel");
                    d.selected = d.board.tasks[0].key.clone();
                    d.popup = popup;
                    if popup == Some(Popup::Machines) {
                        let station = serde_json::json!({
                            "id": "m", "name": "Station", "online": true, "enabled": true
                        });
                        d.machines = Some(Ok(vec![serde_json::from_value(station).unwrap()]));
                    }
                    cx.notify();
                });

                draw(w, cx);
                draw(w, cx);
                if !opener.is_empty() {
                    let pos = target(cx, opener).center();
                    pointer(w, cx, pos, true);
                    draw(w, cx);
                }
                exercise(w, cx, opener, name, inset, dark);
            }
        }
    })
    .unwrap();
}

fn exercise(w: &mut Window, cx: &mut gpui::App, opener: &str, name: &str, inset: u32, dark: bool) {
    let position = target(cx, name).center();
    pointer(w, cx, position, false);
    check(w, cx, name, "hover", inset, dark);
    let button = MouseButton::Left;
    w.dispatch_event(
        PlatformInput::MouseDown(MouseDownEvent {
            position,
            button,
            click_count: 1,
            ..Default::default()
        }),
        cx,
    );
    let immediate = opener.starts_with("Project ");
    // Project properties commit on mouse down and return focus to the trigger.
    if !immediate {
        check(w, cx, name, "press", inset, dark);
    }
    let away = gpui::point(px(1.), px(1.));
    pointer(w, cx, away, false);
    w.dispatch_event(
        PlatformInput::MouseUp(MouseUpEvent {
            position: away,
            button,
            click_count: 1,
            ..Default::default()
        }),
        cx,
    );
    // An unbound key enables focus-visible without activating the focused item.
    w.dispatch_keystroke(gpui::Keystroke::parse("f8").unwrap(), cx);
    let focus = if immediate { opener } else { name };
    // The dependency list keeps keyboard focus in its search field.
    if opener != "Wait for" {
        assert_eq!(
            cx.global::<PaintedTargets>().focused.as_deref(),
            Some(focus),
            "{name}"
        );
    }
    check(w, cx, focus, "focus", inset, dark);
}

#[cfg_attr(not(feature = "menu-pixels"), test)]
pub(crate) fn issue_actions_and_card_controls_keep_their_contrast() {
    for (width, label) in [(900., "Work on it"), (1400., "Work on it in my workspace")] {
        let mut cx = ui::headless::context();
        let window = cx
            .open_window(size(px(width), px(860.)), |_, cx| {
                cx.set_reduce_motion(true);
                cx.set_global(system::channel().0);
                cx.new(|_| Desktop::new(ROUTE.into(), true, false))
            })
            .unwrap();
        cx.simulate_window_scale_factor_change(window.into(), 1.);
        cx.run_until_parked();
        cx.update_window(window.into(), |v, w, cx| {
            let app = v.downcast::<Desktop>().ok().unwrap();
            for dark in [false, true] {
                app.update(cx, |d, cx| {
                    *d = Desktop::new("/teams/sky/issues/i0".into(), true, dark);
                    d.sidebar_initialized = true;
                    cx.notify();
                });
                draw(w, cx);
                draw(w, cx);
                exercise(w, cx, "", label, 36, dark);

                app.update(cx, |d, cx| {
                    *d = Desktop::new(ROUTE.into(), true, dark);
                    let mut thread = Thread::default();
                    thread.append(crate::records::message(client::routes::Message {
                        id: Some("gallery".into()),
                        sender: Some("agent".into()),
                        metadata: Some(serde_json::json!({
                            "type": "a2ui",
                            "messages": [{"createSurface": {"surfaceId": "gallery", "components": [
                                {"id":"root","component":"Tabs","tabs":[{"title":"Views","child":"actions"},{"title":"Poster","child":"poster"}]},
                                {"id":"actions","component":"Row","children":["explore"]},
                                {"id":"explore","component":"Button","child":"caption","variant":"primary","action":{"event":{"name":"explore"}}},
                                {"id":"caption","component":"Text","text":"Explore"},
                                {"id":"poster","component":"Text","text":"Mountain film"}
                            ]}}]
                        })),
                        ..Default::default()
                    }));
                    d.threads.insert(Key::from_path(ROUTE).unwrap(), thread);
                    cx.notify();
                });
                draw(w, cx);
                draw(w, cx);
                for name in ["explore", "Views", "Poster"] {
                    exercise(w, cx, "", name, 6, dark);
                }
            }
        })
        .unwrap();
    }
}
