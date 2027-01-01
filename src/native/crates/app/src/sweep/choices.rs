// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

#[path = "choices/merge_forks.rs"]
mod merge_forks;
#[path = "choices/settings.rs"]
mod settings;
#[path = "choices/tasks.rs"]
pub(super) mod tasks;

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
        "{label} -> {option} keyboard={keyboard}: {:?}",
        names(&tree, label)
    );
    if keyboard {
        if matches!(
            label,
            "Lead" | "Assignee" | "Parent issue" | "Milestone" | "Project" | "Pick a machine"
        ) {
            win.simulate_input(option);
        } else {
            win.simulate_keystrokes("home");
            for _ in 0..index {
                win.simulate_keystrokes("down");
            }
        }
        win.simulate_keystrokes("enter");
    } else {
        ui::rows::click_option(win, option);
    }
    let tree = opener_tree(win);
    let field = nodes(&tree)
        .find(|a| a["role"] == "ComboBox" && a["label"] == label && a["value"].is_string())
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
            controls(&tree)
                .filter_map(|a| a["label"].as_str())
                .any(|name| opener_label(label, name) && focus(win, &tree, name)),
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
    for (path, save, completion) in [
        ("/workspaces/w1/tasks/new", "Create task", "Event"),
        ("/workspaces/w1/tasks/new", "Create task", "Workflow"),
        ("/workspaces/w1/tasks/t1/edit", "Save task", ""),
    ] {
        for keyboard in [false, true] {
            let h = Harness::new();
            h.mode(Choices);
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1280.), px(940.)));
            let tree = h.settle(&app, win, &rx);
            assert!(
                focus_matching(win, &tree, "Instructions", true),
                "{:?}",
                names(&tree, path)
            );
            win.simulate_input("Review");
            if !completion.is_empty() {
                open_menu(win, "On completion", keyboard);
                if completion == "Workflow" {
                    pick_button(win, "Workflow", keyboard);
                    for (i, name) in [(1, "First flow"), (0, "None"), (2, "Last flow")] {
                        select(win, "Workflow", name, i, keyboard);
                    }
                } else {
                    for (i, name) in [(2, "middle_event"), (0, "None"), (3, "last_event")] {
                        select(win, "Event", name, i, keyboard);
                    }
                }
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
            match completion {
                "Event" => assert_eq!(body["task"]["eventId"], "e3"),
                "Workflow" => assert_eq!(body["task"]["workflowId"], "wf2"),
                _ => {}
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn project_and_issue_choices_reach_the_request(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for (path, open, save, field) in [
        (
            "/teams/sample/projects",
            "New project",
            "Create project",
            "Name",
        ),
        (
            "/teams/sample/projects/sample?tab=issues",
            "New issue",
            "Create issue",
            "Title",
        ),
    ] {
        for keyboard in [false, true] {
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1450.), px(1150.)));
            h.settle(&app, win, &rx);
            activate_named(win, open);
            let tree = h.settle(&app, win, &rx);
            assert!(
                focus_matching(win, &tree, field, true),
                "{open}: {:?}",
                names(&tree, path)
            );
            win.simulate_input("Review");
            if field == "Name" {
                for (i, label) in [(3, "Blocked"), (0, "Backlog"), (5, "Rejected")] {
                    select(win, "Status", label, i, keyboard);
                }
                select(win, "Lead", "Robin", 2, keyboard);
                for name in ["Start date", "Target date"] {
                    choose_day(win, name, keyboard);
                }
            } else {
                select(win, "Project", "Launch", 1, keyboard);
                h.settle(&app, win, &rx);
                select(win, "Milestone", "Pilot", 1, keyboard);
                select(win, "Parent issue", "ST-1 · Sample issue", 1, keyboard);
                select(win, "Assignee", "Robin", 2, keyboard);
            }
            for (i, label) in [(2, "Medium"), (4, "No priority"), (0, "Urgent")] {
                select(win, "Priority", label, i, keyboard);
            }
            let from = h.count();
            activate_named(win, save);
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1, "{open}");
            let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
            assert_eq!(body["priority"], "urgent", "{body}");
            if field == "Name" {
                assert_eq!(body["status"], "rejected");
                assert_eq!(body["leadUserId"], "b");
                for name in ["startDate", "targetDate"] {
                    assert_eq!(
                        body[name],
                        chrono::Local::now().date_naive().to_string(),
                        "{body}"
                    );
                }
            } else {
                assert_eq!(body["assigneeUserId"], "b");
                assert_eq!(body["parentId"], "i1");
                assert_eq!(body["milestoneId"], "m");
                assert_eq!(body["projectId"], "other");
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn launch_workspace_choices(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    let (app, win, rx) = h.open(cx, "/machines/w1#new-session", h.board().unwrap());
    win.simulate_resize(gpui::size(px(1100.), px(700.)));
    h.settle(&app, win, &rx);
    for keyboard in [false, true] {
        for (index, name) in ["First space", "Last space", "Middle space"]
            .into_iter()
            .enumerate()
        {
            open_menu(win, "Search workspaces", keyboard);
            if keyboard {
                for _ in 0..=index {
                    win.simulate_keystrokes("down");
                }
                win.simulate_keystrokes("enter");
            } else {
                ui::rows::click_option(win, name);
            }
            let tree = opener_tree(win);
            let field = nodes(&tree)
                .find(|a| a["role"] == "ComboBox" && a["label"] == "Search workspaces")
                .unwrap();
            assert_eq!(field["value"], name);
        }
    }
}

fn choose_day(win: &mut VisualTestContext, name: &'static str, keyboard: bool) {
    if keyboard {
        let tree = opener_tree(win);
        let label = format!("{name}: none");
        if nodes(&tree).filter(|a| a["label"] == label).count() > 1 {
            // From the milestone description, Tab reaches its own date,
            // not the project date behind the dialog.
            assert!(focus_matching(win, &tree, "Description", true));
            win.simulate_keystrokes("tab");
            opener_tree(win);
            activate(win, 1);
            opener_tree(win);
        } else {
            activate_named(win, &label);
        }
        win.simulate_keystrokes("enter");
    } else {
        let center = win
            .debug_bounds(match name {
                "Start date" => "form-Start date",
                "Target date" => "form-Target date",
                "Due date" => "form-Due date",
                _ => unreachable!(),
            })
            .expect(name)
            .center();
        win.simulate_click(center, Default::default());
        opener_tree(win);
        ui::rows::click_option(win, "Today");
    }
    let tree = opener_tree(win);
    let title = format!("{name}: {}", chrono::Local::now().format("%b %-d, %Y"));
    assert!(
        nodes(&tree).any(|a| a["label"] == title),
        "{title} {keyboard}"
    );
}

#[gpui::test]
fn milestone_date_reaches_the_request(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for (open, save) in [
        ("+ Add a milestone", "Add milestone"),
        ("Edit milestone Ready", "Save"),
    ] {
        for keyboard in [false, true] {
            let (app, win, rx) = h.open(cx, "/teams/sample/projects/sample", h.board().unwrap());
            win.simulate_resize(gpui::size(px(1280.), px(1000.)));
            h.settle(&app, win, &rx);
            activate_named(win, open);
            let tree = opener_tree(win);
            assert!(focus_matching(win, &tree, "Name", true));
            win.simulate_input("Review");
            choose_day(win, "Target date", keyboard);
            let from = h.count();
            activate_named(win, save);
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1);
            let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
            assert_eq!(
                body["targetDate"],
                chrono::Local::now().date_naive().to_string(),
                "{body}"
            );
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn agent_launch_compaction(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        let (app, win, rx) = h.open(cx, "/machines/w1#new-session", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1280.), px(980.)));
        h.settle(&app, win, &rx);
        open_menu(win, "Search workspaces", keyboard);
        if keyboard {
            win.simulate_keystrokes("down down down enter");
        } else {
            ui::rows::click_option(win, "Middle space");
        }
        h.settle(&app, win, &rx);
        search_choices(win, "Auto-compact", &["100k", "500k", "900k"], keyboard);
        let from = h.count();
        activate_named(win, "Start Claude Code");
        h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        let call = calls
            .iter()
            .find(|r| r.target.ends_with("/workspaces/w2/agent"))
            .expect("terminal launch");
        let body: Value = serde_json::from_slice(&call.body).unwrap();
        assert_eq!(body["autocompact"], "900k");
        win.update(|w, _| w.remove_window());
    }
}

fn search_choices(
    win: &mut VisualTestContext,
    field: &'static str,
    options: &[&'static str],
    keyboard: bool,
) {
    for &label in options {
        if keyboard {
            let tree = opener_tree(win);
            assert!(focus(win, &tree, field));
            win.simulate_keystrokes("down");
        } else {
            open_menu(win, field, false);
        }
        opener_tree(win);
        win.simulate_input(label);
        opener_tree(win);
        if keyboard {
            win.simulate_keystrokes("enter");
        } else {
            ui::rows::click_option(win, label);
        }
        let tree = opener_tree(win);
        assert!(nodes(&tree).any(|a| a["label"] == field && a["value"] == label));
    }
}

#[gpui::test]
fn skill_destination_reaches_the_request(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        let (app, win, rx) = h.open(cx, "/workspaces/w1/settings?tab=skills", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1280.), px(960.)));
        h.settle(&app, win, &rx);
        activate_named(win, "Give review to the team");
        for (i, name) in [(1, "Beta · QA"), (0, "Alpha · QA"), (2, "Gamma · QA")] {
            select(win, "Team workspace", name, i, keyboard);
        }
        let from = h.count();
        activate_named(win, "Give");
        h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        let call = calls
            .iter()
            .find(|r| r.target.ends_with("/skills/review/give"))
            .expect("give");
        let body: Value = serde_json::from_slice(&call.body).unwrap();
        assert_eq!(body["teamWorkspaceId"], "c");
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn blocker_reaches_the_request(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        let (app, win, rx) = h.open(cx, "/workspaces/w1/tasks/new", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1280.), px(960.)));
        let tree = h.settle(&app, win, &rx);
        assert!(focus_matching(win, &tree, "Instructions", true));
        win.simulate_input("Review");
        open_menu(win, "Wait for", keyboard);
        let tree = h.settle(&app, win, &rx);
        let rows: Vec<_> = nodes(&tree)
            .filter(|a| a["role"] == "ListBoxOption")
            .collect();
        assert!(rows.len() >= 2, "{rows:?}");
        if keyboard {
            win.simulate_keystrokes("down enter");
        } else {
            let center = win.debug_bounds("blocker-option-1").unwrap().center();
            win.simulate_mouse_move(center, None, Default::default());
            let tree = opener_tree(win);
            assert!(
                nodes(&tree).any(|a| a["role"] == "ListBoxOption"
                    && a["selected"] == true
                    && a["label"].as_str().unwrap().starts_with("2 North")),
                "{rows:?}"
            );
            win.simulate_click(center, Default::default());
        }
        win.simulate_keystrokes("escape");
        let from = h.count();
        activate_named(win, "Create task");
        h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        let call = calls
            .iter()
            .find(|r| r.target.ends_with("/tasks"))
            .expect("create task");
        let body: Value = serde_json::from_slice(&call.body).unwrap();
        assert_eq!(body["blockerTaskIds"], json!(["t2"]), "{body}");
        win.update(|w, _| w.remove_window());
    }
}

