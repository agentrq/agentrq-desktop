// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! UI-independent sign-in, account profiles, typed records and live events.
//!
//! * [session::Profiles] owns the server choice and one [session::Session]
//!   per profile and server. Construct it on a worker using the native data
//!   directory. A root token signs in through [session::Session::password].
//! * [routes] builds typed requests. Await [api::Request::send] on a Tokio
//!   worker, or [api::Request::response] for download metadata. Drop a future
//!   to cancel it. Bind writes to the selected account with [api::Request::account].
//! * [live::Live] runs its own network and parsing worker. Keep the handle
//!   until logout, and drain each subscription on a background task. Forward
//!   the latest immutable snapshot to the view, processing every event in order.
//! * [local::Local] keeps per-account drafts, queues and preferences. Use
//!   [local::import_profiles] before opening Profiles and [local::Local::import]
//!   before the first save. Both take explicit paths to closed legacy stores.
//!
//! ```no_run
//! # async fn show(api: client::api::Api) -> client::api::Result<()> {
//! let page = client::routes::get_workspaces_id_tasks("workspace")
//!     .query("limit", 50).send(&api).await?;
//! let live = client::live::Live::start(api)?;
//! let mut frames = live.subscribe();
//! live.open_task("workspace", "task");
//! while let Some(frame) = frames.recv().await {
//!     if let Some(thread) = frame.state.tasks.get("task") {
//!         println!("{} messages", thread.messages.len());
//!     }
//! }
//! # Ok(()) }
//! ```
pub use url::form_urlencoded;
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

#[allow(dead_code)]
#[path = "../../../../tauri/src-tauri/src/sign_in.rs"]
mod cookie_transfer;
/// Temporary guest sign-in and verified transfer into a profile.
pub mod sign_in;
