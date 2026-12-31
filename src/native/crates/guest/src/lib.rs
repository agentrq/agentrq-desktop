// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Only this crate may host webviews. Until then show an inert destination.
use gpui::{Div, div, prelude::*};

/// Approved guest surfaces.
pub enum Guest {
    Attachment(String),
    SidePanel(String),
}

impl Guest {
    /// Placeholder without navigation or network access.
    pub fn view(self) -> Div {
        match self {
            Self::Attachment(url) | Self::SidePanel(url) => div().child(url),
        }
    }
}
