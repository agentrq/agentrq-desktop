// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

#[gpui::test]
fn issue_edits_and_work_use_record_ids(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for edit in [true, false] {
            let h = Harness::new();
            h.mode(Choices);
            let path = "/teams/sample/issues/ST-1";
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1500.), px(1300.)));
            h.settle(&app, win, &rx);
            activate_named(
                win,
                if edit {
                    "Edit issue"
                } else {
                    "Work on it in my workspace"
                },
            );
            h.settle(&app, win, &rx);
            if edit {
                select(win, "Project", "Launch", 1, keyboard);
                h.settle(&app, win, &rx);
                select(win, "Milestone", "Pilot", 1, keyboard);
                select(win, "Parent issue", "ST-2 · Planning", 1, keyboard);
                select(win, "Status", "Blocked", 3, keyboard);
                select(win, "Priority", "High", 1, keyboard);
                select(win, "Assignee", "Robin", 2, keyboard);
                choose_day(win, "Due date", keyboard);
            } else {
                select(
                    win,
                    "Workspace",
                    "Delta · adds it to the project",
                    1,
                    keyboard,
                );
                pick_button(win, "Human", keyboard);
            }
            let from = h.count();
            activate_named(win, if edit { "Save" } else { "Create task" });
            let tree = h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1, "{:?}", names(&tree, path));
            let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
            if edit {
                assert!(calls[0].target.ends_with("/issues/i1"));
                for (key, value) in [
                    ("projectId", "other"),
                    ("milestoneId", "m"),
                    ("parentId", "i2"),
                    ("status", "blocked"),
                    ("priority", "high"),
                    ("assigneeUserId", "b"),
                ] {
                    assert_eq!(body[key], value, "{body}");
                }
                assert_eq!(
                    body["dueDate"],
                    chrono::Local::now().date_naive().to_string()
                );
                for label in [
                    "Status Blocked",
                    "Priority High",
                    "Assignee Robin",
                    "Parent ST-2",
                    "Milestone Pilot",
                    "Project Launch",
                ] {
                    assert!(
                        names(&tree, path).contains(label),
                        "{label}: {:?}",
                        names(&tree, path)
                    );
                }
            } else {
                assert!(calls[0].target.ends_with("/issues/i1/work"));
                assert_eq!(body["workspaceId"], "ws2", "{body}");
                assert_eq!(body["assignee"], "human");
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn issue_properties_recover_from_refusals(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for (label, option, key, id, updated) in [
            (
                "Status Backlog",
                "Blocked",
                "status",
                "blocked",
                "Status Blocked",
            ),
            (
                "Priority Low",
                "Medium",
                "priority",
                "medium",
                "Priority Medium",
            ),
            (
                "Assignee Unassigned",
                "Robin",
                "assigneeUserId",
                "b",
                "Assignee Robin",
            ),
            (
                "Milestone No milestone",
                "Ready",
                "milestoneId",
                "ms",
                "Milestone Ready",
            ),
            (
                "Project Studio",
                "Launch",
                "projectId",
                "other",
                "Project Launch",
            ),
            (
                "Parent No parent",
                "ST-2 Planning",
                "parentId",
                "i2",
                "Parent ST-2",
            ),
        ] {
            for reject in [false, true] {
                let h = Harness::new();
                h.mode(Choices);
                let (app, win, rx) = h.open(cx, "/teams/sample/issues/ST-1", h.board().unwrap());
                win.simulate_resize(gpui::size(px(1500.), px(1200.)));
                h.settle(&app, win, &rx);
                pick_button(win, label, keyboard);
                h.settle(&app, win, &rx);
                let from = h.count();
                if reject {
                    *h.state.lock().unwrap() = (Forbidden, true);
                }
                pick_button(win, option, keyboard);
                let tree = h.settle(&app, win, &rx);
                let calls = writes(&h, from);
                assert_eq!(calls.len(), 1, "{option}");
                assert!(calls[0].target.ends_with("/issues/i1"));
                let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
                assert_eq!(body[key], id, "{body}");
                assert!(
                    names(&tree, label).contains(if reject { label } else { updated }),
                    "{label} {reject} {:?}",
                    names(&tree, label)
                );
                if reject {
                    assert!(tree.to_string().contains("Access denied"), "{label}");
                }
                win.update(|w, _| w.remove_window());
            }
        }
    }
}

