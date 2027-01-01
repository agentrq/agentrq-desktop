// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The `app://` protocol's rules: what is forwarded to the AgentRQ server, what
//! is served from the bundled renderer, and the policy the renderer runs under.
//!
//! The web frontend addresses the API with same-origin *relative* URLs and
//! authenticates with the `at` cookie. A renderer loaded from a file would make
//! every one of those calls cross-origin and the cookie would never be
//! attached. So the renderer is served from a privileged scheme and everything
//! under `/api`, `/mcp` and `/.well-known` is forwarded to the configured server
//! from the main process. The renderer only ever sees same-origin traffic.
//!
//! Only the decisions live here. The network, the filesystem and the shell's
//! `protocol`/`net` calls are the caller's: it asks this module *what* to do
//! (which route, which URL, which headers, which status) and does it.
//!
//! Rust notes:
//! - Nothing here reads a `Request`. A path is a `&str`, a header list is a
//!   slice of pairs, and a body is a `bool` (is there one).
//! - Header names are lowercased on the way out, as `Headers` does.
//! - Where the JS handler lets an exception escape (a malformed escape in a
//!   drawer name, a configured server that is not a URL) this answers with a
//!   status instead, because a handler that never settles is the freeze the JS
//!   code elsewhere goes out of its way to avoid.
//! - A Tauri request path is **not** dot-collapsed the way a WHATWG `URL`
//!   pathname is, so [`traverses`] is the primary control there, not defence in
//!   depth. It runs before any routing decision, and the forwarded URL is built
//!   from the path it cleared rather than resolved with `Url::join`, which
//!   would collapse a `..` *after* the allow-list had already said yes. (The JS
//!   has that flaw in `isProxyPath`; this is a deliberate divergence.)

use crate::uri::decode_uri_component;
use url::Url;

mod assets;
mod headers;
mod policy;
mod replies;

pub use assets::{
    decode_asset_path, is_safe_asset_path, mime_type_for, plan_static, plan_static_request,
    StaticOutcome, StaticPlan, StaticServe,
};

pub use policy::{build_csp, web_socket_origin, CspOptions};

pub use headers::{
    dev_response_headers, filter_request_headers, filter_response_headers,
    proxied_response_headers, HeaderList, PROXIED_RESPONSE_GUARDS,
};

pub use replies::{
    attachment_hit_reply, bad_gateway_reply, dev_failure_message, dev_unreachable_reply,
    forbidden_reply, not_found_reply, proxy_error_reply, serve_from_store,
    stored_content_disposition, timeout_message, BytesReply, ProxyError, Reply,
};

/// Path prefixes forwarded to the AgentRQ server. These mirror the backend's
/// own routing; `/mcp` has no trailing slash there, so both `/mcp` and
/// `/mcp/workspace` match.
pub const PROXY_PREFIXES: [&str; 3] = ["/api/", "/mcp", "/.well-known/"];

/// How long a forwarded request may take to produce *response headers*.
///
/// A request that never settles is worse than one that fails: the renderer's
/// own fetch waits on it forever and nothing is ever reported. The budget
/// covers headers only, so a long-lived body (the event stream) is never cut.
pub const PROXY_TIMEOUT_MS: u64 = 30_000;

/// The same budget for a request that carries a body, longer because the
/// server cannot answer until it has read the upload.
pub const UPLOAD_TIMEOUT_MS: u64 = 120_000;

/// How long a forwarded response's body may go without a byte once its headers
/// are in. The headers budget ends at the headers, and a connection that dies
/// after them would otherwise hold the renderer's `fetch` for the life of the
/// page.
pub const PROXY_IDLE_TIMEOUT_MS: u64 = 30_000;

/// The most a forwarded response's body may hold: the shell buffers it whole.
pub const MAX_PROXIED_BODY_BYTES: u64 = 128 * 1024 * 1024;

