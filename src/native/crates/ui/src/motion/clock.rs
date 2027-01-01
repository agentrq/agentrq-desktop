// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Canvas and text can't use GPUI's retained sprite transformations. Share
//! one timer per window, and keep only weak references to painted elements.
use super::{FPS, foreground};
use gpui::{App, Bounds, Global, Pixels, WeakEntity, Window, WindowId};
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

#[derive(Clone, Copy)]
pub enum Cadence {
    Typing,
    Cursor(usize),
    Caret(usize),
    Seconds,
}

impl Cadence {
    /// Register during paint. GPUI drops the state on the first frame that
    /// skips this element, including when the list recycles its row.
    pub fn phase(self, bounds: Bounds<Pixels>, w: &mut Window, cx: &mut App) -> u32 {
        if !foreground(w)
            || !w.content_mask().bounds.intersects(&bounds)
            || (cx.reduce_motion() && !matches!(self, Self::Seconds))
        {
            return 0;
        }
        // Input changes the key, so a typed character always reveals the caret.
        let (key, period) = match self {
            Self::Caret(reset) => (("caret-blink", reset), 5),
            Self::Cursor(reset) => (("cursor-blink", reset), 6),
            Self::Typing => (("typing", 0), 1),
            Self::Seconds => (("elapsed", 0), FPS),
        };
        let state = w.use_keyed_state(key, cx, |_, _| Tick { period, steps: 0 });
        Clocks::subscribe(state.downgrade(), w, cx);
        state.read(cx).steps / period
    }
}

struct Tick {
    period: u32,
    steps: u32,
}

impl Tick {
    fn advance(&mut self, cx: &mut gpui::Context<Self>) {
        self.steps = self.steps.wrapping_add(1);
        if self.steps.is_multiple_of(self.period) {
            cx.notify();
        }
    }
}

#[derive(Default)]
struct Clocks(HashMap<WindowId, HashSet<WeakEntity<Tick>>>);
impl Global for Clocks {}

impl Clocks {
    fn subscribe(tick: WeakEntity<Tick>, w: &Window, cx: &mut App) {
        let window = w.window_handle();
        let id = window.window_id();
        let listeners = cx.default_global::<Self>().0.entry(id).or_default();
        if !listeners.insert(tick) || listeners.len() > 1 {
            return;
        }
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(1000 / u64::from(FPS)))
                    .await;
                let active = window.update(cx, |_, w, _| foreground(w)).unwrap_or(false);
                let keep = cx.update_global::<Self, _>(|clocks, cx| {
                    let Some(listeners) = clocks.0.get_mut(&id) else {
                        return false;
                    };
                    listeners.retain(|weak| active && weak.update(cx, Tick::advance).is_ok());
                    if listeners.is_empty() {
                        clocks.0.remove(&id);
                        return false;
                    }
                    true
                });
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }
}

#[gpui::test]
fn count_idle_draws_for_five_seconds(cx: &mut gpui::TestAppContext) {
    use gpui::{Context, Render, VisualTestContext, WindowVisibility, canvas, div, prelude::*, px};
    use std::{cell::Cell, rc::Rc};
    struct Sample {
        draws: Rc<Cell<u32>>,
        working: bool,
    }
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let draws = self.draws.clone();
            div()
                .size(px(90.))
                .overflow_hidden()
                .child(
                    canvas(|_, _, _| (), move |_, _, _, _| draws.set(draws.get() + 1)).size(px(2.)),
                )
                .child(
                    div()
                        .id("clipped")
                        .absolute()
                        .top(px(200.))
                        .child(super::typing(0)),
                )
                .when(self.working, |d| {
                    d.child(super::spinner(0))
                        .child(super::pulse_dot(6., 0))
                        .child(super::typing(0))
                        .child(div().id("second").child(super::typing(0)))
                        .child(
                            canvas(
                                |_, _, _| (),
                                |b, _, w, cx| {
                                    Cadence::Seconds.phase(b, w, cx);
                                },
                            )
                            .size(px(20.)),
                        )
                })
        }
    }
    let draws = Rc::new(Cell::new(0));
    let (view, cx) = cx.add_window_view(|_, _| Sample {
        draws: draws.clone(),
        working: false,
    });
    let count = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        draws.set(0);
        for _ in 0..500 {
            cx.executor().advance_clock(Duration::from_millis(10));
            cx.run_until_parked();
        }
        draws.get()
    };
    cx.update(|w, _| w.activate_window());
    assert_eq!(count(cx), 0);
    view.update(cx, |v, cx| {
        v.working = true;
        cx.notify()
    });
    assert_eq!(count(cx), 5 * FPS);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    assert_eq!(count(cx), 5);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    cx.simulate_visibility_change(WindowVisibility::Hidden);
    assert_eq!(count(cx), 0);
    cx.simulate_visibility_change(WindowVisibility::Visible);
    cx.update(|w, _| w.refresh());
    assert_eq!(count(cx), 5 * FPS);
    cx.deactivate_window();
    assert_eq!(count(cx), 0);
}
