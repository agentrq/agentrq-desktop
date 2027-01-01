// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

fn field<'a>(
    cx: &'a mut TestAppContext,
    mac: bool,
    text: &str,
) -> (Entity<Editor>, &'a mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|w, cx| {
        let mut v = Editor::new(Mode::TextArea(2), "Note", crate::theme::LIGHT, cx);
        v.mac = mac;
        v.set_value(text, cx);
        w.focus(&v.handle, cx);
        v
    });
    cx.simulate_resize(size(px(400.), px(300.)));
    cx.update(|w, app| w.draw(app).clear(app));
    (view, cx)
}
fn expect(
    view: &Entity<Editor>,
    cx: &mut VisualTestContext,
    keys: &str,
    text: &str,
    anchor: usize,
    cursor: usize,
) {
    cx.simulate_keystrokes(keys);
    cx.update(|w, app| {
        w.draw(app).clear(app);
        let v = view.read(app);
        assert_eq!(
            (v.value(), v.buffer.current.anchor, v.buffer.current.cursor),
            (text, anchor, cursor),
            "{keys}"
        );
    });
}

#[gpui::test]
fn mac_navigation_and_deletion(cx: &mut TestAppContext) {
    let t = "one two\nthree";
    let (v, cx) = field(cx, true, t);
    for (keys, a, b) in [
        ("alt-right", 3, 3),
        ("shift-alt-right", 3, 7),
        ("shift-alt-left", 3, 4),
        ("cmd-left", 0, 0),
        ("cmd-shift-right", 0, 7),
        ("cmd-shift-left", 0, 0),
        ("cmd-down", 13, 13),
        ("cmd-shift-up", 13, 0),
        ("cmd-shift-down", 13, 13),
        ("alt-up", 8, 8),
        ("shift-alt-up", 8, 0),
        ("shift-alt-down", 8, 7),
        ("cmd-up", 0, 0),
    ] {
        expect(&v, cx, keys, t, a, b)
    }
    expect(&v, cx, "alt-delete", " two\nthree", 0, 0);
    expect(&v, cx, "cmd-z", t, 0, 0);
    expect(&v, cx, "cmd-shift-z", " two\nthree", 0, 0);
    expect(&v, cx, "cmd-z cmd-right alt-backspace", "one \nthree", 4, 4);
    expect(&v, cx, "cmd-backspace", "\nthree", 0, 0);
}
#[gpui::test]
fn mac_control_bindings(cx: &mut TestAppContext) {
    let t = "abc\nabc";
    let (v, cx) = field(cx, true, t);
    for (keys, i) in [
        ("ctrl-e", 3),
        ("ctrl-a", 0),
        ("ctrl-f", 1),
        ("ctrl-n", 5),
        ("ctrl-p", 1),
        ("ctrl-b", 0),
    ] {
        expect(&v, cx, keys, t, i, i)
    }
    expect(&v, cx, "ctrl-d", "bc\nabc", 0, 0);
    expect(&v, cx, "ctrl-e ctrl-h", "b\nabc", 1, 1);
    expect(&v, cx, "ctrl-k", "babc", 1, 1);
    expect(&v, cx, "ctrl-y", "b\nabc", 2, 2);
    expect(&v, cx, "ctrl-f ctrl-t", "b\nbac", 4, 4);
    expect(&v, cx, "ctrl-o", "b\nba\nc", 4, 4);
    expect(&v, cx, "ctrl-k", "b\nbac", 4, 4);
}
#[gpui::test]
fn pc_navigation_clipboard_and_history(cx: &mut TestAppContext) {
    let t = "one two";
    let (v, cx) = field(cx, false, t);
    expect(&v, cx, "ctrl-right", t, 4, 4);
    expect(&v, cx, "ctrl-shift-left", t, 4, 0);
    expect(
        &v,
        cx,
        "ctrl-insert ctrl-end shift-insert",
        "one twoone ",
        11,
        11,
    );
    expect(&v, cx, "ctrl-z", t, 7, 7);
    expect(&v, cx, "ctrl-y", "one twoone ", 11, 11);
    expect(&v, cx, "ctrl-z ctrl-home ctrl-delete", "two", 0, 0);
    expect(&v, cx, "ctrl-z ctrl-shift-z", "two", 0, 0);
    expect(&v, cx, "ctrl-z ctrl-end ctrl-backspace", "one ", 4, 4);
    expect(&v, cx, "ctrl-a shift-delete", "", 0, 0);
    expect(&v, cx, "shift-insert", "one ", 4, 4);
    expect(&v, cx, "ctrl-shift-home", "one ", 4, 0);
}
#[gpui::test]
fn page_and_short_rows_keep_column(cx: &mut TestAppContext) {
    let t = "abcd\nx\nabcd\nx\nabcd";
    let (v, cx) = field(cx, false, t);
    expect(&v, cx, "right right right down", t, 6, 6);
    expect(&v, cx, "down", t, 10, 10);
    expect(&v, cx, "shift-pagedown", t, 10, 17);
    expect(&v, cx, "pageup", t, 10, 10);
}
#[test]
fn unicode_word_and_paragraph_ranges() {
    for s in [
        "e\u{301}cole",
        "👩🏽‍💻",
        "İstanbul",
        "שלום",
        "مرحبا",
        "こんにちは",
        "世界",
        "中国",
    ] {
        let text = format!("a {s} z");
        assert_eq!(&text[click_range(&text, 2, 2)], s);
        let snap = Snapshot {
            text,
            cursor: 2,
            ..Default::default()
        };
        assert_eq!(snap.word(true, false), 2 + s.len(), "{s}");
    }
    assert_eq!(click_range("one\ntwo three\nx", 7, 3), 4..14);
    assert_eq!(click_range("abc", 3, 2), 0..3);
    assert_eq!(click_range("", 0, 2), 0..0);
}
#[gpui::test]
fn words_paragraphs_shift_and_context_menu(cx: &mut TestAppContext) {
    let (view, cx) = field(cx, false, "one two\nthree");
    let pos = |i| {
        view.read_with(cx, |v, _| {
            v.bounds.origin + v.position(i) + point(px(0.), px(4.))
        })
    };
    let (one, two, three) = (pos(1), pos(5), pos(9));
    let down = |position, click_count| MouseDownEvent {
        button: MouseButton::Left,
        position,
        click_count,
        modifiers: Default::default(),
        first_mouse: false,
    };
    cx.simulate_event(down(two, 2));
    cx.update(|w, app| w.draw(app).clear(app));
    view.read_with(cx, |v, _| assert_eq!(v.buffer.current.selection(), 4..7));
    cx.simulate_mouse_move(one, MouseButton::Left, Default::default());
    view.read_with(cx, |v, _| assert_eq!(v.buffer.current.selection(), 0..7));
    cx.simulate_mouse_move(three, MouseButton::Left, Default::default());
    cx.simulate_mouse_up(three, MouseButton::Left, Default::default());
    view.read_with(cx, |v, _| assert_eq!(v.buffer.current.selection(), 4..13));
    cx.simulate_event(down(one, 3));
    cx.simulate_mouse_up(one, MouseButton::Left, Default::default());
    view.read_with(cx, |v, _| assert_eq!(v.buffer.current.selection(), 0..8));
    cx.simulate_click(
        two,
        Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    view.read_with(cx, |v, _| assert_eq!(v.buffer.current.selection(), 0..5));
    cx.simulate_mouse_down(one, MouseButton::Right, Default::default());
    cx.update(|w, app| w.draw(app).clear(app));
    view.read_with(cx, |v, _| assert_eq!(v.menu, Some(one)));
    cx.simulate_keystrokes("escape");
    view.read_with(cx, |v, _| assert!(v.menu.is_none()));
    #[cfg(target_os = "linux")]
    {
        cx.simulate_mouse_down(three, MouseButton::Middle, Default::default());
        view.read_with(cx, |v, _| assert_eq!(v.value(), "one two\ntone three"));
    }
}
