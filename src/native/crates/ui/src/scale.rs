// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Native layout units. Keep the window's device scale and hit testing intact.
//! The shell sets this once per frame on the UI thread for its single window.
use gpui::Pixels;
use std::cell::Cell;

thread_local! { static FACTOR: Cell<f32> = const { Cell::new(1.) }; }

pub fn configure(zoom: f32, text: f32) {
    FACTOR.set((zoom * text.max(1.)).clamp(0.25, 2.));
}

pub fn px(value: f32) -> Pixels {
    gpui::px(value * FACTOR.get())
}

pub fn units(value: Pixels) -> f32 {
    f32::from(value) / FACTOR.get()
}

#[test]
fn device_independent_layout() {
    for (zoom, text, scale) in [
        (1., 1., 1.),
        (1., 1.5, 1.5),
        (0.8, 1.5, 1.2),
        (1.5, 2., 2.),
        (2., 1., 2.),
    ] {
        configure(zoom, text);
        assert_eq!(px(16.), gpui::px(16. * scale));
        assert!((units(px(480.)) - 480.).abs() < 0.001);
    }
    configure(1., 1.);
}
