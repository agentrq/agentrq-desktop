// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! UI-independent sign-in, account profiles, typed records and live events.
pub use agentrq_desktop_core::{auth, profiles, sse};

/// A workspace visible to the signed-in profile.
#[derive(Debug, PartialEq)]
pub struct Workspace {
    pub id: String,
    pub name: String,
}

/// Offline snapshot with no network connection or credentials.
#[derive(Default)]
pub struct Client {
    pub team: Option<String>,
    pub workspaces: Vec<Workspace>,
}

impl Client {
    /// Fixed records shared with the desktop capture fixture.
    pub fn demo() -> Self {
        Self {
            team: Some("Sky survey".into()),
            workspaces: vec![Workspace {
                id: "w0".into(),
                name: "Observatory".into(),
            }],
        }
    }
}

#[test]
fn demo_is_isolated() {
    assert!(Client::default().workspaces.is_empty());
    assert_eq!(Client::demo().workspaces[0].name, "Observatory");
}

pub mod api;
pub mod routes;
pub use agentrq_desktop_core::{identity, server_config};

// These transport modules have no shell dependency. Compile exactly the
// same source in both clients, including the scripted loopback tests.
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../../../tauri/src-tauri/src/test_server.rs"]
mod test_server;
#[path = "../../../../tauri/src-tauri/src/upstream.rs"]
pub mod upstream;

#[cfg(test)]
mod tests;

#[path = "../../../../tauri/src-tauri/src/cookie_jar.rs"]
#[allow(dead_code)]
mod cookie_jar;
pub mod live;
pub mod local;
pub mod session;
#[path = "../../../../tauri/src-tauri/src/vault.rs"]
mod vault;
