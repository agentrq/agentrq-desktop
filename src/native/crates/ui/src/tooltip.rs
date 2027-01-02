// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The host owns pointer tracking, delay, scroll/click dismissal and lifetime.
//! Only the visible tip measures text or listens for keyboard input.
use crate::{
    scale::px,
    theme::{DARK, Palette},
};
use gpui::{
    AnyView, App, AvailableSpace, Bounds, Context, Div, FontWeight, Pixels, Point, Role,
    SharedString, Size, Stateful, Window, canvas, div, point, prelude::*, rgb, size,
};
use std::{cell::Cell, rc::Rc, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Right,
    Left,
    Top,
    Bottom,
}

fn position(
    side: Option<Side>,
    b: Bounds<Pixels>,
    s: Size<Pixels>,
    view: Size<Pixels>,
) -> Point<Pixels> {
    let center = b.center() - point(s.width * 0.5, s.height * 0.5);
    let choose = |near: Pixels, far: Pixels, span: Pixels, limit: Pixels, positive: bool| {
        let before = near - span;
        let after = far;
        if positive && (after + span <= limit || limit - far >= near)
            || !positive && before < px(0.) && limit - far > near
        {
            after
        } else {
            before
        }
    };
    let at = match side {
        None => point(
            b.left(),
            choose(
                b.top() - px(2.),
                b.bottom() + px(16.),
                s.height,
                view.height,
                true,
            ),
        ),
        Some(Side::Right | Side::Left) => point(
            choose(
                b.left() - px(12.),
                b.right() + px(12.),
                s.width,
                view.width,
                side == Some(Side::Right),
            ),
            center.y,
        ),
        Some(Side::Top | Side::Bottom) => point(
            center.x,
            choose(
                b.top() - px(8.),
                b.bottom() + px(8.),
                s.height,
                view.height,
                side == Some(Side::Bottom),
            ),
        ),
    };
    point(
        at.x.min(view.width - s.width).max(px(0.)),
        at.y.min(view.height - s.height).max(px(0.)),
    )
}

struct Tooltip {
    label: SharedString,
    dark: bool,
    side: Option<Side>,
    target: Bounds<Pixels>,
    dismissed: bool,
    _keyboard: Option<gpui::Subscription>,
}

fn show(
    label: SharedString,
    dark: bool,
    side: Option<Side>,
    target: Bounds<Pixels>,
    cx: &mut App,
) -> gpui::Entity<Tooltip> {
    let dismissed = cx.has_active_drag();
    cx.new(|cx: &mut Context<Tooltip>| {
        // Observe before editors or shortcuts consume the key. The subscription
        // lives exactly as long as the tooltip and never consumes input.
        let owner = cx.weak_entity();
        let keyboard = cx.intercept_keystrokes(move |_, _, cx| {
            let _ = owner.update(cx, |this, cx| {
                if !this.dismissed {
                    this.dismissed = true;
                    cx.notify();
                }
            });
        });
        Tooltip {
            label,
            dark,
            side,
            target,
            dismissed,
            _keyboard: Some(keyboard),
        }
    })
}

/// Native title, with the platform toolkit's normal hover delay.
pub fn title(
    label: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let label = label.into();
    move |w, cx| {
        show(
            label.clone(),
            false,
            None,
            Bounds::new(w.mouse_position(), Size::default()),
            cx,
        )
        .into()
    }
}

pub trait Hint: Sized {
    fn hint(self, label: impl Into<SharedString>, side: Side, p: Palette) -> Self;
}