#[gpui::test]
fn issue_board_filters_and_moves(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for reject in [false, true] {
            let h = Harness::new();
            h.mode(Choices);
            let path = "/teams/sample/projects/sample?tab=issues&view=board";
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1600.), px(980.)));
            h.settle(&app, win, &rx);
            for (label, option) in [
                ("Anyone", "Robin"),
                ("Any priority", "High"),
                ("Any milestone", "Ready"),
            ] {
                let from = h.count();
                pick_button(win, label, keyboard);
                pick_button(win, option, keyboard);
                let tree = h.settle(&app, win, &rx);
                assert!(
                    names(&tree, path).contains(option),
                    "{label}: {:?}",
                    names(&tree, path)
                );
                assert!(win.debug_bounds("issue-i1").is_none(), "{label}");
                pick_button(win, option, keyboard);
                pick_button(win, label, keyboard);
                h.settle(&app, win, &rx);
                assert!(win.debug_bounds("issue-i1").is_some());
                assert!(writes(&h, from).is_empty());
            }
            pick_button(win, "Move ST-1", keyboard);
            let from = h.count();
            if reject {
                *h.state.lock().unwrap() = (Forbidden, true);
            }
            if keyboard {
                win.simulate_keystrokes("home down enter");
            } else {
                pick_button(win, "Move to Ongoing", false);
            }
            let tree = h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1, "{:?}", names(&tree, path));
            assert!(calls[0].target.ends_with("/issues/i1"));
            let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
            assert_eq!(body["status"], "ongoing");
            let lane = if reject {
                "issue-lane-backlog"
            } else {
                "issue-lane-ongoing"
            };
            assert!(
                win.debug_bounds(lane)
                    .unwrap()
                    .contains(&win.debug_bounds("issue-i1").unwrap().center())
            );
            if reject {
                assert!(tree.to_string().contains("Access denied"));
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn organization_member_role_is_reloaded(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for reject in [false, true] {
            let h = Harness::new();
            h.mode(Choices);
            let (app, win, rx) = h.open(
                cx,
                "/settings?tab=addon-authn-organization",
                h.board().unwrap(),
            );
            win.simulate_resize(gpui::size(px(1280.), px(1100.)));
            h.settle(&app, win, &rx);
            let label = "Role of Robin";
            let from = h.count();
            if reject {
                *h.state.lock().unwrap() = (Forbidden, true);
            }
            if keyboard {
                let tree = opener_tree(win);
                assert!(focus(win, &tree, label), "{:?}", names(&tree, label));
                win.simulate_keystrokes("down end enter");
            } else {
                open_menu(win, label, false);
                ui::rows::click_option(win, "Admin");
            }
            let tree = h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1);
            assert!(calls[0].target.ends_with("/organization/members/b"));
            let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
            assert_eq!(body["role"], "admin");
            let field = nodes(&tree).find(|a| a["label"] == label).unwrap();
            assert_eq!(
                field["value"],
                if reject { "Member" } else { "Admin" },
                "{field}"
            );
            if reject {
                assert!(tree.to_string().contains("Access denied"));
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn issue_dependency_direction_and_due_date(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for (label, target, id) in [
            ("Blocked by Add", "/issues/i1/blockers", "i2"),
            ("Blocks Add", "/issues/i2/blockers", "i1"),
            ("Due date No due date", "/issues/i1", ""),
        ] {
            let h = Harness::new();
            h.mode(Choices);
            let (app, win, rx) = h.open(cx, "/teams/sample/issues/ST-1", h.board().unwrap());
            win.simulate_resize(gpui::size(px(1500.), px(1250.)));
            h.settle(&app, win, &rx);
            pick_button(win, label, keyboard);
            h.settle(&app, win, &rx);
            if !id.is_empty() {
                let from = h.count();
                *h.state.lock().unwrap() = (Forbidden, true);
                pick_button(win, "ST-2 · Planning · Backlog", keyboard);
                let tree = h.settle(&app, win, &rx);
                h.mode(Choices);
                assert_eq!(writes(&h, from).len(), 1);
                assert!(tree.to_string().contains("Access denied"));
                assert!(
                    !names(&tree, label)
                        .iter()
                        .any(|n| n.starts_with("Remove ST-2"))
                );
            }
            let from = h.count();
            if id.is_empty() {
                choose_day(win, "Due date", keyboard);
                activate_named(win, "Save");
            } else {
                pick_button(win, "ST-2 · Planning · Backlog", keyboard);
            }
            let tree = h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1, "{label}");
            assert!(calls[0].target.ends_with(target), "{}", calls[0].target);
            let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
            if id.is_empty() {
                let now = chrono::Local::now();
                assert_eq!(body["dueDate"], now.date_naive().to_string());
                assert!(
                    names(&tree, label).contains(&format!("Due date {}", now.format("%b %-d")))
                );
            } else {
                assert_eq!(body["blockerId"], id);
                let remove = if id == "i2" {
                    "Remove ST-2 from blocked by"
                } else {
                    "Remove ST-2 from blocks"
                };
                assert!(
                    names(&tree, label).contains(remove),
                    "{:?}",
                    names(&tree, label)
                );
                for reject in [true, false] {
                    let from = h.count();
                    if reject {
                        *h.state.lock().unwrap() = (Forbidden, true);
                    }
                    pick_button(win, remove, keyboard);
                    let tree = h.settle(&app, win, &rx);
                    h.mode(Choices);
                    let calls = writes(&h, from);
                    assert_eq!(calls.len(), 1);
                    assert_eq!(calls[0].method, "DELETE");
                    assert!(calls[0].target.ends_with(&format!("{target}/{id}")));
                    assert_eq!(names(&tree, label).contains(remove), reject);
                    if reject {
                        assert!(tree.to_string().contains("Access denied"));
                    }
                }
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn workspace_templates_and_directory(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for (path, submit) in [
            ("/workspaces/new", "Create Workspace"),
            ("/workspaces/w1/settings", "Update Workspace"),
        ] {
            let h = Harness::new();
            h.mode(Choices);
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1440.), px(1450.)));
            let tree = h.settle(&app, win, &rx);
            if path.ends_with("new") {
                assert!(focus_matching(win, &tree, "Name", true));
                win.simulate_input("review");
            } else {
                pick_button(win, "Coding", keyboard);
            }
            pick_button(win, "Backend", keyboard);
            let tree = opener_tree(win);
            let mission = field_value(&tree, "Mission");
            assert!(mission.contains("backend development"), "{mission}");
            pick_button(win, "Browse", keyboard);
            assert!(win.cx.did_prompt_for_paths());
            win.cx.simulate_path_prompt_response(|opts| {
                assert!(opts.directories && !opts.files && !opts.multiple);
                Some(vec!["/qa/project".into()])
            });
            let tree = h.settle(&app, win, &rx);
            assert_eq!(field_value(&tree, "Working directory"), "/qa/project");
            let from = h.count();
            pick_button(win, submit, keyboard);
            let tree = h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1, "{:?}", names(&tree, path));
            let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
            assert_eq!(body["workspace"]["workingDirectory"], "/qa/project");
            assert_eq!(body["workspace"]["description"], mission);
            assert_eq!(
                calls[0].method,
                if path.ends_with("new") {
                    "POST"
                } else {
                    "PATCH"
                }
            );
            win.update(|w, _| w.remove_window());
            let reload = if path.ends_with("new") {
                "/workspaces/created/settings"
            } else {
                path
            };
            let (app, win, rx) = h.open(cx, reload, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1440.), px(1450.)));
            let tree = h.settle(&app, win, &rx);
            assert_eq!(field_value(&tree, "Working directory"), "/qa/project");
            assert_eq!(field_value(&tree, "Mission"), mission);
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn workspace_settings_changes(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for (tab, labels, expected) in [
            (
                "automations",
                &["YOLO Mode (Execute All)", "Clear context before each task"][..],
                json!({"allowAllCommands":true,"clearContextDefault":true}),
            ),
            (
                "notifications",
                &[
                    "Task Created",
                    "Status Update",
                    "New Message",
                    "Agent Needs You",
                    "Email Delivery",
                ][..],
                json!({"notificationSettings":{"taskCreated":true,"taskStatusUpdated":true,"taskReceivedMessage":true,"agentNeedsInput":true,"channels":[],"channelSwitches":{"email":false}}}),
            ),
            ("input", &["10s"][..], json!({"inputSendDelaySeconds":10})),
        ] {
            let h = Harness::new();
            h.mode(Choices);
            let path = format!("/workspaces/w1/settings?tab={tab}");
            let (app, win, rx) = h.open(cx, &path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1440.), px(1400.)));
            h.settle(&app, win, &rx);
            for label in labels {
                pick_button(win, label, keyboard);
            }
            let from = h.count();
            pick_button(win, "Update Workspace", keyboard);
            let tree = h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1, "{tab} {:?}", names(&tree, &path));
            assert!(calls[0].target.ends_with("/workspaces/w1"));
            let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
            assert_eq!(body["workspace"], expected, "{tab}");
            win.update(|w, _| w.remove_window());
            let (app, win, rx) = h.open(cx, &path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1440.), px(1400.)));
            let tree = h.settle(&app, win, &rx);
            for label in labels {
                let control = nodes(&tree).find(|a| a["label"] == *label).unwrap();
                assert_eq!(
                    control["toggled"],
                    if *label == "Email Delivery" {
                        "False"
                    } else {
                        "True"
                    },
                    "{control}"
                );
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn preset_create_edit_delete(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for (path, scope, name, text) in [
            ("/settings?tab=presets", "account", "Name", "Message"),
            (
                "/workspaces/w1/settings?tab=presets",
                "workspaces/w1",
                "Preset name",
                "Preset text",
            ),
        ] {
            let h = Harness::new();
            h.mode(Choices);
            for (action, method, suffix) in [
                ("Add Preset", "POST", ""),
                ("Save Preset", "PUT", "/review"),
                ("Remove #review", "DELETE", "/review"),
            ] {
                let (app, win, rx) = h.open(cx, path, h.board().unwrap());
                win.simulate_resize(gpui::size(px(1440.), px(1340.)));
                let mut tree = h.settle(&app, win, &rx);
                if method == "POST" {
                    assert!(
                        focus_matching(win, &tree, name, true),
                        "{:?}",
                        names(&tree, path)
                    );
                    win.simulate_input("review");
                    tree = opener_tree(win);
                } else if method == "PUT" {
                    pick_button(win, "Edit #review", keyboard);
                    tree = opener_tree(win);
                    assert_eq!(field_value(&tree, text), "First");
                }
                if method != "DELETE" {
                    assert!(focus_matching(win, &tree, text, true));
                    win.simulate_keystrokes("end");
                    win.simulate_input(if method == "POST" { "First" } else { " update" });
                } else {
                    pick_button(win, "Edit #review", keyboard);
                    assert_eq!(field_value(&opener_tree(win), text), "First update");
                }
                if method == "DELETE" {
                    pick_button(win, "Remove #alpha", keyboard);
                    let tree = h.settle(&app, win, &rx);
                    assert_eq!(field_value(&tree, text), "First update");
                }
                let from = h.count();
                pick_button(win, action, keyboard);
                let tree = h.settle(&app, win, &rx);
                let calls = writes(&h, from);
                assert_eq!(calls.len(), 1, "{path} {action} {:?}", names(&tree, path));
                assert_eq!(calls[0].method, method);
                assert!(
                    calls[0]
                        .target
                        .ends_with(&format!("/{scope}/presets{suffix}"))
                );
                if method != "DELETE" {
                    let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
                    assert_eq!(
                        body,
                        json!({"name":"review","body":if method=="POST"{"First"}else{"First update"}})
                    );
                }
                assert_eq!(
                    names(&tree, path).contains("Edit #review"),
                    method != "DELETE",
                    "{path} {keyboard} {method} {:?}",
                    names(&tree, path)
                );
                if method == "DELETE" {
                    assert_eq!(field_value(&tree, name), "", "{path}");
                    assert_eq!(field_value(&tree, text), "", "{path}");
                    assert!(!names(&tree, path).contains("Save Preset"));
                }
                win.update(|w, _| w.remove_window());
            }
        }
    }
}

