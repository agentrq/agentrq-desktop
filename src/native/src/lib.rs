// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Stable reference IDs for the native gallery. An entry describes a source
//! component. It does not imply that the native view exists or passed review.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Component {
    pub id: &'static str,
    pub fixture: &'static str,
    /// Relative to the desktop repository's src directory.
    pub source: &'static str,
}

/// The registry is checked against both pinned repositories in tests/inventory.rs.
pub fn components() -> impl Iterator<Item = Component> {
    include_str!("../components.tsv").lines().map(|line| {
        let (id, rest) = line.split_once('\t').expect("missing fixture");
        let (fixture, source) = rest.split_once('\t').expect("missing source");
        Component {
            id,
            fixture,
            source,
        }
    })
}
