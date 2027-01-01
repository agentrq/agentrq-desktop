// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Bundled assets, file names and MIME types.

use super::{traverses_with, HeaderList};
use crate::uri::decode_uri_component;

/// What to serve for a non-proxied path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaticPlan {
    Index,
    File { path: String },
    NotFound,
}

/// Decide what to serve for a non-proxied path, mirroring the SPA fallback in
/// the backend: a real file wins; otherwise a path that looks like an asset
/// (an extension that is not `.html`) is a 404, and anything else falls back to
/// `index.html` so the router can handle the route.
pub fn plan_static(pathname: &str, exists: bool) -> StaticPlan {
    if pathname == "/" || pathname.is_empty() {
        return StaticPlan::Index;
    }
    if exists {
        return StaticPlan::File {
            path: pathname.to_string(),
        };
    }
    if let Some(dot) = pathname.rfind('.') {
        // A dot before the last slash belongs to a directory segment.
        let after_slash = pathname.rfind('/').is_none_or(|slash| dot > slash);
        if after_slash && &pathname[dot..] != ".html" {
            return StaticPlan::NotFound;
        }
    }
    StaticPlan::Index
}

/// Reject paths that must never reach the filesystem.
///
/// Takes the path *after* its one decoding (see [`decode_asset_path`]), so a `%`
/// in it is a literal one. Checked on the decoded path, because decoding is
/// what can reintroduce a dangerous character: `%00` becomes a NUL, `%2e%2e`
/// becomes `..`.
///
/// Beyond [`traverses`], every segment must be a plain name, because the path
/// ends up joined onto a directory on a platform whose rules this code does not
/// choose: no `\` (a separator on Windows, at any decoding level), no `:` (a
/// drive letter, `\\?\`, an alternate stream), and no empty segment (`//` is
/// a UNC prefix, and a leading one is absolute). Only a trailing `/` may be empty.
/// Windows also trims a trailing `.` or space from a name and opens a reserved
/// device name (`con`, `aux.js`) as the device, so neither is a file name.
pub fn is_safe_asset_path(pathname: &str) -> bool {
    if traverses_with(pathname, false) || pathname.contains(['\\', ':']) {
        return false;
    }
    if pathname.split('/').any(is_windows_unsafe_name) {
        return false;
    }
    let mut segments = pathname.split('/');
    // The leading `/` leaves one empty segment first.
    segments.next();
    let rest: Vec<&str> = segments.collect();
    match rest.split_last() {
        Some((_, inner)) => inner.iter().all(|segment| !segment.is_empty()),
        None => true,
    }
}

fn is_windows_unsafe_name(segment: &str) -> bool {
    if segment.ends_with(['.', ' ']) {
        return true;
    }
    let stem = segment.split('.').next().unwrap_or("");
    let stem = stem.trim_end_matches(' ');
    let device = ["CON", "PRN", "AUX", "NUL"]
        .iter()
        .any(|name| stem.eq_ignore_ascii_case(name))
        // Bytes, not a `str` slice: byte 3 can fall inside a character (`abé`).
        || ["COM", "LPT"].iter().any(|prefix| {
            let stem = stem.as_bytes();
            stem.len() == 4
                && stem[..3].eq_ignore_ascii_case(prefix.as_bytes())
                && matches!(stem[3], b'1'..=b'9')
        });
    device
}

/// A path is percent-encoded but the filesystem needs real characters; without
/// decoding, an asset whose name has a space would be looked up as `%20`.
///
/// `None` when an escape sequence is malformed.
pub fn decode_asset_path(pathname: &str) -> Option<String> {
    decode_uri_component(pathname)
}

/// A file to serve from the bundled renderer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticServe {
    /// The path to read, `/`-rooted inside the renderer directory.
    pub file_path: String,
    /// True for the SPA entry, which carries the policy and is never cached.
    pub index: bool,
}

impl StaticServe {
    /// The path without its leading `/`, to join onto the renderer directory:
    /// `Path::join` with an absolute path *replaces* the base. The shell must
    /// still canonicalise the result and check it starts with the root before it
    /// reads anything.
    pub fn relative_path(&self) -> &str {
        self.file_path.trim_start_matches('/')
    }

    /// The response headers. `csp` is called only for the SPA entry, so the
    /// policy is built per request and never for an ordinary asset.
    pub fn headers(&self, csp: &dyn Fn() -> String) -> HeaderList {
        let mut headers = vec![(
            "content-type".to_string(),
            mime_type_for(&self.file_path).to_string(),
        )];
        if self.index {
            headers.push(("content-security-policy".to_string(), csp()));
            // The SPA entry: a stale copy would pin the app to an old asset
            // graph after an update.
            headers.push(("cache-control".to_string(), "no-store".to_string()));
        }
        headers
    }
}

/// The answer for a request served from the bundled renderer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaticOutcome {
    /// 403: the path is malformed or must not reach the disk.
    Forbidden,
    /// 404: an asset that does not exist.
    NotFound,
    Serve(StaticServe),
}

/// Decide the answer for a path (still percent-encoded) served from disk.
///
/// `exists` is asked once, with the decoded path, and only for a safe one. It
/// is passed in rather than probed here so the rule stays free of the disk.
pub fn plan_static_request(raw_pathname: &str, exists: &dyn Fn(&str) -> bool) -> StaticOutcome {
    let Some(pathname) = decode_asset_path(raw_pathname) else {
        return StaticOutcome::Forbidden;
    };
    if !is_safe_asset_path(&pathname) {
        return StaticOutcome::Forbidden;
    }
    match plan_static(&pathname, exists(&pathname)) {
        StaticPlan::NotFound => StaticOutcome::NotFound,
        StaticPlan::Index => StaticOutcome::Serve(StaticServe {
            file_path: "/index.html".to_string(),
            index: true,
        }),
        StaticPlan::File { path } => StaticOutcome::Serve(StaticServe {
            file_path: path,
            index: false,
        }),
    }
}

impl StaticOutcome {
    /// The file to serve, when there is one.
    pub fn serve(self) -> Option<StaticServe> {
        match self {
            Self::Serve(serve) => Some(serve),
            Self::Forbidden | Self::NotFound => None,
        }
    }
}

/// The `content-type` for a path, from its extension.
pub fn mime_type_for(pathname: &str) -> &'static str {
    let Some(dot) = pathname.rfind('.') else {
        return "application/octet-stream";
    };
    if pathname.rfind('/').is_some_and(|slash| dot < slash) {
        return "application/octet-stream";
    }
    match pathname[dot..].to_lowercase().as_str() {
        ".html" => "text/html; charset=utf-8",
        ".js" | ".mjs" => "text/javascript; charset=utf-8",
        ".css" => "text/css; charset=utf-8",
        ".json" | ".map" => "application/json; charset=utf-8",
        ".svg" => "image/svg+xml",
        ".png" => "image/png",
        ".jpg" | ".jpeg" => "image/jpeg",
        ".gif" => "image/gif",
        ".webp" => "image/webp",
        ".ico" => "image/x-icon",
        ".woff" => "font/woff",
        ".woff2" => "font/woff2",
        ".ttf" => "font/ttf",
        ".wasm" => "application/wasm",
        ".txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
