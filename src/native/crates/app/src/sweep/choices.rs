// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

fn activate_named(win: &mut VisualTestContext, name: &str) {
    let tree = opener_tree(win);
    assert!(focus(win, &tree, name), "{name}: {:?}", names(&tree, name));
    activate(win, 1);
    opener_tree(win);
}

fn select(
    win: &mut VisualTestContext,
    label: &'static str,
    option: &'static str,
    index: usize,
    keyboard: bool,
) {
    let tree = opener_tree(win);
    if keyboard {
        assert!(focus(win, &tree, label), "{label}");
        win.simulate_keystrokes("down");
    } else {
        let center = win.debug_bounds(label).expect(label).center();
        win.simulate_click(center, Default::default());
    }
    let tree = opener_tree(win);
    assert!(
        nodes(&tree).any(|a| a["role"] == "ListBoxOption" && a["label"] == option),
        "{label} -> {option}: {:?}",
        names(&tree, label)
    );
    if keyboard {
        win.simulate_keystrokes("home");
        for _ in 0..index {
            win.simulate_keystrokes("down");
        }
        win.simulate_keystrokes("enter");
    } else {
        ui::rows::click_option(win, option);
    }
    let tree = opener_tree(win);
    let field = nodes(&tree)
        .find(|a| a["role"] == "ComboBox" && a["label"] == label)
        .expect(label);
    assert_eq!(field["expanded"], false, "{field}");
    assert_eq!(field["value"], option, "{field}");
}

#[gpui::test]
fn operation_choices_reach_the_request(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for (open, save, endpoint, trigger, edit) in [
        (
            "Add a step to alert",
            "Add step",
            "/workflows/w1/steps",
            false,
            false,
        ),
        ("Edit step", "Save", "/workflows/w1/steps/step", false, true),
        (
            "Add trigger",
            "Create trigger",
            "/events/w1/triggers",
            true,
            false,
        ),
        (
            "Edit trigger: Existing",
            "Save trigger",
            "/events/w1/triggers/trigger",
            true,
            true,
        ),
    ] {
        for keyboard in [false, true] {
            let path = if trigger {
                "/events/w1"
            } else {
                "/workflows/w1"
            };
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1280.), px(940.)));
            h.settle(&app, win, &rx);
            if trigger {
                activate_named(win, "TRIGGERS");
            }
            activate_named(win, open);
            let target = if trigger { "Create in" } else { "Workspace" };
            let completion = "When the task is completed, fire";
            for (i, name) in [(1, "Middle space"), (0, "First space"), (2, "Last space")] {
                select(win, target, name, i, keyboard);
            }
            for (i, name) in [(1, "middle_event"), (0, "No event"), (2, "last_event")] {
                select(win, completion, name, i, keyboard);
            }
            if !edit {
                let tree = opener_tree(win);
                assert!(focus_matching(win, &tree, "Task title", true));
                win.simulate_input("Review");
            }
            let from = h.count();
            activate_named(win, save);
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            let call = calls
                .iter()
                .find(|r| r.target.ends_with(endpoint))
                .unwrap_or_else(|| {
                    panic!(
                        "{open}: {:?}",
                        calls.iter().map(|r| &r.target).collect::<Vec<_>>()
                    )
                });
            let body: Value = serde_json::from_slice(&call.body).unwrap();
            assert_eq!(body["workspaceId"], "w3", "{open} {body}");
            assert_eq!(body["emitEventId"], "e3", "{open} {body}");
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn workflow_start_event_reaches_the_request(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for (path, open, save, empty) in [
        (
            "/workflows",
            "New workflow",
            "Create workflow",
            "Choose later",
        ),
        (
            "/workflows/w1",
            "Edit workflow",
            "Save changes",
            "None: nothing can run it",
        ),
    ] {
        for keyboard in [false, true] {
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            h.settle(&app, win, &rx);
            activate_named(win, open);
            for (index, name) in [(2, "middle_event"), (0, empty), (3, "last_event")] {
                select(win, "Start event", name, index, keyboard);
            }
            if path == "/workflows" {
                let tree = opener_tree(win);
                assert!(focus_matching(win, &tree, "Name", true));
                win.simulate_input("review");
            }
            let from = h.count();
            activate_named(win, save);
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1, "{open}");
            assert!(calls[0].target.ends_with(path));
            let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
            assert_eq!(body["startEventId"], "e3");
            win.update(|w, _| w.remove_window());
        }
    }
}

fn open_menu(win: &mut VisualTestContext, label: &'static str, keyboard: bool) {
    let tree = opener_tree(win);
    if keyboard {
        assert!(
            focus(win, &tree, label),
            "{label}: {:?}",
            names(&tree, label)
        );
        activate(win, 1);
    } else {
        let center = win.debug_bounds(label).expect(label).center();
        win.simulate_click(center, Default::default());
    }
    opener_tree(win);
}

#[gpui::test]
fn scheduled_task_choices_reach_the_request(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for (path, save) in [
        ("/workspaces/w1/tasks/new", "Create task"),
        ("/workspaces/w1/tasks/t1/edit", "Save task"),
    ] {
        for keyboard in [false, true] {
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1280.), px(940.)));
            let tree = h.settle(&app, win, &rx);
            assert!(
                focus_matching(win, &tree, "Instructions", true),
                "{:?}",
                names(&tree, path)
            );
            win.simulate_input("Review");
            if path.ends_with("new") {
                open_menu(win, "On completion", keyboard);
                select(win, "Event", "last_event", 3, keyboard);
                win.simulate_keystrokes("escape");
            }
            open_menu(win, "Schedule", keyboard);
            activate_named(win, "Repeated");
            if keyboard {
                let tree = opener_tree(win);
                assert!(focus(win, &tree, "Frequency"));
                win.simulate_keystrokes("down");
                opener_tree(win);
                win.simulate_input("Hourly");
                win.simulate_keystrokes("enter");
            } else {
                select(win, "Frequency", "Hourly", 2, false);
            }
            win.simulate_keystrokes("escape");
            let from = h.count();
            activate_named(win, save);
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            let call = calls
                .iter()
                .find(|r| r.target.contains("/tasks"))
                .expect(path);
            let body: Value = serde_json::from_slice(&call.body).unwrap();
            assert_eq!(body["task"]["cronSchedule"], "0 * * * *", "{path} {body}");
            if path.ends_with("new") {
                assert_eq!(body["task"]["eventId"], "e3");
            }
            win.update(|w, _| w.remove_window());
        }
    }
}
