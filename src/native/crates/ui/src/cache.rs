// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The only place a view is cached. Call [`leaf`] or [`root`], never GPUI's
//! `cached`: a test in this module fails on a direct call.
//!
//! The rule: a cached view records where in the frame it drew. Replaying an
//! outer cached view keeps that record without updating it. Drawing the outer
//! one uncached next replays the inner one from those stale positions, and
//! the app exits. So only a view that holds a cached view is at risk.

use gpui::{AnyElement, AnyView, App, IntoElement, StyleRefinement, Window, prelude::*};

/// Draws `view`, which holds no cached view, cached at `style` when there is
/// one. Such a view may be cached in one frame and not in the next. A debug
/// build panics when it does hold one: draw it with [`root`] instead.
pub fn leaf(view: impl Into<AnyView>, style: Option<StyleRefinement>) -> AnyElement {
    #[cfg(debug_assertions)]
    guard::outside_a_leaf();
    let view = view.into();
    let element = match style {
        Some(style) => view.cached(style).into_any_element(),
        None => view.into_any_element(),
    };
    #[cfg(debug_assertions)]
    let element = guard::Leaf(element).into_any_element();
    element
}

#[derive(Default)]
struct Held {
    held: bool,
    /// The refresh that ends the cache is still to come.
    leaving: bool,
}

/// Draws `view`, which may hold cached views, cached at `style` while `hold`
/// is true. The cache is left through more cached frames until a full refresh,
/// which draws the views inside again.
pub fn root(
    view: impl Into<AnyView>,
    hold: bool,
    style: StyleRefinement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    #[cfg(debug_assertions)]
    guard::outside_a_leaf();
    let view = view.into();
    let key = ("cached-root", view.entity_id().as_u64());
    let state = window.use_keyed_state(key, cx, |_, _| Held::default());
    let (leave, leaving) = state.update(cx, |state, _| {
        let leave = !hold && state.held;
        state.leaving = !hold && (state.leaving || state.held);
        state.held = hold;
        (leave, state.leaving)
    });
    if leave {
        // More than one frame can be drawn before this runs: a key press
        // draws at once. Each of them stays cached.
        window.defer(cx, move |window, cx| {
            state.update(cx, |state, _| state.leaving = false);
            window.refresh();
        });
    }
    if hold || leaving {
        view.cached(style).into_any_element()
    } else {
        view.into_any_element()
    }
}

#[cfg(debug_assertions)]
mod guard {
    use gpui::{
        AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
        Pixels, Window,
    };
    use std::{cell::Cell, panic::Location};

    thread_local!(static IN_LEAF: Cell<bool> = const { Cell::new(false) });

    pub(super) fn outside_a_leaf() {
        assert!(
            !IN_LEAF.get(),
            "a view drawn with cache::leaf holds a cached view: draw it with cache::root"
        );
    }

    fn inside<R>(draw: impl FnOnce() -> R) -> R {
        let outer = IN_LEAF.replace(true);
        let result = draw();
        IN_LEAF.set(outer);
        result
    }

    /// Marks the time in which a leaf view renders.
    pub(super) struct Leaf(pub AnyElement);

    impl Element for Leaf {
        type RequestLayoutState = ();
        type PrepaintState = ();

        fn id(&self) -> Option<ElementId> {
            None
        }

        fn source_location(&self) -> Option<&'static Location<'static>> {
            None
        }

        fn request_layout(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> (LayoutId, ()) {
            (inside(|| self.0.request_layout(window, cx)), ())
        }

        fn prepaint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            inside(|| {
                self.0.prepaint(window, cx);
            });
        }

        fn paint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            _: &mut (),
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            self.0.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, Entity, Render, TestAppContext, VisualTestContext, div, px};
    use std::path::Path;

    fn small() -> StyleRefinement {
        StyleRefinement::default().w(px(80.)).h(px(20.))
    }

