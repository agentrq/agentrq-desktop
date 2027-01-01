// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

#[gpui::test]
fn analytics_filters_and_calendar_reach_both_reports(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        for path in ["/analytics", "/workspaces/w1/analytics"] {
            for width in [1280., 420.] {
                let (app, win, rx) = h.open(cx, path, h.board().unwrap());
                win.simulate_resize(gpui::size(px(width), px(1500.)));
                h.settle(&app, win, &rx);
                for (name, query) in [
                    ("1D", "range=1d"),
                    ("WK", "range=week"),
                    ("30D", "range=30d"),
                    ("MO", "range=month"),
                    ("7D", "range=7d"),
                    ("MIN", "aggregate=min"),
                    ("MAX", "aggregate=max"),
                    ("P50", "aggregate=p50"),
                ] {
                    let from = h.count();
                    pick_button(win, name, keyboard);
                    h.settle(&app, win, &rx);
                    let seen = h.server.seen.lock().unwrap();
                    assert!(
                        seen[from..]
                            .iter()
                            .any(|r| r.target.contains("/stats/latency?")
                                && r.target.contains(query)),
                        "{name} {width}"
                    );
                }
                pick_button(win, "CUST", keyboard);
                let from = h.count();
                for field in ["From mm/dd/yyyy", "To mm/dd/yyyy"] {
                    open_menu(win, field, keyboard);
                    if keyboard {
                        win.simulate_keystrokes("enter");
                    } else {
                        ui::rows::click_option(win, "Today");
                    }
                    let tree = h.settle(&app, win, &rx);
                    let label = format!(
                        "{} {}",
                        field.split_once(' ').unwrap().0,
                        chrono::Local::now().format("%m/%d/%Y")
                    );
                    assert!(nodes(&tree).any(|v| v["label"] == label), "{label} {width}");
                }
                let day = chrono::Local::now()
                    .date_naive()
                    .and_time(chrono::NaiveTime::MIN)
                    .and_utc()
                    .timestamp();
                let query = format!("range=custom&from={day}&to={day}");
                for route in ["/stats?", "/stats/latency?"] {
                    assert!(
                        h.server.seen.lock().unwrap()[from..]
                            .iter()
                            .any(|r| r.target.contains(route) && r.target.contains(&query)),
                        "{route} {query}"
                    );
                }
                win.update(|w, _| w.remove_window());
            }
        }
    }
}
#[gpui::test]
fn detail_choices_reload_or_explain_refusal(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for (path, width) in [
            ("/workspaces/w1/tasks/t1", 1280.),
            ("/tasks/active/w1/t1", 420.),
            ("/tasks/active/w1/t1", 1280.),
            ("/pano/chat/w1/t1", 1280.),
        ] {
            for control in [
                "Change Task Status",
                "Wait for a task",
                "Add a task that needs this task",
                "Emoji",
                "React",
            ] {
                let h = Harness::new();
                for denied in [true, false] {
                    h.mode(Choices);
                    let reverse = control == "Add a task that needs this task";
                    let mut board = h.board().unwrap();
                    if reverse {
                        board.tasks[1].key.space = "w2".into();
                    }
                    let (app, win, rx) = h.open(cx, path, board);
                    win.simulate_resize(gpui::size(px(width), px(900.)));
                    h.settle(&app, win, &rx);
                    if reverse || control == "Wait for a task" {
                        open_menu(win, "Links", keyboard);
                    }
                    open_menu(win, control, keyboard);
                    let tree = h.settle(&app, win, &rx);
                    if denied {
                        *h.state.lock().unwrap() = (Forbidden, true);
                    }
                    let from = h.count();
                    let (endpoint, pointer, value) = match control {
                        "Change Task Status" => {
                            if keyboard {
                                win.simulate_keystrokes("down down enter");
                            } else {
                                ui::rows::click_option(win, "completed");
                            }
                            ("status", "/status/value", "completed")
                        }
                        "Wait for a task" | "Add a task that needs this task" => {
                            let opener = win.debug_bounds(control).unwrap();
                            let menu = win.debug_bounds("linked-task-menu").unwrap();
                            let links = win.debug_bounds("links-bar").unwrap();
                            if links.size.width == px(208.) {
                                assert_eq!(menu.right(), opener.right());
                            } else {
                                assert_eq!(menu.left(), opener.left());
                            }
                            assert_eq!(menu.top(), opener.bottom() + px(8.));
                            assert!(nodes(&tree).any(|a| a["role"] == "ListBoxOption"
                                && a["label"].as_str().unwrap().starts_with("2 North")));
                            if keyboard {
                                win.simulate_keystrokes("enter");
                            } else {
                                let center = win.debug_bounds("blocker-option-0").unwrap().center();
                                win.simulate_mouse_move(center, None, Default::default());
                                assert!(
                                    nodes(&opener_tree(win)).any(|a| a["role"] == "ListBoxOption"
                                        && a["selected"] == true
                                        && a["label"].as_str().unwrap().starts_with("2 North"))
                                );
                                win.simulate_click(center, Default::default());
                            }
                            (
                                "blockers",
                                "/addTaskIds/0",
                                if reverse { "t1" } else { "t2" },
                            )
                        }
                        _ => {
                            pick_button(win, "React 🎉", keyboard);
                            if control == "Emoji" {
                                assert!(nodes(&opener_tree(win)).any(|a| a["value"] == "🎉"));
                                activate_named(win, "Send Message");
                            }
                            ("respond", "/response/text", "🎉")
                        }
                    };
                    let tree = h.settle(&app, win, &rx);
                    let calls = writes(&h, from);
                    let owner = if reverse {
                        "w2/tasks/t2"
                    } else {
                        "w1/tasks/t1"
                    };
                    let target = format!("/api/v1/workspaces/{owner}/{endpoint}");
                    let call = calls
                        .iter()
                        .find(|r| r.target == target)
                        .unwrap_or_else(|| {
                            panic!("{control} {keyboard} {width} {:?}", names(&tree, path))
                        });
                    assert_eq!(
                        serde_json::from_slice::<Value>(&call.body)
                            .unwrap()
                            .pointer(pointer),
                        Some(&json!(value))
                    );
                    if denied {
                        let toast = win.update(|_, cx| app.read(cx).toast.clone());
                        assert!(
                            toast.as_ref().is_some_and(|s| s.contains("Access denied")),
                            "{control} {toast:?}"
                        );
                        assert!(!nodes(&tree).any(|a| {
                            a["label"]
                                .as_str()
                                .is_some_and(|s| s.ends_with("reacted 🎉"))
                        }));
                    }
                    h.mode(Choices);
                    deliver(&app, win, Update::Board(h.board().unwrap()));
                    win.update(|_, cx| {
                        app.update(cx, |d, _| d.dispatch(Command::Open(Key::from_path(path))))
                    });
                    let tree = h.settle(&app, win, &rx);
                    match endpoint {
                        "status" => assert!(
                            nodes(&tree).any(|a| a["label"] == "Change Task Status"
                                && a["value"] == if denied { "notstarted" } else { "completed" }),
                            "{:?}",
                            nodes(&tree).find(|a| a["label"] == "Change Task Status")
                        ),
                        "blockers" => {
                            let remove = if reverse {
                                "2 North no longer waits on this task"
                            } else {
                                "Stop waiting on 2 North"
                            };
                            assert_eq!(
                                nodes(&tree).any(|a| a["label"] == remove),
                                !denied,
                                "{:?}",
                                names(&tree, path)
                            );
                            if !denied {
                                for refuse in [true, false] {
                                    *h.state.lock().unwrap() = if refuse {
                                        (Forbidden, true)
                                    } else {
                                        (Choices, false)
                                    };
                                    let from = h.count();
                                    open_menu(win, remove, keyboard);
                                    let tree = h.settle(&app, win, &rx);
                                    let calls = writes(&h, from);
                                    let call =
                                        calls.iter().find(|r| r.target == target).expect("remove");
                                    assert_eq!(
                                        serde_json::from_slice::<Value>(&call.body).unwrap()["removeTaskIds"],
                                        json!([value])
                                    );
                                    assert_eq!(nodes(&tree).any(|a| a["label"] == remove), refuse);
                                    if refuse {
                                        assert!(
                                            win.update(|_, cx| app.read(cx).toast.clone())
                                                .unwrap()
                                                .contains("Access denied")
                                        );
                                    }
                                }
                            }
                        }
                        _ => assert_eq!(
                            nodes(&tree).any(|a| a["label"]
                                .as_str()
                                .is_some_and(|s| s.ends_with("reacted 🎉"))),
                            !denied,
                            "{control}"
                        ),
                    }
                    win.update(|w, _| w.remove_window());
                }
            }
        }
    }
}

