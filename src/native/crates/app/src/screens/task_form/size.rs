// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The form's size, dragged or moved by keyboard at its edges.
use super::*;

#[derive(Default)]
pub(crate) struct FormSize {
    pub(super) width: Option<f32>,
    pub(super) height: Option<f32>,
    pub(super) drag: Option<(Edge, f32, f32)>,
}
#[derive(Clone, Copy)]
pub(super) enum Edge {
    Left,
    Right,
    Bottom,
}
impl FormSize {
    pub(super) fn resize(&mut self, x: f32, y: f32, room: f32, limit: f32) {
        match self.drag {
            Some((Edge::Bottom, start, height)) => {
                self.height = Some((height + y - start).clamp(160., limit.max(160.)))
            }
            Some((side, start, width)) => {
                let moved = if matches!(side, Edge::Left) {
                    start - x
                } else {
                    x - start
                };
                self.width = Some((width + 2. * moved).clamp(384., room.max(384.)));
            }
            None => {}
        }
    }
}
impl FormSize {
    pub(super) fn key(&mut self, side: Edge, size: f32, limit: f32, key: &str) -> bool {
        let (value, min) = match side {
            Edge::Bottom => (&mut self.height, 160.),
            Edge::Left | Edge::Right => (&mut self.width, 384.),
        };
        let next = match (side, key) {
            (_, "enter") => None,
            (_, "home") => Some(min),
            (_, "end") => Some(limit),
            (Edge::Bottom, "up") | (Edge::Left, "right") | (Edge::Right, "left") => {
                Some(size - 32.)
            }
            (Edge::Bottom, "down") | (Edge::Left, "left") | (Edge::Right, "right") => {
                Some(size + 32.)
            }
            _ => return false,
        };
        *value = next.map(|n| n.clamp(min, limit.max(min)));
        self.drag = None;
        true
    }
}
#[test]
fn resize_from_keyboard() {
    let mut form = FormSize::default();
    for (edge, key) in [(Edge::Left, "left"), (Edge::Right, "right")] {
        assert!(form.key(edge, 512., 640., key));
        assert_eq!(form.width, Some(544.));
        assert!(form.key(edge, 512., 640., "home"));
        assert_eq!(form.width, Some(384.));
        assert!(form.key(edge, 512., 640., "end"));
        assert_eq!(form.width, Some(640.));
        assert!(form.key(edge, 512., 640., "enter"));
        assert_eq!(form.width, None);
    }
    assert!(!form.key(Edge::Bottom, 200., 320., "right"));
    assert!(form.key(Edge::Bottom, 170., 320., "up"));
    assert_eq!(form.height, Some(160.));
    assert!(form.key(Edge::Bottom, 300., 320., "down"));
    assert_eq!(form.height, Some(320.));
}
pub(super) fn grip(side: Edge, size: f32, limit: f32, p: Palette, cx: &Cx) -> Stateful<Div> {
    let label = match side {
        Edge::Left => "Resize left",
        Edge::Right => "Resize right",
        Edge::Bottom => "Resize instructions",
    };
    let grip = row()
        .id(label)
        .aria_label(label)
        .role(Role::Slider)
        .aria_numeric_value(size as f64)
        .aria_description("Use arrows to resize or Enter to reset.")
        .tooltip(ui::tooltip::title("Drag to resize · double-click to reset"))
        .focusable()
        .tab_stop(true)
        .focus_visible(ui::rows::focus_ring)
        .on_key_down(cx.listener(move |t, e: &KeyDownEvent, _, cx| {
            if e.keystroke.modifiers == gpui::Modifiers::default()
                && t.work.form_size.key(side, size, limit, &e.keystroke.key)
            {
                t.work.set("expanded", "false");
                cx.stop_propagation();
                cx.notify();
            }
        }))
        .absolute()
        .justify_center()
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |t, e: &gpui::MouseDownEvent, _, cx| {
                let vertical = matches!(side, Edge::Bottom);
                if e.click_count > 1 {
                    if vertical {
                        t.work.form_size.height = None
                    } else {
                        t.work.form_size.width = None
                    }
                    t.work.form_size.drag = None;
                } else {
                    let start = if vertical { e.position.y } else { e.position.x };
                    t.work.form_size.drag = Some((side, ui::scale::units(start), size));
                }
                t.work.set("expanded", "false");

                cx.stop_propagation();
                cx.notify();
            }),
        );
    if matches!(side, Edge::Bottom) {
        grip.size(px(14.))
            .bottom_0()
            .right_0()
            .cursor_row_resize()
            .child(icon(r#"<path d="M7 21 21 7M13 21 21 13"/>"#, 12., p.quiet))
    } else {
        grip.top(px(16.))
            .bottom(px(16.))
            .w(px(16.))
            .cursor_col_resize()
            .when(matches!(side, Edge::Left), |g| g.left(px(-16.)))
            .when(matches!(side, Edge::Right), |g| g.right(px(-16.)))
            .child(div().w(px(4.)).h(px(40.)).rounded_full().bg(rgb(p.rail)))
    }
}
#[test]
fn drag_both_edges_keeps_the_form_centered_and_bounds_the_input() {
    let mut size = FormSize::default();
    size.resize(300., 100., 800., 500.);
    assert_eq!(size.width, None);
    for (edge, x) in [(Edge::Left, 90.), (Edge::Right, 110.)] {
        size.drag = Some((edge, 100., 600.));
        size.resize(x, 100., 800., 500.);
        assert_eq!(size.width, Some(620.));
    }
    size.resize(-100., 100., 800., 500.);
    assert_eq!(size.width, Some(384.));
    size.resize(700., 100., 800., 500.);
    assert_eq!(size.width, Some(800.));
    size.drag = Some((Edge::Bottom, 100., 200.));
    size.resize(0., 40., 800., 500.);
    assert_eq!(size.height, Some(160.));
    size.resize(0., 800., 800., 500.);
    assert_eq!(size.height, Some(500.));
    assert!(!has_triggers(&json!({"events":[],"workflows":null})));
    assert!(has_triggers(&json!({"events":[{}]})));
    assert!(has_triggers(&json!({"workflows":[{}]})));
}
