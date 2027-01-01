// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Native layout units. Keep the window's device scale and hit testing intact.
//! The shell sets this once per frame on the UI thread for its single window.
use gpui::Pixels;
use std::cell::Cell;

thread_local! { static FACTOR: Cell<f32> = const { Cell::new(1.) }; }

/// Set window zoom and text scale before laying out the frame.
pub fn configure(zoom: f32, text: f32) {
    FACTOR.set((zoom * text.max(1.)).clamp(0.25, 2.));
}

/// Convert a design measurement to scaled GPUI pixels.
pub fn px(value: f32) -> Pixels {
    gpui::px(value * FACTOR.get())
}

/// Convert GPUI pixels back to design units.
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

// A Tab move dispatches this up the new focus path. The target reports its
// content bounds and the nearest scrolling ancestor reveals just that much.
#[derive(Clone, Debug, PartialEq, gpui::Action, Default)]
#[action(no_json)]
pub struct Reveal(Cell<Option<gpui::Bounds<Pixels>>>);

use gpui::{Div, ElementId, ScrollHandle, Stateful, prelude::*};
/// Record child bounds for requests to reveal the focused control.
pub fn target(view: Div, id: impl Into<ElementId>) -> Stateful<Div> {
    let bounds = std::rc::Rc::new(Cell::new(None));
    let measured = bounds.clone();
    view.on_children_prepainted(move |children, _, _| {
        measured.set(children.into_iter().reduce(|a, b| a.union(&b)));
    })
    .id(id)
    .on_action(move |action: &Reveal, _, cx| {
        if action.0.get().is_none() {
            action.0.set(bounds.get());
        }
        cx.propagate();
    })
}

/// Track scrolling and reveal focused targets within the available viewport.
pub fn scroll(view: Stateful<Div>, handle: &ScrollHandle) -> Stateful<Div> {
    let scroll = handle.clone();
    view.track_scroll(handle)
        .on_action(move |action: &Reveal, w, cx| {
            let Some(bounds) = action.0.get() else {
                cx.propagate();
                return;
            };
            let area = scroll.bounds();
            let room = scroll.max_offset().y;
            if room <= px(0.) {
                cx.propagate();
                return;
            }
            let pad = px(12.);
            let mut offset = scroll.offset();
            let delta = if bounds.top() < area.top() + pad {
                area.top() + pad - bounds.top()
            } else {
                (area.bottom() - pad - bounds.bottom()).min(px(0.))
            };
            offset.y = (offset.y + delta).clamp(-room, px(0.));
            if offset != scroll.offset() {
                scroll.set_offset(offset);
                w.refresh();
            }
        })
}