#[gpui::test]
fn task_view_selection_preserves_the_workspace(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        for width in [420., 1280.] {
            for path in ["/tasks/active", "/workspaces/w1"] {
                let (app, win, rx) = h.open(cx, path, h.board().unwrap());
                win.simulate_resize(gpui::size(px(width), px(860.)));
                h.settle(&app, win, &rx);
                for (name, id) in [
                    ("Completed", "completed"),
                    ("Ongoing", "ongoing"),
                    ("Pending on Me", "pending"),
                    ("Not Started", "notstarted"),
                    ("Active", "active"),
                ] {
                    if width == 420. {
                        open_menu(win, "Filters", keyboard);
                    }
                    pick_button(win, name, keyboard);
                    h.settle(&app, win, &rx);
                    let expected = if path.starts_with("/tasks") {
                        format!("/tasks/{id}")
                    } else {
                        format!("{path}?filter={id}")
                    };
                    assert_eq!(
                        win.update(|_, cx| app.read(cx).path.clone()),
                        expected,
                        "{keyboard} {width}"
                    );
                }
                win.update(|w, _| w.remove_window());
            }
        }
    }
}

#[gpui::test]
fn pano_composer_submits_schedule_blocker_and_event(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for repeated in [true, false] {
            let h = Harness::new();
            h.mode(Choices);
            let mut board = h.board().unwrap();
            board.spaces[0].name = "supervisor".into();
            board.spaces[0].connected = true;
            let (app, win, rx) = h.open(cx, "/pano", board);
            win.simulate_resize(gpui::size(px(1280.), px(900.)));
            let tree = h.settle(&app, win, &rx);
            assert!(focus_matching(win, &tree, "Message supervisor", true));
            win.simulate_input("Review");
            open_menu(win, "On completion", keyboard);
            select(win, "Event", "last_event", 3, keyboard);
            win.simulate_keystrokes("escape");
            if repeated {
                open_menu(win, "Schedule", keyboard);
                pick_button(win, "Repeated", keyboard);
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
            } else {
                open_menu(win, "Wait for", keyboard);
                h.settle(&app, win, &rx);
                if keyboard {
                    win.simulate_keystrokes("down enter");
                } else {
                    let center = win.debug_bounds("blocker-option-1").unwrap().center();
                    win.simulate_mouse_move(center, None, Default::default());
                    assert!(nodes(&opener_tree(win)).any(|a| {
                        a["selected"] == true
                            && a["label"]
                                .as_str()
                                .is_some_and(|s| s.starts_with("2 North"))
                    }));
                    win.simulate_click(center, Default::default());
                }
            }
            win.simulate_keystrokes("escape");
            let from = h.count();
            activate_named(win, "Send");
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            let call = calls
                .iter()
                .find(|r| r.target.ends_with("/workspaces/w1/tasks"))
                .expect("supervisor");
            let body: Value = serde_json::from_slice(&call.body).unwrap();
            assert_eq!(body["task"]["eventId"], "e3");
            if repeated {
                assert_eq!(body["task"]["cronSchedule"], "0 * * * *");
            } else {
                assert_eq!(body["blockerTaskIds"], json!(["t2"]));
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn pano_paper_and_sharing_choices(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for path in ["/pano", "/pano/w1"] {
            for denied in [true, false] {
                let h = Harness::new();
                h.mode(Choices);
                let (app, win, rx) = h.open(cx, path, h.board().unwrap());
                win.simulate_resize(gpui::size(px(1280.), px(1024.)));
                h.settle(&app, win, &rx);
                if path == "/pano" {
                    for label in ["Sky blue", "Golden amber", "Canary yellow", "All"] {
                        pick_button(win, label, keyboard);
                        let tree = h.settle(&app, win, &rx);
                        assert!(
                            nodes(&tree).any(|n| n["label"] == label && n["toggled"] == "True"),
                            "{label}"
                        );
                        assert_eq!(
                            nodes(&tree).any(|n| n["label"] == "Color"),
                            matches!(label, "Canary yellow" | "All"),
                            "{label}"
                        );
                    }
                }
                if denied {
                    *h.state.lock().unwrap() = (Forbidden, true);
                }
                let from = h.count();
                if path == "/pano" {
                    if keyboard {
                        activate_named(win, "Color");
                    } else {
                        open_menu(win, "Color-w1", false);
                    }
                    if keyboard {
                        win.simulate_keystrokes("end enter");
                    } else {
                        ui::rows::click_option(win, "Golden amber");
                    }
                } else {
                    pick_button(win, "Share with North", keyboard);
                }
                let tree = h.settle(&app, win, &rx);
                let calls = writes(&h, from);
                let call = calls
                    .iter()
                    .find(|r| r.method == "PUT")
                    .unwrap_or_else(|| panic!("{path}: {:?}", names(&tree, path)));
                let body: Value = serde_json::from_slice(&call.body).unwrap();
                if path == "/pano" {
                    assert!(call.target.ends_with("/pano/w1"));
                    assert_eq!(body["color"], "amber");
                } else {
                    assert!(call.target.ends_with("/pano/w1/shares/sample"));
                    assert_eq!(body["version"], 1);
                }
                if denied {
                    let toast = win.update(|_, cx| app.read(cx).toast.clone());
                    assert!(
                        toast.as_ref().is_some_and(|s| s.contains("Access denied")),
                        "{path} {toast:?}"
                    );
                }
                h.mode(Choices);
                win.update(|w, _| w.remove_window());
                let (app, win, rx) = h.open(cx, path, h.board().unwrap());
                win.simulate_resize(gpui::size(px(1280.), px(1024.)));
                let tree = h.settle(&app, win, &rx);
                if path == "/pano" {
                    if keyboard {
                        activate_named(win, "Color");
                    } else {
                        open_menu(win, "Color-w1", false);
                    }
                    let label = if denied {
                        "Canary yellow"
                    } else {
                        "Golden amber"
                    };
                    assert!(
                        nodes(&opener_tree(win))
                            .any(|v| v["label"] == label && v["toggled"] == "True"),
                        "{label}"
                    );
                } else {
                    let label = if denied {
                        "Share with North"
                    } else {
                        "Stop sharing with North"
                    };
                    assert!(nodes(&tree).any(|v| v["label"] == label), "{label}");
                }
                win.update(|w, _| w.remove_window());
            }
        }
    }
}
#[gpui::test]
fn custom_agent_edit_preserves_the_id_and_arguments(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for width in [1280., 420.] {
            let h = Harness::new();
            h.mode(Choices);
            let (app, win, rx) = h.open(cx, "/machines/w1", h.board().unwrap());
            win.simulate_resize(gpui::size(px(width), px(1420.)));
            h.settle(&app, win, &rx);
            pick_button(win, "Custom Agents", keyboard);
            pick_button(win, "Edit review-bot", keyboard);
            let tree = opener_tree(win);
            assert_eq!(field_value(&tree, "ID"), "review-bot");
            assert!(focus_matching(win, &tree, "Command", true));
            win.simulate_keystrokes("end");
            win.simulate_input(" --verbose");
            let from = h.count();
            pick_button(win, "Save agent", keyboard);
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            let call = calls
                .iter()
                .find(|r| r.target.ends_with("/machines/w1/custom-agents/review-bot"))
                .expect("custom agent");
            let body: Value = serde_json::from_slice(&call.body).unwrap();
            assert_eq!(body["name"], "Reviewer");
            assert_eq!(body["command"], json!(["review", "--stdio", "--verbose"]));
            win.update(|w, _| w.remove_window());
            let (app, win, rx) = h.open(cx, "/machines/w1", h.board().unwrap());
            win.simulate_resize(gpui::size(px(width), px(1420.)));
            h.settle(&app, win, &rx);
            pick_button(win, "Custom Agents", keyboard);
            pick_button(win, "Edit review-bot", keyboard);
            assert!(field_value(&opener_tree(win), "Command").ends_with("--verbose"));
            win.update(|w, _| w.remove_window());
        }
    }
}
#[gpui::test]
fn reply_choices_configure_handoff_and_fork(cx: &mut TestAppContext) {
    for width in [420., 1280.] {
        for keyboard in [false, true] {
            for action in ["handoff", "configure", "fork", "mode"] {
                for denied in [true, false] {
                    let h = Harness::new();
                    h.mode(Choices);
                    let mut board = h.board().unwrap();
                    board.tasks[0].human = false;
                    board.tasks[0].status = "ongoing".into();
                    board.spaces[0].connected = true;
                    board.spaces[0].agents=[("base","Planner"),("review-bot","Reviewer")].map(|(agent,title)|
       crate::records::agent(&json!({"agent":agent,"title":title,
                  "models":{"canSet":true,"currentModel":"fast","models":[{"id":"fast","name":"Swift"},{"id":"deep","name":"Thorough"}]},
                  "effort":{"canSet":true,"currentEffort":"low","efforts":[{"id":"low","name":"Low"},{"id":"high","name":"High"}]},
                  "mode":{"currentMode":"read","modes":[{"id":"read","name":"Inspect"},{"id":"write","name":"Implement"}]}
       })).unwrap()).to_vec();
                    let path = "/tasks/active/w1/t1";
                    let (app, win, rx) = h.open(cx, path, board);
                    win.simulate_resize(gpui::size(px(width), px(920.)));
                    let tree = h.settle(&app, win, &rx);
                    let from = h.count();
                    if denied {
                        *h.state.lock().unwrap() = (Forbidden, true);
                    }
                    match action {
                        "fork" => pick_button(win, "Fork into a new task from here", keyboard),
                        "mode" => {
                            let label = nodes(&tree)
                                .filter_map(|a| a["label"].as_str())
                                .find(|s| s.starts_with("Type instructions"))
                                .unwrap();
                            assert!(focus_matching(win, &tree, label, true));
                            win.simulate_input("/mode");
                            opener_tree(win);
                            if keyboard {
                                win.simulate_keystrokes("down down enter");
                            } else {
                                ui::rows::click_option(win, "/mode write");
                            }
                            activate_named(win, "Send Message");
                        }
                        _ => {
                            open_menu(win, "agent-chip", keyboard);
                            if action == "handoff" {
                                pick_button(win, "Reviewer · over ACP · running", keyboard);
                            }
                            pick_button(win, "Thorough", keyboard);
                            pick_button(win, "High", keyboard);
                            open_menu(win, "agent-chip", keyboard);
                            if action == "handoff" {
                                assert_eq!(writes(&h, from).len(), 0);
                                activate_named(win, "Hand the task over");
                            }
                        }
                    }
                    let tree = h.settle(&app, win, &rx);
                    let calls = writes(&h, from);
                    assert!(
                        !calls.is_empty(),
                        "{action} {keyboard} {:?}",
                        names(&tree, path)
                    );
                    let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
                    match action {
                        "fork" => {
                            assert!(calls[0].target.ends_with("/tasks/t1/fork"));
                            assert_eq!(body["messageId"], "m");
                            assert_eq!(
                                win.update(|_, cx| app.read(cx).path.clone()),
                                if denied {
                                    path
                                } else {
                                    "/workspaces/w1/tasks/forked"
                                }
                            );
                        }
                        "mode" => {
                            assert!(calls[0].target.ends_with("/tasks/t1/respond"));
                            assert_eq!(
                                body["response"]["text"].as_str().unwrap().trim(),
                                "/mode write"
                            );
                        }
                        "handoff" => {
                            assert!(calls[0].target.ends_with("/tasks/t1/handoff"));
                            assert_eq!(body["agent"], "review-bot");
                            assert_eq!(body["model"], "deep");
                            assert_eq!(body["effort"], "high");
                            assert_eq!(
                                nodes(&tree).any(|v| v["label"] == "Hand the task over"),
                                denied
                            );
                        }
                        _ => {
                            assert!(calls[0].target.ends_with("/workspaces/w1/agent/model"));
                            assert_eq!(body["agent"], "base");
                            assert_eq!(body["modelId"], "deep");
                            if !denied {
                                assert!(calls[1].target.ends_with("/workspaces/w1/agent/effort"));
                                let body: Value = serde_json::from_slice(&calls[1].body).unwrap();
                                assert_eq!(body["agent"], "base");
                                assert_eq!(body["effort"], "high");
                            }
                            let expected = if denied {
                                "Swift · Low"
                            } else {
                                "Thorough · High"
                            };
                            assert!(
                                nodes(&tree).any(|v| v["label"]
                                    .as_str()
                                    .is_some_and(|s| s.ends_with(expected))),
                                "{expected} {:?}",
                                names(&tree, path)
                            );
                        }
                    }
                    if denied {
                        let toast = win.update(|_, cx| app.read(cx).toast.clone());
                        assert!(
                            toast.as_ref().is_some_and(|s| s.contains("Access denied")),
                            "{action} {toast:?}"
                        );
                    }
                    win.update(|w, _| w.remove_window());
                }
            }
        }
    }
}
#[gpui::test]
fn refused_report_restores_the_previous_range_and_can_retry(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for path in ["/analytics", "/workspaces/w1/analytics"] {
            let h = Harness::new();
            h.mode(Choices);
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1280.), px(1250.)));
            h.settle(&app, win, &rx);
            pick_button(win, "30D", keyboard);
            h.settle(&app, win, &rx);
            h.mode(Forbidden);
            pick_button(win, "1D", keyboard);
            let tree = h.settle(&app, win, &rx);
            assert!(tree.to_string().contains("Access denied"));
            assert!(
                nodes(&tree).any(|a| a["label"] == "MAX"),
                "latency controls were lost"
            );
            h.mode(Choices);
            let from = h.count();
            pick_button(win, "MAX", keyboard);
            h.settle(&app, win, &rx);
            assert!(
                h.server.seen.lock().unwrap()[from..]
                    .iter()
                    .any(|r| r.target.ends_with("aggregate=max&range=30d"))
            );
            h.mode(Changed);
            pick_button(win, "MIN", keyboard);
            let tree = h.settle(&app, win, &rx);
            assert!(tree.to_string().contains("Latency access denied"));
            h.mode(Choices);
            let from = h.count();
            pick_button(win, "7D", keyboard);
            h.settle(&app, win, &rx);
            assert!(
                h.server.seen.lock().unwrap()[from..]
                    .iter()
                    .any(|r| r.target.ends_with("aggregate=max&range=7d"))
            );
            win.update(|w, _| w.remove_window());
        }
    }
}

