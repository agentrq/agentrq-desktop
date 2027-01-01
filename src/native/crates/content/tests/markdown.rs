// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The companion Node test checks these expectations against renderMarkdown at the pin.
use content::{Document, Kind, Line};
use serde_json::{Value, json};

fn spans(line: &Line) -> Vec<[String; 2]> {
    let mut runs: Vec<[String; 2]> = vec![];
    for (range, s) in &line.runs {
        let mut marks = vec![];
        for (enabled, mark) in [
            (s.bold, "strong"),
            (s.italic, "em"),
            (s.strike, "del"),
            (s.inline, "code"),
        ] {
            if enabled {
                marks.push(mark)
            }
        }
        if let Some(url) = &s.link {
            marks.push(url)
        }
        let style = marks.join(" ");
        let text = &line.text[range.clone()];
        if let Some([last, value]) = runs.last_mut()
            && last == &style
        {
            value.push_str(text);
        } else {
            runs.push([style, text.into()])
        }
    }
    runs
}

fn structure(doc: &Document) -> Vec<Value> {
    doc.blocks
        .iter()
        .map(|(_, b)| {
            let (tag, value) = match &b.kind {
                Kind::Body => ("p".into(), json!(spans(&b.line))),
                Kind::Heading(n) => (format!("h{n}"), json!(spans(&b.line))),
                Kind::Code(lang) => (format!("code {lang}"), json!(b.line.text)),
                Kind::Table(rows) => (
                    "table".into(),
                    json!(
                        rows.iter()
                            .map(|r| r.iter().map(spans).collect::<Vec<_>>())
                            .collect::<Vec<_>>()
                    ),
                ),
                other => panic!("unexpected block {other:?}"),
            };
            json!([
                format!("{}{}{tag}", ">".repeat(b.quote), " ".repeat(b.indent)),
                value
            ])
        })
        .collect()
}

#[test]
fn message_structure_matches_the_pinned_renderer() {
    let cases: Vec<(String, Vec<Value>)> = serde_json::from_str(
        &include_str!("markdown.json").replace("{long}", &"word ".repeat(4096)),
    )
    .unwrap();
    let mut mismatches = vec![];
    for (input, expected) in cases {
        let doc = Document::parse(&input);
        let actual = structure(&doc);
        let midway = input.floor_char_boundary(input.len() / 2);
        let streamed = Document::parse(&input[..midway]).update(&input);
        assert_eq!(structure(&streamed), actual, "streamed {input:?}");
        if actual != expected {
            mismatches.push(format!(
                "{input:?}\nweb {}\nnative {}",
                json!(expected),
                json!(actual)
            ));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn message_diagrams_match_the_pinned_renderer() {
    let cases: Vec<(String, Vec<(String, String)>)> =
        serde_json::from_str(include_str!("diagrams.json")).unwrap();
    for (input, expected) in cases {
        let doc = Document::parse(&input);
        let actual: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|(_, b)| match &b.kind {
                Kind::Code(lang) if b.diagram => Some((lang.clone(), b.line.text.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(actual, expected, "{input:?}");
        let mut stream = Document::default();
        for end in input.char_indices().map(|(i, _)| i).skip(1) {
            stream = stream.update(&input[..end]);
            assert_eq!(stream.blocks, Document::parse(&input[..end]).blocks);
        }
        assert_eq!(stream.update(&input).blocks, doc.blocks);
    }
}
