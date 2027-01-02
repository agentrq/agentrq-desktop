// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! CSS time curves and interruptible layout transitions. GPUI's reduce_motion
//! preference covers AnimationExt and timed SVGs. Use the same switch for
//! layout changes, which need their value before building the element tree.
use crate::scale::px;
use gpui::{Animation, App, ElementId, Pixels, Window};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub struct Curve(f32, f32, f32, f32);

mod clock;
pub use clock::Cadence;
mod feedback;
pub(crate) use feedback::feedback;
pub use feedback::{Hover, control};
mod indicators;
pub use indicators::*;

pub const DEFAULT: Curve = Curve(0.4, 0., 0.2, 1.);
pub const IN: Curve = Curve(0.4, 0., 1., 1.);
pub const OUT: Curve = Curve(0., 0., 0.2, 1.);
pub const EASE: Curve = Curve(0.25, 0.1, 0.25, 1.);
pub const RISE: Curve = Curve(0.16, 1., 0.3, 1.);

impl Curve {
    // Time is the x coordinate of a CSS cubic-bezier, not its parameter.
    /// Evaluate the easing curve at a normalized time.
    pub fn at(self, time: f32) -> f32 {
        if time <= 0. || time >= 1. {
            return time.clamp(0., 1.);
        }
        let coord = |t: f32, a, b| {
            let u = 1. - t;
            t * (3. * u * (u * a + t * b) + t * t)
        };
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..16 {
            let t = (lo + hi) * 0.5;
            if coord(t, self.0, self.2) < time {
                lo = t;
            } else {
                hi = t;
            }
        }
        coord((lo + hi) * 0.5, self.1, self.3)
    }
}

#[derive(Clone, Copy)]
pub struct Timing(pub u64, pub Curve);
// Surface timings from the pinned desktop frontend. Only these surfaces
// opt into transitions. Previews, menus other than the account menu, drawers,
// tabs, page/theme changes, rows, messages and group bodies mount directly.
// CONTROL, PAPER, SIDEBAR and PROGRESS interpolate in both directions.
// MODAL and FADE are the card and backdrop on entry only. PALETTE fades
// both ways for command, workspace and machine search.
pub const CONTROL: Timing = Timing(150, DEFAULT);
pub const ACCOUNT_IN: Timing = Timing(150, OUT);
pub const ACCOUNT_OUT: Timing = Timing(100, IN);
pub const PALETTE: Timing = Timing(180, EASE);
pub const FADE: Timing = Timing(200, EASE);
pub const SIDEBAR: Timing = Timing(300, DEFAULT);
pub const PAPER: Timing = Timing(200, DEFAULT);
pub const TOAST_IN: Timing = Timing(300, DEFAULT);
pub const TOAST_OUT: Timing = Timing(200, EASE);
pub const TOAST_MOVE: Timing = Timing(300, EASE);
pub const MODAL: Timing = Timing(300, RISE);
pub const PROGRESS: Timing = Timing(500, DEFAULT);
pub const UPDATE: Timing = Timing(250, EASE);
pub const DOWNLOAD: Timing = Timing(300, OUT);
pub const SWEEP: Timing = Timing(1400, Curve(0.42, 0., 0.58, 1.));

// Repeating indicators use full periods (ms), including both halves of a pulse.
pub const SPIN_MS: u64 = 1000;
pub const PULSE_MS: u64 = 2000;
pub const RUN_MS: u64 = 2400;
pub const TOAST_LIVE_MS: u64 = 1600;
pub const TOAST_NEW_MS: u64 = 2000;

impl Timing {
    /// Convert this timing into a GPUI animation.
    pub fn animation(self) -> Animation {
        Animation::new(Duration::from_millis(self.0)).with_easing(move |t| self.1.at(t))
    }

    /// Return eased progress for the elapsed duration.
    pub fn progress(self, elapsed: Duration) -> f32 {
        self.1
            .at(elapsed.as_secs_f32() * 1000. / self.0.max(1) as f32)
    }
}

