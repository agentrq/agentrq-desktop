// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Choose a renderer after the account worker has fetched the bytes. The
//! attachment guest receives one inert document, never a path or signed URL.
use base64::{Engine, engine::general_purpose::STANDARD};
use content::preview::Preview;
use std::io::Read;

pub enum Display {
    Native(String, Preview),
    Panel(guest::Attachment),
}
pub fn local(path: &std::path::Path) -> std::io::Result<Display> {
    let mut bytes = vec![];
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    file.take((32 << 20) + 1).read_to_end(&mut bytes)?;
    if bytes.len() > 32 << 20 {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    Ok(open(
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        "",
        bytes,
    ))
}
fn media(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "audio/mpeg" | "mp3" => "audio/mpeg",
        "audio/wav" | "audio/x-wav" | "wav" => "audio/wav",
        "audio/ogg" | "ogg" | "oga" | "opus" => "audio/ogg",
        "audio/mp4" | "m4a" => "audio/mp4",
        "audio/webm" => "audio/webm",
        "audio/flac" | "flac" => "audio/flac",
        "video/mp4" | "mp4" | "m4v" => "video/mp4",
        "video/quicktime" | "mov" => "video/quicktime",
        "video/webm" | "webm" => "video/webm",
        "video/ogg" | "ogv" => "video/ogg",
        _ => return None,
    })
}
pub fn open(name: String, mime: &str, bytes: Vec<u8>) -> Display {
    let ext = name
        .rsplit_once('.')
        .map_or("", |(_, s)| s)
        .to_ascii_lowercase();
    let mime = mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let kind = if mime.is_empty() || mime == "application/octet-stream" {
        ext.as_str()
    } else {
        &mime
    };
    let (format, data) = match kind {
        "htm" | "html" | "text/html" => ("text/html", bytes),
        "pdf" | "application/pdf" => ("application/pdf", bytes),
        "gif" | "image/gif" => ("image/gif", bytes),
        "png" | "image/png" => ("image/png", bytes),
        "jpg" | "jpeg" | "image/jpeg" => ("image/jpeg", bytes),
        "mmd" | "mermaid" | "dot" | "d2" | "plantuml" | "tex" => {
            return diagram(kind, &String::from_utf8_lossy(&bytes));
        }
        _ => match media(kind) {
            Some(format) => {
                return Display::Panel(guest::Attachment::media(
                    name,
                    format,
                    STANDARD.encode(bytes),
                ));
            }
            None => return Display::Native(name.clone(), crate::worker::preview(&name, &bytes)),
        },
    };
    Display::Panel(guest::Attachment::new(name, format, data))
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
// Simple edge chains have a visual preview. Preserve the complete source for
// labels, formulas and diagram syntax that this small renderer cannot lay out.
fn diagram_document(source: &str) -> String {
    let mut html = String::from(
        r#"<!doctype html><meta charset="utf-8"><style>:root{color-scheme:light dark}body{padding:1rem;font:14px system-ui}section{display:flex;gap:12px;flex-wrap:wrap;align-items:center;margin-bottom:12px}span{padding:10px 14px;border:1px solid #8b9db7;border-radius:8px}pre{white-space:pre-wrap;overflow-wrap:anywhere}</style>"#,
    );
    for line in source.split(['\n', ';']).take(200) {
        let line = line
            .trim()
            .trim_end_matches('}')
            .rsplit('{')
            .next()
            .unwrap_or("");
        let nodes = line
            .split("->")
            .map(|n| n.trim().trim_end_matches('-').trim())
            .collect::<Vec<_>>();
        if nodes.len() < 2 || nodes.iter().any(|n| n.is_empty()) {
            continue;
        }
        html.push_str("<section>");
        for (i, node) in nodes.iter().enumerate() {
            if i > 0 {
                html.push('→')
            }
            html.push_str("<span>");
            html.push_str(&escape(node));
            html.push_str("</span>");
        }
        html.push_str("</section>");
    }
    html.push_str("<pre>");
    html.push_str(&escape(source));
    html.push_str("</pre>");
    html
}
pub fn diagram(language: &str, source: &str) -> Display {
    if source.len() > content::preview::LIMIT {
        return Display::Native(language.into(), Preview::TooLarge);
    }
    Display::Panel(guest::Attachment::new(
        language.into(),
        "text/html",
        diagram_document(source).into_bytes(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_is_local_and_inert() {
        assert!(media("video/mp4\" onplay=\"").is_none());
        assert!(matches!(
            open("clip".into(), "audio/ogg; codecs=opus", vec![]),
            Display::Panel(_)
        ));
        assert!(matches!(
            open("README.md".into(), "", vec![]),
            Display::Native(..)
        ));
        for suffix in ["PNG", "gif", "jpg", "html", "pdf", "mmd", "webm"] {
            assert!(matches!(
                open(format!("test.{suffix}"), "", vec![]),
                Display::Panel(_)
            ));
        }
    }
    #[test]
    fn diagram_escapes_nodes_and_source() {
        let html = diagram_document("flowchart LR\nStart --> <script> --> A&B");
        assert!(
            html.contains("<span>Start</span>→<span>&lt;script&gt;</span>→<span>A&amp;B</span>")
        );
        assert!(!html.contains("<script>"));
        assert!(matches!(
            diagram("tex", &"x".repeat(65537)),
            Display::Native(_, Preview::TooLarge)
        ));
    }
}
