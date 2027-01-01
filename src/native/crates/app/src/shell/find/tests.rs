// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use crate::worker::Update;
const PATH: &str = "/tasks/active/w3/t3";
const OPEN: &str = if cfg!(target_os = "macos") {
    "cmd-f"
} else {
    "ctrl-f"
};

fn message(id: usize, text: &str) -> Message {
    crate::records::message(client::routes::Message {
        id: Some(id.to_string()),
        text: Some(text.into()),
        sender: Some("agent".into()),
        ..Default::default()
    })
}

#[test]
fn shortcuts_follow_the_platform_and_leave_mac_control_f_alone() {
    use gpui::OperatingSystem::*;
    for (platform, primary) in [(Mac, "cmd"), (Linux, "ctrl"), (Windows, "ctrl")] {
        let check = |s: &str, field| {
            shortcut(
                &gpui::Keystroke::parse_with_os(s, platform).unwrap(),
                platform == Mac,
                field,
            )
        };
        assert_eq!(check(&format!("{primary}-f"), false), Some(Shortcut::Open));
        for (shift, back) in [("", false), ("shift-", true)] {
            assert_eq!(
                check(&format!("{primary}-{shift}g"), false),
                Some(Shortcut::Step(back))
            );
            assert_eq!(
                check(&format!("{shift}enter"), true),
                Some(Shortcut::Step(back))
            );
            assert_eq!(check(&format!("{shift}enter"), false), None);
        }
        assert_eq!(check("escape", true), Some(Shortcut::Close));
        assert_eq!(check("ctrl-cmd-f", false), None);
        assert_eq!(check("alt-f", false), None);
        assert_eq!(
            check(if platform == Mac { "ctrl-f" } else { "cmd-f" }, true),
            None
        );
    }
}

#[test]
fn rendered_words_in_reading_order() {
    let mut t = Thread::default();
    t.messages[0] = message(0, "A **FÖ**hn 🙂");
    t.append(message(
        1,
        concat!(
            "- [Föhn](https://example.org/föhn)\n\n",
            "|Alpha|Beta|\n|---|---|\n|Föhn|🙂|\n\n",
            "```rs\nlet föhn = 3;\n```"
        ),
    ));
    let meta = serde_json::json!({
        "type": "a2ui",
        "messages": [
            {"createSurface": {"surfaceId": "s"}},
            {"updateComponents": {"components": [
                {"id": "root", "component": "Text", "text": "Föhn"}
            ]}}
        ]
    });
    t.append(crate::records::message(client::routes::Message {
        id: Some("card".into()),
        metadata: Some(meta),
        ..Default::default()
    }));
    t.chat.queue.items.push(crate::conversation::Pending::new(
        "Föhn".into(),
        vec![],
        false,
    ));
    let rows = snapshot(&t, &Revision::new(&t, "Föhn".into()));
    let mut r = Results::scan(&rows, "fÖhn");
    assert_eq!(
        r.order,
        [(TITLE, 0), (0, 0), (1, 0), (1, 1), (1, 2), (2, 0), (3, 0)]
    );
    r.step(true);
    assert_eq!(r.current, 6);
    r.step(false);
    assert_eq!(r.current, 0);
    assert_eq!(Results::scan(&rows, "🙂").order, [(0, 0), (1, 0)]);
    assert_eq!(Results::scan(&rows, "A föhn").order, [(0, 0)]);
    assert!(Results::scan(&rows, ".*").order.is_empty());
}

fn settle(cx: &mut gpui::VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }
}

