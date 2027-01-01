// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use crate::conversation::minimap::{Position, preview};

const PAUSE: &str = r#"<path stroke-width="3" d="M9 5v14M15 5v14"/>"#;
const RESUME: &str = r#"<path stroke-width="3" d="M12 4v12M6 11l6 6 6-6M5 20h14"/>"#;

impl Desktop {
    pub(super) fn minimap(
        &mut self,
        key: &Key,
        pos: Position,
        small: bool,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let thread = self.threads.get_mut(key)?;
        let map = &mut thread.chat.map;
        if !pos.shown {
            map.hovered = None;
            map.focus.clear();
            return None;
        }
        let paused = map.paused;
        let label = if paused {
            "Resume autoscroll"
        } else {
            "Pause autoscroll"
        };
        let k = key.clone();
        let toggle = button("autoscroll", label, p, cx, move |d, _, _| {
            let Some(t) = d.threads.get_mut(&k) else {
                return;
            };
            t.chat.map.pause(&t.list, !paused);
        })
        .aria_toggled(if paused {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .tooltip(move |_, cx| cx.new(|_| Tip(label.into(), p)).into())
        .size(px(14.))
        .flex_none()
        .rounded_full()
        .mb(px(6.))
        .justify_center()
        .when(paused, |d| d.bg(rgb(p.ink)))
        .child(icon(
            if paused { RESUME } else { PAUSE },
            8.,
            if paused { p.stage } else { p.muted },
        ));
        let width = if small { 16. } else { 24. };
        let height = if small { 24. } else { 16. };
        let range = map.range(pos.active);
        let shown = &map.rows[range.clone()];
        map.focus.retain(|i, _| shown.contains(i));
        let mut dots = column().id("dots").min_h_0().overflow_y_scroll();
        for n in range {
            let index = map.rows[n];
            let active = n == pos.active;
            let k = key.clone();
            let focus = map
                .focus
                .entry(index)
                .or_insert_with(|| cx.focus_handle().tab_stop(true));
            let message = preview(&thread.messages[index].text);
            let show =
                map.hovered == Some(index) || (focus.is_focused(w) && w.last_input_was_keyboard());
            let k2 = k.clone();
            let mut dot = ui::scale::target(row(), ("minimap", index))
                .role(Role::Button)
                .track_focus(focus)
                .aria_label(format!("Message {}: {message}", n + 1))
                .aria_selected(active)
                .group("map-dot")
                .focus_visible(ui::rows::focus_ring)
                .w(px(width))
                .h(px(height))
                .flex_none()
                .justify_center()
                .cursor_pointer()
                .on_hover(cx.listener(move |d, inside, _, cx| {
                    if let Some(t) = d.threads.get_mut(&k) {
                        let hover = &mut t.chat.map.hovered;
                        if *inside {
                            *hover = Some(index)
                        } else if *hover == Some(index) {
                            *hover = None
                        }
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |d, _, _, cx| {
                    if let Some(t) = d.threads.get_mut(&k2) {
                        t.chat.map.jump(&t.list, index, cx.reduce_motion());
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .size(px(if active { 8. } else { 6. }))
                        .rounded_full()
                        .bg(rgb(match (active, self.dark) {
                            (true, true) => 0xe4e4e7,
                            (true, false) => 0x364153,
                            (false, true) => p.idle,
                            (false, false) => p.rail,
                        }))
                        .when(!active, |s| {
                            s.group_hover("map-dot", move |s| s.bg(rgb(p.quiet)))
                        }),
                );
            if show {
                let value = if message.is_empty() {
                    "(attachment)".into()
                } else {
                    message
                };
                // An absolutely positioned child of the narrow dot would
                // otherwise wrap to the width of the dot itself.
                let run = gpui::TextRun {
                    len: value.len(),
                    font: theme::face(false, 500),
                    color: rgb(p.button).into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let line = w
                    .text_system()
                    .shape_line(value.clone().into(), px(13.), &[run], None);
                let bubble = div()
                    .absolute()
                    .right(px(width + 4.))
                    .w((line.width.ceil() + px(28.)).min(px(288.)))
                    .px(px(14.))
                    .py(px(10.))
                    .rounded(px(16.))
                    .rounded_br(px(6.))
                    .shadow(theme::shadow_lg())
                    .bg(rgb(if self.dark { p.hover } else { 0xf3f4f6 }))
                    .child(
                        text(
                            value,
                            13.,
                            21.125,
                            if self.dark { 0xe4e4e7 } else { p.button },
                        )
                        .font_weight(FontWeight::MEDIUM)
                        .line_clamp(2),
                    );
                dot = dot.child(gpui::deferred(bubble).priority(2));
            }
            dots = dots.child(dot);
        }
        Some(
            column()
                .w(px(width))
                .h_full()
                .flex_none()
                .items_center()
                .justify_center()
                .py(px(16.))
                .child(
                    column()
                        .id("minimap")
                        .role(Role::Navigation)
                        .aria_label("Your messages")
                        .items_center()
                        .min_h_0()
                        .child(toggle)
                        .child(dots),
                ),
        )
    }
}