#[cfg(feature = "voice")]
#[gpui::test]
fn language_choices(cx: &mut TestAppContext) {
    let (_, win) = cx.add_window_view(|_, cx| {
        cx.set_global(system::channel().0);
        Desktop::new("/workspaces/w0/settings?tab=input".into(), true, false)
    });
    win.simulate_accessibility_activation();
    win.simulate_resize(gpui::size(px(1280.), px(860.)));
    let items = voice::languages();
    for keyboard in [false, true] {
        search_choices(
            win,
            "Voice Input Language",
            &[
                &items[items.len() / 2].1,
                &items[0].1,
                &items[items.len() - 1].1,
            ],
            keyboard,
        );
    }
}

#[gpui::test]
fn organization_role_reaches_the_request(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        let (app, win, rx) = h.open(
            cx,
            "/settings?tab=addon-authn-organization",
            h.board().unwrap(),
        );
        win.simulate_resize(gpui::size(px(1280.), px(1050.)));
        let tree = h.settle(&app, win, &rx);
        assert!(
            focus_matching(win, &tree, "Invite by email", true),
            "{:?}",
            names(&tree, "organization")
        );
        win.simulate_input("qa@example.test");
        select(win, "Role of who you invite", "Admin", 1, keyboard);
        let from = h.count();
        activate_named(win, "Invite");
        h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        assert_eq!(calls.len(), 1);
        let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
        assert_eq!(body["role"], "admin", "{body}");
        win.update(|w, _| w.remove_window());
    }
}

