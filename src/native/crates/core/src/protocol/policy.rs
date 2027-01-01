// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! WebSocket origins and the renderer content security policy.

use url::Url;

/// The WebSocket origin for a server, or `""` when there is not one yet.
///
/// The terminal socket is the only thing the renderer opens that does not go
/// through the protocol handler, so it is addressed absolutely at the configured
/// server, and `connect-src 'self'` refuses it unless it is listed. Only the
/// origin is returned, and only the `ws`/`wss` form of it: the server's https
/// origin does not belong in `connect-src`, because nothing in the renderer is
/// allowed to address it directly.
pub fn web_socket_origin(server_url: &str) -> String {
    if server_url.is_empty() {
        return String::new();
    }
    // Before the connection screen is answered this is whatever somebody has
    // typed so far. A policy with a broken entry is rejected wholesale.
    let Ok(url) = Url::parse(server_url) else {
        return String::new();
    };
    let scheme = match url.scheme() {
        "https" => "wss",
        "http" => "ws",
        _ => return String::new(),
    };
    // An http(s) URL always has a host, so there is nothing to refuse here.
    let host = url.host_str().unwrap_or_default();
    // `;` and `,` are valid in a host, and in a header they end a directive and
    // a policy. A host that is not a plain name or an IPv6 literal gets no
    // entry. (The JS lets it through; this is a deliberate divergence.)
    if !is_plain_host(host) {
        return String::new();
    }
    match url.port() {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    }
}

fn is_plain_host(host: &str) -> bool {
    let name = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    match host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        Some(literal) => {
            !literal.is_empty() && literal.chars().all(|c| c.is_ascii_hexdigit() || c == ':')
        }
        None => !host.is_empty() && host.chars().all(name),
    }
}

/// What the policy is built from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CspOptions {
    /// The Vite client needs inline and eval'd script, so the policy is relaxed
    /// in dev and there only.
    pub dev: bool,
    pub dev_server_url: String,
    /// For the terminal socket, and for nothing else.
    pub server_url: String,
}

/// Content-Security-Policy for the renderer.
///
/// `wasm-unsafe-eval` is what lets the speech-to-text worker instantiate its
/// WASM module, and `worker-src blob:` is how that worker is spawned. Model
/// weights come from the Hugging Face CDN, so those hosts are in `connect-src`;
/// API traffic needs nothing beyond `'self'` because it is proxied through this
/// same origin. `img-src` allows any https host: a profile picture is the
/// server's own bucket or any OAuth2 provider the operator added, so no host
/// list can name them, and one that tried broke every avatar in v0.16.0.
///
/// Deliberately absent: COOP/COEP, because `require-corp` would block every CDN
/// response that lacks a CORP header, including the model weights.
pub fn build_csp(options: &CspOptions) -> String {
    let hf = "https://huggingface.co https://*.hf.co https://cdn-lfs.huggingface.co https://cdn-lfs-us-1.huggingface.co";
    let script = if options.dev {
        "'self' 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'"
    } else {
        "'self' 'wasm-unsafe-eval'"
    };
    // In dev the local sockets stay listed as well: they cover Vite's HMR
    // client, which is a different connection to a different port.
    let socket = web_socket_origin(&options.server_url);
    let connect = if options.dev {
        format!(
            "'self' {hf} {} ws://localhost:* ws://127.0.0.1:* {socket}",
            options.dev_server_url
        )
    } else {
        format!("'self' {hf} {socket}")
    };
    let connect = connect.trim_end();

    [
        "default-src 'self'".to_string(),
        format!("script-src {script}"),
        "style-src 'self' 'unsafe-inline'".to_string(),
        "img-src 'self' data: blob: https:".to_string(),
        "font-src 'self' data:".to_string(),
        format!("connect-src {connect}"),
        "worker-src 'self' blob:".to_string(),
        "media-src 'self' blob:".to_string(),
        // No plugins, and no way for injected markup to navigate the shell away
        // from the app or embed it in a frame.
        "object-src 'none'".to_string(),
        "frame-ancestors 'none'".to_string(),
        "base-uri 'self'".to_string(),
        "form-action 'self'".to_string(),
    ]
    .join("; ")
}
