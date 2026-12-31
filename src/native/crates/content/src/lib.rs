// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Native Markdown, code, table, attachment and A2UI rendering.
use gpui::{Div, div, prelude::*};

/// Plain text until block parsers are implemented.
pub struct Document(String);

impl Document {
    pub fn parse(source: &str) -> Self {
        Self(source.into())
    }
    pub fn view(self) -> Div {
        div().child(self.0)
    }
}

#[test]
fn literal() {
    assert_eq!(Document::parse("**text**").0, "**text**");
}
