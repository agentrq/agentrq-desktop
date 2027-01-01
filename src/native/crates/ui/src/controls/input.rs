// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Single-line fields use the same UTF-16 offsets as the platform IME.
use super::*;
use gpui::{App, ElementInputHandler, EntityInputHandler, Pixels, Point, UTF16Selection, canvas};
use std::ops::Range;

pub struct Field {
    placeholder: Option<&'static str>,
    width: Pixels,
    index: usize,
    handle: FocusHandle,
    text: String,
    selection: Range<usize>,
    layout: gpui::ShapedLine,
    origin: Option<Pixels>,
    scroll: Pixels,

    marked: Option<Range<usize>>,
    disabled: bool,
    answered: bool,
    coarse: bool,
    error: bool,
    dark: bool,
}

impl Field {
    pub fn new(index: usize, state: &str, dark: bool, cx: &mut Context<Self>) -> Self {
        Self {
            placeholder: None,
            width: px(132.),
            index,
            layout: Default::default(),
            origin: None,
            scroll: px(0.),
            handle: cx.focus_handle().tab_stop(true),
            text: "Example".into(),
            selection: 7..7,
            marked: None,
            disabled: matches!(state, "disabled" | "answered"),
            answered: state == "answered",
            coarse: state == "touch",
            error: state == "error",
            dark,
        }
    }
    /// Flexible single-line input with the toolbar's compact metrics.
    pub fn toolbar(label: &'static str, dark: bool, cx: &mut Context<Self>) -> Self {
        let mut field = Self::new(0, "", dark, cx);
        field.placeholder = Some(label);
        field.set_text(String::new(), cx);
        field
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn set_text(&mut self, text: String, cx: &mut Context<Self>) {
        self.text = text;
        let end = self.text.encode_utf16().count();
        self.selection = end..end;
        self.marked = None;
        cx.notify();
    }
    pub fn select_all(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.focus(w, cx);
        self.selection = 0..self.text.encode_utf16().count();
        cx.notify();
    }
    pub fn focus(&self, w: &mut Window, cx: &mut App) {
        if !self.disabled {
            w.focus(&self.handle, cx)
        }
    }
    fn edit(&mut self, range: Option<Range<usize>>, text: &str) -> Option<Range<usize>> {
        if self.disabled || self.index == 3 {
            return None;
        }
        let mut units: Vec<_> = self.text.encode_utf16().collect();
        let range = range
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection.clone());
        let start = range.start;
        units.get(range.clone())?;
        units.splice(range, text.encode_utf16());
        self.text = String::from_utf16(&units).ok()?;
        let end = start + text.encode_utf16().count();
        self.selection = end..end;
        self.marked = None;
        Some(start..end)
    }
    fn x(&self, offset: usize) -> Pixels {
        let mut units = 0;
        for (byte, ch) in self.text.char_indices() {
            if units >= offset {
                return self.layout.x_for_index(byte);
            }
            units += ch.len_utf16();
        }
        self.layout.width
    }
    fn key(&mut self, key: &str) {
        let before = self.selection.start;
        let after = self.selection.end;
        let mut offsets = vec![0];
        for c in self.text.chars() {
            offsets.push(offsets.last().unwrap() + c.len_utf16())
        }
        let prev = offsets
            .iter()
            .copied()
            .take_while(|n| *n < before)
            .last()
            .unwrap_or(0);
        let end = *offsets.last().unwrap();
        let next = offsets.into_iter().find(|n| *n > after).unwrap_or(end);
        let pos = match key {
            "home" => 0,
            "end" => end,
            "left" => prev,
            "right" => next,
            "backspace" | "delete" => {
                let r = if before != after {
                    before..after
                } else if key == "backspace" {
                    prev..after
                } else {
                    before..next
                };
                self.edit(Some(r), "");
                return;
            }
            _ => return,
        };
        self.selection = pos..pos;
    }
}

impl EntityInputHandler for Field {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        String::from_utf16(self.text.encode_utf16().collect::<Vec<_>>().get(r)?).ok()
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.selection.clone(),
            reversed: false,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone()
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify()
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(r, s);
        cx.notify()
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        sel: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(range) = self.edit(r, s) {
            if let Some(sel) = sel.filter(|v| v.end <= range.len()) {
                self.selection = range.start + sel.start..range.start + sel.end
            }
            self.marked = Some(range);
            cx.notify()
        }
    }
    fn bounds_for_range(
        &mut self,
        r: Range<usize>,
        mut bounds: Rect,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Rect> {
        if let Some(origin) = self.origin {
            bounds.origin.x = origin + self.x(r.start) - self.scroll;
            bounds.size.width = (self.x(r.end) - self.x(r.start)).max(px(1.));
        }
        Some(bounds)
    }
    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let byte = self
            .layout
            .closest_index_for_x(point.x - self.origin? + self.scroll);
        Some(self.text.get(..byte)?.encode_utf16().count())
    }
}

