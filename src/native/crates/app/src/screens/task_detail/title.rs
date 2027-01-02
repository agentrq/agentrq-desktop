// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Renaming a task in its header.
use super::*;

pub(crate) struct TitleEdit {
    pub(super) key: Key,
    pub(in crate::shell) field: Entity<ui::editor::Editor>,
}

pub(super) fn title_open(
    created: Option<chrono::DateTime<chrono::FixedOffset>>,
    now: chrono::DateTime<chrono::Utc>,
) -> bool {
    created.is_some_and(|created| now.signed_duration_since(created) <= chrono::Duration::days(7))
}

pub(super) fn limited_title(s: &str) -> &str {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        n += c.len_utf16();
        if n > 200 {
            return &s[..i];
        }
    }
    s
}

pub(super) fn metrics(narrow: bool) -> (ui::editor::Inline, f32) {
    let size = if narrow { 18. } else { 20. };
    (
        ui::editor::Inline {
            size,
            line: size * 1.25,
            height: size * 1.25,
            weight: FontWeight::BLACK,
        },
        -0.025 * size,
    )
}

impl Desktop {
    /// The title to start from: one that could not be saved is not typed twice.
    pub(crate) fn title_to_edit(&self, key: &Key, title: &str) -> String {
        match &self.title_unsaved {
            Some((k, typed)) if k == key => typed.clone(),
            _ => title.to_owned(),
        }
    }
    pub(super) fn edit_title(
        &mut self,
        key: Key,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self.board.task(&key) else {
            return;
        };
        let field = cx.new(|cx| {
            let mut editor = ui::editor::Editor::new(ui::editor::Mode::Field, "Task title", p, cx);
            editor.unframed();
            editor.set_value(&self.title_to_edit(&key, &task.title), cx);
            editor.select_all(cx);
            editor
        });
        cx.subscribe(&field, |_, field, event, cx| {
            if matches!(event, ui::editor::EditorEvent::Changed) {
                let s = field.read(cx).value();
                let short = limited_title(s);
                if short != s {
                    let short = short.to_string();
                    field.update(cx, |e, cx| e.set_value(&short, cx));
                }
            }
        })
        .detach();
        let handle = field.focus_handle(cx);
        self.title_edit = Some(TitleEdit { key, field });
        w.focus(&handle, cx);
        cx.notify();
    }
    pub(super) fn finish_title(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.title_edit.take() else {
            return;
        };
        let title = limited_title(edit.field.read(cx).value()).trim();
        if !title.is_empty()
            && let Some(task) = self.board.task(&edit.key)
            && task.title != title
        {
            if self.demo {
                if let Some(t) = self.board.tasks.iter_mut().find(|t| t.key == edit.key) {
                    t.title = title.into();
                }
            } else {
                self.dispatch(Command::Change(edit.key, Change::Rename(title.into())));
            }
        }
        cx.notify();
    }
}
#[test]
fn rename_window_and_input_limit_match_the_title_field() {
    for (narrow, size) in [(true, 18.), (false, 20.)] {
        let (style, tracking) = metrics(narrow);
        assert_eq!(
            (style.size, style.line, style.height),
            (size, 1.25 * size, 1.25 * size)
        );
        assert_eq!(style.weight, FontWeight::BLACK);
        assert!((tracking + size / 40.).abs() < 0.0001);
    }
    let now = chrono::Utc::now();
    assert!(!title_open(None, now));
    let created = (now - chrono::Duration::days(7)).fixed_offset();
    assert!(title_open(Some(created), now));
    assert!(!title_open(
        Some(created),
        now + chrono::Duration::milliseconds(1)
    ));
    let s = "é".repeat(199);
    assert_eq!(limited_title(&format!("{s}😀")), s);
    assert_eq!(limited_title(&"😀".repeat(101)), "😀".repeat(100));
    assert_eq!(limited_title("abc"), "abc");
}

#[gpui::test]
fn editing_title_follows_the_task_pane_across_resizes(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w3/t3";
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            d.edit_title(Key::from_path(path).unwrap(), theme::LIGHT, w, cx)
        });
    });
    for width in [1280., 420., 1280.] {
        cx.simulate_resize(gpui::size(px(width), px(860.)));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let field = app.read(cx).title_edit.as_ref().unwrap().field.read(cx);
            let (style, spacing) = metrics(width == 420.);
            assert!(field.inline == Some(style));
            assert_eq!(field.letter_spacing, spacing);
        });
    }
}

#[gpui::test]
fn title_edits_cancel_commit_and_save_on_blur(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w3/t3";
    let key = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    let title = |d: &Desktop| d.board.task(&key).unwrap().title.clone();
    let initial = cx.update(|_, cx| title(app.read(cx)));
    for (keys, want) in [
        ("x escape", initial.as_str()),
        ("a b enter", "ab"),
        ("c d tab", "cd"),
        ("m n", "mn"),
    ] {
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            app.update(cx, |t, cx| t.edit_title(key.clone(), theme::LIGHT, w, cx));
            w.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes(keys);
        if keys == "m n" {
            cx.update(|w, cx| w.blur(cx));
        }
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert_eq!(title(app.read(cx)), want);
            assert!(app.read(cx).title_edit.is_none());
        });
    }
}
