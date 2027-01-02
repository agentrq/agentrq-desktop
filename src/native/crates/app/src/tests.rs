// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! End-to-end input tests use native dispatch, including its simulated IME.
use super::*;
#[path = "tests/panels.rs"]
mod panels;
use gpui::{TestAppContext, size};

// The Linux CI image supplies a software renderer. AppKit requires a main thread.
#[cfg(target_os = "linux")]
pub(super) fn editor_focus_pixels(
    path: &str,
    label: &str,
    dark: bool,
    field: impl FnOnce(&Desktop) -> Entity<ui::editor::Editor>,
) {
    use gpui::{Keystroke, MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput};
    let mut cx = ui::headless::context();
    let window = cx
        .open_window(size(px(1200.), px(800.)), |_, cx| {
            cx.new(|_| Desktop::new(path.into(), true, dark))
        })
        .unwrap();
    cx.simulate_window_scale_factor_change(window.into(), 1.);
    cx.run_until_parked();
    cx.update_window(window.into(), |view, w, cx| {
        let app = view.downcast::<Desktop>().ok().unwrap();
        w.draw(cx).clear(cx);
        let editor = field(app.read(cx));
        let handle = editor.focus_handle(cx);
        let bounds = editor.read(cx).text_bounds();
        if label == "Instructions" {
            assert!(handle.is_focused(w), "initial focus");
        }
        w.blur(cx);
        w.draw(cx).clear(cx);
        let position = bounds.center();
        w.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                position,
                button: MouseButton::Left,
                click_count: 1,
                ..Default::default()
            }),
            cx,
        );
        w.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                position,
                button: MouseButton::Left,
                click_count: 1,
                ..Default::default()
            }),
            cx,
        );
        w.draw(cx).clear(cx);
        assert!(handle.is_focused(w), "click {label}");
        let clicked = w.render_to_image().unwrap();
        w.focus_prev(cx);
        w.draw(cx).clear(cx);
        w.dispatch_keystroke(Keystroke::parse("tab").unwrap(), cx);
        w.draw(cx).clear(cx);
        assert!(handle.is_focused(w), "Tab {label}");
        let tabbed = w.render_to_image().unwrap();
        editor.update(cx, |e, cx| e.select_all(cx));
        w.dispatch_keystroke(Keystroke::parse("x").unwrap(), cx);
        w.draw(cx).clear(cx);
        assert_eq!(editor.read(cx).value(), "x");
        assert!(handle.is_focused(w) && w.last_input_was_keyboard());
        let focused = w.render_to_image().unwrap();
        w.blur(cx);
        w.draw(cx).clear(cx);
        let blurred = w.render_to_image().unwrap();
        let x = f32::from(bounds.left()) as u32;
        let y = f32::from(bounds.top()) as u32;
        let right = f32::from(bounds.right()) as u32;
        let bottom = f32::from(bounds.bottom()) as u32;
        // The caret can be on the left edge before typing.
        for row in y..bottom {
            assert_eq!(clicked[(right - 1, row)], blurred[(right - 1, row)]);
            assert_eq!(tabbed[(right - 1, row)], blurred[(right - 1, row)]);
            for col in [x, x + 1, right - 2, right - 1] {
                assert_eq!(
                    focused[(col, row)],
                    blurred[(col, row)],
                    "{label} at {col},{row}"
                );
            }
        }
        assert!(
            (x..right).any(|col| focused[(col, y + 5)] != blurred[(col, y + 5)]),
            "missing caret on {label}"
        );
        if label == "Instructions" {
            // One border pixel plus the 16 px left padding.
            let edge = (x - 17, y + 20);
            let expected = if dark {
                [255, 255, 255, 255]
            } else {
                [16, 24, 40, 255]
            };
            for image in [&clicked, &tabbed, &focused] {
                assert_eq!(image[edge].0, expected);
            }
            assert_ne!(focused[edge], blurred[edge]);
        }
    })
    .unwrap();
}

const ROUTE: &str = "/tasks/active/w3/t3";

#[gpui::test]
fn editor_owns_shortcuts_and_draft(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(ROUTE.into(), true, false));
    cx.simulate_resize(size(px(1320.), px(800.)));
    let key = Key::from_path(ROUTE).unwrap();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus(
            &app.read(cx).threads[&key]
                .editor
                .as_ref()
                .unwrap()
                .focus_handle(cx),
            cx,
        );
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("n p w c");
    cx.update(|w, cx| {
        let field = app.read(cx).threads[&key].editor.clone().unwrap();
        assert_eq!(field.read(cx).value(), "npwc");
        let switch = |d: &mut Desktop, cx: &mut Context<Desktop>| {
            d.visit("/tasks/active/w1/t1".into());
            cx.notify()
        };
        app.update(cx, switch);
        w.draw(cx).clear(cx);
        let other = Key::from_path(&app.read(cx).path).unwrap();
        assert_eq!(
            app.read(cx).threads[&other]
                .editor
                .as_ref()
                .unwrap()
                .read(cx)
                .value(),
            ""
        );
        app.update(cx, |d, cx| {
            d.back(false);
            cx.notify()
        });
        w.draw(cx).clear(cx);
        assert_eq!(app.read(cx).path, ROUTE);
        assert_eq!(field.read(cx).value(), "npwc");
        w.focus(&field.focus_handle(cx), cx);
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("ctrl-enter");
    cx.update(|_, cx| {
        let thread = &app.read(cx).threads[&key];
        assert_eq!(thread.messages.last().unwrap().text, "npwc");
        assert_eq!(thread.editor.as_ref().unwrap().read(cx).value(), "");
    });
}

#[test]
#[ignore = "manual headless timing run with platform fonts and release optimizations"]
fn typing_during_burst() {
    use std::time::{Duration, Instant};
    let mut cx = ui::headless::context();
    let key = Key::from_path(ROUTE).unwrap();
    let mut desktop = Desktop::new(ROUTE.into(), true, false);
    let mut thread = Thread::default();
    for n in 0..2000 {
        thread.append(crate::records::message(client::routes::Message {
            id: Some(n.to_string()),
            sender: Some("agent".into()),
            text: Some(format!("Observation **{n}**\n\n| Field | Count |\n| --- | --- |\n| North | {n} |\n\n```rust\nlet count = {n};\n```\n\n![Image](attachment:field.png)")),
            ..Default::default()
        }))
    }
    desktop.threads.insert(key.clone(), thread);
    let window = cx
        .open_window(size(px(1320.), px(800.)), |_, cx| cx.new(|_| desktop))
        .unwrap();
    cx.run_until_parked();
    let app = cx
        .update_window(window.into(), |view, w, cx| {
            let app = view.downcast::<Desktop>().ok().unwrap();
            w.draw(cx).clear(cx);
            w.focus(
                &app.read(cx).threads[&key]
                    .editor
                    .as_ref()
                    .unwrap()
                    .focus_handle(cx),
                cx,
            );
            w.draw(cx).clear(cx);
            app
        })
        .unwrap();
    // Give visible Markdown rows the same decoded attachment across frames.
    let bytes = include_bytes!("../../../bundle/icons/64x64.png").to_vec();
    let photo = std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, bytes));
    let mut times = vec![];
    let clock = Instant::now();
    for n in 0..100 {
        std::thread::sleep((Duration::from_millis(n * 50)).saturating_sub(clock.elapsed()));
        let message = crate::records::message(client::routes::Message {
            id: Some(format!("live{n}")),
            text: Some(format!("Update **{n}**")),
            ..Default::default()
        });
        cx.update_window(window.into(), |_, w, cx| {
            app.update(cx, |d, cx| {
                let thread = d.threads.get_mut(&key).unwrap();
                if n % 5 == 0 {
                    for i in 998 + n as usize..1006 + n as usize {
                        let mut view =
                            content::View::new(theme::LIGHT, std::rc::Rc::new(|_, _, _| {}), cx);
                        let photo = photo.clone();
                        view.image = std::rc::Rc::new(move |url| {
                            (url == "attachment:field.png")
                                .then(|| gpui::ImageSource::Image(photo.clone()))
                        });
                        thread.views.insert(i, view);
                    }
                    thread.list.pause_following_tail();
                    thread.list.scroll_to(gpui::ListOffset {
                        item_ix: 1000 + n as usize,
                        offset_in_item: px(5.),
                    });
                }
                let before = thread.list.logical_scroll_top();
                thread.append(message);
                let after = thread.list.logical_scroll_top();
                assert_eq!(before.item_ix, after.item_ix);
                assert_eq!(before.offset_in_item, after.offset_in_item);
                assert!(thread.views.len() < 105);
                cx.notify()
            });
            let stroke = gpui::Keystroke::parse("n").unwrap();
            let start = Instant::now();
            assert!(w.dispatch_keystroke(stroke, cx));
            w.draw(cx).clear(cx);
            times.push(start.elapsed());
            assert_eq!(
                app.read(cx).threads[&key]
                    .editor
                    .as_ref()
                    .unwrap()
                    .read(cx)
                    .value()
                    .len(),
                n as usize + 1
            );
        })
        .unwrap();
    }
    times.sort();
    println!(
        "Headless key dispatch through GPUI draw, 2000 messages + 100 updates over {:?}, median {:?}, p95 {:?}, max {:?}",
        clock.elapsed(),
        times[49],
        times[94],
        times[99]
    );
}