#[gpui::test]
fn sharing_skill_access_and_news_recover_from_refusal(cx: &mut TestAppContext) {
    for (path, control, target, expected, on) in [
        (
            "/teams/sample/settings?tab=workspaces",
            "Share First space",
            "workspaces/w1/shares/sample",
            json!({"version":1}),
            true,
        ),
        (
            "/workspaces/w1/settings?tab=sharing",
            "Share North 1 with North",
            "workspaces/w1/shares/sample",
            json!({"version":1}),
            true,
        ),
        (
            "/workspaces/w1/settings?tab=skills",
            "On in this workspace: review",
            "workspaces/w1/skills/review",
            json!({"enabled":true}),
            true,
        ),
        (
            "/workspaces/w1/settings?tab=skills",
            "On in this workspace: triage",
            "workspaces/w1/team-skills/ts",
            json!({"on":true}),
            true,
        ),
        (
            "/workspaces/w1/settings/skills/review",
            "Available to agents",
            "skills/review",
            json!({"enabled":false}),
            false,
        ),
        (
            "/workspaces/w1/settings/skills/review",
            "Turn on in Middle space",
            "workspaces/w2/skills/review",
            json!({"enabled":true}),
            true,
        ),
        (
            "/settings?tab=notifications",
            "News about new features",
            "account/settings",
            json!({"email":{"news":"on"}}),
            true,
        ),
    ] {
        for keyboard in [false, true] {
            let h = Harness::new();
            h.mode(Choices);
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1440.), px(1350.)));
            let tree = h.settle(&app, win, &rx);
            assert!(
                names(&tree, path).contains(control),
                "{control} {:?}",
                names(&tree, path)
            );
            for reject in [true, false] {
                let from = h.count();
                if reject {
                    *h.state.lock().unwrap() = (Forbidden, true);
                }
                pick_button(win, control, keyboard);
                let tree = h.settle(&app, win, &rx);
                h.mode(Choices);
                let calls = writes(&h, from);
                assert_eq!(calls.len(), 1, "{control} {keyboard}");
                assert!(calls[0].target.ends_with(target), "{}", calls[0].target);
                let body: Value = serde_json::from_slice(&calls[0].body).unwrap();
                assert_eq!(body, expected, "{control}");
                let field = nodes(&tree)
                    .find(|a| a["label"] == control)
                    .unwrap_or_else(|| panic!("{control} {:?}", names(&tree, path)));
                assert_eq!(
                    field["toggled"],
                    if on != reject { "True" } else { "False" },
                    "{control} {field}"
                );
                if reject {
                    assert!(tree.to_string().contains("Access denied"), "{control}");
                }
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn news_copy_follows_the_server_independently_of_the_switch(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Changed);
    let path = "/settings?tab=notifications";
    let (app, win, rx) = h.open(cx, path, h.board().unwrap());
    let team = "News, tips and questions about AgentRQ";
    let features = "News about new features";
    let check = |win: &mut VisualTestContext, label: &str, toggled: &str| {
        let tree = h.settle(&app, win, &rx);
        let field = nodes(&tree).find(|a| a["label"] == label).unwrap();
        assert_eq!(field["toggled"], toggled);
        let (heading, help) = if label == team {
            (
                "Emails from our team",
                "On until you turn it off. Emails that your account needs come either way: about signing in, invitations, payments, the end of a trial, the deletion of data, terms, security and changes to the service.",
            )
        } else {
            (
                "Email",
                "Off unless you turn it on. Emails about terms, security and changes to the service come either way.",
            )
        };
        assert!(nodes(&tree).any(|a| a["role"] == "Heading" && a["label"] == heading));
        assert!(nodes(&tree).any(|a| a["role"] == "Paragraph" && a["label"] == help));
    };
    check(win, team, "False");
    pick_button(win, team, false);
    check(win, team, "True");
    h.mode(Choices);
    let from = h.count();
    pick_button(win, team, true);
    check(win, features, "False");
    let calls = writes(&h, from);
    assert_eq!(calls.len(), 1);
    assert_eq!(
        serde_json::from_slice::<Value>(&calls[0].body).unwrap(),
        json!({"email":{"news":"off"}})
    );
    win.update(|w, _| w.remove_window());
}

