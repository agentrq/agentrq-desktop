// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use gpui::{Entity, TestAppContext, VisualTestContext, point};

fn draw(cx: &mut VisualTestContext) {
    cx.update(|w, cx| w.draw(cx).clear(cx))
}
fn sheet<'a>(
    cx: &'a mut TestAppContext,
    state: &str,
    panel: &str,
) -> (Entity<Controls>, &'a mut VisualTestContext) {
    cx.update(crate::bind_navigation);
    let (view, cx) = cx.add_window_view(|_, cx| Controls::new(true, false, state, panel, cx));
    cx.simulate_resize(size(px(320.), px(648.)));
    cx.simulate_accessibility_activation();
    draw(cx);
    (view, cx)
}
fn press(cx: &mut VisualTestContext, key: &str) {
    draw(cx);
    let keystroke =
        cx.update(|_, cx| gpui::Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    draw(cx);
}
fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_click(point(px(x), px(y)), Default::default());
    draw(cx);
}

#[gpui::test]
fn names_focus_and_hit_areas(cx: &mut TestAppContext) {
    let (view, cx) = sheet(cx, "default", "form");
    let tree = cx.update(|w, _| w.debug_a11y_tree_json().unwrap());
    for name in BUTTONS.into_iter().chain(TONES.map(Tone::label)).chain([
        "Notifications",
        "Remember",
        "Chat",
        "Files",
        "Task actions",
        "Help",
        "Workspace",
    ]) {
        assert!(
            tree.contains(&format!(r#""label": "{name}""#)),
            "Missing {name} in {tree}"
        )
    }
    for (i, h) in [38., 38., 38., 38., 38., 38., 25., 25., 25., 36., 36.]
        .into_iter()
        .enumerate()
    {
        let x = 16. + (i % 2) as f32 * 144.;
        let y = 12. + (i / 2) as f32 * 48.;
        let width = if i == 3 { 38. } else { 132. };
        for (dx, dy, hit) in [
            (1., 1., true),
            (width - 1., h - 1., true),
            (width + 1., h - 1., false),
        ] {
            cx.update(|_, app| view.update(app, |v, _| v.last = None));
            click(cx, x + dx, y + dy);
            cx.update(|_, app| {
                assert_eq!(
                    view.read(app).last,
                    hit.then_some(Action::Button(i)),
                    "{i} ({dx},{dy})"
                )
            });
        }
    }
    click(cx, 24., 460.);
    press(cx, "enter");
    cx.update(|_, app| assert!(view.read(app).checked));
    press(cx, "space");
    cx.update(|_, app| assert!(!view.read(app).checked));
    click(cx, 60., 456.);
    cx.update(|_, app| assert!(view.read(app).on));
    press(cx, "enter");
    cx.update(|_, app| assert!(!view.read(app).on));
    click(cx, 26., 495.);
    press(cx, "right");
    cx.update(|_, app| assert!(view.read(app).files));
    press(cx, "left");
    cx.update(|_, app| assert!(!view.read(app).files));
    click(cx, 124., 460.);
    cx.update(|_, app| assert_eq!(view.read(app).last, Some(Action::Help)));
    cx.simulate_resize(size(px(800.), px(648.)));
    draw(cx);
    cx.simulate_mouse_move(point(px(262.), px(616.)), None, Default::default());
    draw(cx);
    click(cx, 262., 616.);
    cx.update(|_, app| assert_eq!(view.read(app).last, Some(Action::Sidebar)));
}

#[gpui::test]
fn disabled_and_loading(cx: &mut TestAppContext) {
    for state in ["disabled", "loading", "touch"] {
        let (view, cx) = sheet(cx, state, "form");
        for i in 0..11 {
            click(
                cx,
                17. + (i % 2) as f32 * 144.,
                12. + (i / 2) as f32 * 48. + if i < 6 && state == "touch" { 43. } else { 10. },
            );
            cx.update(|_, app| {
                assert_eq!(
                    view.read(app).last,
                    (state == "touch").then_some(Action::Button(i))
                )
            });
        }
        if state == "disabled" {
            for (x, y) in [
                (24., 460.),
                (60., 456.),
                (90., 495.),
                (50., 540.),
                (24., 308.),
            ] {
                click(cx, x, y)
            }
            press(cx, "enter");
            cx.update(|_, app| assert!(view.read(app).last.is_none()))
        }
    }
}

#[gpui::test]
fn tab_order_and_search(cx: &mut TestAppContext) {
    let (view, cx) = sheet(cx, "default", "form");
    click(cx, 24., 25.);
    for i in 1..11 {
        cx.update(|w, cx| w.focus_next(cx));
        press(cx, "enter");
        cx.update(|_, app| assert_eq!(view.read(app).last, Some(Action::Button(i))));
    }
    for _ in 0..4 {
        cx.update(|w, cx| w.focus_next(cx));
        draw(cx)
    }
    cx.update(|w, cx| w.focus_next(cx));
    press(cx, "space");
    cx.update(|_, app| assert!(view.read(app).checked));
    for _ in 0..3 {
        cx.update(|w, cx| w.focus_next(cx));
        draw(cx);
    }
    cx.update(|w, app| assert!(view.read(app).tabs[0].is_focused(w)));
    press(cx, "right");
    cx.update(|w, app| assert!(view.read(app).tabs[1].is_focused(w)));
    cx.update(|w, cx| w.focus_next(cx));
    draw(cx);
    cx.update(|w, app| assert!(view.read(app).trigger.is_focused(w)));
    cx.update(|w, cx| w.focus_prev(cx));
    draw(cx);
    cx.update(|w, app| assert!(view.read(app).tabs[1].is_focused(w)));
    cx.update(|w, cx| w.focus_next(cx));
    press(cx, "space");
    cx.update(|_, app| assert!(view.read(app).picker.open));
    press(cx, "up");
    cx.update(|_, app| assert_eq!(view.read(app).picker.active, Some(12)));
    press(cx, "enter");
    cx.update(|w, app| {
        let v = view.read(app);
        assert!(v.trigger.is_focused(w));
        assert!(!v.picker.open);
        assert_eq!(v.picker.secondary, Some(12))
    });
    press(cx, "down");
    press(cx, "a");
    cx.update(|_, app| assert_eq!(view.read(app).picker.query, "a"));
    press(cx, "escape");
    cx.update(|_, app| assert!(!view.read(app).picker.open));
    press(cx, "enter");
    click(cx, 300., 630.);
    cx.update(|_, app| assert!(!view.read(app).picker.open));
    click(cx, 60., 540.);
    click(cx, 92., 300.);
    cx.update(|_, app| assert_eq!(view.read(app).picker.selected, 1));
}

#[gpui::test]
fn keyboard_and_blocker_resize(cx: &mut TestAppContext) {
    let (view, cx) = sheet(cx, "default", "wait");
    let handle = cx.update(|w, _| w.window_handle());
    cx.simulate_window_visual_viewport_change(handle, rect(0., 12., 320., 340.));
    draw(cx);
    click(cx, 24., 602.);
    click(cx, 24., 602.);
    cx.update(|_, app| assert!(view.read(app).wait_open));
    for count in [20, 6, 1, 0] {
        cx.update(|_, app| {
            view.update(app, |v, cx| {
                v.blockers.truncate(count);
                cx.notify()
            })
        });
        draw(cx);
        let bounds = cx.debug_bounds("wait-popup").unwrap();
        assert!(
            bounds.bottom() <= px(344.) && bounds.top() >= px(20.),
            "{bounds:?}"
        );
        if count == 20 {
            let target = cx.debug_bounds("delete-0").unwrap().center();
            click(cx, target.x.into(), target.y.into());
            cx.update(|_, app| assert_eq!(view.read(app).blockers.len(), 19))
        }
    }
    press(cx, "escape");
    cx.update(|w, app| {
        assert!(!view.read(app).wait_open);
        assert!(view.read(app).trigger.is_focused(w))
    })
}

#[gpui::test]
fn touch_drag_and_keyboard_pick(cx: &mut TestAppContext) {
    let (view, cx) = sheet(cx, "touch", "form");
    for phase in [gpui::TouchPhase::Started, gpui::TouchPhase::Ended] {
        cx.simulate_event(gpui::TouchEvent {
            id: gpui::TouchId(1),
            phase,
            position: point(px(202.), px(102.)),
            ..Default::default()
        })
    }
    draw(cx);
    cx.update(|_, app| assert_eq!(view.read(app).last, Some(Action::Button(3))));
    click(cx, 32., 544.);
    let thumb = cx.debug_bounds("thumb").unwrap().center();
    cx.simulate_mouse_down(thumb, MouseButton::Left, Default::default());
    let end = point(thumb.x, thumb.y + px(45.));
    cx.simulate_mouse_move(end, Some(MouseButton::Left), Default::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Default::default());
    draw(cx);
    cx.update(|_, app| assert!(view.read(app).list.offset().y < px(-45.)));
    press(cx, "escape");
    let (view, cx) = sheet(&mut cx.cx, "default", "wait");
    let button = cx.debug_bounds("delete-0").unwrap().center();
    click(cx, button.x.into(), button.y.into());
    cx.update(|w, app| {
        let v = view.read(app);
        assert_eq!(v.blockers.len(), 19);
        assert!(v.wait_search.is_focused(w));
    });
    press(cx, "z");
    press(cx, "enter");
    cx.update(|_, app| assert_eq!(view.read(app).blockers.len(), 19));
    press(cx, "backspace");
    press(cx, "down");
    press(cx, "enter");
    cx.update(|w, app| {
        let v = view.read(app);
        assert_eq!(v.blockers.last().unwrap(), "Task 21");
        assert_eq!(v.blockers.len(), 20);
        assert!(v.trigger.is_focused(w));
    });
}

#[gpui::test]
fn field_focus_clipboard_and_readonly(cx: &mut TestAppContext) {
    for dark in [false, true] {
        for state in ["default", "error"] {
            let (view, cx) =
                cx.add_window_view(|_, cx| Controls::new(true, dark, state, "form", cx));
            cx.simulate_resize(size(px(320.), px(648.)));
            cx.simulate_accessibility_activation();
            draw(cx);
            click(cx, 36., 342.);
            press(cx, "secondary-a");
            press(cx, "secondary-c");
            press(cx, "secondary-x");
            let tree = cx.update(|w, _| w.debug_a11y_tree_json().unwrap());
            assert!(tree.contains(r#""value": """#), "{tree}");
            press(cx, "secondary-v");
            press(cx, "left");
            press(cx, "secondary-z");
            press(cx, "secondary-shift-z");
            click(cx, 182., 397.);
            press(cx, "secondary-a");
            press(cx, "secondary-x");
            let tree = cx.update(|w, _| w.debug_a11y_tree_json().unwrap());
            assert_eq!(tree.matches(r#""value": "Example""#).count(), 4, "{tree}");
            cx.update(|_, app| assert_eq!(view.read(app).last, None));
        }
    }
}

#[gpui::test]
fn menu_focus_scroll_and_reflow(cx: &mut TestAppContext) {
    let (view, cx) = sheet(cx, "default", "tool");
    click(cx, 24., 602.);
    cx.update(|_, app| assert!(!view.read(app).picker.open));
    click(cx, 24., 602.);
    press(cx, "ctrl-a");
    let handle = cx.update(|w, _| w.window_handle());
    cx.simulate_window_visual_viewport_change(handle, rect(0., 40., 320., 362.));
    draw(cx);
    let bounds = cx.debug_bounds("item-popup").unwrap();
    assert_eq!(bounds.bottom(), px(394.));
    let row = point(px(72.), bounds.top() + px(85.));
    cx.simulate_mouse_move(row, None, Default::default());
    draw(cx);
    cx.update(|_, app| assert_eq!(view.read(app).picker.active, Some(1)));
    cx.simulate_event(gpui::ScrollEvent {
        position: row,
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-45.))),
        ..Default::default()
    });
    draw(cx);
    cx.update(|_, app| assert!(view.read(app).list.offset().y < px(0.)));
    press(cx, "z");
    press(cx, "enter");
    cx.update(|_, app| assert!(view.read(app).picker.active.is_none()));
    press(cx, "escape");
    let (view, cx) = sheet(&mut cx.cx, "default", "wait");
    click(cx, 305., 40.);
    cx.update(|_, app| assert!(!view.read(app).wait_open));
    cx.update(|_, app| view.update(app, |v, _| v.blockers.clear()));
    draw(cx);
    click(cx, 24., 604.);
    cx.update(|w, app| assert!(view.read(app).wait_search.is_focused(w)));
    let pos = cx.debug_bounds("task-0").unwrap().center();
    cx.simulate_mouse_move(pos, None, Default::default());
    click(cx, pos.x.into(), pos.y.into());
    cx.update(|_, app| assert_eq!(view.read(app).blockers.len(), 1));
}

#[gpui::test]
fn button_state_matrix(cx: &mut TestAppContext) {
    let output = std::env::var_os("CONTROLS_A11Y").map(std::path::PathBuf::from);
    if let Some(dir) = &output {
        std::fs::create_dir_all(dir).unwrap()
    }
    let record = |key: &str, cx: &mut VisualTestContext| {
        if let Some(dir) = &output {
            let tree = cx.update(|w, _| w.debug_a11y_tree_json().unwrap());
            std::fs::write(dir.join(format!("{key}.json")), tree).unwrap();
        }
    };
    for dark in [true, false] {
        for state in [
            "default", "error", "answered", "selected", "disabled", "loading", "touch",
        ] {
            let (view, cx) =
                cx.add_window_view(|_, cx| Controls::new(true, dark, state, "form", cx));
            cx.simulate_accessibility_activation();
            for (width, scale) in [(320., 1.), (800., 1.5), (320., 2.)] {
                cx.simulate_resize(size(px(width), px(648.)));
                cx.simulate_scale_factor_change(scale);
                draw(cx);
                let key = format!("{dark}-{width}-{scale}-{state}");
                record(&key, cx);
                for i in 0..BUTTONS.len() {
                    let (x, y) = (20. + (i % 2) as f32 * 144., 16. + (i / 2) as f32 * 48.);
                    let pt = point(px(x), px(y));
                    cx.update(|_, app| view.update(app, |v, _| v.last = None));
                    cx.simulate_mouse_move(pt, None, Default::default());
                    draw(cx);
                    cx.simulate_mouse_down(pt, MouseButton::Left, Default::default());
                    draw(cx);
                    cx.update(|_, app| assert_eq!(view.read(app).last, None));
                    cx.simulate_mouse_up(pt, MouseButton::Left, Default::default());
                    draw(cx);
                    let expected =
                        (!matches!(state, "disabled" | "loading")).then_some(Action::Button(i));
                    cx.update(|_, app| assert_eq!(view.read(app).last, expected, "{key} {i}"));
                    for k in ["enter", "space"] {
                        cx.update(|_, app| view.update(app, |v, _| v.last = None));
                        press(cx, k);
                        cx.update(|_, app| {
                            assert_eq!(view.read(app).last, expected, "{key} {i} {k}")
                        });
                    }
                }
                if state == "default" && scale == 1. {
                    click(cx, 24., 25.);
                    for index in 0..=20 {
                        if index > 0 {
                            cx.update(|w, app| w.focus_next(app));
                            draw(cx)
                        }
                        record(&format!("{key}-tab-{index:02}"), cx);
                        cx.update(|w, app| {
                            let controls = view.read(app);
                            assert_eq!(controls.tabs[0].is_focused(w), index == 18);
                            assert_eq!(controls.trigger.is_focused(w), index == 19);
                        });
                    }
                }
            }
        }
    }
}

#[gpui::test]
fn wait_rows_and_keyboard_scroll(cx: &mut TestAppContext) {
    let (view, cx) = sheet(cx, "default", "wait");
    // The test font can wrap the helper. Check the row positions relative
    // to the scrollport independently of the number of helper lines.
    let chosen = cx.debug_bounds("chosen").unwrap();
    assert_eq!(chosen.size.height, px(128.));
    for (i, id) in ["delete-0", "delete-1", "delete-2", "delete-3", "delete-4"]
        .into_iter()
        .enumerate()
    {
        let bounds = cx.debug_bounds(id).unwrap();
        assert_eq!(bounds.top(), chosen.top() + px(6. + 24. * i as f32));
        assert_eq!(bounds.size, size(px(12.), px(12.)));
    }
    let handle = cx.update(|w, _| w.window_handle());
    cx.simulate_window_visual_viewport_change(handle, rect(0., 12., 320., 340.));
    draw(cx);
    let first = cx.debug_bounds("delete-0").unwrap().center();
    click(cx, first.x.into(), first.y.into());
    let results = cx.debug_bounds("tasks").unwrap();
    assert!(results.bottom() <= px(344.));
    press(cx, "up");
    draw(cx);
    let last = cx.debug_bounds("task-12").unwrap();
    assert!(
        last.top() >= results.top() && last.bottom() <= results.bottom(),
        "{last:?} {results:?}"
    );
    press(cx, "down");
    draw(cx);
    assert_eq!(cx.debug_bounds("task-0").unwrap().top(), results.top());
    press(cx, "up");
    press(cx, "enter");
    cx.update(|w, app| {
        let v = view.read(app);
        assert_eq!(v.blockers.last().unwrap(), "Task 32");
        assert!(v.trigger.is_focused(w));
    });
}

#[gpui::test]
fn tool_selection_and_disabled_activation(cx: &mut TestAppContext) {
    for state in ["selected", "disabled"] {
        let (view, cx) = sheet(cx, state, "tool");
        assert!(cx.debug_bounds("item-popup").is_none());
        let target = point(px(30.), px(606.));
        cx.simulate_mouse_move(target, None, Default::default());
        draw(cx);
        cx.update(|_, app| assert!(view.read(app).hover_tool));
        click(cx, 30., 606.);
        let enabled = state == "selected";
        cx.update(|_, app| assert_eq!(view.read(app).picker.open, enabled));
        press(cx, "escape");
        press(cx, "down");
        cx.update(|_, app| assert_eq!(view.read(app).picker.open, enabled));
    }
}
