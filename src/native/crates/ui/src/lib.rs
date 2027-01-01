// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Shared native controls, input, font and color tokens, and icon geometry.
pub mod agent_logo;
pub use agent_logo::agent_logo;
pub mod cache;
pub mod confirmation;
pub mod controls;
pub mod copy;
pub mod find;
pub mod fonts;
pub mod gallery;
pub mod headless;
pub mod icons;
mod layer;
pub use layer::Layer;
pub mod loading;
pub mod motion;
pub mod picker;
pub mod scale;
pub mod theme;
pub mod tooltip;
pub mod typography;

gpui::actions!(gallery, [Next, Previous]);

/// Install keyboard traversal for the root view.
pub fn bind_navigation(cx: &mut gpui::App) {
    cx.bind_keys([
        gpui::KeyBinding::new("tab", Next, None),
        gpui::KeyBinding::new("shift-tab", Previous, None),
    ]);
}

pub mod charts;
pub mod editor;
pub mod forms;
pub mod overlay;
pub mod popover;
pub mod rows;
pub mod virtual_list;
