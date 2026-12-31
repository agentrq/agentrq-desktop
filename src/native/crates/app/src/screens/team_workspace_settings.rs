// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV017 · Team Workspace Settings
use super::Screen;
use gpui::Div;

pub(super) fn render(screen: &Screen) -> Div {
    screen.heading("Team Workspace Settings")
}
