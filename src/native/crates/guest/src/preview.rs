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

#[derive(Clone)]
pub struct Attachment {
    pub name: String,
    mime: &'static str,
    body: Arc<[u8]>,
}
impl Attachment {
    /// Only bytes already fetched by the caller. Never take a path or authenticated URL.
    pub fn new(name: String, mime: &str, body: Vec<u8>) -> Self {
        let mime = match mime.split(';').next().unwrap_or("").trim() {
            "text/html" => "text/html; charset=utf-8",
            "application/pdf" if body.starts_with(b"%PDF-") => "application/pdf",
            "image/png" => "image/png",
            "image/jpeg" => "image/jpeg",
            "image/gif" => "image/gif",
            _ => "text/plain; charset=utf-8",
        };
        Self {
            name,
            mime,
            body: body.into(),
        }
    }
    fn linux_pdf(&self) -> bool {
        cfg!(target_os = "linux") && self.mime == "application/pdf"
    }
    fn respond(&self, request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
        let ok = request.method() == "GET" && request.uri().to_string() == SOURCE;
        Response::builder()
            .status(if ok { 200 } else { 403 })
            .header("Content-Type", self.mime)
            .header(
                "Content-Security-Policy",
                if self.linux_pdf() { PDF_CSP } else { CSP },
            )
            .header("X-Content-Type-Options", "nosniff")
            .header("Cache-Control", "no-store")
            .header("Referrer-Policy", "no-referrer")
            .body(Cow::Owned(if ok { self.body.to_vec() } else { Vec::new() }))
            .unwrap()
    }
    pub fn configure<'a>(&self, builder: WebViewBuilder<'a>) -> WebViewBuilder<'a> {
        let file = self.clone();
        // The built-in Linux PDF viewer needs its own scripts to paint pages.
        let builder = if self.linux_pdf() {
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
