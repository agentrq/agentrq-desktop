// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Forwarded headers and response isolation.

/// Request headers that must not be forwarded to the server: the first three
/// carry the `app://` origin, and the length describes a body the shell
/// re-frames.
const STRIPPED_REQUEST_HEADERS: [&str; 4] = ["origin", "referer", "host", "content-length"];

/// Hop-by-hop headers (RFC 9110 7.6.1), which describe one connection and
/// never cross a proxy, in either direction: the shell's client frames its own
/// request, and the renderer gets a body already de-chunked. Any `proxy-*`
/// header, and any header a `connection` header names, is one too.
const HOP_BY_HOP_HEADERS: [&str; 6] = [
    "connection",
    "keep-alive",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

/// Response headers that must not be forwarded to the renderer.
const STRIPPED_RESPONSE_HEADERS: [&str; 8] = [
    // The cookie jar in the main process already stored these against the real
    // server host; replaying them at the app origin would fork the session.
    "set-cookie",
    // The body has already been decoded, so these would describe bytes the
    // renderer never receives.
    "content-encoding",
    "content-length",
    // Meaningless once the renderer sees the response as same-origin.
    "access-control-allow-origin",
    "access-control-allow-credentials",
    "access-control-allow-headers",
    "access-control-allow-methods",
    "access-control-expose-headers",
];

/// A header list, in order, names lowercased.
pub type HeaderList = Vec<(String, String)>;

fn filter_headers<'a>(
    headers: impl IntoIterator<Item = (&'a str, &'a str)>,
    stripped: &[&str],
) -> HeaderList {
    let headers: HeaderList = headers
        .into_iter()
        .map(|(name, value)| (name.to_ascii_lowercase(), value.to_string()))
        .collect();
    let named_by_connection: Vec<String> = headers
        .iter()
        .filter(|(name, _)| name == "connection")
        .flat_map(|(_, value)| value.split(','))
        .map(|token| token.trim().to_ascii_lowercase())
        .collect();
    headers
        .into_iter()
        .filter(|(name, _)| {
            !stripped.contains(&name.as_str())
                && !HOP_BY_HOP_HEADERS.contains(&name.as_str())
                && !name.starts_with("proxy-")
                && !named_by_connection.contains(name)
        })
        .collect()
}

/// The headers to send to the server: everything but the app origin's.
pub fn filter_request_headers<'a>(
    headers: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> HeaderList {
    filter_headers(headers, &STRIPPED_REQUEST_HEADERS)
}

/// The headers to hand the renderer: everything but what no longer applies.
pub fn filter_response_headers<'a>(
    headers: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> HeaderList {
    filter_headers(headers, &STRIPPED_RESPONSE_HEADERS)
}

/// What every response from the server is served with, forwarded or replayed
/// from the attachment store. An attachment keeps the uploader's type and
/// `inline`, on the renderer's own origin: framed (the PDF preview frames any
/// type containing `pdf`), an HTML one would run same-origin and reach the
/// bridge. `sandbox` gives such a document an opaque origin and no scripts, and
/// `nosniff` stops a type being guessed from the bytes. They replace any the
/// server sent.
///
/// A real PDF keeps only `nosniff`: a sandboxed document cannot load a plugin,
/// so Chromium (WebView2) would refuse to show it in the preview. With
/// `nosniff` and exactly `application/pdf` it can only ever render as a PDF;
/// `text/html;pdf` is HTML, and is sandboxed.
pub const PROXIED_RESPONSE_GUARDS: [(&str, &str); 2] = [
    ("x-content-type-options", "nosniff"),
    ("content-security-policy", "sandbox; default-src 'none'"),
];

/// Is this content type exactly a PDF, parameters aside?
fn is_pdf(headers: &HeaderList) -> bool {
    headers.iter().any(|(name, value)| {
        name == "content-type"
            && value
                .split(';')
                .next()
                .is_some_and(|essence| essence.trim().eq_ignore_ascii_case("application/pdf"))
    })
}

pub(super) fn guarded(mut headers: HeaderList) -> HeaderList {
    headers.retain(|(name, _)| {
        PROXIED_RESPONSE_GUARDS
            .iter()
            .all(|(guard, _)| guard != name)
    });
    let guards = if is_pdf(&headers) {
        &PROXIED_RESPONSE_GUARDS[..1]
    } else {
        &PROXIED_RESPONSE_GUARDS[..]
    };
    for (name, value) in guards {
        headers.push((name.to_string(), value.to_string()));
    }
    headers
}

/// The headers a response forwarded from the server is served with: filtered,
/// then guarded.
pub fn proxied_response_headers<'a>(
    headers: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> HeaderList {
    guarded(filter_response_headers(headers))
}

/// The response headers for a page from the dev server: the same filtering, and
/// the app's policy on HTML only.
pub fn dev_response_headers<'a>(
    upstream: impl IntoIterator<Item = (&'a str, &'a str)>,
    csp: &dyn Fn() -> String,
) -> HeaderList {
    let mut headers = filter_response_headers(upstream);
    let is_html = headers
        .iter()
        .any(|(name, value)| name == "content-type" && value.contains("text/html"));
    if is_html {
        headers.retain(|(name, _)| name != "content-security-policy");
        headers.push(("content-security-policy".to_string(), csp()));
    }
    headers
}