/// True when a path would climb out of its directory, or cannot be trusted not
/// to: a `.` or `..` segment, a control character (a URL parser strips tab and
/// newline, which can complete a `..`), or a NUL.
///
/// Checked raw and after each percent-decoding, with `\` a separator at every
/// level (a WHATWG parser reads it as `/` for `http(s)`, and Windows does for
/// files). `%2e%2e`, `..%5c` and `%252e%252e` are all caught. A malformed
/// escape in the path as given is refused: one bad escape would otherwise stop
/// the decoding and hide a `%2e%2e` elsewhere in the path, which the URL parser
/// still collapses. A later level may fail (`%25` decodes to a literal `%`, and
/// nothing downstream decodes that again), so only the first level refuses. (The
/// JS lets it through; this is a deliberate divergence, and harmless because the
/// frontend builds paths with `encodeURIComponent` and never sends one.)
///
/// A segment is a dot segment when it is any WHATWG dot form, ASCII
/// case-insensitively: `.`, `%2e`, `..`, `.%2e`, `%2e.`, `%2e%2e`.
/// Each decoding shortens the path, so the loop ends.
pub fn traverses(pathname: &str) -> bool {
    traverses_with(pathname, true)
}

/// [`traverses`], where `refuse_malformed` says whether a malformed escape in
/// the path as given is refused. A path that was already decoded once may hold
/// a literal `%` (`100%.js`), which is not an escape and must not be.
fn traverses_with(pathname: &str, refuse_malformed: bool) -> bool {
    let mut current = pathname.to_string();
    let mut first = refuse_malformed;
    loop {
        if current.chars().any(char::is_control) || current.split(['/', '\\']).any(is_dot_segment) {
            return true;
        }
        match decode_uri_component(&current) {
            None => return first,
            Some(next) if next != current => current = next,
            Some(_) => return false,
        }
        first = false;
    }
}

fn is_dot_segment(segment: &str) -> bool {
    const FORMS: [&str; 6] = [".", "%2e", "..", ".%2e", "%2e.", "%2e%2e"];
    FORMS.iter().any(|form| segment.eq_ignore_ascii_case(form))
}

/// True when a path should be forwarded to the AgentRQ server rather than
/// served from the bundled renderer assets.
pub fn is_proxy_path(pathname: &str) -> bool {
    PROXY_PREFIXES.iter().any(|prefix| {
        if prefix.ends_with('/') {
            pathname.starts_with(prefix)
        } else {
            pathname == *prefix || pathname.starts_with(prefix)
        }
    })
}

/// Whether a request with this method carries a body that must be streamed on.
/// `GET` and `HEAD` never do, whatever the request object says.
pub fn sends_body(method: &str, has_body: bool) -> bool {
    has_body && !method.eq_ignore_ascii_case("GET") && !method.eq_ignore_ascii_case("HEAD")
}

/// Where a path is answered from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// 403: the path [`traverses`], whatever it starts with.
    Forbidden,
    /// Forwarded to the AgentRQ server.
    Proxy,
    /// Forwarded to the dev server, which has its own SPA fallback.
    DevServer,
    /// Served from the bundled renderer.
    Static,
}

/// Decide where a path is answered from, in the order the JS handler asks.
pub fn route(pathname: &str, dev: bool) -> Route {
    // First, before any prefix is compared: what a prefix matches must be what
    // the path means, and `/api/../x` does not mean `/api/`.
    if traverses(pathname) {
        return Route::Forbidden;
    }
    if is_proxy_path(pathname) {
        return Route::Proxy;
    }
    if dev {
        return Route::DevServer;
    }
    Route::Static
}

/// The two budgets for a forwarded request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    pub proxy_ms: u64,
    pub upload_ms: u64,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            proxy_ms: PROXY_TIMEOUT_MS,
            upload_ms: UPLOAD_TIMEOUT_MS,
        }
    }
}

impl Timeouts {
    /// A request carrying a body gets the longer one: the server cannot send
    /// headers until it has read the upload, so the transfer is inside the
    /// window.
    pub fn for_request(&self, has_body: bool) -> u64 {
        if has_body {
            self.upload_ms
        } else {
            self.proxy_ms
        }
    }
}

