// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default, Clone)]
pub(super) struct Snapshot {
    pub text: String,
    pub anchor: usize,
    pub cursor: usize,
}

impl Snapshot {
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }
    pub fn utf16(&self, bytes: Range<usize>) -> Range<usize> {
        let start = self.text[..bytes.start].encode_utf16().count();
        start..start + self.text[bytes].encode_utf16().count()
    }
    pub fn bytes(&self, r: Range<usize>) -> Option<Range<usize>> {
        let a = byte(&self.text, r.start)?;
        let b = byte(&self.text, r.end)?;
        (a <= b).then_some(a..b)
    }
    pub fn adjacent(&self, forward: bool) -> usize {
        if forward {
            self.text[self.cursor..]
                .graphemes(true)
                .next()
                .map_or(self.cursor, |s| self.cursor + s.len())
        } else {
            self.text[..self.cursor]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i)
        }
    }
    pub fn token(&self) -> Option<Range<usize>> {
        if self.anchor != self.cursor {
            return None;
        }
        let s = &self.text[..self.cursor];
        let word = s.split_whitespace().next_back()?;
        (word.starts_with(['@', '/']) && s.ends_with(word)).then(|| s.len() - word.len()..s.len())
    }
}

pub(super) fn byte(text: &str, index: usize) -> Option<usize> {
    let mut offset = 0;
    for (i, c) in text.char_indices() {
        if offset == index {
            return Some(i);
        }
        offset += c.len_utf16();
    }
    (offset == index).then_some(text.len())
}

#[derive(Default)]
pub(super) struct Buffer {
    pub current: Snapshot,
    pub marked: Option<Range<usize>>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

impl Buffer {
    pub fn edit(&mut self, range: Option<Range<usize>>, s: &str) -> Option<Range<usize>> {
        let r = range
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.current.selection());
        self.current.text.get(r.clone())?;
        if self.marked.is_none() {
            if self.undo.len() == 100 {
                self.undo.remove(0);
            }
            self.undo.push(self.current.clone());
            self.redo.clear();
        }
        let inserted = r.start..r.start + s.len();
        self.current.text.replace_range(r, s);
        self.current.anchor = inserted.end;
        self.current.cursor = inserted.end;
        self.marked = None;
        Some(inserted)
    }
    pub fn history(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(snapshot) = from.pop() {
            to.push(std::mem::replace(&mut self.current, snapshot));
            self.marked = None;
        }
    }
}
#[test]
fn unicode_offsets_history_and_tokens() {
    let mut b = Buffer::default();
    b.edit(None, "👩‍💻 café @Zo");
    assert_eq!(b.current.bytes(0..5), Some(0..11));
    assert_eq!(b.current.bytes(1..2), None);
    assert_eq!(b.current.utf16(0..11), 0..5);
    assert_eq!(&b.current.text[b.current.token().unwrap()], "@Zo");
    b.edit(b.current.token(), "@Zoë ");
    assert_eq!(b.current.token(), None);
    b.history(false);
    b.history(true);
    b.current.anchor = 0;
    b.current.cursor = 11;
    assert_eq!(b.current.adjacent(false), 0);
    assert_eq!(b.current.adjacent(true), 12);
    b.edit(None, "/help");
    assert_eq!(b.current.token(), Some(0..5));
    assert!(b.current.text.ends_with("@Zoë "));
}
