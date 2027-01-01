// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

const DELETE: &str = "Delete the forks' folders on the machine";

#[gpui::test]
fn merge_forks_from_the_sidebar(cx: &mut TestAppContext) {
    let h = Harness::new();
    h.mode(Choices);
    for keyboard in [false, true] {
        for case in [
            "empty", "busy", "cancel", "one", "several", "changed", "refused",
        ] {
            let mut board = h.board().unwrap();
            for n in [10, 2, 1, 4, 5] {
                if case == "empty" || case == "one" && n != 1 || case == "refused" && n != 2 {
                    continue;
                }
                board.spaces.push(Space {
                    parent: "w1".into(),
                    id: format!("f{n}"),
                    name: format!("first-space-fork{n}"),
                    directory: if n == 1 {
                        "/work".into()
                    } else {
                        String::new()
                    },
                    connected: n == 4 || case == "busy",
                    unfinished: i64::from(n == 5),
                    ..Default::default()
                });
            }
            let (app, win, rx) = h.open(cx, "/tasks/active", board);
            win.simulate_resize(gpui::size(px(1280.), px(960.)));
            h.settle(&app, win, &rx);
            let from = h.count();
            pick_button(win, "First space actions", keyboard);
            let menu = h.settle(&app, win, &rx);
            let merge = nodes(&menu).find(|a| a["label"] == "Merge forks");
            if case == "empty" {
                assert!(merge.is_none());
            } else if case == "busy" {
                assert_eq!(
                    merge.unwrap()["description"],
                    "Every fork is online or has unfinished tasks"
                );
                if keyboard {
                    assert!(!focus(win, &menu, "Merge forks"));
                } else {
                    ui::rows::click_option(win, "Merge forks");
                }
                assert!(!names(&opener_tree(win), case).contains("Merge"));
            } else {
                pick_button(win, "Merge forks", keyboard);
                let dialog = opener_tree(win);
                assert!(nodes(&dialog).any(|a| a["label"] == "Merge forks into First space"));
                assert_eq!(names(&dialog, case).contains(DELETE), case != "refused");
                if matches!(case, "several" | "cancel") {
                    pick_button(win, DELETE, keyboard);
                }
                if case == "changed" {
                    win.update(|_, cx| {
                        app.update(cx, |d, cx| {
                            for s in &mut d.board.spaces {
                                match s.id.as_str() {
                                    "f1" => s.connected = true,
                                    "f2" => s.unfinished = 1,
                                    "f4" => s.connected = false,
                                    _ => {}
                                }
                            }
                            cx.notify();
                        })
                    });
                }
                if case == "cancel" {
                    pick_button(win, "Cancel", keyboard);
                } else {
                    if keyboard {
                        let tree = opener_tree(win);
                        assert!(focus(win, &tree, "Merge"));
                        activate(win, 2);
                    } else {
                        let pos = win.debug_bounds("Merge").unwrap().center();
                        ui::rows::click_option(win, "Merge");
                        win.simulate_click(pos, Default::default());
                    }
                    assert!(names(&opener_tree(win), case).contains("Merging…"));
                }
            }
            h.settle(&app, win, &rx);
            let calls = writes(&h, from);
            let expected: &[(&str, bool)] = match case {
                "one" => &[("f1", false)],
                "several" => &[("f1", true), ("f1", false), ("f2", false), ("f10", false)],
                "changed" => &[("f10", false)],
                "refused" => &[("f2", false)],
                _ => &[],
            };
            assert_eq!(calls.len(), expected.len(), "{case} keyboard={keyboard}");
            for (req, (id, delete)) in calls.iter().zip(expected) {
                assert_eq!(req.method, "POST");
                assert_eq!(req.target, format!("/api/v1/workspaces/{id}/merge"));
                assert_eq!(
                    serde_json::from_slice::<Value>(&req.body).unwrap(),
                    json!({"deleteFolder":delete})
                );
            }
            win.update(|w,cx|{
                let d=app.read(cx);
                let success = matches!(case,"one"|"several"|"changed");
                assert_eq!(d.path, if success {"/workspaces/w1"} else {"/tasks/active"});
                let messages:Vec<_>=d.toasts.iter().map(|(_,t,_)| t.message.as_str()).collect();
                let expected:&[&str] = match case {
                    "one"=> &["Merged 1 fork into First space: 1 task moved back"],
                    "several"=> &["Merged 2 forks into First space: 2 tasks moved back","1 folder could not be deleted and was kept","1 fork not merged. first-space-fork2: Still working"],
                    "changed"=> &["Merged 1 fork into First space: 1 task moved back","2 forks not merged. first-space-fork1: it is no longer inactive; first-space-fork2: it is no longer inactive"],
                    "refused"=> &["1 fork not merged. first-space-fork2: Still working"],
                    _=> &[],
                };
                assert_eq!(messages,expected,"{case}");
                w.remove_window();
            });
        }
    }
}