#[gpui::test]
fn application_palette_selects_every_entry(cx: &mut TestAppContext) {
    use ui::overlay::Outcome;
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(ROUTE.into(), true, false));
    cx.simulate_resize(size(px(1280.), px(820.)));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let focus = app.read(cx).focus.clone().unwrap();
        w.focus(&focus, cx);
        w.draw(cx).clear(cx);
    });
    cx.update(|_, cx| app.update(cx, |d, _| d.connection.signed = true));
    for (i, (name, _)) in system::commands(false, true).iter().enumerate() {
        cx.simulate_keystrokes("f10");
        let chosen = std::rc::Rc::new(std::cell::Cell::new(None));
        let _overlay = cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let overlay = app.read(cx).commands.clone().unwrap();
            let chosen = chosen.clone();
            app.update(cx, |_, cx| {
                cx.subscribe(&overlay, move |_, _, event, _| {
                    if let Outcome::Chosen(n) = event {
                        chosen.set(Some(*n));
                    }
                })
                .detach()
            });
            overlay
        });
        cx.simulate_keystrokes(&format!("{}enter", "down ".repeat(i)));
        assert_eq!(chosen.get(), Some(i), "{name}");
    }
}

#[gpui::test]
fn disconnect_blocks_typing_and_submission_but_preserves_the_draft(cx: &mut TestAppContext) {
    let path = "/workspaces/w0/board/chat/t0";
    let k = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new(path.into(), true, false);
        d.board.spaces[0].connected = true;
        d
    });
    cx.simulate_resize(size(px(1280.), px(820.)));
    let field = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let field = app.read(cx).threads[&k].editor.clone().unwrap();
        w.focus(&field.focus_handle(cx), cx);
        w.draw(cx).clear(cx);
        field
    });
    cx.simulate_keystrokes("d r a f t");
    let connected = |value: bool, w: &mut Window, cx: &mut gpui::App| {
        app.update(cx, |d, cx| {
            d.board.spaces[0].connected = value;
            cx.notify();
        });
        w.draw(cx).clear(cx);
    };
    cx.update(|w, cx| {
        assert_eq!(field.read(cx).value(), "draft");
        connected(false, w, cx);
        assert!(field.read(cx).disabled);
    });
    cx.simulate_keystrokes("x ctrl-enter");
    cx.update(|w, cx| {
        assert_eq!(field.read(cx).value(), "draft");
        assert!(app.read(cx).threads[&k].chat.queue.items.is_empty());
        connected(true, w, cx);
        assert!(!field.read(cx).disabled);
        w.focus(&field.focus_handle(cx), cx);
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("ctrl-enter");
    cx.update(|_, cx| {
        assert_eq!(
            app.read(cx).threads[&k].messages.last().unwrap().text,
            "draft"
        )
    });
}

#[gpui::test]
fn board_expand_keeps_the_conversation(cx: &mut TestAppContext) {
    let path = "/workspaces/w0/board/chat/t0";
    let k = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.simulate_resize(size(px(1280.), px(820.)));
    let editor = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.read(cx).threads[&k].editor.clone().unwrap()
    });
    let expand = cx.debug_bounds("Open full task").unwrap();
    let panel = cx.debug_bounds("Side panel").unwrap();
    assert!(expand.right() <= panel.left());
    cx.simulate_click(expand.center(), Default::default());
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let d = app.read(cx);
        assert_eq!(d.path, "/workspaces/w0/tasks/t0");
        assert!(!d.panel);
        assert_eq!(d.threads[&k].editor.as_ref(), Some(&editor));
    });
}

fn tree(cx: &mut gpui::VisualTestContext) -> serde_json::Value {
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        serde_json::from_str(&w.debug_a11y_tree_json().unwrap()).unwrap()
    })
}

