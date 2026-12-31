// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V032 · Workspace Detail
use super::Screen;
use gpui::Div;

pub(super) fn render(screen: &Screen) -> Div {
    let name = screen
        .client
        .workspaces
        .iter()
        .find(|w| screen.path.ends_with(&format!("/{}", w.id)));
    screen.heading(match name {
        Some(workspace) => format!("Workspace Detail · {}", workspace.name),
        None => "Workspace Detail".into(),
    })
}
