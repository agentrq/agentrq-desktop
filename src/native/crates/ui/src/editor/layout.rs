// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use crate::scale::px;
use gpui::*;
use std::ops::Range;
use unicode_bidi::BidiInfo;
use unicode_segmentation::UnicodeSegmentation;

pub(super) const LINE: f32 = 20.;

pub(super) struct Row {
    pub range: Range<usize>,
    pub line: ShapedLine,
    // Logical character ranges in visual order, with leading and trailing edges.
    pub cells: Vec<(Range<usize>, Pixels, Pixels)>,
}
impl Row {
    pub fn x(&self, byte: usize) -> Pixels {
        self.cells
            .iter()
            .find(|(r, _, _)| r.contains(&byte))
            .map(|(_, x, _)| *x)
            .or_else(|| {
                self.cells
                    .iter()
                    .find(|(r, _, _)| r.end == byte)
                    .map(|(_, _, x)| *x)
            })
            .unwrap_or_default()
    }
    pub fn hit(&self, x: Pixels) -> usize {
        self.cells
            .iter()
            .flat_map(|(r, a, b)| [(r.start, *a), (r.end, *b)])
            .min_by_key(|(_, edge)| (*edge - x).abs())
            .map_or(self.range.start, |(i, _)| i)
    }
}

pub(super) fn rows(
    text: &str,
    width: Pixels,
    mode: super::Mode,
    code_face: Option<&'static str>,
    inline: Option<super::Inline>,
    letter_spacing: f32,
    color: u32,
    w: &Window,
    cx: &App,
) -> Vec<Row> {
    let multiline = mode != super::Mode::Field;
    let size = px(if let Some(style) = inline {
        style.size
    } else if code_face.is_some() {
        12.
    } else if mode == super::Mode::Composer {
        13.
    } else {
        14.
    });
    let mut font = font(code_face.unwrap_or(crate::fonts::SANS));
    if let Some(style) = inline {
        font.weight = style.weight;
    } else if mode == super::Mode::Composer {
        font.weight = FontWeight::MEDIUM
    }
    let mut wrapper = cx.text_system().line_wrapper(font.clone(), size);
    let mut rows = vec![];
    let mut offset = 0;
    for paragraph in text.split('\n') {
        let mut starts = vec![0];
        if multiline {
            starts.extend(
                wrapper
                    .wrap_line(
                        &[LineFragment::text(paragraph)],
                        width.max(px(16.)),
                        IndentAdjustment::NoIndent,
                    )
                    .map(|b| b.ix)
                    .filter(|i| *i > 0 && *i < paragraph.len()),
            );
        }
        starts.push(paragraph.len());
        for pair in starts.windows(2) {
            let start = offset + pair[0];
            let part = &paragraph[pair[0]..pair[1]];
            let run = TextRun {
                len: part.len(),
                font: font.clone(),
                color: rgb(color).into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let mut line = w
                .text_system()
                .shape_line(part.to_string().into(), size, &[run], None);
            // Move the glyphs before deriving caret stops and selection bounds.
            if !multiline
                && letter_spacing != 0.
                && part.bytes().all(|c| c == b' ' || c.is_ascii_graphic())
            {
                crate::rows::space_line(&mut line, letter_spacing);
            }
            let bidi = BidiInfo::new(part, None);
            let mut glyphs: Vec<_> = line
                .runs
                .iter()
                .flat_map(|r| r.glyphs.iter())
                .map(|g| (g.index, g.position.x))
                .collect();
            glyphs.sort_by_key(|g| g.0);
            glyphs.dedup_by_key(|g| g.0);
            let mut cells = vec![];
            for (i, cluster) in part.grapheme_indices(true) {
                let x = glyphs
                    .binary_search_by_key(&i, |g| g.0)
                    .map(|j| glyphs[j].1)
                    .unwrap_or_else(|j| glyphs.get(j.saturating_sub(1)).map_or(px(0.), |g| g.1));
                cells.push((start + i..start + i + cluster.len(), x, x));
            }
            cells.sort_by_key(|c| c.1);
            for i in 0..cells.len() {
                let end = cells.get(i + 1).map_or(line.width, |c| c.1);
                let (range, a, b) = &mut cells[i];
                *b = end;
                if bidi.levels[range.start - start].is_rtl() {
                    std::mem::swap(a, b);
                }
            }
            rows.push(Row {
                range: start..offset + pair[1],
                line,
                cells,
            })
        }
        offset += paragraph.len() + 1;
    }
    rows
}
