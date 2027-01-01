// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Non-modal popovers let a press outside reach the control underneath.
use gpui::{App, Div, KeyDownEvent, MouseButton, Stateful, Window, prelude::*};
use std::rc::Rc;

pub trait Opener: Sized {
    /// Keep the ordinary click listener for opening (including keyboard clicks).
    /// When expanded, finish on press, before the panel's outside handler can
    /// tear it down and arm a fresh click on the now-closed button. This also
    /// handles the second press of a double click on a single-shot button.
    fn opener(self, expanded: bool, close: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self;
}

impl Opener for Stateful<Div> {
    fn opener(self, expanded: bool, close: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        let button = self.focusable().tab_stop(true).aria_expanded(expanded);
        if !expanded {
            return button;
        }
        let close = Rc::new(close);
        let press = close.clone();
        button
            .capture_any_mouse_down(move |e, w, cx| {
                if e.button == MouseButton::Left {
                    press(&(), w, cx);
                    cx.stop_propagation();
                }
            })
            .capture_key_down(move |e: &KeyDownEvent, w, cx| {
                if !e.keystroke.modifiers.modified()
                    && matches!(e.keystroke.key.as_str(), "enter" | "space" | "escape")
                {
                    w.prevent_default();
                    close(&(), w, cx);
                    cx.stop_propagation();
                }
            })
    }
}
