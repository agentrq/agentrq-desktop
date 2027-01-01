// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A single in-memory response. No path resolution, local server or credentials.
use std::{borrow::Cow, sync::Arc};
use wry::{
    WebViewBuilder,
    http::{Request, Response},
};

const SOURCE: &str = "preview://localhost/document";
pub const URL: &str = if cfg!(target_os = "windows") {
    "http://preview.localhost/document"
} else {
    SOURCE
};
pub fn allowed(url: &str) -> bool {
    url == URL
}
// WebKitGTK applies the document policy to its internal viewer as well.
// Keep its modules, worker and styles local and allow only the preview bytes.
const PDF_CSP: &str = concat!(
    "default-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; ",
    "script-src webkit-pdfjs-viewer: 'wasm-unsafe-eval'; worker-src webkit-pdfjs-viewer: blob:; ",
    "style-src webkit-pdfjs-viewer: 'unsafe-inline'; img-src webkit-pdfjs-viewer: blob: data:; ",
    "font-src webkit-pdfjs-viewer: data:; connect-src webkit-pdfjs-viewer: preview: blob: data:"
);
const CSP: &str = "sandbox; default-src 'none'; base-uri 'none'; form-action 'none'; img-src data:; style-src 'unsafe-inline'; frame-ancestors 'none'";

// The media controls use the engine’s own scripts. Only a fixed, locally
// generated document may use them. Page scripts and network loads stay denied.
const MEDIA_CSP: &str = "sandbox allow-scripts; default-src 'none'; base-uri 'none'; form-action 'none'; media-src data:; style-src 'unsafe-inline'; frame-ancestors 'none'";

/// An isolated preview and, optionally, distinct original download bytes.
#[derive(Clone)]
pub struct Attachment {
    /// Optional public link for the footer actions.
    pub public_link: Option<String>,
    /// File name shown in the footer and offered for saving.
    pub name: String,
    /// Type shown in the footer, independent of the inert response type.
    pub display_type: String,
    mime: &'static str,
    body: Arc<[u8]>,
    original: Option<Arc<[u8]>>,
    media: bool,
}
impl Attachment {
    /// Generated preview markup must never replace the file offered for saving.
    pub fn with_original(mut self, bytes: Vec<u8>) -> Self {
        self.original = Some(bytes.into());
        self
    }
    /// Share the original bytes, falling back to the unmodified preview.
    pub fn download(&self) -> Arc<[u8]> {
        self.original.as_ref().unwrap_or(&self.body).clone()
    }