#[gpui::test]
fn every_route_has_named_reachable_controls(cx: &mut TestAppContext) {
    walk_routes(cx, false)
}
#[gpui::test]
fn every_route_at_double_zoom(cx: &mut TestAppContext) {
    walk_routes(cx, true)
}
fn walk_routes(cx: &mut TestAppContext, double: bool) {
    let mut failures = Vec::new();
    for path in router::sample_routes().chain(["/connection".to_owned()]) {
        let (app, cx) = cx.add_window_view(|_, _| {
            let mut app = Desktop::new(path.clone(), true, false);
            if double {
                for _ in 0..10 {
                    app.system_action(system::ActionId::ZoomIn);
                }
            }
            app
        });
        cx.simulate_resize(if double {
            size(gpui::px(840.), gpui::px(1440.))
        } else {
            size(gpui::px(1220.), gpui::px(820.))
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| w.focus(&app.read(cx).focus.clone().unwrap(), cx));
        let initial = tree(cx);
        let mut remaining = HashMap::new();
        for node in initial["nodes"].as_object().unwrap().values() {
            let aria = &node["aria"];
            let interactive = aria["on_action"]
                .as_array()
                .is_some_and(|actions| actions.iter().any(|a| a == "Click" || a == "Focus"));
            if !interactive
                && !matches!(
                    aria["role"].as_str(),
                    Some(
                        "Button"
                            | "Link"
                            | "Tab"
                            | "CheckBox"
                            | "RadioButton"
                            | "Switch"
                            | "TextInput"
                            | "MultilineTextInput"
                            | "PasswordInput"
                            | "Slider"
                            | "MenuItem"
                    )
                )
            {
                continue;
            }
            let label = aria["label"].as_str().unwrap_or_default().trim();
            let id = &node["element_id"];
            if label.is_empty() {
                failures.push(format!("{path} unnamed {id} {aria}"));
            }
            // The debug snapshot omits AccessKit's disabled flag.
            if !interactive && aria["description"] == "Disabled" {
                continue;
            }
            remaining.insert(
                node["accesskit_id"].clone().to_string(),
                format!("{id} {label}"),
            );
        }
        let count = initial["frame"]["tab_stop_count"].as_u64().unwrap();
        let mut advance = "tab";
        for _ in 0..count {
            cx.simulate_keystrokes(advance);
            let snapshot = tree(cx);
            let Some(key) = snapshot["gpui_focus"].as_str() else {
                failures.push(format!("{path} focus missing from tree"));
                break;
            };
            let focused = &snapshot["nodes"][key];
            remaining.remove(&focused["accesskit_id"].to_string());
            advance = if focused["aria"]["label"]
                .as_str()
                .is_some_and(|s| s.starts_with("Terminal, "))
            {
                "f6"
            } else {
                "tab"
            };
            // Charts have one Tab stop. Every sample must be reachable by arrow.
            if focused["aria"]["role"] == "ListBox" {
                let mut chart = snapshot;
                while let Some(active) = chart["active_descendant_focus"].as_str() {
                    if remaining
                        .remove(&chart["nodes"][active]["accesskit_id"].to_string())
                        .is_none()
                    {
                        break;
                    }
                    cx.simulate_keystrokes("down");
                    chart = tree(cx);
                }
            }
        }
        if !remaining.is_empty() {
            failures.push(format!(
                "{path} unreachable {:?}",
                remaining.values().collect::<Vec<_>>()
            ));
        }
        cx.update(|w, _| w.remove_window());
    }
    ui::scale::configure(1., 1.);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[track_caller]
fn focused_label(cx: &mut gpui::VisualTestContext) -> String {
    let tree = tree(cx);
    let key = tree["gpui_focus"].as_str().expect("missing keyboard focus");
    tree["nodes"][key]["aria"]["label"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[gpui::test]
fn keyboard_can_reach_the_last_task_and_return_from_its_menu(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut desktop = Desktop::new("/tasks/active".into(), true, false);
        desktop.board.tasks = (0..5_000)
            .map(|i| Task {
                title: format!("Task {i}"),
                status: "ongoing".into(),
                key: Key {
                    space: "w0".into(),
                    id: format!("task{i}"),
                },
                order: i as f64,
                ..Default::default()
            })
            .collect();
        desktop
    });
    cx.simulate_resize(size(px(460.), px(640.)));
    cx.simulate_accessibility_activation();
    tree(cx);
    cx.simulate_keystrokes("tab tab tab tab tab tab");
    assert_eq!(focused_label(cx), "Task 0");
    cx.simulate_keystrokes("end");
    assert_eq!(focused_label(cx), "Task 4999");
    cx.simulate_keystrokes("up");
    assert_eq!(focused_label(cx), "Task 4998");
    cx.simulate_keystrokes("shift-f10");
    tree(cx);
    cx.update(|w, cx| {
        w.simulate_next_frame(cx);
    });
    cx.update(|w, cx| {
        assert!(app.read(cx).popup == Some(Popup::Task));
        assert!(w.focused(cx).unwrap().is_rendered(w));
    });
    cx.simulate_keystrokes("down tab shift-tab escape");
    assert_eq!(focused_label(cx), "Task 4998");
    cx.simulate_keystrokes("home");
    assert_eq!(focused_label(cx), "Task 0");
}

#[gpui::test]
fn finder_returns_to_the_editor_and_leaves_modified_keys_alone(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(ROUTE.into(), true, false));
    cx.simulate_resize(size(px(1220.), px(800.)));
    cx.simulate_accessibility_activation();
    tree(cx);
    let previous = cx.update(|w, cx| {
        let editor = app.read(cx).threads[&Key::from_path(ROUTE).unwrap()]
            .editor
            .as_ref()
            .unwrap()
            .focus_handle(cx);
        w.focus(&editor, cx);
        editor
    });
    let key = if cfg!(target_os = "macos") {
        "cmd-k"
    } else {
        "ctrl-k"
    };
    cx.simulate_keystrokes(&format!("shift-{key}"));
    cx.update(|_, cx| assert!(app.read(cx).commands.is_none()));
    cx.simulate_keystrokes(key);
    tree(cx);
    cx.update(|_, cx| assert!(app.read(cx).commands.is_some()));
    cx.simulate_keystrokes("down tab shift-tab escape");
    tree(cx);
    cx.update(|w, cx| {
        assert!(app.read(cx).commands.is_none());
        assert!(previous.is_focused(w));
    });
}

#[gpui::test]
fn zoom_preserves_sign_in_controls_and_device_scale(cx: &mut TestAppContext) {
    use system::ActionId::{ResetZoom, ZoomIn, ZoomOut};
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/login".into(), true, false));
    cx.simulate_resize(size(gpui::px(820.), gpui::px(720.)));
    cx.simulate_accessibility_activation();
    let names = |snapshot: &serde_json::Value| {
        snapshot["nodes"]
            .as_object()
            .unwrap()
            .values()
            .filter_map(|node| {
                node["aria"]["on_action"].as_array()?;
                node["aria"]["label"].as_str().map(str::to_owned)
            })
            .collect::<std::collections::BTreeSet<_>>()
    };
    let original = names(&tree(cx));
    assert!(original.len() >= 5);
    let device = cx.update(|w, _| w.scale_factor());
    app.update_in(cx, |app, _, cx| {
        for _ in 0..20 {
            app.system_action(ZoomIn);
        }
        assert_eq!(app.zoom.factor(), 2.);
        cx.notify();
    });
    let zoomed = tree(cx);
    assert_eq!(names(&zoomed), original);
    assert_eq!(px(16.), gpui::px(32.));
    assert_eq!(cx.update(|w, _| w.scale_factor()), device);
    for _ in 0..zoomed["frame"]["tab_stop_count"].as_u64().unwrap() {
        cx.simulate_keystrokes("tab");
        assert!(!focused_label(cx).is_empty());
    }
    cx.update(|_, cx| assert!(app.read(cx).scrolls["sign-in"].offset().y < px(0.)));
    app.update_in(cx, |app, _, cx| {
        app.system_action(ZoomOut);
        assert!(app.zoom.factor() < 2.);
        app.system_action(ResetZoom);
        cx.notify();
    });
    tree(cx);
    assert_eq!(px(16.), gpui::px(16.));
}

fn open_event_dialog(cx: &mut gpui::VisualTestContext) {
    cx.simulate_resize(size(px(1220.), px(820.)));
    cx.simulate_accessibility_activation();
    let count = tree(cx)["frame"]["tab_stop_count"].as_u64().unwrap();
    for _ in 0..count {
        cx.simulate_keystrokes("tab");
        if focused_label(cx) == "New event" {
            break;
        }
    }
    assert_eq!(focused_label(cx), "New event");
    let keystroke = gpui::Keystroke::parse("enter").unwrap();
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
}

#[gpui::test]
fn event_dialog_returns_to_new_event(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| Desktop::new("/events".into(), true, false));
    open_event_dialog(cx);
    let dialog = tree(cx);
    assert!(
        dialog["nodes"]
            .as_object()
            .unwrap()
            .values()
            .any(|node| node["aria"]["role"] == "Dialog")
    );
    cx.simulate_keystrokes("escape");
    assert_eq!(focused_label(cx), "New event");
}

#[gpui::test]
fn enter_in_a_name_sends_the_form(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/events".into(), true, false));
    open_event_dialog(cx);
    tree(cx);
    cx.simulate_input("deploy_done");
    cx.simulate_keystrokes("enter");
    // The demo answers a create with its first event.
    cx.update(|_, cx| assert_eq!(app.read(cx).path, "/events/e0"));
}

#[gpui::test]
fn hooks_that_run_every_command_are_marked(cx: &mut TestAppContext) {
    for path in ["/events/hooks", "/events/hooks/r0"] {
        let (_, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
        cx.simulate_resize(size(px(1220.), px(820.)));
        cx.simulate_accessibility_activation();
        tree(cx);
        let nodes = tree(cx);
        assert!(
            nodes["nodes"]
                .as_object()
                .unwrap()
                .values()
                .any(|node| node["aria"]["label"] == "Runs all commands"),
            "{path}"
        );
    }
}

#[gpui::test]
fn a_click_on_a_step_card_edits_it(cx: &mut TestAppContext) {
    fn dialog(cx: &mut gpui::VisualTestContext) -> bool {
        tree(cx)["nodes"]
            .as_object()
            .unwrap()
            .values()
            .any(|node| node["aria"]["role"] == "Dialog")
    }
    /// Only the edit dialog has the required task title input.
    fn titled(cx: &mut gpui::VisualTestContext) -> bool {
        tree(cx)["nodes"].as_object().unwrap().values().any(|node| {
            node["aria"]["label"] == "Task title" && node["aria"]["role"] == "TextInput"
        })
    }
    for width in [1220., 460.] {
        let (_, cx) = cx.add_window_view(|_, _| Desktop::new("/workflows/wf0".into(), true, false));
        cx.simulate_resize(size(px(width), px(820.)));
        cx.simulate_accessibility_activation();
        tree(cx);
        assert!(!dialog(cx));
        let card = cx.debug_bounds("step:s0").unwrap();
        // Below the buttons, on the title.
        let title = gpui::point(card.left() + px(30.), card.bottom() - px(14.));
        if width > 700. {
            // A drag moves the card and opens nothing.
            let away = gpui::point(title.x + px(40.), title.y + px(30.));
            cx.simulate_mouse_down(title, gpui::MouseButton::Left, Default::default());
            cx.simulate_mouse_move(away, gpui::MouseButton::Left, Default::default());
            cx.simulate_mouse_up(away, gpui::MouseButton::Left, Default::default());
            assert!(!dialog(cx), "a drag opened the step");
        }
        tree(cx);
        let card = cx.debug_bounds("step:s0").unwrap();
        cx.simulate_click(
            gpui::point(card.left() + px(30.), card.bottom() - px(14.)),
            Default::default(),
        );
        assert!(dialog(cx), "at {width}");
        assert!(titled(cx), "at {width}");
        cx.simulate_keystrokes("escape");
        tree(cx);
        // A button on the card does its own work, not the card's.
        let remove = cx.debug_bounds("Remove-s0").unwrap();
        cx.simulate_click(remove.center(), Default::default());
        assert!(dialog(cx) && !titled(cx), "remove at {width}");
    }
}

fn ongoing(id: &str, order: f64) -> Task {
    Task {
        title: id.into(),
        status: "ongoing".into(),
        key: Key {
            space: "w0".into(),
            id: id.into(),
        },
        order,
        ..Default::default()
    }
}

#[gpui::test]
fn keyboard_focus_stays_on_its_task_when_one_arrives_above(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut desktop = Desktop::new("/tasks/active".into(), true, false);
        desktop.board.tasks = (0..5)
            .map(|i| ongoing(&format!("Task {i}"), i as f64))
            .collect();
        desktop
    });
    cx.simulate_resize(size(px(460.), px(640.)));
    cx.simulate_accessibility_activation();
    tree(cx);
    cx.simulate_keystrokes("tab tab tab tab tab tab down down");
    assert_eq!(focused_label(cx), "Task 2");
    cx.update(|_, cx| {
        app.update(cx, |t, cx| {
            t.board.tasks.push(ongoing("New", -1.));
            cx.notify()
        })
    });
    assert_eq!(focused_label(cx), "Task 2");
    // A row reached by Tab follows its task too.
    cx.simulate_keystrokes("tab shift-tab");
    cx.update(|_, cx| {
        app.update(cx, |t, cx| {
            t.board.tasks.push(ongoing("Newer", -2.));
            cx.notify()
        })
    });
    assert_eq!(focused_label(cx), "Task 2");
}

