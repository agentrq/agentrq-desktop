// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Paint behind the label. Never resize a button's hitbox or defer its action.
use super::{CONTROL, Tween};
use crate::scale::px;
use gpui::{
    HitboxBehavior, MouseButton, MouseDownEvent, MouseUpEvent, canvas, fill, prelude::*, rgb,
};
use std::{cell::Cell, rc::Rc};

/// For a small control whose contents change size or opacity on hover.
/// Keep the hit target fixed and reuse the same key while reversing direction.
#[derive(IntoElement)]
pub struct Hover<F: FnOnce(f32) -> gpui::Stateful<gpui::Div> + 'static>(pub gpui::ElementId, pub F);
impl<F: FnOnce(f32) -> gpui::Stateful<gpui::Div> + 'static> RenderOnce for Hover<F> {
    fn render(self, w: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        w.with_global_id(self.0, |_, w| {
            let hovered = w.use_keyed_state("hovered", cx, |_, _| false);
            let amount = super::transition(
                "opacity-or-scale",
                f32::from(*hovered.read(cx)),
                CONTROL,
                w,
                cx,
            );
            (self.1)(amount).on_hover(move |value, _, cx| {
                hovered.update(cx, |old, cx| {
                    if *old != *value {
                        *old = *value;
                        cx.notify();
                    }
                })
            })
        })
    }
}

struct Feedback {
    hover: Tween,
    press: Tween,
    down: Rc<Cell<bool>>,
}

/// Start a control with its hover and press layers already behind the content.
/// GPUI paints siblings in insertion order, even for absolute children.
pub fn control(p: crate::theme::Palette, radius: f32) -> gpui::Div {
    let (color, alpha) = p.hover_layer();
    gpui::div().child(layers(color, alpha, p.press_ink(), radius))
}
/// Build interaction feedback using an explicit tint and opacity.
pub(crate) fn feedback(color: u32, alpha: f32, radius: f32) -> impl IntoElement {
    layers(color, alpha, color, radius)
}
fn layers(color: u32, alpha: f32, pressed: u32, radius: f32) -> impl IntoElement {
    canvas(
        |bounds, w, _| w.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hit, w, cx| {
            let hovered = hit.is_hovered(w) && !cx.has_active_drag() && !w.last_input_was_touch();
            w.with_global_id("button-feedback".into(), |id, w| {
                w.with_element_state(id, |state: Option<Option<Feedback>>, w| {
                    let mut state = state.flatten();
                    if hovered || state.is_some() {
                        let f = state.get_or_insert_with(|| Feedback {
                            hover: Tween::new(0.),
                            press: Tween::new(0.),
                            down: Default::default(),
                        });
                        if hovered {
                            let down = f.down.clone();
                            w.on_mouse_event(move |e: &MouseDownEvent, phase, w, _| {
                                if phase.capture()
                                    && e.button == MouseButton::Left
                                    && hit.is_hovered(w)
                                {
                                    down.set(true);
                                    w.refresh();
                                }
                            });
                            let up = f.down.clone();
                            w.on_mouse_event(move |e: &MouseUpEvent, phase, w, _| {
                                if phase.capture()
                                    && e.button == MouseButton::Left
                                    && up.replace(false)
                                {
                                    w.refresh();
                                }
                            });
                        } else {
                            f.down.set(false)
                        }
                        let hover = f.hover.advance(f32::from(hovered), CONTROL, w, cx);
                        let press = f.press.advance(f32::from(f.down.get()), CONTROL, w, cx);
                        if hover > 0. || press > 0. {
                            w.paint_quad(
                                fill(bounds.inset(px(press)), rgb(color).alpha(alpha * hover))
                                    .corner_radii(px(radius)),
                            );
                            if press > 0. {
                                w.paint_quad(
                                    fill(bounds.inset(px(press)), rgb(pressed).alpha(press * 0.08))
                                        .corner_radii(px(radius)),
                                );
                            }
                        } else if !hovered {
                            state = None
                        }
                    }
                    ((), state)
                });
            });
        },
    )
    .absolute()
    .inset_0()
}

#[gpui::test]
fn settled_and_reduced_controls_do_not_request_frames(cx: &mut gpui::TestAppContext) {
    use gpui::{Context, Render, Window, point};
    struct Sample;
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            control(crate::theme::LIGHT, 4.)
                .id("button")
                .size(px(32.))
                .hover(|d| d)
                .child("OK")
        }
    }
    let (_, cx) = cx.add_window_view(|_, _| Sample);
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    cx.simulate_mouse_move(point(px(100.), px(100.)), None, Default::default());
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
        w.simulate_next_frame(cx);
        cx.set_reduce_motion(false);
        w.draw(cx).clear(cx);
        assert_eq!(w.simulate_next_frame(cx), 0);
    });
    cx.simulate_mouse_move(point(px(12.), px(12.)), None, Default::default());
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(w.simulate_next_frame(cx) > 0);
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
        assert_eq!(w.simulate_next_frame(cx), 0);
    });
}