/// Interpolate opacity, size or a layout coordinate in logical units.
pub fn mix(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

/// Interpolate the explicit RGB ink of a glyph, which cannot inherit text color.
pub fn tint(from: u32, to: u32, t: f32) -> u32 {
    let channel = |shift: u32| {
        let a = ((from >> shift) & 255) as f32;
        let b = ((to >> shift) & 255) as f32;
        (mix(a, b, t.clamp(0., 1.)).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

#[test]
fn ink_does_not_bleed_between_channels() {
    assert_eq!(tint(0x00ff00, 0xff00fe, -1.), 0x00ff00);
    assert_eq!(tint(0x00ff00, 0xff00fe, 0.5), 0x80807f);
    assert_eq!(tint(0x00ff00, 0xff00fe, 2.), 0xff00fe);
}

/// Return the remaining translation as the element settles into place.
pub fn slide(distance: f32, t: f32) -> Pixels {
    px(mix(distance, 0., t))
}

/// Interpolate a width from the initial fraction to full size.
pub fn zoom(width: Pixels, start: f32, t: f32) -> Pixels {
    width * mix(start, 1., t)
}

/// Scale the expanded height by the current progress.
pub fn height(full: Pixels, t: f32) -> Pixels {
    full * t
}

#[derive(Clone, Copy)]
pub struct Tween {
    start: Instant,
    from: f32,
    to: f32,
}

impl Tween {
    /// Initialize a transition at rest.
    pub fn new(value: f32) -> Self {
        Self {
            start: Instant::now(),
            from: value,
            to: value,
        }
    }

    fn sample(&mut self, now: Instant, target: f32, timing: Timing, reduced: bool) -> f32 {
        if reduced {
            self.from = target;
            self.to = target;
        }
        let value = if self.from == self.to {
            self.to
        } else {
            let t = timing.progress(now.saturating_duration_since(self.start));
            if t >= 1. {
                self.from = self.to;
                self.to
            } else {
                mix(self.from, self.to, t)
            }
        };
        if target != self.to {
            self.start = now;
            self.from = value;
            self.to = target;
        }
        value
    }

    /// Sample the transition and schedule another frame only while it is moving.
    pub fn advance(&mut self, target: f32, timing: Timing, w: &Window, cx: &App) -> f32 {
        let value = self.sample(
            Instant::now(),
            target,
            timing,
            cx.reduce_motion() || !foreground(w),
        );
        if self.from != self.to {
            w.request_animation_frame();
        }
        value
    }
}

/// First layout is immediate. Later changes start at the displayed value.
/// The state goes away with the element, including during list recycling.
pub fn transition(
    id: impl Into<ElementId>,
    target: f32,
    timing: Timing,
    w: &mut Window,
    cx: &mut App,
) -> f32 {
    w.with_global_id(id.into(), |id, w| {
        w.with_element_state(id, |old: Option<Tween>, w| {
            let mut tween = old.unwrap_or_else(|| Tween::new(target));
            (tween.advance(target, timing, w, cx), tween)
        })
    })
}

// Keep a dismissed surface just long enough to paint its exit. Its owner
// has already restored focus and handled the action. A replacement cancels
// the old exit, as does switching on reduced motion.
struct Exit<T> {
    item: T,
    start: Option<Instant>,
}

impl<T> Exit<T> {
    fn sample(&mut self, now: Instant, timing: Timing) -> f32 {
        let start = *self.start.get_or_insert(now);
        1. - timing.progress(now.saturating_duration_since(start))
    }
}

/// Return the outgoing item and its remaining opacity only during dismissal.
pub fn leaving<T: Clone + 'static>(
    id: &'static str,
    current: Option<T>,
    timing: Timing,
    w: &mut Window,
    cx: &App,
) -> Option<(T, f32)> {
    if cx.reduce_motion() || !foreground(w) {
        return None;
    }
    w.with_global_id(id.into(), |id, w| {
        w.with_element_state(id, |last: Option<Option<Exit<T>>>, w| {
            if let Some(item) = current {
                return (None, Some(Exit { item, start: None }));
            }
            if let Some(mut exit) = last.flatten() {
                let opacity = exit.sample(Instant::now(), timing);
                if opacity > 0. {
                    w.request_animation_frame();
                    return (Some((exit.item.clone(), opacity)), Some(exit));
                }
            }
            (None, None)
        })
    })
}

#[test]
fn exit_clock_starts_at_dismissal_and_stops_at_the_surface_duration() {
    let now = Instant::now();
    for timing in [ACCOUNT_OUT, PALETTE, TOAST_OUT] {
        let mut exit = Exit {
            item: (),
            start: None,
        };
        assert_eq!(exit.sample(now, timing), 1.);
        assert!(exit.sample(now + Duration::from_millis(timing.0 - 1), timing) > 0.);
        assert_eq!(
            exit.sample(now + Duration::from_millis(timing.0), timing),
            0.
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_coordinates_and_endpoints() {
        for (curve, mid) in [
            (DEFAULT, 0.77556),
            (IN, 0.3248),
            (OUT, 0.8392),
            (EASE, 0.8024),
            (RISE, 0.9718),
        ] {
            assert_eq!(curve.at(-1.), 0.);
            assert!((curve.at(0.5) - mid).abs() < 0.001);
            assert_eq!(curve.at(1.1), 1.);
        }
        assert_eq!(slide(12., 0.25), px(9.));
        assert_eq!(height(px(40.), 0.5), px(20.));
        assert_eq!(zoom(px(100.), 0.96, 0.5), px(98.));
        assert_eq!(ACCOUNT_IN.animation().duration, Duration::from_millis(150));
    }

    #[test]
    fn reversing_does_not_jump_and_reducing_finishes_immediately() {
        let mut t = Tween::new(0.);
        let start = t.start;
        let mut at =
            |ms, goal, reduced| t.sample(start + Duration::from_millis(ms), goal, FADE, reduced);
        assert_eq!(at(0, 1., false), 0.);
        let halfway = at(100, 1., false);
        assert_eq!(at(100, 0., false), halfway);
        assert!(at(180, 0., false) < halfway);
        assert_eq!(at(300, 0., false), 0.);
        assert_eq!(at(310, 1., false), 0.);
        assert_eq!(at(320, 1., true), 1.);
        assert_eq!(at(321, 1., false), 1.);
        assert_eq!(t.from, t.to);
    }
}