impl Render for Field {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = if self.dark { DARK } else { LIGHT };
        let (label, height, radius, padding, font, line) = match self.index {
            _ if self.placeholder.is_some() => (self.placeholder.unwrap(), 28., 6., 10., 12., 16.),
            1 => ("compact", 36., 4., 12., 12., 18.),
            2 => ("chat", 32., 4., 8., 13., 18.),
            _ => (
                if self.index == 0 {
                    "Workspace"
                } else {
                    "readonly"
                },
                if self.coarse { 44. } else { 42. },
                8.,
                12.,
                14.,
                20.,
            ),
        };
        let surface = match (self.dark, self.index == 3 || self.answered) {
            (true, false) => 0x09090b,
            (false, true) => 0xf9fafb,
            _ => p.stage,
        };
        let focus = self.handle.is_focused(w);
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
        let run = gpui::TextRun {
            len: self.text.len(),
            font: face(false, 400),
            color: rgb(p.ink).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        self.layout = w
            .text_system()
            .shape_line(self.text.clone().into(), px(font), &[run], None);
        let caret = self.x(self.selection.end);
        let start = self.x(self.selection.start);
        let capacity = (self.width - px(2. * (padding + edge) + 1.)).max(px(0.));
        self.scroll = if focus {
            self.scroll.min(caret).max(caret - capacity)
        } else {
            px(0.)
        };
        let mut content = div()
            .relative()
            .overflow_hidden()
            .w_full()
            .h(px(line))
            .whitespace_nowrap()
            .child(div().absolute().left(-self.scroll).child(self.text.clone()));
        if let Some(label) = self.placeholder.filter(|_| self.text.is_empty()) {
            content = content.child(
                div()
                    .text_color(rgb(if self.dark { 0x71717b } else { 0x99a1af }))
                    .child(label),
            );
        }
        if focus && (self.index != 3 || !self.selection.is_empty()) {
            content = content.child(
                div()
                    .absolute()
                    .top_0()
                    .left(start - self.scroll)
                    .w((caret - start).max(px(1.)))
                    .h(px(line))
                    .bg(if self.selection.is_empty() {
                        rgb(p.ink)
                    } else {
                        rgba(0x3584e455)
                    }),
            );
        }
        let mut field = div()
            .id("input")
            .role(Role::TextInput)
            .aria_label(label)
            .when(self.error, |d| {
                d.a11y_synthetic_children(crate::rows::invalid)
            })
            .aria_value(self.text.clone())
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
            .child(content);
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
        field = field
            .track_focus(&self.handle)
            .tab_stop(true)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &gpui::MouseDownEvent, w, cx| {
                    if this.placeholder.is_some() && !this.handle.is_focused(w) {
                        this.select_all(w, cx);
                    } else if let Some(i) = this.character_index_for_point(e.position, w, cx) {
                        this.selection = i..i;
                        cx.notify()
                    }
                }),
            )
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, w, cx| {
                if this.marked.is_some() {
                    return;
                }
                let k = &e.keystroke;
                if k.modifiers.control || k.modifiers.platform {
                    match k.key.as_str() {
                        "a" => this.selection = 0..this.text.encode_utf16().count(),
                        "c" | "x" if !this.selection.is_empty() => {
                            if let Some(text) =
                                this.text_for_range(this.selection.clone(), &mut None, w, cx)
                            {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                                if k.key == "x" {
                                    this.edit(None, "");
                                }
                            }
                        }
                        "v" => {
                            if let Some(item) = cx.read_from_clipboard() {
                                this.paste(item, w, cx)
                            }
                        }
                        _ => return,
                    }
                    w.prevent_default()
                } else {
                    this.key(&k.key)
                }
                cx.notify()
            }));
        let view = cx.entity();
        let handle = self.handle.clone();
        let readonly = self.index == 3;
        field = field.when(readonly, |el| el.aria_description("Read only"));
        field.child(
            canvas(
                |_, _, _| (),
                move |bounds, _, w, cx| {
                    view.update(cx, |this, _| {
                        this.width = bounds.size.width;
                        this.origin = Some(bounds.left() + px(padding))
                    });
                    if !readonly {
                        w.handle_input(&handle, ElementInputHandler::new(bounds, view), cx)
                    }
                },
            )
            .absolute()
            .size_full(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[gpui::test]
    fn toolbar_replaces_selected_address(cx: &mut gpui::TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| Field::toolbar("Address", false, cx));
        cx.update(|w, app| {
            view.update(app, |v, cx| {
                assert!(v.text().is_empty());
                v.select_all(w, cx);
                assert!(v.selection.is_empty());
                v.set_text("a🌍".into(), cx);
                v.select_all(w, cx);
                v.edit(None, "next");
                assert_eq!(v.text(), "next");
            })
        });
    }
    #[gpui::test]
    fn selection_editing_and_composition(cx: &mut gpui::TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| Field::new(0, "default", false, cx));
        cx.update(|w, app| {
            view.update(app, |v, cx| {
                v.focus(w, cx);
                v.replace_text_in_range(Some(0..7), "a🌍b", w, cx);
                assert_eq!(v.selected_text_range(false, w, cx).unwrap().range, 4..4);
                assert_eq!(
                    v.text_for_range(1..3, &mut None, w, cx).as_deref(),
                    Some("🌍")
                );
                assert_eq!(v.edit(Some(0..2), "x"), None);
                v.key("left");
                v.key("backspace");
                assert_eq!(v.text, "ab");
                v.key("home");
                v.key("right");
                v.replace_and_mark_text_in_range(None, "ni", Some(1..2), w, cx);
                assert_eq!(v.marked_text_range(w, cx), Some(1..3));
                v.replace_and_mark_text_in_range(None, "に", None, w, cx);
                v.unmark_text(w, cx);
                assert_eq!(v.text, "aにb");
                v.key("end");
                v.key("left");
                v.key("delete");
                assert_eq!(v.text, "aに");
                v.selection = 0..2;
                v.key("backspace");
                assert_eq!(v.text, "");
                v.index = 3;
                assert!(v.edit(None, "ignored").is_none());
                let b = rect(0., 0., 132., 42.);
                assert_eq!(
                    v.bounds_for_range(0..0, b, w, cx).unwrap().size.width,
                    px(1.)
                );
                v.origin = None;
                assert_eq!(v.bounds_for_range(0..0, b, w, cx), Some(b));
                assert!(v.character_index_for_point(b.center(), w, cx).is_none());
            })
        });
    }
}