fn pick_button(win: &mut VisualTestContext, label: &'static str, keyboard: bool) {
    if keyboard {
        activate_named(win, label);
    } else {
        opener_tree(win);
        ui::rows::click_option(win, label);
        opener_tree(win);
    }
}

#[gpui::test]
fn hook_route_reaches_the_request(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        let (app, win, rx) = h.open(cx, "/events/hooks/new", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1380.), px(1150.)));
        let tree = h.settle(&app, win, &rx);
        assert!(
            focus_matching(win, &tree, "agentrq/agentrq CI", true),
            "{:?}",
            names(&tree, "hooks")
        );
        win.simulate_input("Review");
        for name in ["Beta", "Alpha", "Gamma"] {
            pick_button(win, name, keyboard);
        }
        for (i, name) in [(2, "middle_event"), (0, "Not routed"), (3, "last_event")] {
            select(win, "update", name, i, keyboard);
        }
        let from = h.count();
        activate_named(win, "Create registration");
        h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        let call = calls
            .iter()
            .find(|r| r.target.ends_with("/hooks/registrations"))
            .expect("hook");
        let body: Value = serde_json::from_slice(&call.body).unwrap();
        assert_eq!(body["hookId"], "c", "{body}");
        assert_eq!(body["routes"]["update"], "e3", "{body}");
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn moving_a_task_sends_the_destination(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for (path, width) in [
            ("/tasks/notstarted", 1280.),
            ("/tasks/notstarted", 420.),
            ("/workspaces/w1", 420.),
        ] {
            for denied in [true, false] {
                let h = Harness::new();
                h.mode(Choices);
                let mut board = h.board().unwrap();
                board.tasks.truncate(1);
                let (app, win, rx) = h.open(cx, path, board);
                win.simulate_resize(gpui::size(px(width), px(960.)));
                h.settle(&app, win, &rx);
                if width == 420. {
                    open_menu(win, "Task actions", keyboard);
                } else if !keyboard {
                    let row = win.debug_bounds("1 North").unwrap().center();
                    win.simulate_mouse_move(row, None, Default::default());
                    win.simulate_mouse_down(row, gpui::MouseButton::Right, Default::default());
                    win.simulate_mouse_up(row, gpui::MouseButton::Right, Default::default());
                }
                let action = if width == 420. && path.starts_with("/tasks") {
                    "Move to workspace"
                } else {
                    "Move Task"
                };
                open_menu(win, action, keyboard);
                pick_button(win, "Middle space", keyboard);
                pick_button(win, "Last space", keyboard);
                if denied {
                    *h.state.lock().unwrap() = (Forbidden, true);
                }
                let from = h.count();
                activate_named(win, "Move");
                h.settle(&app, win, &rx);
                let calls = writes(&h, from);
                let call = calls
                    .iter()
                    .find(|r| r.target.ends_with("/tasks/t1/workspace"))
                    .expect("move");
                let body: Value = serde_json::from_slice(&call.body).unwrap();
                assert_eq!(body["workspace"]["value"], "w3", "{body}");
                if denied {
                    let toast = win.update(|_, cx| app.read(cx).toast.clone());
                    assert!(
                        toast.as_ref().is_some_and(|t| t.contains("Access denied")),
                        "{toast:?}"
                    );
                }
                h.mode(Choices);
                deliver(&app, win, Update::Board(h.board().unwrap()));
                h.settle(&app, win, &rx);
                assert_eq!(
                    win.update(|_, cx| app.read(cx).board.tasks[0].key.space.clone()),
                    if denied { "w1" } else { "w3" }
                );
                win.update(|w, _| w.remove_window());
            }
        }
    }
}