#[gpui::test]
fn alt_arrows_keep_moving_the_card_that_was_moved(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| {
        let mut desktop = Desktop::new("/kanban".into(), true, false);
        desktop.board.tasks = vec![ongoing("First", 0.), ongoing("Second", 1.)];
        desktop
    });
    cx.simulate_resize(size(px(1440.), px(900.)));
    cx.simulate_accessibility_activation();
    tree(cx);
    for _ in 0..80 {
        cx.simulate_keystrokes("tab");
        if focused_label(cx) == "First" {
            break;
        }
    }
    cx.simulate_keystrokes("down up");
    assert_eq!(focused_label(cx), "First");
    cx.simulate_keystrokes("alt-right");
    assert_eq!(focused_label(cx), "First");
    cx.simulate_keystrokes("alt-right");
    assert_eq!(focused_label(cx), "First");
    let tree = tree(cx).to_string();
    assert!(tree.contains("Ongoing, 1"), "the other card stayed");
}

#[gpui::test]
fn workspace_menu_focus_and_keyboard_selection(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    cx.simulate_resize(size(px(1152.), px(800.)));
    cx.simulate_accessibility_activation();
    tree(cx);
    for _ in 0..30 {
        cx.simulate_keystrokes("tab");
        if focused_label(cx) == "Observatory-north actions" {
            break;
        }
    }
    assert_eq!(focused_label(cx), "Observatory-north actions");
    for key in ["shift-f10", "menu"] {
        cx.simulate_keystrokes(key);
        tree(cx);
        cx.update(|w, cx| w.simulate_next_frame(cx));
        assert_eq!(focused_label(cx), "New task");
        cx.simulate_keystrokes("down");
        assert_eq!(focused_label(cx), "Merge into Observatory");
        cx.simulate_keystrokes("down");
        assert_eq!(focused_label(cx), "New task");
        if key == "menu" {
            cx.simulate_keystrokes("enter");
            cx.update(|_, cx| assert_eq!(app.read(cx).path, "/workspaces/w0/tasks/new?fork=w1"));
        } else {
            cx.simulate_keystrokes("escape");
            assert_eq!(focused_label(cx), "Observatory-north actions");
        }
    }
}

#[gpui::test]
fn workspace_sections_are_headings_with_their_count(cx: &mut TestAppContext) {
    fn headings(node: &serde_json::Value, found: &mut Vec<String>) {
        match node {
            serde_json::Value::Object(map) => {
                if map.get("role").and_then(|r| r.as_str()) == Some("Heading")
                    && let Some(label) = map.get("label").and_then(|l| l.as_str())
                {
                    found.push(label.into());
                }
                map.values().for_each(|v| headings(v, found));
            }
            serde_json::Value::Array(all) => all.iter().for_each(|v| headings(v, found)),
            _ => {}
        }
    }
    let (_, cx) = cx.add_window_view(|_, _| Desktop::new("/workspaces/w0".into(), true, false));
    cx.simulate_resize(size(px(1280.), px(860.)));
    cx.simulate_accessibility_activation();
    let mut found = vec![];
    headings(&tree(cx), &mut found);
    for section in ["Needs you, ", "Stuck, ", "Working, "] {
        assert!(
            found.iter().any(|h| h
                .strip_prefix(section)
                .is_some_and(|n| n.parse::<usize>().is_ok())),
            "{section} in {found:?}"
        );
    }
}

#[gpui::test]
fn fork_links_and_creation_survive_a_closed_sidebar(cx: &mut TestAppContext) {
    for width in [420., 1280.] {
        let (app, view) = cx.add_window_view(|_, cx| {
            cx.set_reduce_motion(true);
            let mut d = Desktop::new("/tasks/active".into(), true, false);
            d.titlebar.mac = true;
            d.collapsed = true;
            d.sidebar_initialized = true;
            d.board.tasks[1].title = "Check field".into();
            d
        });
        view.simulate_resize(size(px(width), px(900.)));
        if width > 768. {
            click_task_button(view, "expand-sidebar");
        }
        for (label, path) in [
            ("north, Check field, Blocked", "/workspaces/w1/tasks/t1"),
            (
                "east, Review the catalogue, Task ongoing, agent offline",
                "/workspaces/w2/tasks/t2",
            ),
            (
                "west, Verify timestamps, Waiting on you",
                "/workspaces/w3/tasks/t3",
            ),
            ("south, , No current task", "/workspaces/w0"),
            ("Observatory actions", "/workspaces/w0"),
        ] {
            if width < 768. {
                click_task_button(view, "floating-menu");
            }
            click_task_button(view, label);
            view.update(|_, cx| assert_eq!(app.read(cx).path, path, "{label} at {width}"));
        }
        click_task_button(view, "Fork workspace");
        view.update(|_, cx| assert!(app.read(cx).popup == Some(Popup::Fork)));
    }
}

#[gpui::test]
fn shared_fork_links_keep_the_team_scope(cx: &mut TestAppContext) {
    let (app, view) = cx.add_window_view(|_, cx| {
        cx.set_reduce_motion(true);
        let mut d = Desktop::new("/teams/sky/tasks/active".into(), true, false);
        d.connection.team_id = "sky".into();
        d.connection.team_spaces = d.board.spaces.clone();
        d.connection.shares.insert(
            "sky".into(),
            d.board
                .spaces
                .iter()
                .map(|s| {
                    serde_json::from_value(serde_json::json!({
                        "id":s.id,"name":s.name,"sharedName":"Sky","forkOfId":s.parent,
                        "owner":{"userId":"a","name":"Ada"}
                    }))
                    .unwrap()
                })
                .collect(),
        );
        d
    });
    view.simulate_resize(size(px(1280.), px(900.)));
    view.update(|w, cx| w.draw(cx).clear(cx));
    assert_member_centres(
        view,
        "Toggle Sky",
        &["agent-dot-w0", "agent-dot-w4", "member-mark-w1"],
    );
    click_task_button(view, "Observatory-south, , No current task");
    view.update(|_, cx| assert_eq!(app.read(cx).path, "/teams/sky/workspaces/w4"));
    click_task_button(view, "Observatory, , Task ongoing");
    view.update(|_, cx| assert_eq!(app.read(cx).path, "/teams/sky/workspaces/w0"));
}

