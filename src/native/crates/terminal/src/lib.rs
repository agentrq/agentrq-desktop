// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Terminal emulation and its native view.
use gpui::{Div, div, prelude::*};

/// Inert session until the emulator is connected.
#[derive(Default)]
pub struct Terminal;

impl Terminal {
    pub fn feed(&mut self, _bytes: &[u8]) {}
    pub fn view(&self) -> Div {
        div().child("Terminal")
    }
}