#[gpui::test]
fn cloning_a_task_sends_the_destination(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        let (app, win, rx) = h.open(cx, "/teams/sample/tasks/active/w1/t1", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1280.), px(960.)));
        h.settle(&app, win, &rx);
        activate_named(win, "Clone this task to your workspace");
        for label in ["Middle space", "First space", "Last space", "Agent"] {
            pick_button(win, label, keyboard);
        }
        let from = h.count();
        activate_named(win, "Clone");
        h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        let call = calls
            .iter()
            .find(|r| r.target.ends_with("/tasks/t1/clone"))
            .expect("clone");
        let body: Value = serde_json::from_slice(&call.body).unwrap();
        assert_eq!(body["workspaceId"], "w3", "{body}");
        assert_eq!(body["assignee"], "agent");
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn report_kind_reaches_the_issue_url(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        for (label, kind) in [
            ("Feature", "enhancement"),
            ("Bug", "bug"),
            ("Question", "question"),
            ("Docs", "documentation"),
        ] {
            let (app, win, rx) = h.open(cx, "/tasks/active", h.board().unwrap());
            win.simulate_resize(gpui::size(px(1280.), px(960.)));
            h.settle(&app, win, &rx);
            activate_named(win, "Report an issue");
            if label == "Bug" {
                pick_button(win, "Feature", keyboard);
            }
            pick_button(win, label, keyboard);
            let tree = opener_tree(win);
            let option = nodes(&tree)
                .find(|a| a["label"] == label && a["role"] == "RadioButton")
                .unwrap();
            assert_eq!(option["toggled"], "True", "{option}");
            assert!(focus_matching(win, &tree, "Title", true));
            let title = format!("{label} & {keyboard}");
            win.simulate_input(&title);
            activate_named(win, "Continue on GitHub");
            assert!(!buttons(&opener_tree(win)).any(|b| b == "Continue on GitHub"));
            win.update(|w, _| w.remove_window());
            let url = url::Url::parse(&cx.opened_url().unwrap()).unwrap();
            assert_eq!(url.host_str(), Some("github.com"));
            assert_eq!(url.path(), "/agentrq/agentrq/issues/new");
            let query: std::collections::HashMap<_, _> = url.query_pairs().collect();
            assert_eq!(query["labels"], kind);
            assert_eq!(query["title"], title);
            assert!(query["body"].contains("· desktop"));
        }
    }
}

