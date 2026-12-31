// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! System child views for the side panel and attachment preview.
use gpui::Application;
#[cfg(target_os = "linux")]
use gpui::{GraphicalEnvironment, WindowingRequest};
/// Select XWayland before creating any windows. Never change process environment.
pub fn application(app: Application) -> Application {
    #[cfg(target_os = "linux")]
    {
        let mut env = GraphicalEnvironment::detect();
        if env.x11_display.as_ref().is_some_and(|s| !s.is_empty()) {
            env.wayland_display = None;
            return app.with_windowing(WindowingRequest::Windowed(env));
        }
    }
    app
}