    /// Only bytes already fetched by the caller. Never take a path or authenticated URL.
    pub fn new(name: String, mime: &str, body: Vec<u8>) -> Self {
        let mime = match mime.split(';').next().unwrap_or("").trim() {
            "text/html" => "text/html; charset=utf-8",
            "application/pdf" if body.starts_with(b"%PDF-") => "application/pdf",
            "image/png" => "image/png",
            "image/jpeg" => "image/jpeg",
            "image/gif" => "image/gif",
            "image/webp" => "image/webp",
            _ => "text/plain; charset=utf-8",
        };
        Self {
            name,
            display_type: mime.split(';').next().unwrap_or_default().into(),
            mime,
            body: body.into(),
            public_link: None,
            original: None,
            media: false,
        }
    }
    /// Build a local player from a media type and base64 payload.
    pub fn media(name: String, mime: &str, encoded: String) -> Self {
        let tag = if mime.starts_with("audio/") {
            "audio"
        } else {
            "video"
        };
        if !(mime.starts_with("audio/") || mime.starts_with("video/"))
            || !mime.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'/')
            || !encoded
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'='))
        {
            return Self::new(name, "text/plain", b"Invalid media".to_vec());
        }
        let controls = if tag == "audio" {
            "audio{width:min(400px,70vw)}div{display:grid;justify-items:center;gap:24px}span{background:#101828;border-radius:50%;width:80px;height:80px;display:grid;place-items:center}span:before{content:'';border:12px solid transparent;border-left:20px solid white;transform:translateX(8px)}"
        } else {
            "div,video{width:100%;max-height:100vh}"
        };
        let badge = if tag == "audio" { "<span></span>" } else { "" };
        let html = format!(
            r#"<!doctype html><meta name="viewport" content="width=device-width"><style>body{{margin:0;background:black;display:grid;place-items:center;height:100vh}}{controls}</style><div>{badge}<{tag} controls playsinline preload="metadata" src="data:{mime};base64,{encoded}">Unsupported media format.</{tag}></div>"#
        );
        let mut file = Self::new(name, "text/html", html.into_bytes());
        file.display_type = mime.into();
        file.media = true;
        file
    }
    fn linux_pdf(&self) -> bool {
        cfg!(target_os = "linux") && self.mime == "application/pdf"
    }
    fn respond(&self, request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
        // URI equality folds case in the authority. Require the exact
        // serialized spelling of our one preview address.
        let ok = request.method() == "GET" && request.uri().to_string() == SOURCE;
        Response::builder()
            .status(if ok { 200 } else { 403 })
            .header("Content-Type", self.mime)
            .header(
                "Content-Security-Policy",
                if self.media {
                    MEDIA_CSP
                } else if self.linux_pdf() {
                    PDF_CSP
                } else {
                    CSP
                },
            )
            .header("X-Content-Type-Options", "nosniff")
            .header("Cache-Control", "no-store")
            .header("Referrer-Policy", "no-referrer")
            .body(Cow::Owned(if ok { self.body.to_vec() } else { Vec::new() }))
            .expect("fixed response status and allowlisted MIME and policy headers")
    }
    pub(crate) fn black_canvas(&self) -> bool {
        self.media || self.display_type.starts_with("image/")
    }

    /// Register this file as the only document in a private viewer.
    pub fn configure<'a>(&self, builder: WebViewBuilder<'a>) -> WebViewBuilder<'a> {
        let file = self.clone();
        // Match the generated media document before the first decoded frame.
        let builder = if self.black_canvas() {
            builder.with_background_color((0, 0, 0, 255))
        } else {
            builder
        };
        // The built-in Linux PDF viewer needs its own scripts to paint pages.
        let builder = if self.linux_pdf() || self.media {
            builder
        } else {
            builder.with_javascript_disabled()
        };
        builder
            .with_incognito(true)
            .with_permission_handler(|_| wry::PermissionResponse::Deny)
            .with_custom_protocol("preview".into(), move |_, req| file.respond(req))
    }
}
#[test]
fn only_one_sandboxed_response() {
    let file = Attachment::new(
        "../token".into(),
        "text/html",
        b"<script>fetch('/token')</script>".to_vec(),
    );
    for (verb, url) in [
        ("GET", "file://localhost/etc/passwd"),
        ("GET", "preview://localhost/token"),
        ("GET", "preview://LOCALHOST/document"),
        ("GET", "ipc://localhost/run"),
        ("POST", SOURCE),
        ("GET", "preview://localhost/document?token"),
    ] {
        let req = Request::builder()
            .method(verb)
            .uri(url)
            .body(vec![])
            .unwrap();
        let res = file.respond(req);
        assert_eq!(res.status(), 403);
        assert!(res.body().is_empty());
    }
    let res = file.respond(Request::get(SOURCE).body(vec![]).unwrap());
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["content-security-policy"], CSP);
    assert_eq!(res.headers()["cache-control"], "no-store");
    assert!(!allowed("https://example.org"));
    assert_eq!(
        Attachment::new(String::new(), "application/pdf", vec![]).mime,
        "text/plain; charset=utf-8"
    );
}

#[test]
fn pdf_policy_is_local_and_requires_pdf_bytes() {
    let file = Attachment::new("file.pdf".into(), "application/pdf", b"%PDF-1.7".to_vec());
    let res = file.respond(Request::get(SOURCE).body(vec![]).unwrap());
    assert_eq!(res.headers()["content-type"], "application/pdf");
    let policy = res.headers()["content-security-policy"].to_str().unwrap();
    assert!(!policy.contains("http"));
    assert!(policy.contains("default-src 'none'"));
    assert_eq!(
        policy.contains("webkit-pdfjs-viewer:"),
        cfg!(target_os = "linux")
    );
    let spoof = Attachment::new(
        "fake.pdf".into(),
        "application/pdf",
        b"<script>1</script>".to_vec(),
    );
    assert!(!spoof.linux_pdf());
}

#[test]
fn player_accepts_only_embedded_bytes() {
    let file = Attachment::media("demo".into(), "video/mp4", "PHNjcmlwdD4=".into());
    let html = std::str::from_utf8(&file.body).unwrap();
    assert!(
        html.contains("<video controls") && html.contains("data:video/mp4;base64,PHNjcmlwdD4=")
    );
    assert!(!html.contains("<script>") && !html.contains("autoplay"));
    assert!(!Attachment::media("demo".into(), "audio/wav", "<script>".into()).media);
    assert!(!Attachment::media("demo".into(), "audio/wav;url", "".into()).media);
    assert!(!Attachment::new("demo".into(), "text/html", file.body.to_vec()).media);
}
