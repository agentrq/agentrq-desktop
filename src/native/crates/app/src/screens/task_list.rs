// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V028 · Task List
use super::Screen;
use gpui::Div;

pub(super) fn render(screen: &Screen) -> Div {
    screen.heading(if screen.path == "/tasks/active" || screen.path == "/" {
        "Active Tasks"
    } else {
        "Task List"
    })
}