#[track_caller]
fn assert_member_centres(
    view: &mut gpui::VisualTestContext,
    arrow: &'static str,
    marks: &[&'static str],
) {
    let mut xs = std::iter::once(arrow)
        .chain(marks.iter().copied())
        .map(|name| {
            view.debug_bounds(name)
                .unwrap_or_else(|| panic!("missing {name}"))
                .center()
                .x
        });
    let first = xs.next().unwrap();
    let (min, max) = xs.fold((first, first), |(min, max), x| (min.min(x), max.max(x)));
    assert!(max - min <= gpui::px(0.5), "{arrow}: {min:?} to {max:?}");
}

#[gpui::test]
fn sidebar_member_centres_survive_badges_hover_and_folding(cx: &mut TestAppContext) {
    for (width, steps, scale) in [
        (1280., 0, 1.),
        (420., 0, 1.),
        (1440., 1, 1.),
        (1600., 2, 2.),
        (520., 2, 2.),
    ] {
        let (_, view) = cx.add_window_view(|_, cx| {
            cx.set_reduce_motion(true);
            let mut d = Desktop::new("/tasks/active".into(), true, false);
            for _ in 0..steps {
                d.zoom.apply(system::ActionId::ZoomIn);
            }
            d.board.spaces[4].queued = 12;
            d
        });
        let window = view.update(|w, _| w.window_handle());
        view.simulate_window_scale_factor_change(window, scale);
        view.simulate_resize(size(gpui::px(width), gpui::px(1100.)));
        if width < 768. {
            click_task_button(view, "floating-menu");
        }
        view.update(|w, cx| w.draw(cx).clear(cx));
        let marks = [
            "member-mark-w0",
            "member-mark-w1",
            "agent-dot-w4",
            "member-mark-w2",
        ];
        assert_member_centres(view, "Toggle forks", &marks);
        let dot = view.debug_bounds("agent-dot-w4").unwrap().center();
        view.simulate_mouse_move(dot, None, Default::default());
        view.update(|w, cx| w.draw(cx).clear(cx));
        assert_member_centres(view, "Toggle forks", &marks);
        click_task_button(view, "Toggle forks");
        assert!(view.debug_bounds("agent-dot-w4").is_none());
        assert_member_centres(view, "Toggle forks", &["member-mark-w0"]);
    }
    ui::scale::configure(1., 1.);
}

#[gpui::test]
fn unfolding_workspaces_waits_for_pointer_motion_before_hover(cx: &mut TestAppContext) {
    let (app, view) = cx.add_window_view(|_, cx| {
        cx.set_reduce_motion(true);
        let mut d = Desktop::new("/analytics".into(), true, false);
        d.titlebar.mac = true;
        d
    });
    view.simulate_resize(size(px(1200.), px(900.)));
    click_task_button(view, "collapse-sidebar");
    let pointer = view.debug_bounds("Workspaces").unwrap().center();
    view.simulate_mouse_move(pointer, None, Default::default());
    click_task_button(view, "Workspaces");
    let tasks = view.debug_bounds("Tasks").unwrap();
    assert!(tasks.contains(&pointer));
    let highlighted = |view: &mut gpui::VisualTestContext, label| {
        let centre = view.debug_bounds(label).unwrap().center();
        view.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.painted_quads().iter().any(|q| {
                q.bounds.contains(&centre.scale(w.scale_factor()))
                    && q.background.as_solid() == Some(rgb(theme::LIGHT.selected_fill()).into())
            })
        })
    };
    view.update(|_, cx| assert_eq!(app.read(cx).path, "/analytics"));
    assert!(highlighted(view, "Analytics"));
    assert!(!highlighted(view, "Tasks"));
    view.simulate_mouse_move(tasks.center(), None, Default::default());
    assert!(highlighted(view, "Tasks"));
    click_task_button(view, "Tasks");
    view.update(|_, cx| assert_eq!(app.read(cx).path, "/tasks/active"));
}

#[gpui::test]
fn folded_sidebar_keeps_navigation_and_expands(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(ROUTE.into(), true, false));
    cx.simulate_resize(size(px(1200.), px(800.)));
    for (name, folded) in [("collapse-sidebar", true), ("expand-sidebar", false)] {
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let bounds = cx.debug_bounds(name).unwrap();
        cx.simulate_click(bounds.center(), Default::default());
        cx.update(|_, cx| assert_eq!(app.read(cx).collapsed, folded));
    }
}

#[track_caller]
fn click_task_button(cx: &mut gpui::VisualTestContext, label: &'static str) {
    cx.update(|w, cx| {
        w.simulate_next_frame(cx);
        w.draw(cx).clear(cx)
    });
    let pos = cx
        .debug_bounds(label)
        .unwrap_or_else(|| panic!("missing {label}"))
        .center();
    cx.simulate_click(pos, Default::default());
    cx.update(|w, cx| w.draw(cx).clear(cx));
}

#[gpui::test]
fn task_pointer_menu_and_compact_filters(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new("/tasks/active".into(), true, false);
        d.board.tasks = vec![ongoing("First", 0.), ongoing("Second", 1.)];
        d
    });
    cx.simulate_resize(size(px(470.), px(860.)));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let pos = cx.debug_bounds("Second").unwrap().center();
    cx.simulate_mouse_down(pos, gpui::MouseButton::Right, Default::default());
    cx.simulate_mouse_up(pos, gpui::MouseButton::Right, Default::default());
    cx.update(|_, cx| assert!(app.read(cx).popup == Some(Popup::TaskContext(pos))));
    click_task_button(cx, "Move Task");
    cx.update(|_, cx| {
        assert_eq!(app.read(cx).selected.id, "Second");
        assert!(app.read(cx).popup == Some(Popup::Move));
    });
    cx.simulate_keystrokes("escape");
    click_task_button(cx, "Filters");
    assert!(cx.debug_bounds("Kanban board").is_none());
    let tab = cx.debug_bounds("Completed").unwrap();
    assert_eq!(tab.size, size(px(30.), px(28.)));
    click_task_button(cx, "Completed");
    cx.update(|_, cx| {
        assert_eq!(app.read(cx).path, "/tasks/completed");
        assert!(app.read(cx).popup.is_none());
    });
}

