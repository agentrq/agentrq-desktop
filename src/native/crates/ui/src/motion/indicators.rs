// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Keep recurring SVG motion on GPUI's shared scene clock. Only sprites
//! intersecting the clip get into the scene. Presenting those sprites skips
//! layout and paint, and the cap doesn't throttle input or short transitions.
use super::{CONTROL, PROGRESS, transition};
use crate::{icons::icon, scale::px};
use gpui::{
    App, Bounds, Easing, ElementId, IntoElement, Svg, TimedTransformation, Transformation, Window,
    canvas, div, fill, point, prelude::*, relative, rgb, size,
};
use std::time::Duration;

pub(super) const FPS: u32 = 10;

/// Focus-dependent effects such as a caret stop on deactivation.
pub fn foreground(w: &Window) -> bool {
    w.is_window_active() && w.is_visible()
}

/// Ongoing work remains visible when a different window has focus.
pub fn presented(w: &Window) -> bool {
    #[cfg(windows)]
    if COVERED.with(|windows| windows.borrow().contains(&w.window_handle().window_id())) {
        return false;
    }
    w.is_visible()
}

#[cfg(windows)]
thread_local! {
    static COVERED: std::cell::RefCell<std::collections::HashSet<gpui::WindowId>> = Default::default();
}

#[cfg(windows)]
/// Supplement show/hide events with changes in native window coverage.
pub fn set_covered(w: &mut Window, covered: bool) {
    let id = w.window_handle().window_id();
    if COVERED.with(|windows| {
        let mut windows = windows.borrow_mut();
        if covered {
            windows.insert(id)
        } else {
            windows.remove(&id)
        }
    }) {
        w.refresh();
    }
}

pub(super) fn rate(w: &Window) -> u32 {
    if !presented(w) {
        0
    } else if cfg!(target_os = "linux") && !w.is_window_active() {
        1
    } else {
        FPS
    }
}

// Decide when the element is mounted, including in a cached list. A window
// refresh on activation or visibility change replaces the retained scene.
#[derive(IntoElement)]
pub struct Indicator(Svg, Option<Motion>);

enum Motion {
    Spin,
    Pulse(u64, f32),
}

impl From<Svg> for Indicator {
    fn from(svg: Svg) -> Self {
        Self(svg, None)
    }
}

impl Styled for Indicator {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.0.style()
    }
}

impl RenderOnce for Indicator {
    fn render(self, w: &mut Window, _: &mut App) -> impl IntoElement {
        let fps = rate(w);
        let Some(motion) = self.1.filter(|_| fps != 0) else {
            return self.0;
        };
        // Sampling a one-second revolution once per second would look frozen.
        let scale = u64::from(FPS / fps);
        let timing = match motion {
            Motion::Spin => TimedTransformation::rotation(
                Duration::from_millis(super::SPIN_MS * scale),
                Transformation::default(),
            ),
            Motion::Pulse(period, low) => {
                TimedTransformation::new(Duration::from_millis(period * scale))
                    .to(Transformation::alpha(low))
                    .alternate()
                    .with_easing(Easing::EaseInOut)
            }
        };
        self.0
            .with_timed_transformation(timing.with_max_fps(fps as f32))
    }
}

/// Animate an icon between the supplied minimum opacity and full opacity.
pub fn pulse(svg: Svg, period_ms: u64, low: f32) -> Indicator {
    Indicator(svg, Some(Motion::Pulse(period_ms, low)))
}

/// Draw a pulsing circular status indicator.
pub fn pulse_dot(diameter: f32, color: u32) -> Indicator {
    pulse(
        icon(
            r#"<circle cx="12" cy="12" r="12" fill="black" stroke="none"/>"#,
            diameter,
            color,
        ),
        super::PULSE_MS,
        0.5,
    )
}

/// Rotate an icon continuously while motion is enabled.
pub fn spin(svg: Svg) -> Indicator {
    Indicator(svg, Some(Motion::Spin))
}

/// Draw a loading spinner in the supplied color.
pub fn spinner(color: u32) -> Indicator {
    spin(icon(
        r#"<circle cx="12" cy="12" r="9" opacity=".25" stroke-width="3"/><path d="M12 3a9 9 0 0 1 9 9" stroke-width="3"/>"#,
        16.,
        color,
    ))
}

/// Draw the loading placeholder in the supplied color.
pub fn placeholder(color: u32) -> Indicator {
    pulse(
        icon(
            r#"<rect width="24" height="24" rx="4" fill="black" stroke="none"/>"#,
            12.,
            color,
        ),
        super::PULSE_MS,
        0.5,
    )
}

fn bounce(seconds: f32, dot: usize) -> f32 {
    let t = (seconds + [0.3, 0.15, 0.][dot]).fract();
    if t < 0.5 {
        super::Curve(0.8, 0., 1., 1.).at(2. * t) - 1.
    } else {
        -super::Curve(0., 0., 0.2, 1.).at(2. * t - 1.)
    }
}

/// Only the chevron turns when a disclosure opens. The body changes immediately.
#[derive(IntoElement)]
pub struct Chevron(pub Svg, pub f32);

impl RenderOnce for Chevron {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let turns = transition("chevron", self.1, CONTROL, w, cx);
        self.0
            .with_transformation(Transformation::rotate(gpui::Radians(
                turns * std::f32::consts::TAU,
            )))
    }
}

/// Draw three staggered typing dots.
pub fn typing(color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, cx| {
            if !presented(w) || !w.content_mask().bounds.intersects(&bounds) {
                return;
            }
            let moving = !cx.reduce_motion();
            let phase = super::Cadence::Typing.phase(bounds, w, cx);
            let seconds = (phase % FPS) as f32 / FPS as f32;
            for i in 0..3 {
                let y = if moving { bounce(seconds, i) } else { 0. };
                let start = bounds.origin + point(px(i as f32 * 8.), px(1. + y));
                w.paint_quad(
                    fill(Bounds::new(start, size(px(4.), px(4.))), rgb(color)).corner_radii(px(2.)),
                );
            }
        },
    )
    .w(px(20.))
    .h(px(6.))
    .flex_none()
}

#[derive(IntoElement)]
pub struct Progress(pub ElementId, pub f32, pub u32);
impl RenderOnce for Progress {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let value = transition(self.0, self.1.clamp(0., 1.), PROGRESS, w, cx);
        div()
            .h_full()
            .rounded_full()
            .w(relative(value))
            .bg(rgb(self.2))
    }
}

#[derive(IntoElement)]
pub struct Thumb(pub bool, pub u32);
impl RenderOnce for Thumb {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let x = transition(
            "switch-position",
            if self.0 { 23. } else { 3. },
            CONTROL,
            w,
            cx,
        );
        div()
            .absolute()
            .top(px(3.))
            .left(px(x))
            .rounded_full()
            .size(px(16.))
            .bg(rgb(self.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typing_phases_are_staggered_and_periodic() {
        assert_eq!(bounce(0., 2), -1.);
        assert_eq!(bounce(0.5, 2), 0.);
        assert!(bounce(0., 0) > bounce(0., 1));
        for i in 0..3 {
            assert!((bounce(0.4, i) - bounce(1.4, i)).abs() < 0.0001);
        }
    }
}