#[gpui::test]
fn find_floats_below_the_plan_without_moving_the_task(cx: &mut gpui::TestAppContext) {
    let key = Key::from_path(PATH).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(PATH.into(), true, false));
    for width in [1120., 700., 390.] {
        cx.simulate_resize(gpui::size(px(width), px(820.)));
        settle(cx);
        let list = cx.update(|_, cx| app.read(cx).threads[&key].list.clone());
        let viewport = list.viewport_bounds();
        let first = (1..list.item_count())
            .find(|&i| {
                list.bounds_for_item(i).is_some_and(|b| {
                    b.size.height > px(0.)
                        && b.bottom() > viewport.top()
                        && b.top() < viewport.bottom()
                })
            })
            .expect("a visible message");
        let geometry = |cx: &mut gpui::VisualTestContext| {
            let controls = [
                "task-title",
                "Change Task Status",
                "plan-bar",
                "task-composer",
            ]
            .map(|id| cx.debug_bounds(id).expect(id));
            (controls, list.bounds_for_item(first).unwrap())
        };
        let before = geometry(cx);
        cx.simulate_keystrokes(OPEN);
        settle(cx);
        assert_eq!(geometry(cx), before);
        let bar = cx.debug_bounds("task-find-bar").unwrap();
        assert_eq!(bar.top(), viewport.top());
        assert!(bar.top() >= before.0[2].bottom());
        assert_eq!(bar.right(), before.0[2].right());
        if width < 768. {
            assert_eq!(bar.left(), before.0[2].left());
        } else {
            assert_eq!(bar.size.width, px(370.));
        }
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert!(cx.debug_bounds("task-find-bar").is_none());
        assert_eq!(geometry(cx), before);
    }
}

#[gpui::test]
fn finding_the_end_of_a_long_title_keeps_the_header_on_one_line(cx: &mut gpui::TestAppContext) {
    let key = Key::from_path(PATH).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new(PATH.into(), true, false);
        let task = d
            .board
            .tasks
            .iter_mut()
            .find(|task| task.key == key)
            .unwrap();
        task.title = format!("{}quartz", "observations ".repeat(12));
        d
    });
    cx.simulate_resize(gpui::size(px(390.), px(820.)));
    settle(cx);
    let geometry = |cx: &mut gpui::VisualTestContext| {
        ["task-title", "plan-bar", "task-composer"].map(|id| cx.debug_bounds(id).unwrap())
    };
    let before = geometry(cx);
    cx.simulate_keystrokes(OPEN);
    cx.simulate_keystrokes("q u a r t z");
    settle(cx);
    assert_eq!(geometry(cx), before);
    cx.update(|_, cx| {
        let f = app.read(cx).find.as_ref().unwrap();
        assert_eq!(f.status(), "1 of 1");
        assert!(f.horizontal.offset().x < px(0.));
    });
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(geometry(cx), before);
}

#[gpui::test]
fn first_match_has_room_below_find_even_in_a_short_thread(cx: &mut gpui::TestAppContext) {
    let key = Key::from_path(PATH).unwrap();
    let (_, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new(PATH.into(), true, false);
        let mut t = Thread::default();
        t.append(message(1, "quartz"));
        d.threads.insert(key, t);
        d
    });
    cx.simulate_resize(gpui::size(px(390.), px(740.)));
    settle(cx);
    cx.simulate_keystrokes(OPEN);
    settle(cx);
    let bar = cx.debug_bounds("task-find-bar").unwrap();
    let first = cx.debug_bounds("message-1").unwrap();
    assert!(first.top() < bar.bottom());
    cx.simulate_keystrokes("q u a r t z");
    settle(cx);
    let found = cx.debug_bounds("message-1").unwrap();
    assert!(found.top() > first.top());
    assert!(
        found.bottom() >= bar.bottom() + px(20.),
        "{found:?} {bar:?}"
    );
    assert!(found.bottom() <= cx.debug_bounds("task-composer").unwrap().top());
}

