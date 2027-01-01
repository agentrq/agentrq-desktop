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
    // Nothing is left before the caret, then only the line break.
    expect(&v, cx, "cmd-backspace", "\nthree", 0, 0);
    expect(&v, cx, "cmd-down cmd-left cmd-backspace", "three", 0, 0);
    expect(&v, cx, "o n e enter cmd-up cmd-delete", "\nthree", 0, 0);
    expect(&v, cx, "cmd-delete", "three", 0, 0);
    expect(&v, cx, "cmd-delete cmd-delete", "", 0, 0);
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

#[gpui::test]
fn typing_paste_and_selection_undo_separately(cx: &mut TestAppContext) {
    let (v, cx) = field(cx, false, "old");
    expect(&v, cx, "ctrl-end ctrl-shift-home n e w", "new", 3, 3);
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("!".into())));
    expect(&v, cx, "ctrl-shift-v", "new!", 4, 4);
    expect(&v, cx, "ctrl-z", "new", 3, 3);
    expect(&v, cx, "ctrl-z", "old", 3, 0);
    expect(&v, cx, "ctrl-y left right x ctrl-z", "new", 3, 3);
    expect(&v, cx, "y ctrl-y", "newy", 4, 4);
}

#[gpui::test]
fn secret_fields_keep_editing_private(cx: &mut TestAppContext) {
    let (v, cx) = cx.add_window_view(|w, cx| {
        let mut v = Editor::secret("Token", crate::theme::LIGHT, cx);
        v.mac = false;
        v.set_value("abc👩‍💻", cx);
        w.focus(&v.handle, cx);
        v
    });
    cx.simulate_accessibility_activation();
    cx.update(|w, app| {
        w.draw(app).clear(app);
        let tree = w.debug_a11y_tree_json().unwrap();
        assert!(!tree.contains("abc") && tree.contains("PasswordInput"));
        app.write_to_clipboard(ClipboardItem::new_string("unchanged".into()));
        v.update(app, |v, cx| {
            assert_eq!(v.rows[0].cells.len(), 4);
            assert!(v.text_for_range(0..3, &mut None, w, cx).is_none());
            assert_eq!(v.text_length_utf16(w, cx), Some(8));
            v.set_selected_text_range(3..8, w, cx);
            assert_eq!(v.buffer.current.selection(), 3..14);
        })
    });
    expect(&v, cx, "ctrl-c ctrl-x backspace", "abc", 3, 3);
    assert_eq!(
        cx.read_from_clipboard().unwrap().text().unwrap(),
        "unchanged"
    );
    cx.update(|_, app| {
        v.update(app, |v, cx| {
            v.masked = false;
            v.numeric = true;
            v.set_value("", cx);
        })
    });
    expect(&v, cx, "1 a 2 ctrl-v", "12", 2, 2);
}

#[gpui::test]
fn wrapped_line_end_stays_on_the_same_visual_row(cx: &mut TestAppContext) {
    let t = "one two three four five six seven eight nine ten ".repeat(5);
    let (v, cx) = field(cx, true, &t);
    cx.update(|w, app| w.draw(app).clear(app));
    let end = v.read_with(cx, |v, _| {
        assert!(v.rows.len() > 2);
        v.rows[0].range.end
    });
    expect(&v, cx, "cmd-right", &t, end, end);
    v.read_with(cx, |v, _| assert_eq!(v.row(end), 0));
    expect(&v, cx, "cmd-shift-left", &t, end, 0);
    expect(&v, cx, "cmd-down", &t, t.len(), t.len());
    v.read_with(cx, |v, _| assert!(v.scroll.y > px(0.)));
    expect(&v, cx, "cmd-up", &t, 0, 0);
    v.read_with(cx, |v, _| assert_eq!(v.scroll.y, px(0.)));
}