#[gpui::test]
fn closed_accounts_can_change_only_team_emails(cx: &mut TestAppContext) {
    let path = "/settings?tab=notifications";
    let team = "News, tips and questions about AgentRQ";
    for news_to_all in [false, true] {
        let h = Harness::new();
        h.mode(Closed { news_to_all });
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        let tree = h.settle(&app, win, &rx);
        let controls = names(&tree, path);
        assert!(controls.contains("Task Created"));
        assert!(!controls.contains("News about new features"));
        assert_eq!(controls.contains(team), news_to_all);
        if news_to_all {
            let from = h.count();
            pick_button(win, team, false);
            let saved = h.settle(&app, win, &rx);
            assert!(nodes(&saved).any(|a| a["label"] == team && a["toggled"] == "True"));
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1);
            assert!(calls[0].target.ends_with("/account/settings"));
            assert_eq!(
                serde_json::from_slice::<Value>(&calls[0].body).unwrap(),
                json!({"email":{"news":"on"}})
            );
        }
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn skill_import_sends_only_the_selected_paths(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        for (path, target, overwrite) in [
            (
                "/workspaces/w1/settings?tab=skills",
                "/skills/import",
                "Overwrite skills you already have",
            ),
            (
                "/teams/sample/skills?workspace=Alpha",
                "/teams/sample/team-workspaces/sample/skills/import",
                "Overwrite team skills of the same name",
            ),
        ] {
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1440.), px(1450.)));
            let tree = h.settle(&app, win, &rx);
            assert!(
                focus_matching(win, &tree, "Repository URL", true),
                "{:?}",
                names(&tree, path)
            );
            let url = "https://github.com/qa/handbook";
            win.simulate_input(url);
            let from = h.count();
            pick_button(win, "Discover", keyboard);
            let tree = h.settle(&app, win, &rx);
            assert!(
                names(&tree, path).contains("Import review"),
                "{:?}",
                names(&tree, path)
            );
            pick_button(win, "Import review", keyboard);
            pick_button(win, overwrite, keyboard);
            pick_button(win, "Import 1", keyboard);
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 2);
            for (i, call) in calls.iter().enumerate() {
                assert!(call.target.ends_with(target), "{}", call.target);
                let body: Value = serde_json::from_slice(&call.body).unwrap();
                assert_eq!(body["url"], url);
                if path.starts_with("/workspaces") {
                    assert_eq!(body["workspaceIds"], json!(["w1"]));
                }
                if i == 0 {
                    assert_eq!(body["list"], true);
                } else {
                    assert_eq!(body["skills"], json!(["docs/check"]));
                    assert_eq!(body["overwrite"], true);
                }
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn billing_stops_at_the_hosted_address(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for active in [false, true] {
            let h = Harness::new();
            h.mode(if active { Changed } else { Choices });
            let path = "/billing";
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1440.), px(1750.)));
            let tree = h.settle(&app, win, &rx);
            let yearly = "Yearly, 2 months off";
            assert!(
                names(&tree, path).contains(yearly),
                "{active} {:?}",
                names(&tree, path)
            );
            pick_button(win, yearly, keyboard);
            let from = h.count();
            let address = if active {
                pick_button(win, "Pay by the year", keyboard);
                let tree = h.settle(&app, win, &rx);
                assert!(
                    names(&tree, path).contains("Change and pay $8.75"),
                    "{:?}",
                    names(&tree, path)
                );
                pick_button(win, "Change and pay $8.75", keyboard);
                "https://example.invalid/change"
            } else {
                pick_button(
                    win,
                    "I agree to the Terms of Service (1.0). No refunds.",
                    keyboard,
                );
                pick_button(win, "I agree to automatic yearly renewal.", keyboard);
                pick_button(win, "Subscribe to Studio", keyboard);
                "https://example.invalid/checkout"
            };
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            assert_eq!(
                calls.len(),
                if active { 2 } else { 1 },
                "{:?}",
                calls.iter().map(|c| &c.target).collect::<Vec<_>>()
            );
            for (i, call) in calls.iter().enumerate() {
                let endpoint = if !active {
                    "checkout"
                } else if i == 0 {
                    "quote"
                } else {
                    "change"
                };
                assert!(call.target.ends_with(&format!("/billing/{endpoint}")));
                let body: Value = serde_json::from_slice(&call.body).unwrap();
                assert_eq!(body["planId"], 1, "{body}");
                assert_eq!(body["period"], "year", "{body}");
                if active && i == 1 {
                    assert_eq!(body["quote"]["revision"], 12);
                }
                if !active {
                    assert_eq!(body["agreesToRenew"], true);
                    assert_eq!(body["seatAmount"], 12000);
                    assert_eq!(body["terms"]["version"], "1.0");
                }
            }
            let from = h.count();
            win.update(|_, cx| {
                assert_eq!(app.read(cx).panel_url.as_deref(), Some(address));
                app.update(cx, |d, cx| {
                    d.close_guest(cx);
                    cx.notify();
                });
            });
            let tree = h.settle(&app, win, &rx);
            assert!(!names(&tree, path).contains("Look again"));
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1);
            assert!(calls[0].target.ends_with("/billing/refresh"));
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn team_switch_and_filters_show_only_matching_tasks(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        let h = Harness::new();
        h.mode(Choices);
        let (app, win, rx) = h.open(cx, "/tasks/active", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1440.), px(1100.)));
        let tree = h.settle(&app, win, &rx);
        assert!(
            tree.to_string().contains("1 North"),
            "{:?}",
            names(&tree, "me")
        );
        pick_button(win, "Teams menu", keyboard);
        let tree = h.settle(&app, win, &rx);
        assert!(
            names(&tree, "teams").contains("North"),
            "{:?}",
            names(&tree, "teams")
        );
        let from = h.count();
        pick_button(win, "North", keyboard);
        h.settle(&app, win, &rx);
        assert!(
            h.server.seen.lock().unwrap()[from..]
                .iter()
                .any(|r| r.target.contains("/teams/sample/tasks"))
        );
        h.mode(Changed);
        let shares =
            h.rt.block_on(r::get_teams_team_id_workspaces("sample").send(&h.api))
                .unwrap()
                .workspaces
                .unwrap();
        h.mode(Choices);
        deliver(
            &app,
            win,
            Update::TeamSpaces("sample".into(), vec![], shares),
        );
        let tree = h.settle(&app, win, &rx);
        for name in ["Alpha task", "Delta task", "Beta task"] {
            assert!(
                tree.to_string().contains(name),
                "{name} {:?}",
                names(&tree, "team")
            )
        }
        assert!(!tree.to_string().contains("1 North"));
        for (open, option, member, workspace, visible) in [
            ("All members", "Tester", "u", "", [true, true, false]),
            (
                "All workspaces",
                "Delta",
                "u",
                "Delta",
                [false, true, false],
            ),
            (
                "All members, Tester",
                "Robin",
                "b",
                "Delta",
                [false, false, false],
            ),
            (
                "All workspaces, Delta",
                "All workspaces",
                "b",
                "",
                [false, false, true],
            ),
        ] {
            pick_button(win, open, keyboard);
            pick_button(win, option, keyboard);
            let tree = h.settle(&app, win, &rx);
            let path = win.update(|_, cx| app.read(cx).path.clone());
            assert_eq!(screens::account::query(&path, "member"), member, "{path}");
            assert_eq!(
                screens::account::query(&path, "workspace"),
                workspace,
                "{path}"
            );
            for (name, show) in ["Alpha task", "Delta task", "Beta task"]
                .into_iter()
                .zip(visible)
            {
                assert_eq!(tree.to_string().contains(name), show, "{path} {name}")
            }
        }
        pick_button(win, "Me", keyboard);
        let tree = h.settle(&app, win, &rx).to_string();
        assert!(tree.contains("1 North") && !tree.contains("Beta task"));
        assert!(writes(&h, from).is_empty());
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn account_switch_recovers_then_loads_the_selected_board(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        let h = Harness::new();
        h.mode(Choices);
        let (app, win, rx) = h.open(cx, "/tasks/active", h.board().unwrap());
        win.simulate_resize(gpui::size(px(1440.), px(1150.)));
        assert!(h.settle(&app, win, &rx).to_string().contains("1 North"));
        pick_button(win, "Account menu", keyboard);
        let tree = h.settle(&app, win, &rx);
        assert!(
            names(&tree, "account").contains("South"),
            "{:?}",
            names(&tree, "account")
        );
        let from = h.count();
        *h.state.lock().unwrap() = (Forbidden, true);
        pick_button(win, "South", keyboard);
        let tree = h.settle(&app, win, &rx);
        assert!(
            tree.to_string().contains("Access denied"),
            "{:?}",
            names(&tree, "account")
        );
        assert!(nodes(&tree).any(|a| a["label"] == "North" && a["toggled"] == "True"));
        assert!(tree.to_string().contains("1 North"));
        h.mode(Choices);
        pick_button(win, "South", keyboard);
        win.run_until_parked();
        assert!(matches!(rx.try_recv(),Ok(Command::Activate(id)) if id=="sweep"));
        let calls = writes(&h, from);
        assert_eq!(calls.len(), 2);
        for c in calls {
            assert!(c.target.ends_with("/auth/refresh/account"));
            assert_eq!(
                serde_json::from_slice::<Value>(&c.body).unwrap()["accountId"],
                "south"
            );
        }
        // The worker replaces the session after Activate. Use the selected account's
        // actual loopback identity and task list for the next board.
        deliver(&app, win, Update::SignedOut(false));
        let user = h.rt.block_on(r::get_auth_user().send(&h.api)).unwrap();
        assert_eq!(user.additional["accountId"], "south");
        deliver(
            &app,
            win,
            Update::Signed(
                user.id.unwrap(),
                user.name.unwrap(),
                h.api.clone(),
                "sweep".into(),
                Default::default(),
                None,
                user.addons.unwrap_or_default(),
                None,
            ),
        );
        deliver(&app, win, Update::Board(h.board().unwrap()));
        let tree = h.settle(&app, win, &rx);
        assert!(
            tree.to_string().contains("South only") && !tree.to_string().contains("1 North"),
            "{:?}",
            names(&tree, "new board")
        );
        pick_button(win, "Account menu", keyboard);
        let tree = h.settle(&app, win, &rx);
        assert!(nodes(&tree).any(|a| a["label"] == "South" && a["toggled"] == "True"));
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn membership_and_shared_workspace_removal(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for (path, action, confirm, target) in [
            (
                "/teams/sample/settings?tab=members",
                "Remove",
                "Remove",
                "teams/sample/members/b?version=1",
            ),
            (
                "/teams/sample/settings?tab=workspaces",
                "Share First space",
                "Stop sharing",
                "workspaces/w1/shares/sample?version=1",
            ),
        ] {
            let h = Harness::new();
            h.mode(Choices);
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.simulate_resize(gpui::size(px(1400.), px(1300.)));
            let tree = h.settle(&app, win, &rx);
            assert!(
                names(&tree, path).contains(action),
                "{:?}",
                names(&tree, path)
            );
            if action != confirm {
                pick_button(win, action, keyboard);
                h.settle(&app, win, &rx);
            }
            pick_button(win, action, keyboard);
            for reject in [true, false] {
                let tree = h.settle(&app, win, &rx);
                assert!(
                    nodes(&tree).any(|a| a["role"] == "Dialog" || a["role"] == "AlertDialog"),
                    "{:?}",
                    names(&tree, path)
                );
                let from = h.count();
                if reject {
                    *h.state.lock().unwrap() = (Forbidden, true);
                }
                if keyboard {
                    // The opener and the submit button can both say Remove.
                    assert!(focus(win, &tree, "Cancel"));
                    win.update(|w, cx| w.focus_next(cx));
                    let tree = opener_tree(win);
                    assert_eq!(
                        tree["nodes"][tree["gpui_focus"].as_str().unwrap()]["aria"]["label"],
                        confirm
                    );
                    activate(win, 1)
                } else {
                    let center = win.debug_bounds("confirmation-submit").unwrap().center();
                    win.simulate_click(center, Default::default());
                }
                let tree = h.settle(&app, win, &rx);
                h.mode(Choices);
                let calls = writes(&h, from);
                assert_eq!(calls.len(), 1, "{action} {keyboard} {reject}");
                assert_eq!(calls[0].method, "DELETE");
                assert!(calls[0].target.ends_with(target), "{}", calls[0].target);
                if reject {
                    assert!(
                        tree.to_string().contains("Access denied"),
                        "{action} {:?}",
                        names(&tree, path)
                    );
                    if win.debug_bounds("confirmation-submit").is_none() {
                        pick_button(win, action, keyboard);
                    }
                } else if action == confirm {
                    assert!(!names(&tree, path).contains("Remove"));
                } else {
                    assert!(nodes(&tree).any(|a| a["label"] == action && a["toggled"] == "False"));
                }
            }
            win.update(|w, _| w.remove_window());
        }
    }
}
#[gpui::test]
fn sharing_preserves_the_other_permissions(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        let h = Harness::new();
        h.mode(Choices);
        let path = "/workspaces/w1/settings?tab=sharing";
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        win.simulate_resize(gpui::size(px(1460.), px(1550.)));
        h.settle(&app, win, &rx);
        pick_button(win, "Share North 1 with North", keyboard);
        h.settle(&app, win, &rx);
        let mut expected = json!({"version":1,"tasks":true,"memory":true,"autoOptInSkills":true,"teamMission":true,"teamSelfLearningNote":true});
        for (key, label) in [
            ("tasks", "Share the tasks of North 1 with North"),
            ("memory", "Share the memory of North 1 with North"),
            ("autoOptInSkills", "Turn new team skills on in North 1"),
            ("teamMission", "Use team mission of North in North 1"),
            (
                "teamSelfLearningNote",
                "Use team self-learning strategy of North in North 1",
            ),
        ] {
            expected[key] = json!(false);
            for reject in [true, false] {
                let from = h.count();
                if reject {
                    *h.state.lock().unwrap() = (Forbidden, true);
                }
                pick_button(win, label, keyboard);
                let tree = h.settle(&app, win, &rx);
                h.mode(Choices);
                let calls = writes(&h, from);
                assert_eq!(calls.len(), 1, "{key}");
                assert!(calls[0].target.ends_with("/workspaces/w1/shares/sample"));
                assert_eq!(
                    serde_json::from_slice::<Value>(&calls[0].body).unwrap(),
                    expected
                );
                assert!(
                    nodes(&tree).any(|a| a["label"] == label
                        && a["toggled"] == if reject { "True" } else { "False" }),
                    "{key} {reject} {:?}",
                    names(&tree, path)
                );
                if reject {
                    assert!(tree.to_string().contains("Access denied"))
                }
            }
        }
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn silence_choices_are_scoped_to_the_account_or_workspace(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        for (path, key, labels) in [
            (
                "/settings?tab=notifications",
                "accountSilence",
                [
                    "Task Created",
                    "Status Update",
                    "New Message",
                    "Agent Needs You",
                    "Agent Connection",
                ],
            ),
            (
                "/workspaces/w1/settings?tab=notifications",
                "silence:w1",
                [
                    "Silence Task Created",
                    "Silence Status Update",
                    "Silence New Message",
                    "Silence Agent Needs You",
                    "Silence Agent Connection",
                ],
            ),
        ] {
            let h = Harness::new();
            h.mode(Choices);
            let (app, win, rx) = h.open(cx, path, h.board().unwrap());
            win.update(|_, cx| app.update(cx, |d, _| d.profile = "silence-choices".into()));
            win.simulate_resize(gpui::size(px(1400.), px(1750.)));
            h.settle(&app, win, &rx);
            let from = h.count();
            for label in labels {
                pick_button(win, label, keyboard);
                let tree = opener_tree(win);
                assert!(
                    nodes(&tree).any(|a| a["label"] == label && a["toggled"] == "False"),
                    "{label}"
                );
            }
            pick_button(win, labels[2], keyboard);
            for duration in ["15m", "30m", "1h", "2h", "4h", "8h"] {
                pick_button(win, duration, keyboard);
                assert!(
                    nodes(&opener_tree(win))
                        .any(|a| a["label"] == duration && a["toggled"] == "True")
                );
            }
            let now = chrono::Utc::now().timestamp();
            pick_button(win, "Silence", keyboard);
            let Command::Device(prefs) = rx.try_recv().unwrap() else {
                panic!("device preference")
            };
            let rule: Value = serde_json::from_str(prefs[key].as_str().unwrap()).unwrap();
            assert_eq!(rule["kinds"], json!(["reply.received"]));
            let end = rule["until"].as_i64().unwrap() - 8 * 3600;
            assert!((now..=chrono::Utc::now().timestamp()).contains(&end));
            let tree = h.settle(&app, win, &rx);
            assert!(
                names(&tree, path).contains("Turn back on"),
                "{:?}",
                names(&tree, path)
            );
            pick_button(win, "Turn back on", keyboard);
            let Command::Device(reset) = rx.try_recv().unwrap() else {
                panic!("clear preference")
            };
            assert_eq!(reset[key], "");
            assert!(writes(&h, from).is_empty());
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn device_storage_and_alerts(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        let h = Harness::new();
        h.mode(Choices);
        let path = "/workspaces/w1/settings?tab=storage";
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        win.simulate_resize(gpui::size(px(1440.), px(1300.)));
        h.settle(&app, win, &rx);
        for (label, key, value) in [
            ("7 days", "retention:w1", "7"),
            ("30 days", "retention:w1", "30"),
            ("90 days", "retention:w1", "90"),
            ("Until I clear it", "retention:w1", "0"),
            ("Keep a copy on this device", "cache:w1", "false"),
            ("Keep a copy on this device", "cache:w1", "true"),
        ] {
            pick_button(win, label, keyboard);
            let Command::Device(prefs) = rx.try_recv().unwrap() else {
                panic!("local save")
            };
            assert_eq!(prefs, json!({(key):value}));
            let tree = h.settle(&app, win, &rx);
            assert!(
                nodes(&tree).any(|a| a["label"] == label
                    && a["toggled"] == if value == "false" { "False" } else { "True" }),
                "{label}"
            );
        }
        win.update(|w, _| w.remove_window());
        let path = "/workspaces/w1/settings?tab=notifications";
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        win.simulate_resize(gpui::size(px(1440.), px(1400.)));
        h.settle(&app, win, &rx);
        for refused in [true, false] {
            pick_button(win, "Desktop Alerts On", keyboard);
            let Command::SaveDevice(prefs, answer) = rx.try_recv().unwrap() else {
                panic!("device write")
            };
            assert_eq!(prefs, json!({"alerts:w1":"false"}));
            answer
                .try_send(if refused {
                    Err("Device unavailable".into())
                } else {
                    Ok(0)
                })
                .unwrap();
            let tree = h.settle(&app, win, &rx);
            assert!(names(&tree, path).contains(if refused {
                "Desktop Alerts On"
            } else {
                "Desktop Alerts Off"
            }));
            if refused {
                assert!(tree.to_string().contains("Device unavailable"));
            }
        }
        assert!(writes(&h, 0).is_empty());
        win.update(|w, _| w.remove_window());
    }
}
#[gpui::test]
fn webhook_event_selection_reloads(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        let h = Harness::new();
        h.mode(Choices);
        let path = "/workspaces/w1/settings?tab=addon-webhook-webhooks&webhook=wh";
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        win.simulate_resize(gpui::size(px(1460.), px(1420.)));
        let tree = h.settle(&app, win, &rx);
        assert!(
            names(&tree, path).contains("Send events"),
            "{:?}",
            names(&tree, path)
        );
        for (enable, reject) in [(true, true), (true, false), (false, true)] {
            if reject {
                *h.state.lock().unwrap() = (Forbidden, true);
            }
            let from = h.count();
            pick_button(win, "Send events", keyboard);
            let tree = h.settle(&app, win, &rx);
            h.mode(Choices);
            let calls = writes(&h, from);
            assert_eq!(calls.len(), 1);
            assert!(calls[0].target.ends_with("/workspaces/w1/webhooks/wh"));
            assert_eq!(
                serde_json::from_slice::<Value>(&calls[0].body).unwrap(),
                json!({"enabled":enable})
            );
            assert!(nodes(&tree).any(|a| a["label"] == "Send events"
                && a["toggled"] == if enable != reject { "True" } else { "False" }));
            if reject {
                let action = if enable { "on" } else { "off" };
                assert!(nodes(&tree).any(|a| a["role"] == "Alert"
                    && a["label"] == format!("Not turned {action}. Access denied")));
            }
        }
        pick_button(win, "Edit webhook", keyboard);
        h.settle(&app, win, &rx);
        for (label, on) in [
            ("All events", true),
            ("All events", false),
            ("All Tasks events", true),
            ("All Tasks events", false),
            ("task.status", true),
        ] {
            pick_button(win, label, keyboard);
            let tree = opener_tree(win);
            assert!(
                nodes(&tree)
                    .any(|a| a["label"] == label
                        && a["toggled"] == if on { "True" } else { "False" }),
                "{label} {:?}",
                names(&tree, path)
            );
        }
        let from = h.count();
        pick_button(win, "Save changes", keyboard);
        h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        assert_eq!(calls.len(), 1);
        assert!(calls[0].target.ends_with("/workspaces/w1/webhooks/wh"));
        assert_eq!(
            serde_json::from_slice::<Value>(&calls[0].body).unwrap()["events"],
            json!(["task.status"])
        );
        win.update(|w, _| w.remove_window());
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        win.simulate_resize(gpui::size(px(1460.), px(1420.)));
        h.settle(&app, win, &rx);
        pick_button(win, "Edit webhook", keyboard);
        let tree = h.settle(&app, win, &rx);
        assert!(nodes(&tree).any(|a| a["label"] == "task.status" && a["toggled"] == "True"));
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn team_invitation_retains_the_address_on_refusal(cx: &mut TestAppContext) {
    for keyboard in [false, true] {
        let h = Harness::new();
        h.mode(Choices);
        let path = "/teams/sample/settings?tab=invitations";
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        win.simulate_resize(gpui::size(px(1400.), px(1160.)));
        let tree = h.settle(&app, win, &rx);
        let address = "candidate@example.invalid";
        assert!(focus_matching(win, &tree, "Invite by email", true));
        win.simulate_input(address);
        for action in ["Send", "Resend", "Revoke"] {
            for reject in [true, false] {
                if reject {
                    *h.state.lock().unwrap() = (Forbidden, true);
                }
                let from = h.count();
                pick_button(win, action, keyboard);
                let tree = h.settle(&app, win, &rx);
                h.mode(Choices);
                let calls = writes(&h, from);
                let resend = action == "Resend" && !reject;
                assert_eq!(
                    calls.len(),
                    if resend { 2 } else { 1 },
                    "{action} {reject} {:?}",
                    names(&tree, path)
                );
                if action != "Send" {
                    assert_eq!(calls[0].method, "DELETE");
                    assert!(
                        calls[0]
                            .target
                            .ends_with("/teams/sample/invitations/new?version=1"),
                        "{}",
                        calls[0].target
                    );
                }
                if resend || action == "Send" {
                    let post = calls.last().unwrap();
                    assert_eq!(post.method, "POST");
                    assert!(post.target.ends_with("/teams/sample/invitations"));
                    assert_eq!(
                        serde_json::from_slice::<Value>(&post.body).unwrap(),
                        json!({"email":address,"version":if resend{2}else{1}})
                    );
                }
                if reject {
                    assert!(tree.to_string().contains("Access denied"));
                    if action == "Send" {
                        assert_eq!(field_value(&tree, "Invite by email"), address);
                    }
                }
                assert_eq!(
                    names(&tree, path).contains("Revoke"),
                    match action {
                        "Send" => !reject,
                        "Revoke" => reject,
                        _ => true,
                    }
                );
            }
        }
        win.update(|w, _| w.remove_window());
    }
}

#[gpui::test]
fn organization_move_needs_confirmation_and_keeps_a_refused_workspace(cx: &mut TestAppContext) {
    let path = "/workspaces/w1/settings?tab=addon-authn-organization";
    for reject in [true, false] {
        let h = Harness::new();
        h.mode(Choices);
        let (app, win, rx) = h.open(cx, path, h.board().unwrap());
        win.simulate_resize(gpui::size(px(1280.), px(1100.)));
        h.settle(&app, win, &rx);
        win.update(|_, cx| assert_eq!(app.read(cx).menu_organization(cx), Some("North")));
        let label = "Move to another organization";
        select(win, label, "South", 0, reject);
        let from = h.count();
        activate_named(win, "Move workspace");
        activate_named(win, "Cancel");
        assert!(writes(&h, from).is_empty());
        activate_named(win, "Move workspace");
        if reject {
            *h.state.lock().unwrap() = (Forbidden, true);
        }
        let center = win.debug_bounds("confirmation-submit").unwrap().center();
        win.simulate_click(center, Default::default());
        let tree = h.settle(&app, win, &rx);
        let calls = writes(&h, from);
        assert_eq!(calls[0].method, "POST");
        assert!(
            calls[0]
                .target
                .ends_with("/organization/workspaces/w1/move")
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&calls[0].body).unwrap(),
            json!({"accountId":"south"})
        );
        if reject {
            assert_eq!(calls.len(), 1);
            assert!(nodes(&tree).any(|a| a["role"] == "Alert" && a["label"] == "Access denied."));
            win.update(|_, cx| assert_eq!(app.read(cx).path, path));
            assert!(nodes(&tree).any(|a| a["label"] == label && a["value"] == "South"));
            select(win, label, "South", 0, false);
            assert!(!nodes(&opener_tree(win)).any(|a| a["label"] == "Access denied."));
            assert_eq!(writes(&h, from).len(), 1);
        } else {
            assert_eq!(calls.len(), 2);
            assert!(calls[1].target.ends_with("/auth/refresh/account"));
            win.update(|_, cx| {
                assert_eq!(
                    app.read(cx).connection.moved_workspace,
                    Some(("sweep".into(), "south".into(), "w1".into()))
                )
            });
        }
        win.update(|w, _| w.remove_window());
    }
}