#[gpui::test]
fn draft_selection_wrap_focus_and_route(cx: &mut gpui::TestAppContext) {
    let key = Key::from_path(PATH).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(PATH.into(), true, false));
    let draft = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let e = app.read(cx).threads[&key].editor.clone().unwrap();
        e.update(cx, |e, cx| {
            e.set_value("clock draft", cx);
            e.select_range(0..5, cx);
        });
        w.focus(&e.focus_handle(cx), cx);
        e
    });
    cx.simulate_keystrokes(OPEN);
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let f = app.read(cx).find.as_ref().unwrap();
        assert_eq!(f.field.read(cx).value(), "clock");
        assert!(f.field.focus_handle(cx).is_focused(w));
        assert!(f.results.order.len() >= 3, "{}", f.status());
    });
    cx.simulate_keystrokes("shift-enter");
    cx.update(|_, cx| {
        let f = app.read(cx).find.as_ref().unwrap();
        assert_eq!(f.results.current + 1, f.results.order.len());
    });
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-g"
    } else {
        "ctrl-g"
    });
    cx.update(|_, cx| assert_eq!(app.read(cx).find.as_ref().unwrap().results.current, 0));
    cx.simulate_keystrokes(OPEN);
    cx.simulate_keystrokes("z z z");
    cx.run_until_parked();
    cx.update(|_, cx| {
        let f = app.read(cx).find.as_ref().unwrap();
        assert_eq!(f.field.read(cx).value(), "zzz");
        assert_eq!(f.status(), "No results");
    });
    cx.simulate_keystrokes("escape");
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(app.read(cx).find.is_none());
        assert!(draft.focus_handle(cx).is_focused(w));
        assert_eq!(draft.read(cx).value(), "clock draft");
        assert_eq!(draft.read(cx).selection(), 0..5);
    });
    cx.simulate_keystrokes(OPEN);
    cx.update(|_, cx| {
        app.update(cx, |d, _| {
            d.visit("/tasks/active".into());
            assert!(d.find.is_none())
        })
    });
}

#[gpui::test]
fn waits_for_detail_finds_an_unmounted_row_and_keeps_it_on_append(cx: &mut gpui::TestAppContext) {
    let key = Key::from_path(PATH).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(PATH.into(), true, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            d.demo = false;
            d.connection.signed = true;
            d.open_find(key.clone(), w, cx);
            let f = d.find.as_ref().unwrap();
            f.field.update(cx, |e, cx| e.set_value("violet", cx));
            d.update_find(cx);
            assert_eq!(d.find.as_ref().unwrap().status(), "Searching…");
            let rows = (0..200)
                .map(|i| message(i, if i == 3 { "violet" } else { "unchanged" }))
                .collect();
            d.stream_update(Update::Feed(key.clone(), 0, rows, vec![]), cx);
            assert!(!d.threads[&key].views.contains_key(&3));
            assert_eq!(d.find.as_ref().unwrap().status(), "Searching…");
            d.stream_update(
                Update::TaskRead(key.clone(), Some(client::live::DetailRead::Loaded)),
                cx,
            );
        });
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            let f = d.find.as_ref().unwrap();
            assert_eq!(f.status(), "1 of 1");
            assert_eq!(f.results.anchor(), Some(("3", 0)));
            assert!(d.threads[&key].views.contains_key(&3));
            assert!(!d.threads[&key].list.is_following_tail());
            d.stream_update(
                Update::Feed(key.clone(), 200, vec![message(200, "violet")], vec![]),
                cx,
            );
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let f = app.read(cx).find.as_ref().unwrap();
        assert_eq!(f.status(), "1 of 2");
        assert_eq!(f.results.anchor(), Some(("3", 0)));
        assert!(app.read(cx).threads[&key].list.logical_scroll_top().item_ix <= 3);
    });
}

#[gpui::test]
fn opens_folded_description(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w1/t0";
    let key = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, true));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(app.read(cx).threads[&key].body_folded);
    });
    cx.simulate_keystrokes(OPEN);
    cx.simulate_keystrokes("r e a d i n g s");
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let d = app.read(cx);
        assert!(!d.threads[&key].body_folded);
        assert!(!d.find.as_ref().unwrap().reveal.get());
    });
}