#[gpui::test]
fn composer_keeps_literal_breaks_and_completes_at_the_caret(cx: &mut TestAppContext) {
    let (v, cx) = field(cx, false, "");
    cx.update(|_, app| {
        v.update(app, |v, cx| {
            v.mode = Mode::Composer;
            v.documents = vec![
                ("a".into(), "Last day".into()),
                ("b".into(), "Day one".into()),
            ];
            v.set_value("see #day here", cx);
            v.select(8, false);
            assert_eq!(v.options(), ["b", "a"]);
        })
    });
    expect(&v, cx, "tab", "see  here", 4, 4);
    expect(&v, cx, "ctrl-z shift-enter", "see #day\n here", 9, 9);
    cx.update(|_, app| v.update(app, |v, cx| v.set_value("- first", cx)));
    expect(&v, cx, "enter", "- first\n- ", 10, 10);
    expect(&v, cx, "ctrl-z shift-enter", "- first\n", 8, 8);
}
// The same unframed editor serves searches, workflow source, step instructions,
// skill files, project descriptions and workspace settings.
#[cfg(target_os = "linux")]
#[test]
fn padded_editor_focus_pixels() {
    struct Sample(Entity<Editor>, Feedback);
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let frame = div()
                .bg(rgb(0xaaaaaa))
                .border_1()
                .border_color(rgb(0xcccccc))
                .p(px(8.))
                .child(self.0.clone());
            div()
                .bg(rgb(0x888888))
                .p(px(4.))
                .child(Frame(frame, self.0.clone(), self.1))
        }
    }
    let mut cx = crate::headless::context();
    for (style, border, ring) in [
        (Feedback::Border(0x99a1af), 0x99a1af, false),
        (Feedback::Search(DARK), 0x52525c, false),
        (Feedback::Search(crate::theme::LIGHT), 0x99a1af, false),
        (Feedback::Ring(0), 0xcccccc, true),
        (Feedback::Field(false), 0x101828, true),
        (Feedback::Field(true), 0xd4d4d8, true),
    ] {
        let window = cx
            .open_window(size(px(200.), px(60.)), |w, cx| {
                let editor = cx.new(|cx| {
                    let mut e = Editor::new(Mode::TextArea(1), "Text", crate::theme::LIGHT, cx);
                    e.unframed();
                    w.focus(&e.handle, cx);
                    e
                });
                cx.new(|_| Sample(editor, style))
            })
            .unwrap()
            .into();
        cx.simulate_window_scale_factor_change(window, 1.);
        cx.update_window(window, |_, w, cx| {
            w.draw(cx).clear(cx);
            w.dispatch_keystroke(Keystroke::parse("x").unwrap(), cx);
            w.draw(cx).clear(cx);
            let on = w.render_to_image().unwrap();
            w.blur(cx);
            w.draw(cx).clear(cx);
            let off = w.render_to_image().unwrap();
            assert_eq!(u32::from_be_bytes(on[(4, 18)].0) >> 8, border);
            assert_eq!(on[(2, 18)] != off[(2, 18)], ring);
            assert_eq!(on[(13, 18)], off[(13, 18)]);
        })
        .unwrap();
    }
}

#[gpui::test]
fn caret_blink_restarts_after_input(cx: &mut TestAppContext) {
    let (v, cx) = field(cx, false, "");
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(550));
    cx.run_until_parked();
    v.read_with(cx, |v, _| assert!(v.caret_hidden));
    expect(&v, cx, "x", "x", 1, 1);
    v.read_with(cx, |v, _| assert!(!v.caret_hidden));
}

#[cfg(target_os = "linux")]
#[gpui::test]
fn regular_composer_paste_prefers_files_but_plain_paste_never_attaches(cx: &mut TestAppContext) {
    let (v, cx) = field(cx, false, "");
    let attached = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = attached.clone();
    cx.update(|_, app| {
        app.set_global(ClipboardFiles(|| vec!["/tmp/demo.txt".into()]));
        app.write_to_clipboard(ClipboardItem::new_string("plain".into()));
        app.subscribe(&v, move |_, event: &EditorEvent, _| {
            if let EditorEvent::Attach(entries) = event
                && let [ClipboardEntry::ExternalPaths(paths)] = entries.as_slice()
            {
                assert_eq!(paths.0[0], std::path::Path::new("/tmp/demo.txt"));
                seen.set(seen.get() + 1);
            }
        })
        .detach();
    });
    expect(&v, cx, "ctrl-v", "plain", 5, 5);
    cx.update(|_, app| v.update(app, |v, _| v.mode = Mode::Composer));
    expect(&v, cx, "ctrl-v", "plain", 5, 5);
    expect(&v, cx, "ctrl-shift-v", "plainplain", 10, 10);
    assert_eq!(attached.get(), 1);
}