/// The URL a path is forwarded to: the path and query on the server's origin.
/// `search` carries its `?`.
///
/// Built from the origin and the path, never by resolving the path against the
/// base, so nothing in it can change the host (`//host/x`) or be collapsed
/// after the fact. A path that [`traverses`] has no URL.
///
/// After the parser has run, the path must still have the shape it was given: a
/// parser that collapsed or split a segment is refused, so no gap in
/// [`traverses`] becomes an escape from the allow-list. `allowed` is that
/// allow-list, tested on the parsed path.
fn join_target(
    base: &str,
    pathname: &str,
    search: &str,
    allowed: &dyn Fn(&str) -> bool,
) -> Result<String, ProxyError> {
    if traverses(pathname) {
        return Err(ProxyError::Forbidden);
    }
    let invalid = || ProxyError::Unreachable("invalid server URL".to_string());
    let mut url = Url::parse(base).map_err(|_| invalid())?;
    if url.cannot_be_a_base() {
        return Err(invalid());
    }
    url.set_path(pathname);
    let segments = |path: &str| path.split(['/', '\\']).count();
    let given = if pathname.starts_with('/') {
        segments(pathname)
    } else {
        segments(pathname) + 1
    };
    if segments(url.path()) != given || !allowed(url.path()) {
        return Err(ProxyError::Forbidden);
    }
    url.set_query(search.strip_prefix('?'));
    url.set_fragment(None);
    Ok(url.into())
}

fn proxy_url(base: &str, pathname: &str, search: &str) -> Result<String, ProxyError> {
    if base.is_empty() {
        // Before the first run's connection screen is answered there is nowhere
        // to forward to. Saying so plainly beats failing the load.
        return Err(ProxyError::NoServer);
    }
    if !is_proxy_path(pathname) {
        return Err(ProxyError::Forbidden);
    }
    join_target(base, pathname, search, &is_proxy_path)
}

/// What the shell reports and the protocol is configured with.
///
/// The server is a function rather than a value: it is answered by the shell
/// and changes under a running app (switching profile, answering the connection
/// screen), and the policy names it, so a policy built once at startup would
/// still name the previous server.
pub struct AppProtocol<S: Fn() -> String> {
    server_url: S,
    dev_server_url: String,
    timeouts: Timeouts,
}

impl<S: Fn() -> String> AppProtocol<S> {
    pub fn new(server_url: S, dev_server_url: &str) -> Self {
        Self {
            server_url,
            dev_server_url: dev_server_url.to_string(),
            timeouts: Timeouts::default(),
        }
    }

    pub fn with_timeouts(mut self, timeouts: Timeouts) -> Self {
        self.timeouts = timeouts;
        self
    }

    /// Whether static assets come from the dev server instead of disk.
    pub fn dev(&self) -> bool {
        !self.dev_server_url.is_empty()
    }

    /// Where a path is answered from.
    pub fn route(&self, pathname: &str) -> Route {
        route(pathname, self.dev())
    }

    /// The policy, rebuilt on every call so it names the server as it is now.
    pub fn csp(&self) -> String {
        build_csp(&CspOptions {
            dev: self.dev(),
            dev_server_url: self.dev_server_url.clone(),
            server_url: (self.server_url)(),
        })
    }

    /// The URL to forward a request to, or why there is none.
    pub fn proxy_target(&self, pathname: &str, search: &str) -> Result<String, ProxyError> {
        proxy_url(&(self.server_url)(), pathname, search)
    }

    /// The URL to fetch from the dev server, or the message for the 502.
    pub fn dev_target(&self, pathname: &str, search: &str) -> Result<String, String> {
        join_target(&self.dev_server_url, pathname, search, &|_| true)
            .map_err(|_| "Invalid URL".to_string())
    }

    /// How long a forwarded request may take to produce response headers.
    pub fn timeout_ms(&self, has_body: bool) -> u64 {
        self.timeouts.for_request(has_body)
    }
}

#[cfg(test)]
mod tests;