#[gpui::test]
fn hook_edit_route_reaches_the_request(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        let (app, win, rx) = h.open(cx, "/events/hooks/reg", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1380.), px(1150.)));
        h.settle(&app, win, &rx);
        activate_named(win, "Edit registration");
        for (i, name) in [(2, "middle_event"), (0, "Not routed"), (3, "last_event")] {
            select(win, "update", name, i, keyboard);
        }
        let from = h.count();
        activate_named(win, "Save changes");
        h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        let call = calls
            .iter()
            .find(|r| r.target.ends_with("/hooks/registrations/reg"))
            .expect("hook edit");
        let body: Value = serde_json::from_slice(&call.body).unwrap();
        assert_eq!(body["routes"]["update"], "e3", "{body}");
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn preset_reaches_the_task_body(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        let (app, win, rx) = h.open(cx, "/workspaces/w1/tasks/new", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1280.), px(960.)));
        let tree = h.settle(&app, win, &rx);
        assert!(focus_matching(win, &tree, "Instructions", true));
        win.simulate_input("#");
        opener_tree(win);
        if keyboard {
            win.simulate_keystrokes("down down enter");
        } else {
            ui::rows::click_option(win, "#gamma");
        }
        let from = h.count();
        activate_named(win, "Create task");
        h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        let call = calls
            .iter()
            .find(|r| r.target.ends_with("/tasks"))
            .expect("new task");
        let body: Value = serde_json::from_slice(&call.body).unwrap();
        assert_eq!(body["task"]["body"], "Third template", "{body}");
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn team_skill_workspace_changes_route(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        let (app, win, rx) = h.open(
            cx,
            "/teams/sample/skills?workspace=Alpha",
            h.board().unwrap(),
        );
        win.simulate_resize(gpui::size(px(1280.), px(960.)));
        h.settle(&app, win, &rx);
        for (i, name) in [(1, "Beta"), (0, "Alpha"), (2, "Gamma")] {
            if keyboard {
                let tree = opener_tree(win);
                assert!(
                    focus(win, &tree, "Team workspace"),
                    "{:?}",
                    names(&tree, "skills")
                );
                win.simulate_keystrokes("down");
                opener_tree(win);
                win.simulate_keystrokes("home");
                for _ in 0..i {
                    win.simulate_keystrokes("down");
                }
                win.simulate_keystrokes("enter");
            } else {
                open_menu(win, "Team workspace", false);
                ui::rows::click_option(win, name);
            }
            h.settle(&app, win, &rx);
            win.update(|_, cx| {
                assert_eq!(
                    app.read(cx).path,
                    format!("/teams/sample/skills?workspace={name}")
                )
            });
        }
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn inline_project_choices_update_the_property(cx: &mut TestAppContext) {
    for (name, choice, key, expected) in [
        ("Project lead", "Robin", "leadUserId", "b"),
        ("Project status", "Blocked", "status", "blocked"),
        ("Project priority", "Medium", "priority", "medium"),
    ] {
        for keyboard in [false, true] {
            let h = Harness::new();
            h.mode(Choices);
            let (app, win, rx) = h.open(cx, "/teams/sample/projects/sample", h.board().unwrap());
            win.simulate_resize(gpui::size(px(1280.), px(960.)));
            h.settle(&app, win, &rx);
            let before = opener_tree(win);
            let original = nodes(&before).find(|a| a["label"] == name).unwrap()["value"].clone();
            for reject in [true, false] {
                if reject {
                    *h.state.lock().unwrap() = (Forbidden, true);
                }
                open_menu(win, name, keyboard);
                let from = h.count();
                if keyboard {
                    win.simulate_input(choice);
                    opener_tree(win);
                    win.simulate_keystrokes("enter");
                } else {
                    ui::rows::click_option(win, choice);
                }
                let tree = h.settle(&app, win, &rx);
                h.mode(Choices);
                let calls = writes(&h, from);
                assert_eq!(calls.len(), 1, "{name} {keyboard}");
                let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
                assert_eq!(body[key], expected, "{body}");
                let after = nodes(&tree).find(|a| a["label"] == name).unwrap();
                if reject {
                    assert!(tree.to_string().contains("Access denied"));
                    assert_eq!(after["value"], original);
                } else {
                    assert_eq!(after["value"], choice, "{name}");
                }
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn git_repository_reaches_sync_settings(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    let team = routes()
        .find(|s| router::resolve(s).main == "AV017")
        .unwrap();
    for (path, shared) in [
        ("/workspaces/w1/settings?tab=git".to_owned(), false),
        (format!("{team}?tab=git"), true),
    ] {
        for keyboard in [false, true] {
            let (app, win, rx) = h.open(cx, &path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1480.), px(1250.)));
            let tree = h.settle(&app, win, &rx);
            if shared {
                pick_button(win, "github · qa/gamma", keyboard);
            } else if keyboard {
                assert!(
                    focus_matching(win, &tree, "Repository", true),
                    "{:?}",
                    names(&tree, &path)
                );
                win.simulate_keystrokes("down");
                let selected = |tree: &Value| {
                    nodes(tree).any(|a| {
                        a["role"] == "ListBoxOption"
                            && a["selected"] == true
                            && a["label"] == "GitHub · qa/gamma"
                    })
                };
                for _ in 0..3 {
                    if selected(&opener_tree(win)) {
                        break;
                    }
                    win.simulate_keystrokes("down");
                }
                assert!(selected(&opener_tree(win)));
                win.simulate_keystrokes("enter");
            } else {
                assert!(
                    win.debug_bounds("Repository").is_some(),
                    "{path} {:?}",
                    names(&tree, &path)
                );
                open_menu(win, "Repository", false);
                ui::rows::click_option(win, "GitHub · qa/gamma");
            }
            let from = h.count();
            activate_named(win, "Start syncing");
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            let call = calls
                .iter()
                .find(|r| r.target.ends_with("/git-sync"))
                .expect("sync");
            let body: Value = serde_json::from_slice(&call.body).unwrap();
            assert_eq!(body["repo"], "qa/gamma", "{path} {keyboard} {body}");
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn spin_machine_choices_and_escape(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    let (app, win, rx) = h.open(cx, "/tasks/notstarted", h.board().unwrap());
    win.simulate_resize(gpui::size(px(1280.), px(820.)));
    h.settle(&app, win, &rx);
    win.update(|_, cx| {
        app.update(cx, |d, cx| {
            d.spin(
                d.board.tasks[0].key.clone(),
                "Review".into(),
                ui::theme::LIGHT,
                cx,
            )
        })
    });
    h.settle(&app, win, &rx);
    for keyboard in [false, true] {
        for (i, name) in [(1, "Station B"), (0, "Station A"), (2, "Station C")] {
            select(win, "Pick a machine", name, i, keyboard);
            h.settle(&app, win, &rx);
        }
    }
    open_menu(win, "Pick a machine", false);
    win.simulate_keystrokes("escape");
    let tree = opener_tree(win);
    assert!(nodes(&tree).any(|a| a["label"] == "Pick a machine" && a["expanded"] == false));
}

#[gpui::test]
fn conversation_card_sends_the_chosen_option_and_date(cx: &mut TestAppContext) {
    for width in [420., 1280.] {
        for keyboard in [false, true] {
            let h = Harness::new();
            h.mode(Choices);
            let (app, win, rx) = h.open(cx, "/workspaces/w1/tasks/card", h.board().unwrap());
            win.simulate_resize(gpui::size(px(width), px(1600.)));
            let tree = h.settle(&app, win, &rx);
            if keyboard {
                assert!(focus(win, &tree, "Decimals"), "{:?}", names(&tree, "card"));
                win.simulate_keystrokes("right right");
            } else {
                ui::rows::click_option(win, "Decimals");
            }
            h.settle(&app, win, &rx);
            let tree = opener_tree(win);
            assert!(focus_matching(win, &tree, "Filter", true));
            win.simulate_input("Wri");
            let tree = opener_tree(win);
            assert!(!nodes(&tree).any(|v| v["label"] == "Reader"));
            pick_button(win, "Writer", keyboard);
            h.settle(&app, win, &rx);
            let tree = opener_tree(win);
            assert!(focus_matching(win, &tree, "Filter", true));
            win.simulate_keystrokes(if cfg!(target_os = "macos") {
                "cmd-a backspace"
            } else {
                "ctrl-a backspace"
            });
            h.settle(&app, win, &rx);
            for option in [
                "Middle",
                "First",
                "Last",
                "Reader",
                "Writer",
                "Later",
                "Now",
                "Blue",
                "Red",
                "Notify",
                "Risk",
                "Accept risk",
                "Review: choose date",
                "2027-01-01",
                "2027-01-16",
                "2027-01-31",
            ] {
                pick_button(win, option, keyboard);
                h.settle(&app, win, &rx);
            }
            for (part, value) in [("Hour", "03"), ("Minute", "04")] {
                if keyboard {
                    // The message also has a clock. Tab from the last day into
                    // the modal's own fields, just as a keyboard user would.
                    win.simulate_keystrokes("tab");
                    let tree = opener_tree(win);
                    let focus = tree["gpui_focus"].as_str().unwrap();
                    assert_eq!(tree["nodes"][focus]["aria"]["label"], part, "{part}");
                    win.simulate_keystrokes("down");
                    opener_tree(win);
                } else {
                    open_menu(win, part, false);
                }
                win.simulate_input(value);
                opener_tree(win);
                if keyboard {
                    win.simulate_keystrokes("enter");
                } else {
                    ui::rows::click_option(win, value);
                }
            }
            pick_button(win, "Apply", keyboard);
            h.settle(&app, win, &rx);
            let from = h.count();
            pick_button(win, "Send", keyboard);
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            let call = calls
                .iter()
                .find(|r| r.target.ends_with("/tasks/card/a2ui/actions"))
                .expect("card action");
            let body: Value = serde_json::from_slice(&call.body).unwrap();
            assert_eq!(body["messageId"], "question");
            assert_eq!(body["surfaceId"], "review");
            assert_eq!(
                body["dataModel"],
                json!({"who":["c"],"roles":["r2"],"priority":["p1"],"tags":["b","r"],"notify":true,"decimals":2.0,"risk":true,"when":"2027-01-31T03:04"})
            );
            win.update(|w, _| w.remove_window());
            let (app, win, rx) = h.open(cx, "/workspaces/w1/tasks/card", h.board().unwrap());
            win.simulate_resize(gpui::size(px(width), px(1600.)));
            let tree = h.settle(&app, win, &rx);
            for label in ["Last", "Reader", "Now", "Blue", "Red", "Notify"] {
                assert!(
                    nodes(&tree).any(|n| n["label"] == label && n["toggled"] == "True"),
                    "{label} {:?}",
                    nodes(&tree).find(|n| n["label"] == label)
                );
            }
            assert!(nodes(&tree).any(|n| n["label"] == "Decimals" && n["value"] == "2"));
            win.update(|w, _| w.remove_window());
        }
    }
}
#[gpui::test]
fn workspace_copy_sends_the_source(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        let (app, win, rx) = h.open(
            cx,
            "/teams/sample/team-workspaces/sample/settings",
            h.board().unwrap(),
        );
        win.simulate_resize(gpui::size(px(1350.), px(1450.)));
        h.settle(&app, win, &rx);
        for (i, name) in [
            (1, "Tester's Alpha"),
            (0, "Copy from a workspace…"),
            (2, "Tester's Delta"),
        ] {
            select(win, "From", name, i, keyboard);
        }
        let from = h.count();
        activate_named(win, "Copy");
        h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        assert_eq!(calls.len(), 1);
        let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
        assert_eq!(body["fromWorkspaceId"], "ws2", "{body}");
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn account_clock_choices_reach_the_request(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        let h = Harness::new();
        h.mode(Choices);
        let (app, win, rx) = h.open(cx, "/settings?tab=general", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1280.), px(960.)));
        h.settle(&app, win, &rx);
        let mut selected = "24h";
        for label in ["12h", "Browser", "24h", "12h"] {
            for reject in [true, false] {
                let from = h.count();
                if reject {
                    *h.state.lock().unwrap() = (Forbidden, true);
                }
                pick_button(win, label, keyboard);
                let tree = h.settle(&app, win, &rx);
                h.mode(Choices);
                let calls = writes(&h, from);
                assert_eq!(calls.len(), 1);
                assert!(calls[0].target.ends_with("/account/settings"));
                let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
                assert_eq!(body["display"]["timeFormat"], label.to_lowercase());
                if reject {
                    assert!(tree.to_string().contains("Access denied"));
                } else {
                    selected = label;
                }
                assert!(
                    nodes(&tree).any(|a| a["label"] == selected && a["toggled"] == "True"),
                    "{selected} {reject}"
                );
            }
        }
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn project_trigger_sends_an_issue_destination(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        let (app, win, rx) = h.open(cx, "/events/w1", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1280.), px(1050.)));
        h.settle(&app, win, &rx);
        activate_named(win, "TRIGGERS");
        activate_named(win, "Add trigger");
        select(win, "Create in", "Launch", 4, keyboard);
        assert!(nodes(&opener_tree(win)).any(|a| a["label"] == "Description"));
        select(win, "Create in", "First space", 0, keyboard);
        assert!(nodes(&opener_tree(win)).any(|a| a["label"] == "Instructions"));
        select(win, "Create in", "Launch", 4, keyboard);
        let tree = opener_tree(win);
        assert!(
            focus_matching(win, &tree, "Issue title", true),
            "{:?}",
            names(&tree, "issue")
        );
        win.simulate_input("Review");
        let from = h.count();
        activate_named(win, "Create trigger");
        h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        assert_eq!(calls.len(), 1);
        assert!(calls[0].target.ends_with("/events/w1/triggers"));
        let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
        assert_eq!(body["targetId"], "other", "{body}");
        assert_eq!(body["targetKind"], "project");
        assert_eq!(body["title"], "Review");
        assert!(body.get("workspaceId").is_none());
        win.update(|w, _| w.remove_window());
        let (app, win, rx) = h.open(cx, "/events/w1", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1280.), px(1050.)));
        h.settle(&app, win, &rx);
        activate_named(win, "TRIGGERS");
        activate_named(win, "Edit trigger: Review");
        let tree = opener_tree(win);
        assert!(
            nodes(&tree).any(|a| a["label"] == "Create in" && a["value"] == "Launch"),
            "{:?}",
            names(&tree, "project")
        );
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn edit_project_reloads_the_saved_appearance_and_text(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        let h = Harness::new();
        h.mode(Choices);
        let (app, win, rx) = h.open(cx, "/teams/sample/projects/sample", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1440.), px(1150.)));
        h.settle(&app, win, &rx);
        let edit = "Edit name, description, icon";
        activate_named(win, edit);
        h.settle(&app, win, &rx);
        let fields = [("Name", "Studio"), ("Summary", ""), ("Description", "")];
        for (field, _) in fields {
            let tree = opener_tree(win);
            assert!(focus_matching(win, &tree, field, true), "{field}");
            win.simulate_keystrokes("end");
            win.simulate_input("Review");
        }
        for chip in ["Book", "Sky"] {
            pick_button(win, chip, keyboard);
            assert!(nodes(&opener_tree(win)).any(|a| a["label"] == chip && a["toggled"] == "True"));
        }
        let from = h.count();
        activate_named(win, "Save");
        h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, "PATCH");
        assert!(calls[0].target.ends_with("/projects/sample"));
        let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
        assert_eq!(
            body,
            json!({"name":"StudioReview","summary":"Review","description":"Review","icon":"book","color":"sky","version":1})
        );
        activate_named(win, edit);
        let tree = h.settle(&app, win, &rx);
        for (field, original) in fields {
            assert_eq!(field_value(&tree, field), format!("{original}Review"));
        }
        for chip in ["Book", "Sky"] {
            assert!(nodes(&tree).any(|a| a["label"] == chip && a["toggled"] == "True"));
        }
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn inline_project_dates_reload_or_keep_the_previous_value(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        let h = Harness::new();
        h.mode(Choices);
        let (app, win, rx) = h.open(cx, "/teams/sample/projects/sample", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1280.), px(960.)));
        h.settle(&app, win, &rx);
        for (label, key) in [("Start date", "startDate"), ("Target date", "targetDate")] {
            for reject in [true, false] {
                let from = h.count();
                if reject {
                    *h.state.lock().unwrap() = (Forbidden, true);
                }
                if keyboard {
                    activate_named(win, &format!("{label}: none"));
                    win.simulate_keystrokes("enter");
                } else {
                    open_menu(win, label, false);
                    ui::rows::click_option(win, "Today");
                }
                let tree = h.settle(&app, win, &rx);
                h.mode(Choices);
                let calls = writes(&h, from);
                assert_eq!(calls.len(), 1, "{label}");
                let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
                let now = chrono::Local::now();
                assert_eq!(body[key], now.format("%Y-%m-%d").to_string(), "{body}");
                let value = if reject {
                    "none".to_owned()
                } else {
                    now.format("%b %-d, %Y").to_string()
                };
                assert!(
                    nodes(&tree).any(|a| a["label"] == format!("{label}: {value}")),
                    "{:?}",
                    names(&tree, label)
                );
                if reject {
                    assert!(tree.to_string().contains("Access denied"));
                }
            }
        }
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn machine_and_fork_launch_send_the_selected_agent(cx: &mut TestAppContext) {
    for width in [420., 1280.] {
        for keyboard in [false, true] {
            for spin in [false, true] {
                let h = Harness::new();
                h.mode(Choices);
                let path = if spin {
                    "/workspaces/w1"
                } else {
                    "/machines/w1#new-session"
                };
                let mut board = h.board().unwrap();
                board.tasks.truncate(1);
                let (app, win, rx) = h.open(cx, path, board);
                win.simulate_resize(gpui::size(px(width), px(1080.)));
                h.settle(&app, win, &rx);
                if spin {
                    if width == 420. {
                        open_menu(win, "Task actions", keyboard);
                    }
                    pick_button(win, "Spin up in a fork", keyboard);
                    h.settle(&app, win, &rx);
                    select(win, "Pick a machine", "Station C", 2, keyboard);
                } else {
                    open_menu(win, "Search workspaces", keyboard);
                    if keyboard {
                        win.simulate_keystrokes("down down down enter");
                    } else {
                        ui::rows::click_option(win, "Middle space");
                    }
                }
                h.settle(&app, win, &rx);
                for name in ["Add an agent", "Reviewer", "Thorough", "High", "Implement"] {
                    pick_button(win, name, keyboard);
                    let tree = h.settle(&app, win, &rx);
                    if !matches!(name, "Add an agent" | "Reviewer") {
                        assert!(
                            nodes(&tree).any(|v| v["label"] == name && v["selected"] == true),
                            "{name}"
                        );
                    }
                }
                if spin {
                    *h.state.lock().unwrap() = (Forbidden, true);
                    let from = h.count();
                    activate_named(win, "Spin up");
                    let tree = h.settle(&app, win, &rx);
                    let calls = writes(&h, from);
                    assert_eq!(calls.len(), 1);
                    assert!(calls[0].target.ends_with("/workspaces/w1/forks"));
                    assert!(tree.to_string().contains("Access denied"));
                    assert!(
                        nodes(&tree).any(|n| n["label"] == "Thorough" && n["selected"] == true)
                    );
                    h.mode(Choices);
                }
                let from = h.count();
                activate_named(win, if spin { "Spin up" } else { "Start Reviewer" });
                h.settle(&app, win, &rx);
                let calls = writes(&h, from);
                let paths = calls.iter().map(|r| r.target.as_str()).collect::<Vec<_>>();
                if spin {
                    assert_eq!(
                        paths,
                        [
                            "/api/v1/workspaces/w1/forks",
                            "/api/v1/workspaces/w1/tasks/t1/workspace",
                            "/api/v1/workspaces/branch/agent"
                        ]
                    );
                    assert_eq!(
                        serde_json::from_slice::<Value>(&calls[1].body).unwrap()["workspace"]["value"],
                        "branch"
                    );
                } else {
                    assert_eq!(paths, ["/api/v1/workspaces/w2/agent"]);
                }
                let body: Value = serde_json::from_slice(&calls.last().unwrap().body).unwrap();
                assert_eq!(body["machineId"], if spin { "C" } else { "w1" });
                assert_eq!(body["agent"], "review-bot");
                assert_eq!(body["mode"], "write");
                assert_eq!(body["model"], "deep");
                assert_eq!(body["effort"], "high");
                win.update(|w, _| w.remove_window());
            }
        }
    }
}
#[gpui::test]
fn task_agent_choices_survive_dismissal_and_save(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for (path, save, width) in [
            ("/workspaces/w1/tasks/new", "Create task", 1280.),
            ("/workspaces/w1/tasks/t1/edit", "Save task", 1280.),
            ("/workspaces/w1/tasks/new", "Create task", 420.),
            ("/workspaces/w1/tasks/t1/edit", "Save task", 420.),
            ("/pano", "Send", 1280.),
        ] {
            let h = Harness::new();
            h.mode(Choices);
            let mut board = h.board().unwrap();
            board.spaces[0].agents=vec![
                crate::records::agent(&json!({"agent":"base","title":"Planner"})).unwrap(),
                crate::records::agent(&json!({"agent":"review-bot","title":"Reviewer",
                  "models":{"canSet":true,"models":[{"id":"fast","name":"Swift"},{"id":"deep","name":"Thorough"}]},
                  "effort":{"canSet":true,"efforts":[{"id":"low","name":"Low"},{"id":"high","name":"High"}]},
                  "mode":{"modes":[{"id":"read","name":"Inspect"},{"id":"write","name":"Implement"}]}
                })).unwrap()
            ];
            let input = if path == "/pano" {
                board.spaces[0].name = "supervisor".into();
                board.spaces[0].connected = true;
                "Message supervisor"
            } else {
                "Instructions"
            };
            let agents = board.spaces[0].agents.clone();
            let (app, win, rx) = h.open(cx, path, board);
            win.simulate_resize(gpui::size(px(width), px(940.)));
            let tree = h.settle(&app, win, &rx);
            assert!(focus_matching(win, &tree, input, true));
            win.simulate_input("Review");
            if save == "Save task" {
                pick_button(
                    win,
                    if width == 420. {
                        "Switch assignee"
                    } else {
                        "AGENT"
                    },
                    keyboard,
                );
            }
            open_menu(win, "Default", keyboard);
            for name in [
                "Reviewer · over ACP · running",
                "Thorough",
                "High",
                "Implement",
            ] {
                pick_button(win, name, keyboard);
                assert!(
                    nodes(&opener_tree(win)).any(|v| v["label"] == name && v["selected"] == true),
                    "{name}"
                );
            }
            open_menu(win, "Default", keyboard);
            let tree = opener_tree(win);
            assert!(
                nodes(&tree).any(|a| a["label"]
                    .as_str()
                    .is_some_and(|s| s.contains("Thorough · High · Implement"))
                    && a["expanded"] == false),
                "{:?}",
                names(&tree, path)
            );
            let from = h.count();
            activate_named(win, save);
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            let call = calls
                .iter()
                .find(|r| r.target.contains("/tasks"))
                .expect(save);
            let body: Value = serde_json::from_slice(&call.body).unwrap();
            for (key, value) in [
                ("chosenAgent", "review-bot"),
                ("chosenModel", "deep"),
                ("chosenEffort", "high"),
                ("chosenMode", "write"),
                ("assignee", "agent"),
            ] {
                assert_eq!(body["task"][key], value, "{path} {body}");
            }
            win.update(|w, _| w.remove_window());
            let mut board = h.board().unwrap();
            board.spaces[0].agents = agents;
            let (app, win, rx) = h.open(cx, "/workspaces/w1/tasks/t1/edit", board);
            win.simulate_resize(gpui::size(px(width), px(940.)));
            let tree = h.settle(&app, win, &rx);
            assert!(
                nodes(&tree).any(|a| a["label"]
                    .as_str()
                    .is_some_and(|s| s.contains("Thorough · High · Implement"))),
                "{path} {width} {:?}",
                names(&tree, path)
            );
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn new_task_taker_and_assignment_reach_the_request(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        for (option, id) in [
            ("middle-space, No agent running", "w2"),
            ("New fork, Made with the task", "branch"),
        ] {
            let mut board = h.board().unwrap();
            board.spaces[1].parent = "w1".into();
            let (app, win, rx) = h.open(cx, "/workspaces/w1/tasks/new", board);
            win.simulate_resize(gpui::size(px(1280.), px(940.)));
            let tree = h.settle(&app, win, &rx);
            assert!(focus_matching(win, &tree, "Instructions", true));
            win.simulate_input("Review");
            open_menu(win, "Fork", keyboard);
            pick_button(win, option, keyboard);
            pick_button(win, "HUMAN", keyboard);
            let from = h.count();
            activate_named(win, "Create task");
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            let call = calls
                .iter()
                .find(|r| r.target.ends_with(&format!("/workspaces/{id}/tasks")))
                .expect("selected fork");
            let body: Value = serde_json::from_slice(&call.body).unwrap();
            assert_eq!(body["task"]["assignee"], "human");
            assert!(body["task"]["chosenAgent"].is_null());
            win.update(|w, _| w.remove_window());
        }
    }
}