    struct Text;
    impl Render for Text {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child("leaf")
        }
    }

    /// A view that holds a cached one.
    struct Page {
        text: Entity<Text>,
        cache_text: bool,
    }
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(leaf(self.text.clone(), self.cache_text.then(small)))
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Way {
        Direct,
        Root,
        Leaf,
    }

    struct Frame {
        page: Entity<Page>,
        way: Way,
        hold: bool,
        /// Text drawn before the page, which moves its place in the text cache.
        lines: usize,
    }
    impl Render for Frame {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let full = StyleRefinement::default().size_full();
            let page = match self.way {
                // What the helpers are for: caching only sometimes.
                Way::Direct if self.hold => AnyView::from(self.page.clone())
                    .cached(full)
                    .into_any_element(),
                Way::Direct => self.page.clone().into_any_element(),
                Way::Root => root(self.page.clone(), self.hold, full, w, cx),
                Way::Leaf => leaf(self.page.clone(), self.hold.then_some(full)),
            };
            div()
                .relative()
                .size_full()
                .children((0..self.lines).map(|line| div().child(format!("line {line}"))))
                .child(div().absolute().inset_0().child(page))
        }
    }

    fn frame(cx: &mut TestAppContext, way: Way) -> (Entity<Frame>, &mut VisualTestContext) {
        let (frame, cx) = cx.add_window_view(|_, cx| {
            let text = cx.new(|_| Text);
            Frame {
                page: cx.new(|_| Page {
                    text,
                    cache_text: true,
                }),
                way,
                hold: true,
                lines: 30,
            }
        });
        cx.run_until_parked();
        (frame, cx)
    }

    fn set(frame: &Entity<Frame>, hold: bool, lines: usize, cx: &mut App) {
        frame.update(cx, |frame, cx| {
            (frame.hold, frame.lines) = (hold, lines);
            cx.notify();
        });
    }

    /// The sequence that ends the app: replayed once, then drawn uncached.
    const LEAVE: [(bool, usize); 3] = [(true, 0), (false, 0), (false, 1)];

    fn run(way: Way, cx: &mut TestAppContext) {
        let (frame, cx) = frame(cx, way);
        for (hold, lines) in LEAVE {
            cx.update(|_, cx| set(&frame, hold, lines, cx));
            cx.run_until_parked();
        }
    }

    // GPUI's behaviour that the helpers work around. If this stops panicking
    // after a GPUI update, `root` no longer needs to wait for a refresh.
    #[gpui::test]
    #[should_panic(expected = "out of range")]
    fn caching_only_sometimes_ends_the_app(cx: &mut TestAppContext) {
        run(Way::Direct, cx);
    }

    #[gpui::test]
    fn a_root_leaves_the_cache_safely(cx: &mut TestAppContext) {
        run(Way::Root, cx);
    }

    #[gpui::test]
    fn a_root_stays_cached_for_every_frame_before_the_refresh(cx: &mut TestAppContext) {
        let (frame, cx) = frame(cx, Way::Root);
        cx.update(|_, cx| set(&frame, true, 0, cx));
        cx.run_until_parked();
        // Two frames in one update, as when a key press draws before the
        // deferred refresh has run.
        cx.update(|w, cx| {
            set(&frame, false, 0, cx);
            w.draw(cx).clear(cx);
            set(&frame, false, 1, cx);
            w.draw(cx).clear(cx);
        });
        cx.run_until_parked();
    }

    #[cfg(debug_assertions)]
    #[gpui::test]
    #[should_panic(expected = "holds a cached view")]
    fn a_leaf_that_holds_a_cached_view_is_refused(cx: &mut TestAppContext) {
        self::frame(cx, Way::Leaf);
    }

    #[gpui::test]
    fn a_leaf_may_come_and_go_inside_a_held_root(cx: &mut TestAppContext) {
        let (frame, cx) = frame(cx, Way::Root);
        let page = frame.read_with(cx, |frame, _| frame.page.clone());
        let mut seed = 7u32;
        for _ in 0..400 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let [a, b, c, ..] = seed.to_be_bytes();
            cx.update(|_, cx| {
                if c & 1 == 0 {
                    page.update(cx, |page, cx| {
                        page.cache_text = b & 1 == 0;
                        cx.notify();
                    });
                }
                set(&frame, a & 1 == 0, usize::from(b % 4), cx);
            });
            cx.run_until_parked();
        }
    }

    fn direct_calls(dir: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                direct_calls(&path, found);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let source = std::fs::read_to_string(&path).unwrap();
                for (at, line) in source.lines().enumerate() {
                    let code = line.split("//").next().unwrap();
                    if [".cached(", "AnyView::cached", "Entity::cached"]
                        .iter()
                        .any(|call| code.contains(call))
                    {
                        found.push(format!("{}:{}", path.display(), at + 1));
                    }
                }
            }
        }
    }

    #[test]
    fn nothing_else_caches_a_view() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut found = Vec::new();
        direct_calls(crates, &mut found);
        let this = Path::new("ui").join("src").join("cache.rs");
        found.retain(|at| !at.contains(this.to_str().unwrap()));
        assert_eq!(
            found,
            Vec::<String>::new(),
            "cache a view with ui::cache::leaf or ui::cache::root"
        );
    }
}