#[gpui::test]
fn mac_composer_uses_command_for_cut_paste_history_and_send(cx: &mut TestAppContext) {
    let (view, cx) = field(cx, true, "");
    let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let messages = sent.clone();
    let draft = "Hello 👋 مرحبا\n/review ";
    cx.update(|_, app| {
        view.update(app, |editor, cx| {
            editor.mode = Mode::Composer;
            editor.set_value(draft, cx);
        });
        app.subscribe(&view, move |_, event: &EditorEvent, _| {
            if let EditorEvent::Submit(text) = event {
                messages.borrow_mut().push(text.clone())
            }
        })
        .detach();
    });
    cx.update(|w, app| w.draw(app).clear(app));
    let start = draft.find('/').unwrap();
    expect(&view, cx, "ctrl-a", draft, start, start);
    expect(&view, cx, "cmd-a cmd-x cmd-v cmd-z", "", 0, 0);
    expect(&view, cx, "cmd-shift-z", draft, draft.len(), draft.len());
    assert!(sent.borrow().is_empty());
    cx.simulate_keystrokes("cmd-enter");
    assert_eq!(*sent.borrow(), [draft]);
}

#[test]
fn text_wins_over_the_picture_beside_it() {
    use gpui::{ClipboardEntry, ClipboardString, ExternalPaths, Image, ImageFormat};
    let image = || ClipboardEntry::Image(Image::from_bytes(ImageFormat::Png, b"picture".to_vec()));
    let words = |s: &str| ClipboardEntry::String(ClipboardString::new(s.into()));
    let file = || ClipboardEntry::ExternalPaths(ExternalPaths(Default::default()));
    assert!(super::attaches(&[image()]));
    assert!(super::attaches(&[words(""), image()]));
    assert!(!super::attaches(&[image(), words("cells")]));
    assert!(!super::attaches(&[words("cells")]));
    assert!(super::attaches(&[words("notes.txt"), file()]));
}
#[gpui::test]
fn slash_menu_ranks_prefix_before_contains(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let field = cx.new(|cx| Editor::new(Mode::Composer, "Commands", crate::theme::LIGHT, cx));
        field.update(cx, |e, cx| {
            e.candidates = vec!["/review".into(), "/view".into(), "/check".into()];
            e.set_value("/Vi", cx);
            assert_eq!(e.options(), ["/view", "/review"]);
            e.descriptions
                .insert("/view".into(), ("".into(), "".into()));
            e.descriptions
                .insert("/review".into(), ("".into(), "skill".into()));
            e.set_value("try /vi", cx);
            assert_eq!(e.options(), ["/review"]);
            e.set_value("try /tmp/vi", cx);
            assert!(e.options().is_empty());
        });
    })
}

#[gpui::test]
fn accepting_skill_replaces_the_suffix_and_reuses_the_space(cx: &mut TestAppContext) {
    let (v, cx) = field(cx, false, "");
    cx.update(|w, app| {
        v.update(app, |e, cx| {
            e.mode = Mode::Composer;
            e.candidates = vec!["/review".into(), "/check".into()];
            e.descriptions
                .insert("/check".into(), ("".into(), "".into()));
            e.set_value("use /rex here", cx);
            e.select(7, false);
            e.choose("/review".into(), w, cx);
            assert_eq!(e.value(), "use /review here");
            assert_eq!(e.selection(), 12..12);
            e.set_value("/ch", cx);
            e.choose("/check".into(), w, cx);
            assert_eq!(e.value(), "/check");
            assert!(e.options().is_empty());
        })
    });
}

#[gpui::test]
fn input_filter_preserves_caret_and_undo(cx: &mut TestAppContext) {
    let (view, cx) = field(cx, false, "tail");
    view.update(cx, |editor, cx| {
        editor.input_filter = Some(|s| s.to_ascii_lowercase().replace(' ', "_"));
        editor.type_over(0..0, "QA ", cx);
        assert_eq!(editor.value(), "qa_tail");
        assert_eq!(editor.selection(), 3..3);
    });
    expect(&view, cx, "ctrl-z", "tail", 0, 0);
}

#[gpui::test]
fn select_inside_unicode_markup(cx: &mut TestAppContext) {
    let (view, cx) = field(cx, false, "**café**");
    view.update(cx, |e, cx| {
        e.select_range(2..7, cx);
        assert_eq!(e.selection(), 2..7);
        e.select_range(1..6, cx);
        assert_eq!(e.selection(), 2..7);
        e.select_all(cx);
        assert_eq!(e.selection(), 0..9);
    });
}
