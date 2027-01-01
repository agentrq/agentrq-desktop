// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use crate::{api::Request, test_server::Seen};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};

// First refuse the action. Only a second, explicit submission may send it again.
pub(super) async fn action<T: serde::de::DeserializeOwned>(
    method: &str,
    path: &str,
    request: impl Fn() -> Request<T>,
    success: &'static str,
) -> (T, Seen) {
    let denied = AtomicBool::new(true);
    let server = TestServer::start(move |_| {
        if denied.swap(false, Ordering::SeqCst) {
            reply(
                "403 Forbidden",
                &[],
                r#"{"error":{"message":"Access denied"}}"#,
            )
        } else if success.is_empty() {
            reply("204 No Content", &[], "")
        } else {
            reply("200 OK", &[], success)
        }
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    assert!(
        matches!(request().send(&api).await, Err(Error::Http(403, v)) if v["error"]["message"]=="Access denied"),
        "{method} {path}"
    );
    assert_eq!(server.requests().len(), 1);
    let result = request().send(&api).await.unwrap();
    let mut calls = server.requests();
    assert_eq!(calls.len(), 2);
    for call in &calls {
        assert_eq!(call.method, method);
        assert_eq!(call.target, format!("/api/v1/{path}"));
        assert_eq!(call.body, calls[0].body);
    }
    (result, calls.pop().unwrap())
}

pub(super) fn body(call: Seen) -> Value {
    serde_json::from_slice(&call.body).unwrap()
}