#[gpui::test]
fn each_task_menu_item_is_bound_to_the_right_row(cx: &mut TestAppContext) {
    use actions::Change;
    for (label, status, change) in [
        ("Open task", "notstarted", None),
        ("Edit", "notstarted", None),
        ("Rename", "notstarted", None),
        ("Runs", "cron", None),
        ("Open terminal", "ongoing", None),
        ("Move to workspace", "notstarted", None),
        ("Delete…", "notstarted", None),
        ("Move up", "notstarted", Some(Change::Order(-1.))),
        ("Move down", "notstarted", Some(Change::Order(3.))),
        ("Allow", "ongoing", Some(Change::Proposal(true))),
        ("Deny", "ongoing", Some(Change::Proposal(false))),
        ("Stop agent", "ongoing", Some(Change::Stop)),
        ("End turn", "ongoing", Some(Change::EndTurn)),
    ] {
        // Start each action from the same queue. Move down must not inherit
        // the window state left by Move up after replacing the rows.
        let (app, cx) =
            cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
        cx.simulate_resize(size(px(1280.), px(860.)));
        let rx = cx.update(|_, cx| app.update(cx, |d, _| d.connection.record_commands()));
        let key = cx.update(|w, cx| {
            let key = app.update(cx, |d, cx| {
                d.board.tasks = (0..3)
                    .map(|i| {
                        let mut t = ongoing(&format!("Item {i}"), i as f64);
                        t.status = if i == 1 { status } else { "notstarted" }.to_owned();
                        t.proposal = matches!(label, "Allow" | "Deny") && i == 1;
                        t
                    })
                    .collect();
                cx.notify();
                d.board.tasks[1].key.clone()
            });
            w.draw(cx).clear(cx);
            key
        });
        // Focus the same row for the full keyboard action menu.
        cx.update(|w, cx| {
            let focus = cx.focus_handle();
            app.update(cx, |d, _| {
                d.navigation.keep(
                    key.path("/tasks/active") + if status == "cron" { "/instances" } else { "" },
                    focus.clone(),
                )
            });
            w.draw(cx).clear(cx);
            w.focus(&focus, cx);
        });
        cx.simulate_keystrokes("shift-f10");
        cx.update(|_, cx| {
            let d = app.read(cx);
            assert!(d.popup == Some(Popup::Task), "{label}");
            assert_eq!(d.selected, key, "{label}");
        });
        while rx.try_recv().is_ok() {}
        click_task_button(cx, label);
        cx.update(|_, cx| {
            let d = app.read(cx);
            let path = format!("/workspaces/{}/tasks/{}", key.space, key.id);
            match label {
                "Open task" => assert_eq!(d.path, path),
                "Edit" => assert_eq!(d.path, format!("{path}/edit")),
                "Runs" => assert_eq!(d.path, format!("{path}/instances")),
                "Open terminal" => assert_eq!(d.path, "/sessions/demo"),
                "Rename" => assert!(d.popup == Some(Popup::Rename)),
                "Move to workspace" => assert!(d.popup == Some(Popup::Move)),
                "Delete…" => assert!(d.popup == Some(Popup::Delete)),
                _ => assert!(d.popup.is_none(), "{label}"),
            }
            let changed = std::iter::from_fn(|| rx.try_recv().ok())
                .filter_map(|c| {
                    if let Command::Change(k, v) = c {
                        Some((k, v))
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(
                changed,
                change.map(|c| (key, c)).into_iter().collect::<Vec<_>>(),
                "{label}"
            );
        });
    }
}

#[gpui::test]
fn task_hover_controls_use_the_clicked_row(cx: &mut TestAppContext) {
    let (app, cx) =
        cx.add_window_view(|_, _| Desktop::new("/tasks/notstarted".into(), true, false));
    cx.simulate_resize(size(px(1280.), px(860.)));
    let rx = cx.update(|_, cx| app.update(cx, |d, _| d.connection.record_commands()));
    cx.simulate_accessibility_activation();
    for label in [
        "Move Up",
        "Move Down",
        "Move Task",
        "Edit Task",
        "Delete Task",
        "Spin up in a fork",
    ] {
        let spin = label == "Spin up in a fork";
        let key = cx.update(|w, cx| {
            let key = app.update(cx, |d, cx| {
                d.visit(
                    if spin {
                        "/workspaces/w0"
                    } else {
                        "/tasks/notstarted"
                    }
                    .into(),
                );
                d.board.tasks = (0..3)
                    .map(|i| {
                        let mut task = ongoing(&format!("Item {i}"), i as f64);
                        task.status = "notstarted".into();
                        task
                    })
                    .collect();
                cx.notify();
                d.board.tasks[1].key.clone()
            });
            w.draw(cx).clear(cx);
            key
        });
        let mut pos = cx
            .debug_bounds(label)
            .unwrap_or_else(|| panic!("missing {label}"))
            .center();
        if !spin {
            pos.y = cx.debug_bounds("Item 1").unwrap().center().y;
        }
        cx.simulate_mouse_move(pos, None, Default::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        while rx.try_recv().is_ok() {}
        cx.simulate_click(pos, Default::default());
        cx.update(|_, cx| {
            let d = app.read(cx);
            match label {
                "Move Up" | "Move Down" => {
                    let expected = if label == "Move Up" { -1. } else { 3. };
                    let Ok(Command::Change(k, actions::Change::Order(v))) = rx.try_recv() else {
                        panic!("missing {label}")
                    };
                    assert_eq!((k, v), (key, expected));
                    assert!(rx.try_recv().is_err());
                }
                "Move Task" => assert!(d.selected == key && d.popup == Some(Popup::Move)),
                "Delete Task" => assert!(d.selected == key && d.popup == Some(Popup::Delete)),
                "Edit Task" => assert_eq!(d.path, "/workspaces/w0/tasks/Item 1/edit"),
                _ => assert!(spin),
            }
        });
        if spin {
            assert!(tree(cx).to_string().contains("\"Spin up\""));
        }
    }
}

#[gpui::test]
fn a_link_cancels_the_previous_pages_confirmation(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/pano".into(), true, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let previous = app.update(cx, |d, cx| {
            d.ask(
                "Delete Doc",
                "Delete this doc?".into(),
                "Delete",
                theme::palette(false),
                w,
                cx,
                |_, _| panic!("stale confirmation"),
            );
            let previous = d.commands.clone().unwrap();
            d.visit("/tasks/active".into());
            assert!(d.commands.is_none());
            previous
        });
        previous.update(cx, |_, cx| cx.emit(ui::overlay::Outcome::Chosen(1)));
        w.draw(cx).clear(cx);
        assert_eq!(app.read(cx).path, "/tasks/active");
    });
}

#[gpui::test]
fn pending_window_distinguishes_assignments_from_cards(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new("/tasks/pending".into(), true, false);
        d.board.spaces[0].connected = false;
        d.board.tasks = ["Card", "Assignment"]
            .into_iter()
            .map(|id| Task {
                pending: true,
                human: true,
                status: "notstarted".into(),
                ..ongoing(id, 0.)
            })
            .collect();
        d.board.page_order.insert(
            "pending".into(),
            std::sync::Arc::new(std::collections::HashMap::from([("Card".into(), 0)])),
        );
        d
    });
    cx.simulate_resize(size(px(1280.), px(860.)));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert!(cx.debug_bounds("Card").is_some());
    assert!(cx.debug_bounds("Assignment").is_none());
    assert!(cx.debug_bounds("Review").is_none());
}

#[gpui::test]
fn pending_task_answers_dispatch_once_to_the_correct_request(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/pending".into(), true, false));
    cx.simulate_resize(size(px(1200.), px(800.)));
    for (label, permission, yes) in [
        ("Assign to agent", false, true),
        ("Deny", false, false),
        ("Allow", true, true),
        ("Deny", true, false),
    ] {
        let (key, rx) = cx.update(|_, cx| {
            app.update(cx, |d, cx| {
                // Each case starts a fresh decision, not a second answer for the previous one.
                d.connection.answering.clear();
                let mut task = ongoing("Approval", 0.);
                task.pending = true;
                task.proposal = !permission;
                task.permission = permission.then(|| crate::model::Permission {
                    description: "Inspect".into(),
                    message: "m".into(),
                    request: "r".into(),
                    tool: "Read".into(),
                    input: "sample.txt".into(),
                    whole: true,
                });
                let key = task.key.clone();
                d.board.tasks = vec![task];
                cx.notify();
                (key, d.connection.record_commands())
            })
        });
        click_task_button(cx, label);
        let cmds = std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|c| matches!(c, Command::Change(..) | Command::Permission(..)))
            .collect::<Vec<_>>();
        assert_eq!(cmds.len(), 1, "{label}");
        match &cmds[0] {
            Command::Change(k, actions::Change::Proposal(v)) => {
                assert!(!permission && k == &key && *v == yes)
            }
            Command::Permission(k, m, r, v) => {
                assert!(permission && k == &key && m == "m" && r == "r" && *v == yes)
            }
            _ => panic!("unexpected command for {label}"),
        }
    }
}

#[gpui::test]
fn fork_and_allow_all_follow_the_open_task(cx: &mut TestAppContext) {
    let route = "/tasks/active/w0/t0";
    let key = Key::from_path(route).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(route.into(), true, false));
    cx.simulate_resize(size(px(1320.), px(940.)));
    let rx = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            d.connection.signed = true;
            d.demo = false;
            d.threads.get_mut(&key).unwrap().load = Some(client::live::DetailRead::Loaded);
            cx.notify();
            d.connection.record_commands()
        })
    });
    click_task_button(cx, "YOLO Mode: Skip approval for sensitive commands");
    assert!(
        std::iter::from_fn(|| rx.try_recv().ok())
            .any(|cmd| matches!(cmd,Command::Yolo(k,true) if k==key))
    );
    click_task_button(cx, "Fork into a new task from here");
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(
        |cmd| matches!(cmd,Command::Change(k, actions::Change::Fork(m)) if k==key && !m.is_empty())
    ));
}

