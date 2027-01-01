// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! GPUI dirties every ancestor of an animated view. Keep the toast stack
//! beside the cached desktop so a countdown never lays out the page.
use super::*;
use gpui::WeakEntity;
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};
use ui::motion::{TOAST_MOVE, TOAST_OUT};

// Keep only the text and last measured height after a dismissal. The live
// card and its countdown can be released immediately, even on eviction.
struct Slot {
    id: usize,
    toast: Toast,
    height: Rc<Cell<gpui::Pixels>>,
    removed: Option<Instant>,
}

fn exit_progress(elapsed: Duration) -> (f32, f32) {
    let opacity = 1. - TOAST_OUT.progress(elapsed);
    let remaining =
        1. - TOAST_MOVE.progress(elapsed.saturating_sub(Duration::from_millis(TOAST_OUT.0)));
    (opacity, remaining)
}

#[test]
fn toast_leaves_before_its_neighbours_move() {
    let at = |ms| exit_progress(Duration::from_millis(ms));
    assert_eq!(at(0), (1., 1.));
    assert!(at(100).0 < 1.);
    assert_eq!(at(200), (0., 1.));
    assert!(at(350).1 > 0. && at(350).1 < 1.);
    assert_eq!(at(500), (0., 0.));
}

fn stack_contents(desktop: &Desktop, w: &mut Window, cx: &gpui::App) -> Vec<gpui::AnyElement> {
    if cx.reduce_motion() || !ui::motion::presented(w) {
        return desktop
            .toasts
            .iter()
            .map(|(_, _, card)| card.clone().into_any_element())
            .collect();
    }
    let now = cx.background_executor().now();
    w.with_global_id("toast-slots".into(), |key, w| {
        w.with_element_state(key, |old: Option<Vec<Slot>>, w| {
            let mut slots = old.unwrap_or_default();
            for (id, toast, _) in &desktop.toasts {
                if !slots.iter().any(|s| s.id == *id) {
                    slots.push(Slot {
                        id: *id,
                        toast: toast.clone(),
                        height: Default::default(),
                        removed: None,
                    });
                }
            }
            let mut cards = Vec::new();
            slots.retain_mut(|s| {
                if let Some((_, _, card)) = desktop.toasts.iter().find(|(id, _, _)| *id == s.id) {
                    let height = s.height.clone();
                    cards.push(
                        div()
                            .relative()
                            .flex_none()
                            .child(card.clone())
                            .child(
                                gpui::canvas(
                                    move |b, _, _| height.set(b.size.height),
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .into_any_element(),
                    );
                    return true;
                }
                let elapsed = now.saturating_duration_since(*s.removed.get_or_insert(now));
                let (opacity, space) = exit_progress(elapsed);
                if space == 0. || s.height.get() == px(0.) {
                    return false;
                }
                w.request_animation_frame();
                let slot = div()
                    .relative()
                    .flex_none()
                    .h(s.height.get() * space)
                    .mt(-px(12.) * (1. - space));
                cards.push(
                    slot.when(opacity > 0., |d| {
                        d.child(
                            s.toast
                                .card(s.id, theme::palette(desktop.dark), true, |_, _, _| {})
                                .opacity(opacity)
                                .left(px(24.) * (1. - opacity))
                                .child(div().absolute().inset_0().occlude()),
                        )
                    })
                    .into_any_element(),
                );
                true
            });
            (cards, slots)
        })
    })
}

// Each tick still replays the cached scene and presents the entire window.
const STEP: Duration = Duration::from_millis(100);

pub struct DesktopWindow(pub Entity<Desktop>);

impl Render for DesktopWindow {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let desktop = self.0.read(cx);
        let frame = div().relative().size_full();
        let cards = stack_contents(desktop, w, cx);
        // Cached scene replay omits accessibility nodes. Keep the page's
        // fields and actions available while an assistive client is attached.
        let hold = !cards.is_empty() && !w.is_a11y_active();
        let frame = frame.child(cached_while(self.0.clone().into(), hold, w, cx));
        if cards.is_empty() {
            return frame;
        }
        let stack = ui::overlay::toast_stack(w)
            .font_family(ui::fonts::SANS)
            .text_size(px(12.))
            .line_height(px(16.))
            .children(cards);
        frame.child(ui::Layer::Toast.wrap(stack))
    }
}

/// Draws `view` cached while `hold` is true.
///
/// A view cached inside `view` records where it was drawn, and a frame that
/// replays `view` leaves that record as it was. Drawn uncached right after,
/// the inner view replays from the stale record, which ends the app. So the
/// cache is left with one more cached frame and then a full refresh.
fn cached_while(
    view: gpui::AnyView,
    hold: bool,
    w: &mut Window,
    cx: &mut gpui::App,
) -> gpui::AnyElement {
    let held = w.use_keyed_state("cached-while", cx, |_, _| false);
    let leaving = !hold && *held.read(cx);
    held.update(cx, |held, _| *held = hold);
    if leaving {
        w.defer(cx, |w, _| w.refresh());
    }
    if hold || leaving {
        view.cached(gpui::StyleRefinement::default().size_full())
            .into_any_element()
    } else {
        view.into_any_element()
    }
}

pub(in crate::shell) struct Card {
    owner: WeakEntity<Desktop>,
    id: usize,
    remaining: Duration,
    running: Option<(Instant, gpui::Task<()>)>,
    frame: Option<gpui::Task<()>>,
}

impl Card {
    pub(in crate::shell) fn new(
        owner: WeakEntity<Desktop>,
        id: usize,
        ms: u64,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut card = Self {
            owner,
            id,
            remaining: Duration::from_millis(ms),
            running: None,
            frame: None,
        };
        card.resume(cx);
        card
    }

    fn resume(&mut self, cx: &mut Context<Self>) {
        let delay = self.remaining;
        let deadline = cx.background_executor().now() + delay;
        let timer = cx.background_executor().timer(delay);
        self.running = Some((
            deadline,
            cx.spawn(async move |card, cx| {
                timer.await;
                let _ = card.update(cx, |card, cx| card.dismiss(None, cx));
            }),
        ));
    }

    fn hover(&mut self, inside: &bool, _: &mut Window, cx: &mut Context<Self>) {
        if *inside {
            if let Some((deadline, _)) = self.running.take() {
                self.remaining = deadline.saturating_duration_since(cx.background_executor().now());
                self.frame = None;
            }
        } else if self.running.is_none() {
            self.resume(cx);
        }
        cx.notify();
    }

    fn dismiss(&self, path: Option<String>, cx: &mut Context<Self>) {
        let _ = self.owner.update(cx, |desktop, cx| {
            desktop.remove_toast(self.id);
            if let Some(path) = path {
                desktop.visit(path);
            }
            cx.notify();
        });
    }
}

impl Render for Card {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        CARD_DRAWS.set(CARD_DRAWS.get() + 1);
        let now = cx.background_executor().now();
        let left = self
            .running
            .as_ref()
            .map_or(self.remaining, |(deadline, _)| {
                deadline.saturating_duration_since(now)
            });
        if self.running.is_some() && ui::motion::presented(w) && !cx.reduce_motion() {
            if self.frame.is_none() && left > STEP {
                // Align to the deadline. Waiting another full step after
                // presentation adds a display frame to every interval.
                let until_step = (left.as_nanos() - 1) % STEP.as_nanos() + 1;
                let timer = cx
                    .background_executor()
                    .timer(Duration::from_nanos(until_step as u64));
                self.frame = Some(cx.spawn(async move |card, cx| {
                    timer.await;
                    let _ = card.update(cx, |card, cx| {
                        card.frame = None;
                        cx.notify();
                    });
                }));
            }
        } else {
            self.frame = None;
        }
        // Rendering the page can add a plain error and evict the oldest
        // card after DesktopWindow has already collected this frame's stack.
        let Some(owner) = self.owner.upgrade() else {
            return gpui::Empty.into_any_element();
        };
        let desktop = owner.read(cx);
        let id = self.id;
        let Some((_, toast, _)) = desktop.toasts.iter().find(|(key, _, _)| *key == id) else {
            return gpui::Empty.into_any_element();
        };
        let fraction = left.as_secs_f32() / Duration::from_millis(toast.duration()).as_secs_f32();
        toast
            .card(
                id,
                theme::palette(desktop.dark),
                self.running.is_none(),
                cx.listener(|card, _, _, cx| card.dismiss(None, cx)),
            )
            .on_hover(cx.listener(Self::hover))
            .when_some(toast.path.clone(), |d, path| {
                d.on_click(cx.listener(move |card, _, _, cx| card.dismiss(Some(path.clone()), cx)))
            })
            .when(!cx.reduce_motion(), |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .h(px(2.))
                        .bg(rgb(if desktop.dark { 0x9cc3a2 } else { 0x3d5a42 }))
                        .opacity(0.35)
                        .w(gpui::relative(fraction)),
                )
            })
            .with_animation(
                ("toast-in", id),
                ui::motion::TOAST_IN.animation(),
                |d, t| d.opacity(t).top(ui::motion::slide(12., t)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
thread_local! {
    pub(in crate::shell) static SHELL_DRAWS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static CARD_DRAWS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[gpui::test]
fn countdown_only_draws_the_card_and_hover_holds_expiry(cx: &mut gpui::TestAppContext) {
    let (root, cx) = cx.add_window_view(|_, cx| {
        let desktop = cx.new(|_| Desktop::new("/settings".into(), true, false));
        DesktopWindow(desktop)
    });
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    let desktop = root.read_with(cx, |r, _| r.0.clone());
    let second = |cx: &mut gpui::VisualTestContext| {
        cx.run_until_parked();
        SHELL_DRAWS.set(0);
        CARD_DRAWS.set(0);
        for _ in 0..20 {
            cx.executor().advance_clock(Duration::from_millis(50));
            cx.run_until_parked();
        }
        (SHELL_DRAWS.get(), CARD_DRAWS.get())
    };
    second(cx);
    assert_eq!(second(cx), (0, 0));
    desktop.update(cx, |d, cx| {
        d.add_toast(
            Toast {
                message: "Saved".into(),
                ..Default::default()
            },
            cx,
        )
    });
    second(cx);
    assert_eq!(second(cx), (0, 10));
    cx.simulate_mouse_move(gpui::point(px(1000.), px(810.)), None, Default::default());
    // Allow the one-shot title tooltip to appear before counting idle draws.
    second(cx);
    for _ in 0..5 {
        assert_eq!(second(cx), (0, 0));
    }
    assert_eq!(desktop.read_with(cx, |d, _| d.toasts.len()), 1);
    cx.simulate_mouse_move(gpui::point(px(50.), px(80.)), None, Default::default());
    assert_eq!(second(cx), (0, 10));
    second(cx);
    assert!(desktop.read_with(cx, |d, _| d.toasts.is_empty()));
    assert_eq!(second(cx), (0, 0));
}

#[gpui::test]
fn incoming_error_can_replace_a_card_during_page_layout(cx: &mut gpui::TestAppContext) {
    let (root, cx) = cx.add_window_view(|_, cx| {
        DesktopWindow(cx.new(|_| Desktop::new("/settings".into(), true, false)))
    });
    let desktop = root.read_with(cx, |r, _| r.0.clone());
    desktop.update(cx, |d, cx| {
        for _ in 0..4 {
            d.add_toast(Toast::default(), cx);
        }
        d.toast = Some("Download failed".into());
    });
    cx.run_until_parked();
    desktop.read_with(cx, |d, _| {
        assert_eq!(d.toasts.len(), 4);
        assert_eq!(d.toasts[0].0, 2);
        assert_eq!(d.toasts[3].1.message, "Download failed");
    });
}

#[cfg(test)]
mod leaving_the_cache {
    use super::*;

    struct Leaf;
    impl Render for Leaf {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child("leaf")
        }
    }

    struct Page(Entity<Leaf>);
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let size = gpui::StyleRefinement::default().w(px(80.)).h(px(20.));
            div().child(gpui::AnyView::from(self.0.clone()).cached(size))
        }
    }

    struct Root {
        page: Entity<Page>,
        hold: bool,
        /// Text drawn before the page, which moves its place in the text cache.
        lines: usize,
    }
    impl Render for Root {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let page = cached_while(self.page.clone().into(), self.hold, w, cx);
            div()
                .relative()
                .size_full()
                .children((0..self.lines).map(|line| div().child(format!("line {line}"))))
                .child(div().absolute().inset_0().child(page))
        }
    }

    #[gpui::test]
    fn an_inner_cached_view_is_drawn_again_not_replayed(cx: &mut gpui::TestAppContext) {
        let (root, cx) = cx.add_window_view(|_, cx| {
            let leaf = cx.new(|_| Leaf);
            Root {
                page: cx.new(|_| Page(leaf)),
                hold: true,
                lines: 30,
            }
        });
        cx.run_until_parked();
        for (hold, lines) in [(true, 0), (false, 0), (false, 1)] {
            root.update(cx, |root, cx| {
                root.hold = hold;
                root.lines = lines;
                cx.notify();
            });
            cx.run_until_parked();
        }
    }
}