#[gpui::test]
fn navigation_reveals_a_line_inside_long_code_and_a_folded_card(cx: &mut gpui::TestAppContext) {
    let key = Key::from_path(PATH).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new(PATH.into(), true, false);
        let mut t = Thread::default();
        let code = format!(
            "```text\n{}{}quartz\n```",
            "line\n".repeat(100),
            "x".repeat(300)
        );
        t.messages[0] = message(0, &code);
        let meta = serde_json::json!({
            "type": "a2ui",
            "messages": [
                {"createSurface": {"surfaceId": "s"}},
                {"updateComponents": {"components": [
                    {"id": "root", "component": "Tabs", "tabs": [
                        {"title": "First", "child": "one"},
                        {"title": "Second", "child": "two"}
                    ]},
                    {"id": "one", "component": "Text", "text": "first tab"},
                    {"id": "two", "component": "Text", "text": "quartz"}
                ]}}
            ]
        });
        t.append(crate::records::message(client::routes::Message {
            id: Some("card".into()),
            metadata: Some(meta),
            ..Default::default()
        }));
        t.chat.collapsed.insert("card".into());
        t.append(message(2, &code));
        d.threads.insert(key.clone(), t);
        d
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_keystrokes(OPEN);
    cx.simulate_keystrokes("q u a r t z");
    settle(cx);
    cx.update(|_, cx| {
        let f = app.read(cx).find.as_ref().unwrap();
        assert_eq!(f.status(), "1 of 3");
        assert!(
            f.description.offset().y < px(-500.),
            "description {:?} bounds {:?} horizontal {:?}, pending {}",
            f.description.offset(),
            f.description.bounds(),
            f.horizontal.offset(),
            f.reveal.get()
        );
        assert!(
            f.horizontal.offset().x < px(-500.),
            "{:?}",
            f.horizontal.offset()
        );
    });
    cx.simulate_keystrokes("enter");
    settle(cx);
    cx.update(|_, cx| {
        let d = app.read(cx);
        assert!(!d.threads[&key].chat.collapsed.contains("card"));
        assert!(
            !d.find.as_ref().unwrap().reveal.get(),
            "the text on the second tab was drawn"
        );
    });
    cx.simulate_keystrokes("enter");
    settle(cx);
    cx.update(|_, cx| {
        let d = app.read(cx);
        let top = d.threads[&key].list.logical_scroll_top();
        assert_eq!(top.item_ix, 2);
        assert!(top.offset_in_item > px(500.));
    });
}

#[gpui::test]
fn revealing_an_approval_never_marks_it_reviewed(cx: &mut gpui::TestAppContext) {
    let key = Key::from_path(PATH).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new(PATH.into(), true, false);
        let mut t = Thread::default();
        let meta = serde_json::json!({
            "type": "permission_request",
            "toolName": "Read",
            "requestId": "req",
            "inputPreview": format!("{}quartz", "file ".repeat(200)),
            "status": "pending"
        });
        t.append(crate::records::message(client::routes::Message {
            id: Some("permission".into()),
            metadata: Some(meta),
            ..Default::default()
        }));
        d.threads.insert(key.clone(), t);
        d
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_keystrokes(OPEN);
    cx.simulate_keystrokes("q u a r t z");
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let d = app.read(cx);
        let f = d.find.as_ref().unwrap();
        assert_eq!(f.status(), "1 of 1");
        assert!(!f.reveal.get());
        assert!(d.threads[&key].chat.reviewed.is_empty());
    });
}

#[test]
fn two_thousand_messages() {
    let mut t = Thread::default();
    let text = "The receiver records **local** time before transmission. Keep the UTC offset, compare [both clocks](https://example.org), and document the correction.";
    t.replace_tail(1, (1..=2000).map(|i| message(i, text)));
    let start = std::time::Instant::now();
    let rows = snapshot(&t, &Revision::new(&t, "Clocks".into()));
    let snapshot_time = start.elapsed();
    let mut times = vec![];
    for q in ["o", "of", "off", "offs", "offse", "offset"]
        .into_iter()
        .cycle()
        .take(60)
    {
        let start = std::time::Instant::now();
        let hits = Results::scan(&rows, q);
        times.push(start.elapsed());
        assert!(hits.order.len() >= 2000);
    }
    times.sort();
    eprintln!(
        "2000 messages, {} bytes: snapshot {snapshot_time:?}, 60 searches p50 {:?}, p95 {:?}, max {:?}",
        text.len() * 2000,
        times[29],
        times[56],
        times[59]
    );
}