impl Hint for Stateful<Div> {
    fn hint(self, label: impl Into<SharedString>, side: Side, p: Palette) -> Self {
        let label = label.into();
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let capture = bounds.clone();
        self.child(
            canvas(move |b, _, _| capture.set(b), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        )
        .tooltip_show_delay(Duration::ZERO)
        .tooltip(move |_, cx| {
            show(
                label.clone(),
                p.stage == DARK.stage,
                Some(side),
                bounds.get(),
                cx,
            )
            .into()
        })
    }
}

/// GPUI keeps the view created on pointer entry. Refresh it while the same
/// control remains under the pointer, without restarting a dismissed hint.
#[derive(IntoElement)]
pub struct LiveHint {
    pub id: gpui::ElementId,
    pub control: Stateful<Div>,
    pub label: SharedString,
    pub side: Side,
    pub palette: Palette,
}

#[derive(Default)]
struct HintState {
    bounds: Cell<Bounds<Pixels>>,
    visible: std::cell::RefCell<Option<gpui::WeakEntity<Tooltip>>>,
}

impl RenderOnce for LiveHint {
    fn render(self, w: &mut Window, _: &mut App) -> impl IntoElement {
        let state = w.with_global_id(self.id, |id, w| {
            w.with_element_state(id, |old: Option<Rc<HintState>>, _| {
                let state = old.unwrap_or_default();
                (state.clone(), state)
            })
        });
        let capture = state.clone();
        let label = self.label.clone();
        let dark = self.palette.stage == DARK.stage;
        self.control
            .child(
                canvas(
                    move |bounds, _, cx| {
                        capture.bounds.set(bounds);
                        if let Some(view) =
                            capture.visible.borrow().as_ref().and_then(|v| v.upgrade())
                        {
                            view.update(cx, |tip, _| {
                                tip.label = label;
                                tip.target = bounds;
                                tip.dark = dark;
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .tooltip_show_delay(Duration::ZERO)
            .tooltip(move |_, cx| {
                let view = show(
                    self.label.clone(),
                    dark,
                    Some(self.side),
                    state.bounds.get(),
                    cx,
                );
                state.visible.replace(Some(view.downgrade()));
                view.into()
            })
    }
}

/// Keyboard exposure is opt-in. Most titles on the web are pointer-only.
#[derive(IntoElement)]
pub struct FocusHint {
    pub id: gpui::ElementId,
    pub control: Stateful<Div>,
    pub label: SharedString,
    pub side: Side,
    pub palette: Palette,
}
struct KeyboardState {
    focus: gpui::FocusHandle,
    dismissed: Rc<Cell<bool>>,
}
impl RenderOnce for FocusHint {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let (focus, dismissed) = w.with_global_id(self.id, |id, w| {
            w.with_element_state(id, |old: Option<KeyboardState>, _| {
                let state = old.unwrap_or_else(|| KeyboardState {
                    focus: cx.focus_handle().tab_stop(true),
                    dismissed: Default::default(),
                });
                ((state.focus.clone(), state.dismissed.clone()), state)
            })
        });
        let focused = focus.is_focused(w);
        if !focused {
            dismissed.set(false)
        }
        let visible =
            focused && !dismissed.get() && w.last_input_was_keyboard() && !cx.has_active_drag();
        let target = self.control.track_focus(&focus).tab_stop(true).hint(
            self.label.clone(),
            self.side,
            self.palette,
        );
        if !visible {
            return target;
        }
        let tip = Tooltip {
            label: self.label,
            dark: self.palette.stage == DARK.stage,
            side: Some(self.side),
            target: Bounds::default(),
            dismissed: false,
            _keyboard: None,
        };
        let dismiss = move |w: &mut Window| {
            if !dismissed.replace(true) {
                w.refresh()
            }
        };
        let modifier = dismiss.clone();
        let click = dismiss.clone();
        let scroll = dismiss.clone();
        target
            .on_key_down(move |_, w, _| dismiss(w))
            .on_modifiers_changed(move |_, w, _| modifier(w))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, w, _| {
                        w.on_mouse_event(move |_: &gpui::MouseDownEvent, phase, w, _| {
                            if phase.capture() {
                                click(w)
                            }
                        });
                        w.on_mouse_event(move |_: &gpui::ScrollEvent, phase, w, _| {
                            if phase.capture() {
                                scroll(w)
                            }
                        });
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(crate::Layer::Tooltip.wrap(tip.surface(w, true)))
    }
}

impl Render for Tooltip {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.dismissed || cx.has_active_drag() || self.label.is_empty() {
            return div().into_any_element();
        }
        self.surface(w, false).into_any_element()
    }
}

impl Tooltip {
    fn surface(&self, w: &Window, keyboard: bool) -> impl IntoElement + use<> {
        let view = w.viewport_size();
        let Self {
            dark, side, target, ..
        } = *self;
        let body = div()
            .id("tooltip")
            .role(Role::Tooltip)
            .debug_selector(|| "visible-tip".into())
            .aria_label(self.label.clone())
            .max_w(view.width)
            .max_h(view.height)
            .overflow_hidden()
            // Pointer tooltips are laid out as separate roots, outside the frame.
            .font_family(crate::fonts::SANS)
            .text_size(px(12.))
            .line_height(px(16.))
            .when_else(
                side.is_some(),
                |d| {
                    d.px(px(12.))
                        .py(px(6.))
                        .rounded(px(2.))
                        .shadow_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(if dark { 0xffffff } else { 0 }))
                        .bg(rgb(if dark { 0x27272a } else { 0xffffff }))
                        .border_1()
                        .border_color(rgb(if dark { 0x3f3f46 } else { 0xe5e7eb }))
                },
                |d| {
                    d.px(px(6.))
                        .py(px(3.))
                        .rounded(px(3.))
                        .bg(rgb(0x27272a))
                        .text_color(rgb(0xffffff))
                },
            )
            .child(self.label.clone());
        #[cfg(test)]
        let body = body.child(
            canvas(
                |_, w, cx| {
                    if cx.has_global::<PopupStyle>() {
                        cx.global_mut::<PopupStyle>().0 = Some(w.text_style());
                    }
                },
                |_, _, _, _| (),
            )
            .absolute(),
        );
        // Measure after wrapping to the viewport. Absolute placement keeps the
        // host tooltip hit area empty so it can't intercept an adjacent control.
        canvas(
            move |bounds, w, cx| {
                let target = if keyboard { bounds } else { target };
                let mut el = body.into_any_element();
                let s = el.layout_as_root(
                    size(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
                    w,
                    cx,
                );
                el.prepaint_at(position(side, target, s, view), w, cx);
                el
            },
            |_, mut el, w, cx| el.paint(w, cx),
        )
        .when_else(keyboard, |d| d.absolute().inset_0(), |d| d.size(px(0.)))
    }
}

#[test]
fn anchors_flip_clamp_and_center() {
    use Side::*;
    let anchor = |x, y, side| {
        position(
            side,
            Bounds::new(point(px(x), px(y)), size(px(20.), px(20.))),
            size(px(80.), px(30.)),
            size(px(240.), px(160.)),
        )
    };
    let pt = |x, y| point(px(x), px(y));
    assert_eq!(anchor(100., 70., Some(Right)), pt(132., 65.));
    assert_eq!(anchor(100., 70., Some(Left)), pt(8., 65.));
    assert_eq!(anchor(100., 70., Some(Top)), pt(70., 32.));
    assert_eq!(anchor(100., 70., Some(Bottom)), pt(70., 98.));
    assert_eq!(anchor(220., 0., Some(Right)), pt(128., 0.));
    assert_eq!(anchor(0., 140., Some(Left)), pt(32., 130.));
    assert_eq!(anchor(220., 0., Some(Top)), pt(160., 28.));
    assert_eq!(anchor(0., 140., Some(Bottom)), pt(0., 102.));
    assert_eq!(anchor(220., 140., None), pt(160., 108.));
    assert_eq!(anchor(30., 20., None), pt(30., 56.));
}

#[cfg(test)]
#[derive(Default)]
struct PopupStyle(Option<gpui::TextStyle>);
#[cfg(test)]
impl gpui::Global for PopupStyle {}

#[gpui::test]
fn popup_uses_bundled_inter_outside_the_window_text_style(cx: &mut gpui::TestAppContext) {
    struct Sample;
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .font_family(crate::fonts::SANS)
                .child(
                    div()
                        .id("hint")
                        .size(px(60.))
                        .hint("Agent\nModel", Side::Right, DARK),
                )
                .child(div().id("title").size(px(60.)).tooltip(title("Name")))
        }
    }
    let (_, win) = cx.add_window_view(|_, _| Sample);
    for (y, weight) in [(20., FontWeight::SEMIBOLD), (90., FontWeight::NORMAL)] {
        win.update(|w, cx| {
            cx.set_global(PopupStyle::default());
            w.draw(cx).clear(cx);
        });
        win.simulate_mouse_move(point(px(20.), px(y)), None, Default::default());
        win.cx.dispatcher.advance_clock(Duration::from_secs(1));
        win.run_until_parked();
        win.update(|w, cx| {
            w.draw(cx).clear(cx);
            let style = cx.global::<PopupStyle>().0.as_ref().expect("visible popup");
            assert_eq!(style.font_family.as_ref(), crate::fonts::SANS);
            assert_eq!(style.font_weight, weight);
            assert_eq!(style.font_size.to_pixels(w.rem_size()), px(12.));
            assert_eq!(style.line_height_in_pixels(w.rem_size()), px(16.));
        });
    }
}

#[gpui::test]
fn immediate_delayed_and_dismissed(cx: &mut gpui::TestAppContext) {
    struct Sample {
        focus: gpui::FocusHandle,
        handled: bool,
    }
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .track_focus(&self.focus)
                .on_key_down(cx.listener(|this, _: &gpui::KeyDownEvent, _, cx| {
                    this.handled = true;
                    cx.stop_propagation();
                }))
                .child(
                    div()
                        .id("one")
                        .size(px(60.))
                        .hint("Open\nproject", Side::Right, DARK),
                )
                .child(div().id("two").size(px(60.)).tooltip(title("Name")))
        }
    }
    let (sample, cx) = cx.add_window_view(|w, cx| {
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        Sample {
            focus,
            handled: false,
        }
    });
    let visible = |cx: &mut gpui::VisualTestContext| {
        cx.run_until_parked();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.debug_bounds("visible-tip")
    };
    let first = point(px(20.), px(20.));
    let second = point(px(20.), px(90.));
    assert!(visible(cx).is_none());
    cx.simulate_mouse_move(first, None, Default::default());
    cx.cx.dispatcher.advance_clock(Duration::from_millis(1));
    assert_eq!(visible(cx).unwrap().left(), px(72.));
    cx.simulate_keystrokes("a");
    assert!(cx.update(|_, cx| sample.read(cx).handled));
    assert!(visible(cx).is_none());
    cx.simulate_mouse_move(second, None, Default::default());
    assert!(visible(cx).is_none());
    cx.cx.dispatcher.advance_clock(Duration::from_secs(1));
    assert!(visible(cx).is_some());
    cx.simulate_click(second, Default::default());
    assert!(visible(cx).is_none());
    cx.simulate_mouse_move(first, None, Default::default());
    cx.cx.dispatcher.advance_clock(Duration::from_millis(1));
    assert!(visible(cx).is_some());
    cx.simulate_event(gpui::ScrollEvent {
        position: first,
        delta: gpui::ScrollDelta::Lines(point(0., -1.)),
        ..Default::default()
    });
    assert!(visible(cx).is_none());
    cx.simulate_mouse_move(second, None, Default::default());
    cx.cx.dispatcher.advance_clock(Duration::from_secs(1));
    assert!(visible(cx).is_some());
    cx.simulate_modifiers_change(gpui::Modifiers {
        shift: true,
        ..Default::default()
    });
    cx.simulate_modifiers_change(Default::default());
    assert!(visible(cx).is_none());
}

#[gpui::test]
fn keyboard_hint_leaves_focus_on_the_owner(cx: &mut gpui::TestAppContext) {
    struct Sample;
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(FocusHint {
                id: "focus-key".into(),
                control: div().id("owner").size(px(36.)),
                label: "Context".into(),
                side: Side::Top,
                palette: DARK,
            })
        }
    }
    let (_, cx) = cx.add_window_view(|_, _| Sample);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_keystrokes("tab");
    cx.update(|w, cx| w.focus_next(cx));
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert!(w.last_input_was_keyboard());
        assert!(w.focused(cx).is_some());
        w.draw(cx).clear(cx);
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert!(cx.debug_bounds("visible-tip").is_some());
    let focus = cx.update(|w, cx| w.focused(cx).unwrap());
    cx.simulate_keystrokes("escape");
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(focus.is_focused(w));
    });
    assert!(cx.debug_bounds("visible-tip").is_none());
}
