// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Text files below the byte limit and host-resolved images.
use crate::{Action, Block, Document, Kind, Line, View, code, markdown::Style};
use gpui::{prelude::*, *};
use ui::scale::px;

pub const LIMIT: usize = 64 * 1024;
#[derive(Debug, Clone, PartialEq)]
pub enum FileKind {
    Text,
    Markdown,
    Csv,
    Json,
    Code(String),
}
#[derive(Debug)]
pub enum Preview {
    TooLarge,
    Image(String),
    File {
        rendered: Option<Document>,
        source: Document,
        label: &'static str,
    },
}
impl Preview {
    pub fn parse(kind: FileKind, bytes: &[u8]) -> Self {
        if kind != FileKind::Markdown && bytes.len() >= LIMIT {
            return Self::TooLarge;
        }
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim_start_matches('\u{feff}');
        let mut raw = Line::default();
        raw.push(
            text,
            &Style {
                mono: true,
                ..Style::default()
            },
        );
        let source = Document::single(Block {
            line: raw,
            ..Default::default()
        });
        let (rendered, label) = match kind {
            FileKind::Text => (None, ""),
            FileKind::Markdown => (
                Some(Document::default().parse_with_breaks(text, false)),
                "Markdown",
            ),
            FileKind::Csv => (
                Some(Document::single(Block {
                    kind: Kind::Table(csv(text)),
                    ..Default::default()
                })),
                "CSV",
            ),
            other => {
                let lang = if let FileKind::Code(s) = other {
                    s
                } else {
                    "json".into()
                };
                let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
                let body = normalized.strip_suffix('\n').unwrap_or(&normalized);
                (
                    Some(Document::single(Block {
                        line: code::highlight(&lang, body),
                        formatted: code::pretty(&lang, body),
                        kind: Kind::Code(lang),
                        ..Default::default()
                    })),
                    "Raw",
                )
            }
        };
        Self::File {
            rendered,
            source,
            label,
        }
    }
    pub fn view(&self, raw: bool, v: &View) -> Div {
        let p = v.palette;
        let root = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(p.stage))
            .text_color(rgb(p.ink));
        match self {
            Self::TooLarge => root.child("File too large to preview"),
            Self::Image(key) => match (v.image)(key) {
                Some(src) => root.child(img(src).object_fit(ObjectFit::Contain).size_full()),
                None => root.child("Could not load this file."),
            },
            Self::File {
                rendered,
                source,
                label,
            } => {
                let mut d = root;
                if rendered.is_some() {
                    let mut bar = div()
                        .id("display-as")
                        .role(Role::Group)
                        .aria_label("Show the file as")
                        .flex()
                        .justify_center()
                        .py(px(8.))
                        .border_b_1()
                        .border_color(rgb(p.line));
                    for (i, name) in ["Preview", *label].into_iter().enumerate() {
                        let send = v.send.clone();
                        bar = bar.child(
                            v.button(("source", i), name, move |w, cx| {
                                send(Action::Source(i == 1), w, cx)
                            })
                            .when(raw == (i == 1), |b| b.bg(rgb(p.hover))),
                        )
                    }
                    d = d.child(bar)
                }
                let doc = if raw {
                    source
                } else {
                    rendered.as_ref().unwrap_or(source)
                };
                d.child(
                    div()
                        .id(("page", usize::from(raw)))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .px(px(20.))
                        .py(px(32.))
                        .child(doc.view(v)),
                )
            }
        }
    }
}
// Delimiters in quoted headers do not participate in dialect detection.
// Keep rows ragged: padding a single wide row across every line is quadratic.
fn csv(text: &str) -> Vec<Vec<Line>> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut score = 0;
    let mut quoted = false;
    for ch in normalized.chars() {
        match ch {
            '"' => quoted = !quoted,
            ';' if !quoted => score += 1,
            ',' if !quoted => score -= 1,
            '\n' if !quoted => break,
            _ => {}
        }
    }
    let sep = if score > 0 { ';' } else { ',' };
    quoted = false;
    let mut rows = Vec::new();
    let mut row = vec![];
    let mut cell = String::new();
    let mut chars = normalized.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch != '"' {
                cell.push(ch)
            } else if chars.peek() == Some(&'"') {
                cell.push('"');
                chars.next();
            } else {
                quoted = false
            }
        } else if ch == '"' && cell.is_empty() {
            quoted = true
        } else if ch == sep {
            row.push(Line::plain(&cell));
            cell.clear()
        } else if ch == '\n' {
            if !cell.is_empty() || !row.is_empty() {
                row.push(Line::plain(&cell));
                rows.push(std::mem::take(&mut row));
                cell.clear()
            }
        } else {
            cell.push(ch)
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(Line::plain(&cell));
        rows.push(row)
    }
    rows
}
#[::core::prelude::v1::test]
fn sparse_csv() {
    let rows = csv("\"a,b,c\";b\r\n\"he\"\"llo\nworld\";\n\nsingle\nx;y;z");
    assert_eq!(rows.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2, 1, 3]);
    assert_eq!(rows[1][0].text, "he\"llo\nworld");
    assert_eq!(csv("a,b,")[0].len(), 3);
    assert!(csv("").is_empty())
}
#[::core::prelude::v1::test]
fn file_breaks_and_limit() {
    assert!(matches!(
        Preview::parse(FileKind::Text, &vec![0; LIMIT]),
        Preview::TooLarge
    ));
    assert!(
        matches!(Preview::parse(FileKind::Markdown,b"one\ntwo"),Preview::File{rendered:Some(d),source,..}if d.blocks[0].1.line.text=="one two"&&source.blocks[0].1.line.text=="one\ntwo")
    );
    assert!(matches!(
        Preview::parse(FileKind::Json, b"{}"),
        Preview::File {
            rendered: Some(_),
            ..
        }
    ))
}
