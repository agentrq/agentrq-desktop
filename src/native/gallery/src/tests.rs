// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use gpui::{App, Bounds, Pixels, Point, TestAppContext, UTF16Selection, point};
use std::ops::Range;

#[gpui::test]
fn switch_input_and_accessibility(cx: &mut TestAppContext) {
    cx.update(bind_navigation);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let root = cx.focus_handle();
        window.focus(&root, cx);
        Gallery {
            root,
            specimen: Specimen::Switch,
            dark: false,
            checked: false,
        }
    });
    cx.simulate_resize(size(px(192.), px(96.)));
    cx.simulate_accessibility_activation();
    cx.simulate_keystrokes("tab");
    for (key, checked) in [("space", true), ("enter", false)] {
        let keystroke = cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            gpui::Keystroke::parse_with_os(key, cx.platform_info().os).unwrap()
        });
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).checked, checked);
            window.draw(cx).clear(cx);
            let tree = window.debug_a11y_tree_json().unwrap();
            assert!(tree.contains(r#""role": "Switch""#));
            assert!(tree.contains(r#""label": "Notifications""#));
            assert!(
                tree.contains(if checked {
                    r#""toggled": "True""#
                } else {
                    r#""toggled": "False""#
                }),
                "{tree}"
            );
        });
    }
    for scale in [1., 1.5, 2., 1.] {
        cx.simulate_scale_factor_change(scale);
        cx.run_until_parked();
        cx.update(|window, _| {
            assert_eq!(window.scale_factor(), scale);
            assert_eq!(window.viewport_size(), size(px(192.), px(96.)));
        });
        cx.simulate_click(point(px(96.), px(48.)), Default::default());
        cx.update(|_, cx| assert!(view.read(cx).checked));
        cx.simulate_click(point(px(96.), px(48.)), Default::default());
        cx.update(|_, cx| assert!(!view.read(cx).checked));
    }
}

// A single insertion point exercises GPUI's platform IME boundary independently
// of the editor planned for the component library. Offsets cross the boundary
// in UTF-16 code units, including text outside the basic multilingual plane.
#[derive(Default)]
struct Composition {
    units: Vec<u16>,
    marked: Option<Range<usize>>,
}

impl gpui::InputHandler for Composition {
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut App,
    ) -> Option<UTF16Selection> {
        let end = self.units.len();
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(&mut self, _: &mut Window, _: &mut App) -> Option<Range<usize>> {
        self.marked.clone()
    }

    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<String> {
        String::from_utf16(self.units.get(range)?).ok()
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.replace_and_mark_text_in_range(range, text, None, window, cx);
        self.unmark_text(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        _: &mut App,
    ) {
        let end = self.units.len();
        let range = range.or(self.marked.take()).unwrap_or(end..end);
        let start = range.start;
        self.units.splice(range, text.encode_utf16());
        self.marked = Some(start..start + text.encode_utf16().count());
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut App) {
        self.marked = None;
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<Bounds<Pixels>> {
        None
    }
    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<usize> {
        None
    }
}

#[gpui::test]
fn ime_preedit_commit_and_cancel(cx: &mut TestAppContext) {
    let cx = cx.add_empty_window();
    let mut input = cx.update(|window, cx| {
        gpui::PlatformInputHandler::new(window.to_async(cx), Box::<Composition>::default())
    });
    input.replace_text_in_range(None, "🌍");
    input.replace_and_mark_text_in_range(None, "ni", None);
    assert_eq!(input.marked_text_range(), Some(2..4));
    input.replace_and_mark_text_in_range(None, "に", None);
    assert_eq!(input.marked_text_range(), Some(2..3));
    input.replace_text_in_range(None, "日");
    assert_eq!(input.marked_text_range(), None);
    input.replace_and_mark_text_in_range(None, "仮", None);
    input.replace_text_in_range(None, "");
    assert_eq!(input.marked_text_range(), None);
    assert_eq!(input.selected_text_range(false).unwrap().range, 3..3);
    assert_eq!(
        input.text_for_range(0..3, &mut None).as_deref(),
        Some("🌍日")
    );
}
