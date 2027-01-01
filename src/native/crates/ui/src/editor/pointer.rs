// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

/// Byte range under a click, shared with read-only message selection.
pub fn click_range(text: &str, at: usize, clicks: usize) -> Range<usize> {
    let at = text.floor_char_boundary(at.min(text.len()));
    if clicks >= 3 {
        let mut line = commands::paragraph(text, at);
        if line.end < text.len() {
            line.end += 1
        }
        line
    } else if clicks == 2 {
        commands::segments(text)
            .find(|(r, _)| r.end > at || r.end == text.len())
            .map_or(at..at, |(r, _)| r)
    } else {
        at..at
    }
}

pub(super) struct Drag {
    origin: Range<usize>,
    clicks: usize,
    pos: Point<Pixels>,
}

impl Editor {
    pub(super) fn publish_selection(&self, _cx: &App) {
        #[cfg(target_os = "linux")]
        if !self.masked
            && let Some(text) = self
                .value()
                .get(self.buffer.current.selection())
                .filter(|s| !s.is_empty())
        {
            _cx.write_to_primary(ClipboardItem::new_string(text.into()));
        }
    }
    pub(super) fn pointer_down(
        &mut self,
        e: &MouseDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focused = self.handle.is_focused(w);
        w.focus(&self.handle, cx);
        self.menu = None;
        let at = self.hit(e.position);
        let clicks = e.click_count;
        let origin = if e.modifiers.shift {
            let anchor = self.buffer.current.anchor;
            anchor..anchor
        } else {
            click_range(self.value(), at, clicks)
        };
        self.drag = Some(Drag {
            origin,
            clicks,
            pos: e.position,
        });
        if self.toolbar && !focused && clicks == 1 && !e.modifiers.shift {
            self.select_all(cx)
        } else {
            self.drag_to(e.position, cx);
        }
        self.publish_selection(cx);
        cx.notify()
    }
    fn drag_to(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = &mut self.drag else { return };
        drag.pos = pos;
        let start = drag.origin.clone();
        let clicks = drag.clicks;
        let end = click_range(self.value(), self.hit(pos), clicks);
        let (anchor, to) = if end.start < start.start {
            (start.end, end.start)
        } else {
            (start.start, end.end)
        };
        if !self.value().is_char_boundary(anchor) {
            return;
        }
        self.select(anchor, false);
        self.select(to, true);
        self.publish_selection(cx);
        cx.notify()
    }
    pub(super) fn listen_drag(&self, view: &Entity<Self>, w: &mut Window) {
        let view = view.downgrade();
        w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
            if phase.capture() {
                let _ = view.update(cx, |editor, cx| {
                    if e.dragging() {
                        editor.drag_to(e.position, cx)
                    } else {
                        editor.drag = None
                    }
                });
            }
        });
    }
    pub(super) fn autoscroll(&self, w: &mut Window, cx: &Context<Self>) {
        if let Some(drag) = &self.drag
            && !self.bounds.contains(&drag.pos)
        {
            let view = cx.entity().downgrade();
            w.on_next_frame(move |_, cx| {
                let _ = view.update(cx, |v, cx| {
                    let Some(drag) = &v.drag else { return };
                    let pos = drag.pos;
                    let old = v.scroll;
                    let height = px(v.line_height());
                    let max_y = (height * v.rows.len() as f32 - v.bounds.size.height).max(px(0.));
                    let max_x = (v.rows.first().map_or(px(0.), |r| r.line.width)
                        - v.bounds.size.width
                        + px(1.))
                    .max(px(0.));
                    let delta = |p: Pixels, lo: Pixels, hi: Pixels| {
                        (p - p.clamp(lo, hi)).clamp(-height, height)
                    };
                    v.scroll.y = (old.y + delta(pos.y, v.bounds.top(), v.bounds.bottom()))
                        .clamp(px(0.), max_y);
                    if v.mode == Mode::Field {
                        v.scroll.x = (old.x + delta(pos.x, v.bounds.left(), v.bounds.right()))
                            .clamp(px(0.), max_x)
                    }
                    if v.scroll != old {
                        let edge = point(
                            pos.x.clamp(v.bounds.left(), v.bounds.right()),
                            pos.y.clamp(v.bounds.top(), v.bounds.bottom() - px(1.)),
                        );
                        v.drag_to(edge, cx);
                        v.drag.as_mut().unwrap().pos = pos;
                        v.manual_scroll = true;
                    }
                });
            });
        }
    }
    pub(super) fn context_menu(
        &self,
        pos: Point<Pixels>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let mut menu = div()
            .id("edit-menu")
            .occlude()
            .w(px(156.))
            .p(px(4.))
            .rounded(px(8.))
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(p.line))
            .shadow(crate::theme::shadow_lg())
            .on_mouse_down_out(cx.listener(|v, _, _, cx| {
                v.menu = None;
                cx.notify()
            }));
        for (label, cmd) in [
            ("Cut", Command::Cut),
            ("Copy", Command::Copy),
            ("Paste", Command::Paste),
            ("Select All", Command::SelectAll),
        ] {
            let enabled = match cmd {
                Command::Cut | Command::Copy => {
                    !self.masked
                        && !self.buffer.current.selection().is_empty()
                        && (!self.readonly || cmd == Command::Copy)
                }
                Command::Paste => !self.readonly,
                _ => !self.value().is_empty(),
            };
            menu = menu.child(
                div()
                    .id(label)
                    .role(Role::MenuItem)
                    .aria_label(label)
                    .rounded(px(4.))
                    .px(px(9.))
                    .py(px(5.))
                    .when(!enabled, |d| d.opacity(0.45))
                    .when(enabled, |d| d.hover(move |s| s.bg(p.wash_on(rgb(p.stage)))))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |v, _, w, cx| {
                            w.prevent_default();
                            cx.stop_propagation();
                            v.menu = None;
                            if enabled {
                                v.execute(cmd, false, w, cx)
                            }
                            cx.notify()
                        }),
                    )
                    .child(text(label, 13., 18., p.ink)),
            );
        }
        deferred(anchored().position(pos).snap_to_window().child(menu))
    }
}