#[gpui::test]
fn a_staged_handoff_uses_the_chosen_agent_and_the_composer(cx: &mut TestAppContext) {
    let route = "/tasks/active/w0/t0";
    let key = Key::from_path(route).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(route.into(), true, false));
    cx.simulate_resize(size(px(1320.), px(840.)));
    let rx = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let rx = app.update(cx, |d, cx| {
            d.connection.signed = true;
            d.demo = false;
            let thread = d.threads.get_mut(&key).unwrap();
            thread.load = Some(client::live::DetailRead::Loaded);
            thread.staged = Some(Pick {
                agent: "other".into(),
                model: "test".into(),
                ..Default::default()
            });
            cx.notify();
            d.connection.record_commands()
        });
        w.focus(
            &app.read(cx).threads[&key]
                .editor
                .as_ref()
                .unwrap()
                .focus_handle(cx),
            cx,
        );
        w.draw(cx).clear(cx);
        rx
    });
    cx.simulate_keystrokes("n e x t ctrl-enter ctrl-enter");
    let mut sent = std::iter::from_fn(|| rx.try_recv().ok())
        .filter(|c| matches!(c, Command::Handoff(..) | Command::Queued(..)));
    let Some(Command::Handoff(k, pick, text, stopped)) = sent.next() else {
        panic!("expected handoff")
    };
    assert!(k == key && pick.agent == "other" && pick.model == "test" && text == "next" && stopped);
    assert!(sent.next().is_none());
}

#[gpui::test]
fn task_filters_open_empty_and_show_all_cached_rows_offline(cx: &mut TestAppContext) {
    for (filter, status) in [
        ("active", "ongoing"),
        ("ongoing", "blocked"),
        ("notstarted", "notstarted"),
        ("pending", "ongoing"),
        ("completed", "completed"),
        ("completed", "rejected"),
        ("scheduled", "cron"),
    ] {
        let path = format!("/tasks/{filter}");
        let (app, cx) = cx.add_window_view(|_, _| {
            let mut d = Desktop::new(path.clone(), true, false);
            d.board.tasks.clear();
            d
        });
        cx.simulate_resize(size(px(460.), px(740.)));
        cx.simulate_accessibility_activation();
        assert!(tree(cx).to_string().contains("Tasks, 0"), "empty {filter}");
        cx.update(|_, cx| {
            app.update(cx, |d, cx| {
                d.connection.offline = true;
                d.board.tasks = (0..5000)
                    .map(|i| {
                        let mut task = ongoing(&format!("Row {i}"), i as f64);
                        task.status = status.into();
                        task.pending = filter == "pending";
                        task
                    })
                    .collect();
                cx.notify()
            })
        });
        assert!(
            tree(cx).to_string().contains("Tasks, 5000"),
            "offline {filter} {status}"
        );
        assert!(cx.debug_bounds("Filters").is_some());
        cx.simulate_resize(size(px(1250.), px(780.)));
        tree(cx);
        assert!(cx.debug_bounds("Kanban board").is_some());
        cx.update(|_, cx| assert_eq!(app.read(cx).path, path));
    }
}

#[gpui::test]
fn all_task_view_tabs_navigate_and_history_returns_to_the_previous_list(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    cx.simulate_resize(size(px(1360.), px(870.)));
    for (label, path) in [
        ("Not Started", "/tasks/notstarted"),
        ("Pending on Me", "/tasks/pending"),
        ("Ongoing", "/tasks/ongoing"),
        ("Completed", "/tasks/completed"),
        ("Active", "/tasks/active"),
        ("Kanban board", "/kanban"),
    ] {
        click_task_button(cx, label);
        cx.update(|_, cx| assert_eq!(app.read(cx).path, path, "{label}"));
    }
    cx.simulate_keystrokes("alt-left");
    cx.update(|_, cx| assert_eq!(app.read(cx).path, "/tasks/active"));
    cx.simulate_keystrokes("alt-right");
    cx.update(|_, cx| assert_eq!(app.read(cx).path, "/kanban"));
}

#[gpui::test]
fn task_details_fold_once_and_stop_keeps_the_draft(cx: &mut TestAppContext) {
    let route = "/tasks/active/w0/t0";
    let key = Key::from_path(route).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(route.into(), true, false));
    cx.simulate_resize(size(px(1280.), px(860.)));
    let rx = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            d.connection.signed = true;
            d.demo = false;
            let t = d.threads.get_mut(&key).unwrap();
            t.load = Some(client::live::DetailRead::Loaded);
            t.chat.queue.working = true;
            assert!(t.body_folded);
            w.focus(&t.editor.as_ref().unwrap().focus_handle(cx), cx);
            cx.notify();
            d.connection.record_commands()
        })
    });
    cx.simulate_keystrokes("d r a f t");
    click_task_button(cx, "Expand task");
    cx.update(|_, cx| {
        app.update(cx, |d, cx| {
            let t = d.threads.get_mut(&key).unwrap();
            assert!(!t.body_folded);
            t.append(crate::model::Message {
                id: "later".into(),
                text: "Later".into(),
                ..Default::default()
            });
            assert!(!t.body_folded);
            cx.notify()
        })
    });
    click_task_button(cx, "Collapse details");
    click_task_button(cx, "Stop the agent working on this task");
    cx.update(|_, cx| {
        let t = &app.read(cx).threads[&key];
        assert!(t.body_folded);
        assert_eq!(t.editor.as_ref().unwrap().read(cx).value(), "draft");
    });
    let mut writes = std::iter::from_fn(|| rx.try_recv().ok())
        .filter(|cmd| matches!(cmd, Command::Change(..) | Command::Queued(..)));
    assert!(matches!(writes.next(),Some(Command::Change(k,actions::Change::Stop)) if k==key));
    assert!(writes.next().is_none());
}

