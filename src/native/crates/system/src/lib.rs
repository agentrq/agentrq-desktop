// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! OS integration boundary. The shell can dispatch requests before platform adapters exist.
pub enum Request {
    Tray,
    Notify(String),
    DeepLink(String),
    SingleInstance,
    SaveWindow,
    CheckUpdates,
}

/// Return whether a platform adapter accepted the request.
pub fn dispatch(_request: Request) -> bool {
    false
}

#[test]
fn no_adapter() {
    assert!(!dispatch(Request::CheckUpdates));
}
