// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Choose a renderer after the account worker has fetched the bytes. The
//! attachment guest receives one inert document, never a path or signed URL.
use base64::{Engine, engine::general_purpose::STANDARD};
use content::preview::Preview;
use std::io::{Read, Write};

/// Write over a path the save dialog already confirmed. An older file stays
/// whole when this fails.
pub fn save(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut part = path.as_os_str().to_owned();
    part.push(format!(".{}.part", std::process::id()));
    let part = std::path::PathBuf::from(part);
    std::fs::File::create(&part)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| std::fs::rename(&part, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })
}
/// The name to offer for a file the server named: never a path.
pub fn save_name(name: &str) -> String {
    let name: String = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control() && !r#":*?"<>|"#.contains(*c))
        .collect();
    match name.trim_matches([' ', '.']) {
        "" => "attachment".into(),
        _ => name,
    }
}
pub struct Document {
    pub public_link: Option<String>,
    pub name: String,
    pub preview: Preview,
    pub raw: bool,
    pub data: std::sync::Arc<[u8]>,
    pub downloading: bool,
}
pub enum Display {
    Unavailable,
    Native(Document),
    Panel(guest::Attachment),
}
impl Display {
    /// Keep a public link supplied by the server separate from the private
    /// route used to fetch bytes. It is only copied from a native button.
    pub fn with_link(mut self, link: Option<String>) -> Self {
        let link = link.filter(|s| !s.is_empty());
        match &mut self {
            Self::Native(doc) => doc.public_link = link,
            Self::Panel(file) => file.public_link = link,
            Self::Unavailable => {}
        }
        self
    }
}
#[test]
fn copy_link_uses_only_the_supplied_public_url() {
    let link = Some("https://example.invalid/shared".to_owned());
    let Display::Native(doc) =
        open("notes.txt".into(), "", b"one".to_vec()).with_link(link.clone())
    else {
        panic!()
    };
    assert_eq!(doc.public_link, link);
    let Display::Panel(file) =
        open("notes.html".into(), "", b"one".to_vec()).with_link(Some(String::new()))
    else {
        panic!()
    };
    assert!(file.public_link.is_none());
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
            return diagram_file(name, bytes);
        }
        _ => match media(kind) {
            Some(format) => {
                return Display::Panel(
                    guest::Attachment::media(name, format, STANDARD.encode(&bytes))
                        .with_original(bytes),
                );
            }
            None => {
                return Display::Native(Document {
                    public_link: None,
                    preview: crate::worker::preview(&name, &bytes),
                    name,
                    raw: false,
                    data: bytes.into(),
                    downloading: false,
                });
            }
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
    diagram_file(language.into(), source.as_bytes().to_vec())
}
fn diagram_file(name: String, bytes: Vec<u8>) -> Display {
    if bytes.len() > content::preview::LIMIT {
        return Display::Native(Document {
            public_link: None,
            name,
            preview: Preview::TooLarge,
            raw: false,
            data: bytes.into(),
            downloading: false,
        });
    }
    Display::Panel(
        guest::Attachment::new(
            name,
            "text/html",
            diagram_document(&String::from_utf8_lossy(&bytes)).into_bytes(),
        )
        .with_original(bytes),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn downloads_preserve_names_and_bytes_even_with_generated_documents() {
        for name in [
            "test.mmd",
            "sound.mp3",
            "clip.mp4",
            "test.html",
            "lines.txt",
            "image.png",
        ] {
            let original = vec![1, 0, 255, 128];
            let (filename, data) = match open(name.into(), "", original.clone()) {
                Display::Panel(file) => (file.name.clone(), file.download()),
                Display::Native(doc) => (doc.name, doc.data),
                Display::Unavailable => panic!(),
            };
            assert_eq!(name, filename);
            assert_eq!(original.as_slice(), &*data);
        }
    }
    #[test]
    fn saving_replaces_the_confirmed_file() {
        let dir = std::env::temp_dir().join(format!("agentrq-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("export.gz");
        save(&file, b"old").unwrap();
        save(&file, b"new").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"new");
        // A folder cannot be replaced, and nothing is left behind.
        assert!(save(&dir, b"x").is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn a_suggested_name_is_never_a_path() {
        assert_eq!(save_name("report.pdf"), "report.pdf");
        assert_eq!(save_name("../../.ssh/config"), "config");
        assert_eq!(save_name("a\\b:\u{7}c.txt"), "bc.txt");
        for bad in ["", "..", "dir/", " . "] {
            assert_eq!(save_name(bad), "attachment");
        }
    }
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
            Display::Native(Document {
                preview: Preview::TooLarge,
                ..
            })
        ));
    }
}
