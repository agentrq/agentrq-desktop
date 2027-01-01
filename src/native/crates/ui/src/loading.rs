// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A content region with a stable footprint while the destination loads.
use crate::{scale::px, theme::Palette};
use gpui::{App, Context, Div, Window, div, prelude::*, rgb};
use std::time::Duration;

// A keyed child owns the deadline across successive reads. Its weak timer
// can only repaint that child and disappears with the destination.
#[derive(IntoElement)]
struct Pending(String, Palette);

impl RenderOnce for Pending {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let status = w.use_keyed_state(format!("pending/{}", self.0), cx, |_, cx| {
            cx.spawn(async move |weak, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                let _ = weak.update(cx, |s: &mut Status, cx| {
                    s.slow = true;
                    cx.notify();
                });
            })
            .detach();
            Status {
                slow: false,
                palette: self.1,
            }
        });
        status.update(cx, |s, _| s.palette = self.1);
        status
    }
}

struct Status {
    slow: bool,
    palette: Palette,
}
impl Render for Status {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let mark = div()
            .debug_selector(|| "loading-sign".into())
            .flex()
            .items_center()
            .justify_center()
            .w(px(96.))
            .h(px(32.));
        if self.slow {
            mark.id("page-loading")
                .role(gpui::Role::Status)
                .aria_label("Loading…")
                .child(crate::motion::spinner(p.quiet).size(px(22.)))
                .into_any_element()
        } else {
            mark.child(div().w(px(80.)).h(px(8.)).rounded(px(4.)).bg(rgb(p.line)))
                .into_any_element()
        }
    }
}

/// Fill the remaining column or tab panel. The timer belongs to this destination.
pub fn pending(path: &str, p: Palette) -> Div {
    div()
        .debug_selector(|| "loading-area".into())
        .flex()
        .flex_1()
        .min_w_0()
        .min_h(px(40.))
        .w_full()
        .items_center()
        .justify_center()
        .child(Pending(path.into(), p))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture;
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            pending("/settings", crate::theme::LIGHT)
        }
    }

    #[gpui::test]
    fn loading_waits_for_a_slow_reply(cx: &mut gpui::TestAppContext) {
        let (_, win) = cx.add_window_view(|_, _| Fixture);
        win.simulate_accessibility_activation();
        for (ms, slow) in [
            (0, false),
            (50, false),
            (149, false),
            (101, true),
            (1200, true),
        ] {
            win.executor().advance_clock(Duration::from_millis(ms));
            win.run_until_parked();
            win.update(|w, cx| {
                w.draw(cx).clear(cx);
                if !slow {
                    assert!(w.painted_quads().iter().any(|q| q.bounds.size.width.0
                        == 80. * w.scale_factor()
                        && q.background.as_solid() == Some(rgb(crate::theme::LIGHT.line).into())));
                }
                assert_eq!(w.debug_a11y_tree_json().unwrap().contains("Loading…"), slow);
            });
            let area = win.debug_bounds("loading-area").unwrap();
            let mark = win.debug_bounds("loading-sign").unwrap();
            assert_eq!(mark.center(), area.center());
        }
    }
}