#[gpui::test]
fn agent_questions_offer_the_actions_for_their_mode(cx: &mut TestAppContext) {
    for (mode, label, verb, absent) in [
        ("form", "Submit", "accept", "Cancel"),
        ("form", "Decline", "decline", "I'm Done"),
        ("url", "I'm Done", "accept", "Decline"),
        ("url", "Cancel", "cancel", "Submit"),
    ] {
        let path = "/tasks/active/w0/t0";
        let key = Key::from_path(path).unwrap();
        let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
        cx.simulate_resize(size(px(1280.), px(860.)));
        let rx=cx.update(|w,cx|{
            w.draw(cx).clear(cx);
            app.update(cx,|d,cx|{
                d.demo=false;
                d.connection.signed=true;
                let mut t=Thread::default();
                t.load=Some(client::live::DetailRead::Loaded);
                t.append(crate::records::message(client::routes::Message {
                    id:Some("message".into()),sender:Some("agent".into()),text:Some("Which camera?".into()),
                    metadata:Some(serde_json::json!({"type":"elicitation_request","mode":mode,"requestId":"request","status":"pending",
                       "requestedSchema":{"properties":{"camera":{"type":"string","default":"rear"}}}})),
                    ..Default::default()
                }));
                d.threads.insert(key.clone(),t);
                cx.notify();
                d.connection.record_commands()
            })
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        assert!(cx.debug_bounds(absent).is_none());
        click_task_button(cx, label);
        let mut answers = std::iter::from_fn(|| rx.try_recv().ok()).filter_map(|c| match c {
            Command::Change(k, actions::Change::Elicit(id, action, content)) => {
                Some((k, id, action, content))
            }
            _ => None,
        });
        let values =
            (mode == "form" && verb == "accept").then(|| serde_json::json!({"camera":"rear"}));
        assert_eq!(
            answers.next(),
            Some((key, "request".into(), verb.into(), values))
        );
        assert!(answers.next().is_none());
    }
}

#[gpui::test]
fn status_menu_anchors_to_the_trigger_and_applies_the_choice(cx: &mut TestAppContext) {
    for (width, menu_width) in [(420., 38.), (1280., 142.)] {
        let (app, cx) = cx.add_window_view(|_, _| Desktop::new(ROUTE.into(), true, false));
        cx.simulate_resize(size(px(width), px(860.)));
        click_task_button(cx, "Change Task Status");
        let trigger = cx.debug_bounds("Change Task Status").unwrap();
        let first = cx.debug_bounds("notstarted").unwrap();
        assert_eq!(first.size.width, px(menu_width));
        assert_eq!(
            first.right(),
            trigger.right() - px(if width < 500. { 5. } else { 9. })
        );
        assert!(first.top() > trigger.bottom());
        click_task_button(cx, "rejected");
        cx.update(|_, cx| {
            let d = app.read(cx);
            assert!(d.popup.is_none());
            assert_eq!(
                d.board
                    .task(&Key::from_path(ROUTE).unwrap())
                    .unwrap()
                    .status,
                "rejected"
            );
        });
    }
}

#[gpui::test]
fn status_menu_keyboard_starts_at_current_and_wraps(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(ROUTE.into(), true, false));
    cx.simulate_resize(size(px(1280.), px(860.)));
    cx.simulate_accessibility_activation();
    tree(cx);
    click_task_button(cx, "Change Task Status");
    click_task_button(cx, "rejected");
    let mut current = "rejected";
    for (keys, expected) in [
        ("down enter", "notstarted"),
        ("up enter", "rejected"),
        ("home enter", "notstarted"),
        ("end space", "rejected"),
        ("tab", "rejected"),
    ] {
        click_task_button(cx, "Change Task Status");
        cx.update(|w, cx| {
            w.simulate_next_frame(cx);
            w.draw(cx).clear(cx);
        });
        assert_eq!(focused_label(cx), current, "opened before {keys}");
        if let Some((arrow, accept)) = keys.split_once(' ') {
            cx.simulate_keystrokes(arrow);
            assert_eq!(focused_label(cx), expected, "{arrow}");
            cx.simulate_keystrokes(accept);
        } else {
            cx.simulate_keystrokes(keys);
        }
        current = expected;
        cx.update(|_, cx| {
            let t = app.read(cx);
            assert!(t.popup.is_none(), "{keys}");
            assert_eq!(
                t.board
                    .task(&Key::from_path(ROUTE).unwrap())
                    .unwrap()
                    .status,
                expected,
                "{keys}"
            );
        });
    }
}

fn approval(id: &str, request: &str) -> Task {
    let mut t = ongoing(id, 0.);
    t.pending = true;
    t.permission = Some(Permission {
        message: format!("msg-{request}"),
        request: request.into(),
        description: String::new(),
        input: "cargo test".into(),
        tool: "Shell".into(),
        whole: true,
    });
    t
}

#[gpui::test]
fn list_answers_stay_with_the_pressed_card_through_live_events(cx: &mut TestAppContext) {
    use crate::worker::Update;
    use gpui::MouseButton::Left;
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/pending".into(), true, false));
    cx.simulate_resize(size(px(420.), px(800.)));
    let rx = cx.update(|_, cx| app.update(cx, |d, _| d.connection.record_commands()));
    for change in [
        "insert",
        "remove",
        "move",
        "replace",
        "elsewhere",
        "disconnect",
        "edited",
    ] {
        cx.update(|w, cx| {
            app.update(cx, |d, cx| {
                let mut board = Board::demo();
                board.tasks = vec![approval("b", "first"), approval("a", "other")];
                d.stream_update(Update::Board(board), cx);
                cx.notify();
            });
            w.draw(cx).clear(cx)
        });
        let pos = cx.debug_bounds("Allow").unwrap().center();
        cx.simulate_mouse_down(pos, Left, Default::default());
        cx.update(|w, cx| {
            app.update(cx, |d, cx| {
                let changes = match change {
                    "insert" => vec![("c".into(), Some(approval("c", "inserted")))],
                    "remove" => vec![("b".into(), None), ("a".into(), None)],
                    "move" => vec![
                        ("a".into(), Some(approval("a", "other"))),
                        ("b".into(), Some(approval("b", "first"))),
                    ]
                    .into_iter()
                    .map(|(id, t)| {
                        let mut t = t.unwrap();
                        t.key.space = "w1".into();
                        (id, Some(t))
                    })
                    .collect(),
                    "replace" => vec![
                        ("b".into(), Some(approval("b", "next"))),
                        ("a".into(), Some(approval("a", "next2"))),
                    ],
                    "elsewhere" => vec![
                        ("b".into(), Some(ongoing("b", 0.))),
                        ("a".into(), Some(ongoing("a", 0.))),
                    ],
                    "disconnect" => {
                        d.board.spaces[0].connected = false;
                        vec![]
                    }
                    _ => d
                        .board
                        .tasks
                        .iter()
                        .cloned()
                        .map(|mut t| {
                            t.permission.as_mut().unwrap().input = "other".into();
                            (t.key.id.clone(), Some(t))
                        })
                        .collect(),
                };
                d.stream_update(Update::Patch(changes), cx);
                cx.notify()
            });
            w.draw(cx).clear(cx)
        });
        cx.simulate_mouse_up(pos, Left, Default::default());
        assert!(
            !std::iter::from_fn(|| rx.try_recv().ok())
                .any(|v| matches!(v, Command::Permission(..))),
            "{change}"
        );
    }
}

#[gpui::test]
fn list_verdict_reaches_loopback_once_and_can_retry_a_refusal(cx: &mut TestAppContext) {
    use crate::worker::{Update, post};
    use actions::test_server::{TestServer, reply};
    use serde_json::{Value, json};
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new("/tasks/pending".into(), true, false);
        d.board.tasks = vec![approval("b", "first")];
        d
    });
    cx.simulate_resize(size(px(1280.), px(800.)));
    cx.simulate_accessibility_activation();
    let rx = cx.update(|_, cx| app.update(cx, |d, _| d.connection.record_commands()));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for (label, behavior) in [("Allow", "allow"), ("Deny", "deny")] {
        if label == "Allow" {
            click_task_button(cx, label);
            click_task_button(cx, label);
        } else {
            for _ in 0..50 {
                cx.simulate_keystrokes("tab");
                if focused_label(cx) == label {
                    break;
                }
            }
            assert_eq!(focused_label(cx), label);
            for _ in 0..2 {
                let keystroke = gpui::Keystroke::parse("enter").unwrap();
                cx.simulate_event(gpui::KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held: false,
                    prefer_character_input: false,
                });
                cx.simulate_event(gpui::KeyUpEvent { keystroke });
            }
        }
        let mut sent = std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|v| matches!(v, Command::Permission(..)));
        let cmd = sent.next().expect(label);
        assert!(sent.next().is_none());
        let refused = label == "Allow";
        rt.block_on(async {
            let server = TestServer::start(move |_| {
                if refused {
                    reply("403 Forbidden", &[], "{}")
                } else {
                    reply("200 OK", &[], "OK")
                }
            })
            .await;
            let api = client::api::Api::new(&server.url).unwrap();
            assert_eq!(post(&api, cmd).await.is_err(), refused);
            let calls = server.requests();
            assert_eq!(calls.len(), 1);
            assert_eq!(calls[0].target, "/api/v1/workspaces/w0/tasks/b/permission");
            assert_eq!(
                serde_json::from_slice::<Value>(&calls[0].body).unwrap(),
                json!({"messageId":"msg-first","requestId":"first","behavior":behavior})
            );
        });
        if refused {
            cx.update(|_, cx| {
                app.update(cx, |d, cx| {
                    d.stream_update(
                        Update::AnswerRefused(
                            d.board.tasks[0].key.clone(),
                            "msg-first".into(),
                            "first".into(),
                        ),
                        cx,
                    )
                })
            });
        }
    }
    click_task_button(cx, "Review");
    cx.update(|_, cx| assert_eq!(app.read(cx).path, "/tasks/pending/w0/b"));
    assert!(
        !std::iter::from_fn(|| rx.try_recv().ok()).any(|v| matches!(v, Command::Permission(..)))
    );
}

#[gpui::test]
fn fold_is_shared_across_feeds_and_new_task_uses_parent(cx: &mut TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    cx.simulate_resize(size(px(1280.), px(800.)));
    click_task_button(cx, "Working");
    assert!(cx.debug_bounds("Compare nightly observations").is_none());
    cx.update(|w, cx| {
        app.update(cx, |d, cx| {
            d.visit("/workspaces/w0".into());
            cx.notify()
        });
        w.draw(cx).clear(cx)
    });
    assert!(cx.debug_bounds("Compare nightly observations").is_none());
    click_task_button(cx, "Working");
    assert!(cx.debug_bounds("Compare nightly observations").is_some());
    cx.update(|_, cx| {
        app.update(cx, |d, cx| {
            d.visit("/tasks/active".into());
            cx.notify()
        })
    });
    click_task_button(cx, "New task in Observatory");
    cx.update(|_, cx| assert_eq!(app.read(cx).path, "/workspaces/w0/tasks/new"));
}

#[cfg(any(target_os = "linux", feature = "menu-pixels"))]
#[path = "tests/menu_pixels.rs"]
pub(crate) mod menu_pixels;
