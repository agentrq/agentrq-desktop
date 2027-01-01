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
    // At a soft wrap the same offset belongs to two visual rows.
    pub upstream: bool,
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
        (word.starts_with(['@', '/', '#']) && s.ends_with(word))
            .then(|| s.len() - word.len()..s.len())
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
    pub max_utf16: Option<usize>,
    pub marked: Option<Range<usize>>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    typing: Option<std::time::Instant>,
}

impl Buffer {
    pub fn edit(&mut self, range: Option<Range<usize>>, s: &str) -> Option<Range<usize>> {
        self.apply(range, s, false)
    }
    pub fn break_typing(&mut self) {
        self.typing = None
    }
    pub fn type_text(&mut self, s: &str) -> Option<Range<usize>> {
        let typing = self.marked.is_none() && !s.contains('\n') && s.graphemes(true).count() == 1;
        self.apply(None, s, typing)
    }
    fn apply(
        &mut self,
        range: Option<Range<usize>>,
        s: &str,
        typing: bool,
    ) -> Option<Range<usize>> {
        let r = range
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.current.selection());
        self.current.text.get(r.clone())?;
        // The input limit counts UTF-16 units, excluding the selected text.
        // Never cut a scalar or erase the selection for an insertion that cannot fit.
        let s = if let Some(limit) = self.max_utf16 {
            let keep = self.current.text[..r.start].encode_utf16().count()
                + self.current.text[r.end..].encode_utf16().count();
            let room = limit.saturating_sub(keep);
            let mut left = room;
            let end = s
                .char_indices()
                .find_map(|(i, c)| {
                    if c.len_utf16() > left {
                        Some(i)
                    } else {
                        left -= c.len_utf16();
                        None
                    }
                })
                .unwrap_or(s.len());
            if end == 0 && !s.is_empty() {
                return None;
            }
            &s[..end]
        } else {
            s
        };
        let continuing =
            typing && r.is_empty() && self.typing.is_some_and(|t| t.elapsed().as_millis() < 1000);
        self.typing = typing.then(std::time::Instant::now);
        if self.marked.is_none() && !continuing {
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
        self.current.upstream = false;
        self.marked = None;
        Some(inserted)
    }
    pub fn insert_phrase(&mut self, phrase: &str) -> bool {
        let phrase = phrase.trim();
        if phrase.is_empty() {
            return false;
        }
        let range = self.current.selection();
        let before = &self.current.text[..range.start];
        let after = &self.current.text[range.end..];
        let lead = !before.is_empty() && !before.ends_with(char::is_whitespace);
        let trail = !after.is_empty() && !after.starts_with(char::is_whitespace);
        let mut insertion = String::new();
        if lead {
            insertion.push(' ');
        }
        insertion.push_str(phrase);
        let caret = range.start + insertion.len();
        if trail {
            insertion.push(' ');
        }
        let Some(inserted) = self.edit(Some(range), &insertion) else {
            return false;
        };
        let caret = caret.min(inserted.end);
        self.current.anchor = caret;
        self.current.cursor = caret;
        true
    }
    pub fn history(&mut self, redo: bool) -> bool {
        self.break_typing();
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(snapshot) = from.pop() {
            to.push(std::mem::replace(&mut self.current, snapshot));
            self.marked = None;
            true
        } else {
            false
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

#[test]
fn phrase_replaces_current_selection_and_keeps_caret_before_padding() {
    let mut b = Buffer::default();
    assert!(!b.insert_phrase("  "));
    assert!(b.insert_phrase("猫old🐾"));
    b.current.cursor = "猫".len();
    b.current.anchor = "猫old".len();
    b.insert_phrase(" café ");
    assert_eq!(b.current.text, "猫 café 🐾");
    let end = "猫 café".len();
    assert_eq!(b.current.selection(), end..end);
    b.insert_phrase("again");
    assert_eq!(b.current.text, "猫 café again 🐾");
    b.history(false);
    b.history(false);
    assert_eq!(b.current.text, "猫old🐾");
    b.edit(None, "  ");
    b.current.anchor -= 1;
    b.current.cursor -= 1;
    b.insert_phrase("word");
    assert_eq!(b.current.text, "猫 word 🐾");
}

#[test]
fn capped_edits_preserve_selection_and_unicode_boundaries() {
    let mut b = Buffer {
        max_utf16: Some(4),
        ..Default::default()
    };
    assert_eq!(b.edit(None, "a😀xy"), Some(0..6));
    assert_eq!(b.current.text, "a😀x");
    assert_eq!(b.type_text("!"), None);
    assert_eq!(b.edit(Some(0..1), "😀"), None);
    assert_eq!(b.current.text, "a😀x");
    assert_eq!(b.edit(Some(1..5), "ééé"), Some(1..5));
    assert_eq!(b.current.text, "aééx");
    assert!(!b.insert_phrase("ab"));
    b.edit(Some(1..6), "");
    assert!(b.insert_phrase("abc"));
    assert_eq!(b.current.text, "a ab");
    assert_eq!(b.current.cursor, 4);
}