pub(in super::super) fn review_card() -> Value {
    let components = vec![
        json!({"id":"root","component":"Column","children":["person","roles","priority","tags","notify","slider","sections","date","Send"]}),
        json!({"id":"roles","component":"ChoicePicker","label":"Roles","filterable":true,"variant":"multipleSelection",
                    "value":{"@path":"/roles"},"options":[{"label":"Writer","value":"r1"},{"label":"Reader","value":"r2"}]}),
        json!({"id":"priority","component":"ChoicePicker","displayStyle":"chips","label":"Priority",
                    "value":{"@path":"/priority"},"options":[{"label":"Later","value":"p2"},{"label":"Now","value":"p1"}]}),
        json!({"id":"tags","component":"ChoicePicker","displayStyle":"chips","variant":"multipleSelection","label":"Tags",
                    "value":{"@path":"/tags"},"options":[{"label":"Blue","value":"b"},{"label":"Red","value":"r"}]}),
        json!({"id":"notify","component":"CheckBox","label":"Notify","value":{"@path":"/notify"}}),
        json!({"id":"slider","component":"Slider","label":"Decimals","min":0,"max":4,"steps":4,"value":{"@path":"/decimals"}}),
        json!({"id":"sections","component":"Tabs","tabs":[{"title":"Why","child":"note"},{"title":"Risk","child":"confirm"}]}),
        json!({"id":"note","component":"Text","text":"Choose a reviewer."}),
        json!({"id":"confirm","component":"CheckBox","label":"Accept risk","value":{"@path":"/risk"}}),
        json!({"id":"person","component":"ChoicePicker","label":"Reviewer",
        "value":{"@path":"/who"},"options":[
            {"label":"First","value":"a"},{"label":"Middle","value":"b"},{"label":"Last","value":"c"}
        ]}),
        json!({"id":"date","component":"DateTimeInput","label":"Review",
                    "enableDate":true,"enableTime":true,"value":{"@path":"/when"}}),
        json!({"id":"Send","component":"Button","child":"label","action":{"event":{"name":"submit"}}}),
        json!({"id":"label","component":"Text","text":"Send"}),
    ];

    json!({"type":"a2ui","messages":[{"createSurface":{"surfaceId":"review","components":components,"dataModel":json!({"when":"2027-01-10T00:00","who":[],"roles":[],"tags":[],"priority":[],"notify":false,"decimals":0,"risk":false})}}]})
}

