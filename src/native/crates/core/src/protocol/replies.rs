// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Error responses and cached attachments.

use super::{
    headers::guarded, is_proxy_path, traverses, HeaderList, MAX_PROXIED_BODY_BYTES,
    PROXY_IDLE_TIMEOUT_MS, PROXY_TIMEOUT_MS,
};

/// A response the shell can send as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub headers: HeaderList,
    pub body: String,
}

impl Reply {
    /// A plain-text reply, as `new Response("…", { status })` builds.
    pub fn text(status: u16, body: &str) -> Self {
        Self {
            status,
            headers: vec![(
                "content-type".to_string(),
                "text/plain;charset=UTF-8".to_string(),
            )],
            body: body.to_string(),
        }
    }

    /// A JSON reply from a body already serialised, as `Response.json` builds.
    fn json(status: u16, body: String) -> Self {
        Self {
            status,
            headers: vec![("content-type".to_string(), "application/json".to_string())],
            body,
        }
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// The 403 for a path that must not reach the disk.
pub fn forbidden_reply() -> Reply {
    Reply::text(403, "Forbidden")
}

/// The 404 for an asset that does not exist.
pub fn not_found_reply() -> Reply {
    Reply::text(404, "Not Found")
}

/// Why a request could not be forwarded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyError {
    /// No server is configured, or the one that is cannot be a base URL.
    NoServer,
    /// The path [`traverses`]: it is refused rather than forwarded anywhere.
    Forbidden,
    /// No response headers arrived within the budget.
    Timeout,
    /// The body went silent for [`PROXY_IDLE_TIMEOUT_MS`].
    Stalled,
    /// The body is over [`MAX_PROXIED_BODY_BYTES`].
    TooLarge,
    /// The request failed; the message is the failure's own.
    Unreachable(String),
}

/// The reply for a request that could not be forwarded.
///
/// A timeout is its own answer: 502 says the server refused us, and the
/// renderer's retry policy for the two is not the same. The server being
/// unreachable is an ordinary state for a desktop client, so it is a normal
/// response to the renderer rather than a failed handler.
pub fn proxy_error_reply(error: &ProxyError) -> Reply {
    match error {
        ProxyError::Forbidden => forbidden_reply(),
        ProxyError::NoServer => Reply::json(
            503,
            r#"{"error":"No AgentRQ server is configured"}"#.to_string(),
        ),
        ProxyError::Timeout => Reply::json(
            504,
            r#"{"error":"The AgentRQ server did not respond in time"}"#.to_string(),
        ),
        ProxyError::Stalled => Reply::json(
            504,
            r#"{"error":"The AgentRQ server stopped sending its response"}"#.to_string(),
        ),
        ProxyError::TooLarge => Reply::json(
            502,
            r#"{"error":"The AgentRQ server's response is too large"}"#.to_string(),
        ),
        ProxyError::Unreachable(detail) => Reply::json(
            502,
            format!(
                r#"{{"error":"Cannot reach the AgentRQ server","detail":{}}}"#,
                json_string(detail)
            ),
        ),
    }
}

/// The reply when the dev server cannot be reached, which is 502 for a refusal
/// and for a deadline alike.
pub fn dev_unreachable_reply(message: &str) -> Reply {
    Reply::text(502, &format!("Cannot reach the dev server: {message}"))
}

/// The message a deadline carries, which a dev request surfaces in its 502.
pub fn timeout_message(ms: u64) -> String {
    format!("no response headers after {ms}ms")
}

/// What a dev request that failed surfaces in its 502.
pub fn dev_failure_message(error: &ProxyError) -> String {
    match error {
        ProxyError::Unreachable(detail) => detail.clone(),
        ProxyError::Stalled => format!("no data for {PROXY_IDLE_TIMEOUT_MS}ms"),
        ProxyError::TooLarge => format!("over {MAX_PROXIED_BODY_BYTES} bytes"),
        // A dev request has no server to miss and no path to refuse.
        _ => timeout_message(PROXY_TIMEOUT_MS),
    }
}

fn json_string(value: &str) -> String {
    serde_json::Value::String(value.to_string()).to_string()
}

/// Whether a proxied request goes through the attachment store: a `GET` for
/// `…/tasks/:id/attachments/:id`, and only under a proxied prefix, as the JS
/// reaches the store only inside its proxy branch. Anything else is forwarded
/// untouched.
pub fn serve_from_store(method: &str, pathname: &str) -> bool {
    method == "GET" && is_proxy_path(pathname) && !traverses(pathname) && {
        let segments: Vec<&str> = pathname.split('/').collect();
        matches!(
            segments.as_slice(),
            [_, .., "tasks", task, "attachments", attachment]
                if !task.is_empty() && !attachment.is_empty()
        )
    }
}

/// A response whose body is bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BytesReply {
    pub status: u16,
    pub headers: HeaderList,
    pub body: Vec<u8>,
}

/// The answer for an attachment found in the store: `content-type` always,
/// `content-disposition` only when there is one, and the guards a forwarded
/// response gets.
pub fn attachment_hit_reply(
    body: Vec<u8>,
    content_type: &str,
    content_disposition: &str,
) -> BytesReply {
    let mut headers = vec![("content-type".to_string(), content_type.to_string())];
    if !content_disposition.is_empty() {
        headers.push((
            "content-disposition".to_string(),
            content_disposition.to_string(),
        ));
    }
    BytesReply {
        status: 200,
        headers: guarded(headers),
        body,
    }
}

/// The 502 for an attachment whose body could not be read to the end.
pub fn bad_gateway_reply() -> Reply {
    Reply::text(502, "Bad Gateway")
}

/// What an attachment is stored with, from the upstream header: `""` when the
/// response had none.
pub fn stored_content_disposition(upstream: Option<&str>) -> &str {
    upstream.unwrap_or("")
}
