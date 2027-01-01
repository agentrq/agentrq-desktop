// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Compact chrome around the same editor used for forms and the composer.
use super::*;
use crate::editor::{Editor, EditorEvent, Inline, Mode};
use gpui::{App, Entity, Focusable, FontWeight};

pub struct Field {
    placeholder: Option<&'static str>,
    index: usize,
    editor: Entity<Editor>,
    // The guest toolbar reads its value without an App reference.
    text: String,
    disabled: bool,
    answered: bool,
    coarse: bool,
    error: bool,
    dark: bool,
}
fn metrics(
    index: usize,
    placeholder: Option<&'static str>,
    coarse: bool,
) -> (&'static str, f32, f32, f32, f32, f32) {
    if let Some(label) = placeholder {
        return (label, 28., 6., 10., 12., 16.);
    }
    match index {
        1 => ("compact", 36., 4., 12., 12., 18.),
        2 => ("chat", 32., 4., 8., 13., 18.),
        _ => (
            if index == 0 { "Workspace" } else { "readonly" },
            if coarse { 44. } else { 42. },
            8.,
            12.,
            14.,
            20.,
        ),
    }
}
impl Field {
    /// Create a field specimen for the selected state and palette.
    pub fn new(index: usize, state: &str, dark: bool, cx: &mut Context<Self>) -> Self {
        Self::create(index, state, None, dark, cx)
    }
    /// Create a compact toolbar field with the supplied placeholder.
    pub fn toolbar(label: &'static str, dark: bool, cx: &mut Context<Self>) -> Self {
        Self::create(0, "", Some(label), dark, cx)
    }
    fn create(
        index: usize,
        state: &str,
        placeholder: Option<&'static str>,
        dark: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let coarse = state == "touch";
        let (label, _, _, _, size, line) = metrics(index, placeholder, coarse);
        let disabled = matches!(state, "disabled" | "answered");
        let text = if placeholder.is_some() { "" } else { "Example" };
        let mut palette = if dark { DARK } else { LIGHT };
        palette.button = match (placeholder.is_some(), state == "answered", dark) {
            (true, _, true) => 0xf4f4f5,
            (true, _, false) => 0x1e2939,
            (_, true, true) => 0xd4d4d8,
            (_, true, false) => 0x364153,
            (_, _, true) => palette.button,
            _ => palette.ink,
        };
        let editor = cx.new(|cx| {
            let mut v = Editor::new(Mode::Field, label, palette, cx);
            v.inline = Some(Inline {
                size,
                line,
                height: line,
                weight: FontWeight::NORMAL,
            });
            v.disabled = disabled;
            v.readonly = index == 3;
            v.compact = true;
            v.toolbar = placeholder.is_some();
            v.placeholder = placeholder;
            v.error = (state == "error").then(|| "Required".into());
            v.set_value(text, cx);
            v
        });
        cx.subscribe(&editor, |v, editor, e, cx| {
            if matches!(e, EditorEvent::Changed) {
                v.text = editor.read(cx).value().into();
                cx.notify();
            }
        })
        .detach();
        Self {
            placeholder,
            index,
            editor,
            text: text.into(),
            disabled,
            answered: state == "answered",
            coarse,
            error: state == "error",
            dark,
        }
    }
    /// Read the value last synchronized with the editor.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// Replace the contents and retain the text accepted by the editor.
    pub fn set_text(&mut self, text: String, cx: &mut Context<Self>) {
        self.text = self.editor.update(cx, |v, cx| {
            v.set_value(&text, cx);
            v.value().to_owned()
        });
        cx.notify()
    }
    /// Focus the field and select its entire value.
    pub fn select_all(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.focus(w, cx);
        self.editor.update(cx, |v, cx| v.select_all(cx));
    }
    /// Move keyboard focus to the embedded editor.
    pub fn focus(&self, w: &mut Window, cx: &mut App) {
        if !self.disabled {
            w.focus(&self.editor.read(cx).focus_handle(cx), cx)
        }
    }
}
impl Render for Field {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = if self.dark { DARK } else { LIGHT };
        let (_, height, radius, padding, font, line) =
            metrics(self.index, self.placeholder, self.coarse);
        let surface = match (self.dark, self.index == 3 || self.answered) {
            (true, false) => 0x09090b,
            (false, true) => 0xf9fafb,
            _ => p.stage,
        };
        let focus = self.editor.read(cx).focus_handle(cx).is_focused(w);
        let border = match (self.error, focus, self.dark) {
            (true, true, true) => 0xff6467,
            (true, true, false) => 0xe7000b,
            (true, false, true) => 0xb2262b,
            (true, false, false) => 0xfb2c36,
            (false, true, true) => 0xd4d4d8,
            (false, true, false) => p.ink,
            _ => p.rail,
        };
        let scale = w.scale_factor();
        let edge = if self.placeholder.is_some() {
            0.
        } else {
            scale.floor() / scale
        };
        let h = if self.placeholder.is_some() || (self.coarse && height == 44.) {
            height
        } else {
            height - 2. + 2. * edge
        };
        let mut field = div()
            .id("input")
            .flex()
            .items_center()
            .w(px(132.))
            .h(px(h))
            .px(px(padding))
            .rounded(px(radius))
            .border(px(edge))
            .bg(rgb(surface))
            .border_color(rgb(border))
            .text_size(px(font))
            .line_height(px(line))
            .text_color(rgb(match (self.answered, self.dark) {
                (true, true) => 0xd4d4d8,
                (true, false) => 0x364153,
                (false, true) => p.button,
                _ => p.ink,
            }))
            .when(self.error, |el| el.aria_description("Required"))
            .when(focus, |el| {
                el.shadow(vec![
                    BoxShadow::new(
                        px(0.),
                        px(0.),
                        rgba(match (self.error, self.dark) {
                            (_, true) if self.placeholder.is_some() => 0x52525cff,
                            (_, false) if self.placeholder.is_some() => 0xd1d5dcff,
                            (true, true) => 0xfb2c3633,
                            (true, false) => 0xfb2c3626,
                            (false, true) => 0xffffff1a,
                            _ => 0x1018281a,
                        })
                        .into(),
                    )
                    .spread_radius(px(2.)),
                ])
            })
            .child(self.editor.clone());
        if self.placeholder.is_some() {
            field = field
                .flex_1()
                .min_w_0()
                .bg(rgb(if self.dark { 0x27272a } else { 0xf3f4f6 }))
                .text_color(rgb(if self.dark { 0xf4f4f5 } else { 0x1e2939 }));
        }
        if self.disabled {
            return field
                .opacity(if self.answered { 1. } else { 0.5 })
                .aria_description("Disabled");
        }

        field.cursor_text().on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, w, cx| {
                if !this.editor.read(cx).focus_handle(cx).is_focused(w) {
                    if this.placeholder.is_some() {
                        this.select_all(w, cx)
                    } else {
                        this.focus(w, cx)
                    }
                }
            }),
        )
    }
}
#[cfg(test)]
#[gpui::test]
fn toolbar_uses_editor_selection_and_undo(cx: &mut gpui::TestAppContext) {
    let (field, cx) = cx.add_window_view(|_, cx| Field::toolbar("Address", false, cx));
    cx.update(|w, app| {
        field.update(app, |v, cx| {
            assert!(v.text().is_empty());
            v.set_text("a🌍".into(), cx);
            v.select_all(w, cx);
        })
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_keystrokes("n e x t");
    field.read_with(cx, |v, _| assert_eq!(v.text(), "next"));
    cx.simulate_keystrokes("home delete");
    field.read_with(cx, |v, _| assert_eq!(v.text(), "ext"));
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-z"
    } else {
        "ctrl-z"
    });
    field.read_with(cx, |v, _| assert_eq!(v.text(), "next"));
}