#[gpui::test]
fn pano_formats_the_selection_and_reloads_the_saved_draft(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        let h = Harness::new();
        h.mode(Choices);
        for saving in [true, false] {
            let (app, win, rx) = h.open(cx, "/pano/w1?edit=1", h.board().unwrap());
            win.simulate_resize(gpui::size(px(1280.), px(1220.)));
            let tree = h.settle(&app, win, &rx);
            let md = "Write in markdown";
            if saving {
                assert!(
                    focus_matching(win, &tree, md, true),
                    "{:?}",
                    names(&tree, "note")
                );
                win.simulate_keystrokes(if cfg!(target_os = "macos") {
                    "cmd-a"
                } else {
                    "ctrl-a"
                });
                for label in [
                    "Bold",
                    "Italic",
                    "Code",
                    "List",
                    "Checklist item",
                    "Sky blue",
                ] {
                    pick_button(win, label, keyboard);
                }
                let from = h.count();
                pick_button(win, "Save changes", keyboard);
                h.settle(&app, win, &rx);
                let calls = writes(&h, from);
                let call = calls
                    .iter()
                    .find(|r| r.target.ends_with("/pano/w1"))
                    .expect("update note");
                let body: Value = serde_json::from_slice(&call.body).unwrap();
                assert_eq!(body["color"], "blue");
                assert_eq!(body["markdown"], "- [ ] - **_`Body`_**");
            } else {
                assert_eq!(field_value(&tree, md), "- [ ] - **_`Body`_**");
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn queue_step_survives_refresh_or_shows_the_refusal(cx: &mut TestAppContext) {
    for workspace in [true, false] {
        for keyboard in [false, true] {
            for denied in [false, true] {
                let h = Harness::new();
                h.mode(Choices);
                let mut board = h.board().unwrap();
                board.tasks[1].order = 10.;
                let path = if workspace {
                    h.mode(Changed);
                    "/workspaces/w1?filter=notstarted"
                } else {
                    "/tasks/notstarted"
                };
                let (app, win, rx) = h.open(cx, path, board);
                win.simulate_resize(gpui::size(px(420.), px(840.)));
                h.settle(&app, win, &rx);
                if keyboard {
                    let tree = opener_tree(win);
                    assert!(focus(win, &tree, "1 North"), "{:?}", names(&tree, path));
                    win.simulate_keystrokes("tab");
                    let tree = opener_tree(win);
                    assert_eq!(
                        tree["nodes"][tree["gpui_focus"].as_str().unwrap()]["aria"]["label"],
                        "Task actions"
                    );
                    activate(win, 1);
                } else {
                    let mut center = win.debug_bounds("Task actions").unwrap().center();
                    center.y = win.debug_bounds("1 North").unwrap().center().y;
                    win.simulate_mouse_move(center, None, Default::default());
                    opener_tree(win);
                    win.simulate_click(center, Default::default());
                }
                h.mode(Choices);
                let from = h.count();
                if denied {
                    *h.state.lock().unwrap() = (Forbidden, true);
                }
                pick_button(
                    win,
                    if workspace { "Move Down" } else { "Move down" },
                    keyboard,
                );
                h.settle(&app, win, &rx);
                let calls = writes(&h, from);
                let call = calls
                    .iter()
                    .find(|r| r.target.ends_with("/tasks/t1/order"))
                    .expect("reorder");
                assert_eq!(
                    serde_json::from_slice::<Value>(&call.body).unwrap()["order"]["value"],
                    11.
                );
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
                    win.update(|_, cx| app.read(cx).board.tasks[0].order),
                    if denied { 0. } else { 11. }
                );
                win.update(|w, _| w.remove_window());
            }
        }
    }
}
#[gpui::test]
fn question_choices_keep_their_types_and_allow_retry(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for (mode, button, action) in [
            ("form", "Submit", "accept"),
            ("form", "Decline", "decline"),
            ("url", "I'm Done", "accept"),
            ("url", "Cancel", "cancel"),
        ] {
            let h = Harness::new();
            h.mode(Choices);
            let path = format!("/workspaces/w1/tasks/{mode}");
            let (app, win, rx) = h.open(cx, &path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(420.), px(1250.)));
            h.settle(&app, win, &rx);
            if button == "Submit" {
                for name in [
                    "Matt", "Gloss", "Medium", "Large", "Binding", "Cover", "Yes",
                ] {
                    pick_button(win, name, keyboard);
                    let tree = h.settle(&app, win, &rx);
                    assert!(
                        nodes(&tree).any(|n| n["label"] == name && n["toggled"] == "True"),
                        "{name}"
                    );
                }
            }
            for rejected in [true, false] {
                if rejected {
                    *h.state.lock().unwrap() = (Forbidden, true);
                } else {
                    h.mode(Choices);
                }
                let from = h.count();
                pick_button(win, button, keyboard);
                let tree = h.settle(&app, win, &rx);
                let calls = writes(&h, from);
                let call = calls
                    .iter()
                    .find(|r| r.target.ends_with(&format!("/tasks/{mode}/elicitation")))
                    .expect(button);
                let body: Value = serde_json::from_slice(&call.body).unwrap();
                assert_eq!(body["requestId"], "choice");
                assert_eq!(body["action"], action);
                if button == "Submit" {
                    assert_eq!(
                        body["content"],
                        json!({"paper":"Gloss","size":"l","extras":["b","c"],"delivery":true})
                    );
                } else {
                    assert!(body["content"].is_null());
                }
                if rejected {
                    assert!(nodes(&tree).any(|n| n["label"] == button));
                    assert!(win.update(|_, cx| {
                        app.read(cx)
                            .toast
                            .as_ref()
                            .is_some_and(|s| s.contains("Access denied"))
                    }));
                }
            }
            win.update(|w, _| w.remove_window());
            let (app, win, rx) = h.open(cx, &path, h.board().unwrap());
            let tree = h.settle(&app, win, &rx);
            assert!(!nodes(&tree).any(|n| n["label"] == button));
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn narrow_row_edit_and_delete_target_the_same_task(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for (path, edit, delete) in [
            ("/tasks/notstarted", "Edit", "Delete…"),
            ("/workspaces/w1", "Edit Task", "Delete Task"),
        ] {
            let h = Harness::new();
            for action in [edit, delete] {
                h.mode(Choices);
                let mut board = h.board().unwrap();
                board.tasks.truncate(1);
                let (app, win, rx) = h.open(cx, path, board);
                win.simulate_resize(gpui::size(px(420.), px(840.)));
                h.settle(&app, win, &rx);
                open_menu(win, "Task actions", keyboard);
                pick_button(win, action, keyboard);
                h.settle(&app, win, &rx);
                if action == edit {
                    assert_eq!(
                        win.update(|_, cx| app.read(cx).path.clone()),
                        "/workspaces/w1/tasks/t1/edit"
                    );
                } else {
                    for denied in [true, false] {
                        if denied {
                            *h.state.lock().unwrap() = (Forbidden, true);
                        } else {
                            h.mode(Choices);
                            open_menu(win, "Task actions", keyboard);
                            pick_button(win, delete, keyboard);
                        }
                        let from = h.count();
                        activate_named(win, "Delete");
                        h.settle(&app, win, &rx);
                        let calls = writes(&h, from);
                        assert!(calls.iter().any(|r| r.method == "DELETE"
                            && r.target.ends_with("/workspaces/w1/tasks/t1")));
                        if denied {
                            assert!(win.update(|_, cx| {
                                app.read(cx)
                                    .toast
                                    .as_ref()
                                    .is_some_and(|s| s.contains("Access denied"))
                            }));
                        }
                        h.mode(Choices);
                        assert_eq!(
                            h.board().unwrap().tasks.iter().any(|t| t.key.id == "t1"),
                            denied
                        );
                    }
                }
                win.update(|w, _| w.remove_window());
            }
        }
    }
}

#[gpui::test]
fn workspace_session_actions_leave_the_list_below_the_header(cx: &mut TestAppContext) {
    let h = Harness::new();
    for (width, opener) in [(1280., "Agent mode"), (420., "Workspace actions")] {
        let mut top = None;
        for count in 0..=2 {
            h.mode(if count == 0 { Normal } else { Choices });
            let mut board = h.board().unwrap();
            board.spaces[0].connected = true;
            board.spaces[0].agents = ["Planner","Reviewer"].into_iter().take(count).map(|name|
                crate::records::agent(&json!({"agent":name,"title":name,
                    "mode":{"currentMode":"read","modes":[{"id":"read","name":"Inspect","description":"Read files"},{"id":"write","name":"Implement","description":"Edit files"}]}
                })).unwrap()).collect();
            let (app, win, rx) = h.open(cx, "/workspaces/w1", board);
            win.simulate_resize(gpui::size(px(width), px(860.)));
            h.settle(&app, win, &rx);
            let y = win.debug_bounds("workspace-feed").unwrap().origin.y;
            assert_eq!(*top.get_or_insert(y), y);
            assert_eq!(
                win.debug_bounds("Open terminal").is_some(),
                count > 0 && width > 420.
            );
            assert_eq!(win.debug_bounds(opener).is_some(), count > 0);
            if count > 0 {
                let from = h.count();
                open_menu(win, opener, true);
                assert!(win.debug_bounds("Planner · Inspect").is_some());
                assert_eq!(
                    win.debug_bounds("Reviewer · Implement").is_some(),
                    count == 2
                );
                win.simulate_keystrokes("escape");
                opener_tree(win);
                assert!(win.debug_bounds("Planner · Inspect").is_none());
                open_menu(win, opener, false);
                pick_button(win, "Planner · Inspect", false);
                assert!(writes(&h, from).is_empty());
                open_menu(win, opener, true);
                if count == 2 {
                    pick_button(win, "Reviewer · Implement", false);
                } else {
                    let tree = opener_tree(win);
                    assert!(focus(win, &tree, "Planner · Inspect"));
                    win.simulate_keystrokes("down");
                    let tree = opener_tree(win);
                    let id = tree["gpui_focus"].as_str().unwrap();
                    assert_eq!(tree["nodes"][id]["aria"]["label"], "Planner · Implement");
                    activate(win, 1);
                }
                h.settle(&app, win, &rx);
                let calls = writes(&h, from);
                assert_eq!(calls.len(), 1, "width={width}, count={count}");
                assert!(calls[0].target.ends_with("/workspaces/w1/agent/mode"));
                let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
                assert_eq!(
                    body["agent"],
                    if count == 2 { "Reviewer" } else { "Planner" }
                );
                assert_eq!(body["mode"], "write");
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn list_rows_leave_eight_pixels_inside_both_hover_edges(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for (path, label, start, end, height) in [
        (
            "/tasks/active",
            "1 North",
            "task-content-t1",
            "task-content-t1",
            32.,
        ),
        (
            "/workspaces/w1",
            "First task",
            "task-content-t1",
            "task-content-t1",
            32.,
        ),
        (
            "/teams/sample/projects",
            "project-Studio",
            "project-start-Studio",
            "project-end-Studio",
            40.,
        ),
        (
            "/teams/sample/projects/sample?tab=issues&view=list",
            "ST-1 Sample issue",
            "issue-start-i1",
            "issue-end-i1",
            36.,
        ),
    ] {
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        win.simulate_resize(gpui::size(px(1280.), px(860.)));
        h.settle(&app, win, &rx);
        let row = win.debug_bounds(label).expect(label);
        let first = win.debug_bounds(start).expect(start);
        let last = win.debug_bounds(end).expect(end);
        assert_eq!(row.size.height, px(height), "{path}");
        assert_eq!(first.left() - row.left(), px(8.), "{path}");
        assert_eq!(row.right() - last.right(), px(8.), "{path}");
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn terminal_chip_uses_the_running_session(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(TerminalAgent);
    let mut board = h.board().unwrap();
    board.tasks[0].human = false;
    board.tasks[0].chosen = "claude-code".into();
    board.spaces[0].connected = true;
    board.spaces[0].agents =
        vec![crate::records::agent(&json!({"agent":"claude-code","name":"claude-code"})).unwrap()];
    let (app, win, rx) = h.open(cx, "/tasks/active/w1/t1", board);
    let tree = h.settle(&app, win, &rx);
    let label = nodes(&tree)
        .filter_map(|n| n["label"].as_str())
        .find(|s| s.starts_with("Agent: "));
    assert_eq!(label, Some("Agent: Claude Code · Opus · High"));
    let from = h.count();
    open_menu(win, "agent-chip", false);
    for name in ["Opus", "High"] {
        assert!(nodes(&opener_tree(win)).any(|n| n["label"] == name && n["selected"] == true));
    }
    pick_button(win, "Sonnet", false);
    pick_button(win, "Low", false);
    // Inspect the instant after dismissal, before either HTTP response
    // can be delivered. The terminal still shows its last accepted pair.
    win.update(|w, cx| {
        app.update(cx, |d, cx| {
            d.close_menu(&(), w, cx);
            assert!(d.work.terminal_sending());
            let agent = d
                .picker_agent("w1", "claude-code", crate::agent_picker::Purpose::Reply)
                .unwrap();
            assert_eq!((&*agent.model, &*agent.effort), ("opus", "high"));
        })
    });
    let tree = h.settle(&app, win, &rx);
    assert!(!win.update(|_, cx| app.read(cx).work.terminal_sending()));
    assert!(nodes(&tree).any(|n| n["label"] == "Agent: Claude Code · Sonnet · Low"));
    assert!(!nodes(&tree).any(|n| n["label"] == "waiting for the agent"));
    let calls = writes(&h, from);
    assert_eq!(calls.len(), 2);
    for (path, expected) in [
        ("/agent/model", json!({"modelId":"sonnet"})),
        ("/agent/effort", json!({"effort":"low"})),
    ] {
        let call = calls.iter().find(|r| r.target.ends_with(path)).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&call.body).unwrap(),
            expected
        );
    }
    open_menu(win, "agent-chip", true);
    pick_button(win, "Opus", true);
    *h.state.lock().unwrap() = (Forbidden, true);
    open_menu(win, "agent-chip", true);
    let tree = h.settle(&app, win, &rx);
    assert!(nodes(&tree).any(|n| n["label"] == "Agent: Claude Code · Sonnet · Low"));
    let calls = h.server.seen.lock().unwrap();
    assert_eq!(
        calls
            .iter()
            .filter(|r| r.target.ends_with("/w1/session"))
            .count(),
        1
    );
    let models: Vec<_> = calls
        .iter()
        .filter(|r| r.target.contains("/acp-models"))
        .collect();
    assert_eq!(models.len(), 1);
    assert!(
        models[0].target.contains("machineId=station")
            && models[0].target.contains("agent=claude-acp")
    );
}

#[gpui::test]
fn terminal_chip_forms_keep_their_own_pick(cx: &mut TestAppContext) {
    for (path, expected) in [
        ("/workspaces/w1/tasks/new", "Opus · High"),
        ("/workspaces/w1/tasks/new?fork=new", "Opus · High"),
        ("/workspaces/w2/tasks/new?fork=w1", "Opus · High"),
        ("/workspaces/w1/tasks/t1/edit", "Sonnet · Medium"),
        ("/pano", "Opus · High"),
    ] {
        let h = Harness::new();
        h.mode(TerminalAgent);
        let mut board = h.board().unwrap();
        let space = &mut board.spaces[0];
        space.name = "supervisor".into();
        if path.contains("fork=w1") {
            space.parent = "w2".into();
        }
        space.connected = true;
        space.agents = vec![
            crate::records::agent(&json!({"agent":"claude-code","name":"claude-code"})).unwrap(),
        ];
        let (app, win, rx) = h.open(cx, path, board);
        win.simulate_resize(gpui::size(px(1280.), px(940.)));
        let tree = h.settle(&app, win, &rx);
        let label = nodes(&tree)
            .filter_map(|n| n["label"].as_str())
            .find(|s| s.starts_with("Agent: "));
        assert_eq!(
            label,
            Some(format!("Agent: Claude Code · {expected}").as_str()),
            "{path}"
        );
        let from = h.count();
        // The first model is also called Default. Click the original trigger.
        let trigger = win.debug_bounds("Default").unwrap();
        let center = trigger.center();
        win.simulate_click(center, Default::default());
        pick_button(win, "Low", false);
        win.simulate_click(center, Default::default());
        let tree = h.settle(&app, win, &rx);
        assert!(
            nodes(&tree).any(|n| n["label"].as_str().is_some_and(|s| s.ends_with(" · Low"))),
            "{path} {:?}",
            names(&tree, path)
        );
        let updated = win.debug_bounds("Default").unwrap();
        assert_eq!(trigger.origin, updated.origin);
        assert_eq!(trigger.size.height, updated.size.height);
        assert!(writes(&h, from).is_empty());
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn terminal_chip_fetches_aliases_only_while_visible(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(TerminalAgent);
    let mut board = h.board().unwrap();
    board.spaces[0].connected = true;
    board.tasks[0].human = true;
    let (app, win, rx) = h.open(cx, "/tasks/active/w1/t1", board);
    let tree = h.settle(&app, win, &rx);
    assert!(!nodes(&tree).any(|n| {
        n["label"]
            .as_str()
            .is_some_and(|s| s.starts_with("Agent: "))
    }));
    assert!(
        !h.server
            .requests()
            .iter()
            .any(|r| r.target.contains("/acp-models"))
    );
    win.update(|_, cx| {
        app.update(cx, |d, cx| {
            d.board.tasks[0].human = false;
            cx.notify();
        })
    });
    let tree = h.settle(&app, win, &rx);
    assert!(nodes(&tree).any(|n| n["label"] == "Agent: Claude Code · Opus · High"));
    let calls = h.server.requests();
    assert_eq!(
        calls
            .iter()
            .filter(|r| r.target.contains("/acp-models"))
            .count(),
        1
    );
    assert_eq!(
        calls
            .iter()
            .filter(|r| r.target.ends_with("/w1/session"))
            .count(),
        1
    );
}
