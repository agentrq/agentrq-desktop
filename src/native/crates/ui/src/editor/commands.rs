// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Unit {
    Character,
    Word,
    NextStart,
    Line,
    Paragraph,
    Document,
    Row,
    Page,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Command {
    Move(Unit, bool),
    Delete(Unit, bool),
    SelectAll,
    Cut,
    Copy,
    Paste,
    PastePlain,
    History(bool),
    Kill,
    Yank,
    Transpose,
    OpenLine,
}

pub(super) fn command(k: &Keystroke, mac: bool) -> Option<Command> {
    use Command::*;
    use Unit::*;
    let m = k.modifiers;
    let key = k.key.as_str();
    let right = matches!(key, "right" | "down" | "delete");
    let primary = if mac { m.platform } else { m.control };
    Some(if primary && !m.alt {
        match key {
            "a" => SelectAll,
            "x" => Cut,
            "c" => Copy,
            "v" if m.shift => PastePlain,
            "v" => Paste,
            "z" => History(m.shift),
            "y" if !mac => History(true),
            "insert" if !mac => Copy,
            "left" | "right" if mac => Move(Line, right),
            "up" | "down" if mac => Move(Document, right),
            "backspace" | "delete" if mac => Delete(Line, right),
            "left" | "right" => Move(NextStart, right),
            "home" | "end" => Move(Document, key == "end"),
            "backspace" | "delete" if !mac => Delete(NextStart, right),
            _ => return None,
        }
    } else if mac && m.control && !m.alt {
        match key {
            "a" | "e" => Move(Line, key == "e"),
            "b" | "f" => Move(Character, key == "f"),
            "n" | "p" => Move(Row, key == "n"),
            "d" | "h" => Delete(Character, key == "d"),
            "k" => Kill,
            "y" => Yank,
            "t" => Transpose,
            "o" => OpenLine,
            _ => return None,
        }
    } else if mac && m.alt && !m.platform && !m.control {
        match key {
            "left" | "right" => Move(Word, right),
            "up" | "down" => Move(Paragraph, right),
            "backspace" | "delete" => Delete(Word, right),
            _ => return None,
        }
    } else if !m.alt && !m.control && !m.platform {
        match key {
            "insert" if m.shift && !mac => Paste,
            "delete" if m.shift && !mac => Cut,
            "left" | "right" => Move(Character, right),
            "up" | "down" => Move(Row, right),
            "home" | "end" => Move(Line, key == "end"),
            "pageup" | "pagedown" => Move(Page, key == "pagedown"),
            "backspace" | "delete" => Delete(Character, right),
            _ => return None,
        }
    } else {
        return None;
    })
}

pub(super) fn segments(text: &str) -> impl Iterator<Item = (Range<usize>, bool)> + '_ {
    let segmenter = icu_segmenter::WordSegmenter::new_dictionary(Default::default());
    segmenter
        .segment_str(text)
        .iter_with_word_type()
        .skip(1)
        .scan(0, move |start, (end, kind)| {
            let range = *start..end;
            *start = end;
            let symbol = text[range.clone()].starts_with(
                |c: char| matches!(c,'_'|'\u{2600}'..='\u{27bf}'|'\u{1f000}'..='\u{1faff}'),
            );
            Some((range, kind.is_word_like() || symbol))
        })
}

pub(super) fn paragraph(text: &str, at: usize) -> Range<usize> {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| i + at);
    start..end
}

impl Snapshot {
    pub(super) fn word(&self, forward: bool, next_start: bool) -> usize {
        let at = self.cursor;
        let mut spans = segments(&self.text).filter_map(|(r, word)| word.then_some(r));
        if !forward {
            spans
                .take_while(|r| r.start < at)
                .last()
                .map_or(0, |r| r.start)
        } else if next_start {
            spans
                .find(|r| r.start > at)
                .map_or(self.text.len(), |r| r.start)
        } else {
            spans
                .find(|r| r.end > at)
                .map_or(self.text.len(), |r| r.end)
        }
    }
    fn paragraph_edge(&self, forward: bool) -> usize {
        let mut r = paragraph(&self.text, self.cursor);
        if forward {
            if r.end == self.cursor && r.end < self.text.len() {
                r = paragraph(&self.text, r.end + 1)
            }
            r.end
        } else {
            if r.start == self.cursor && r.start > 0 {
                r = paragraph(&self.text, r.start - 1)
            }
            r.start
        }
    }
}

impl Editor {
    fn destination(&mut self, unit: Unit, forward: bool) -> (usize, bool) {
        use Unit::*;
        let s = &self.buffer.current;
        let i = self.row(s.cursor);
        let line = self.rows.get(i);
        let pos = match unit {
            Character => s.adjacent(forward),
            Word | NextStart => s.word(forward, unit == NextStart),
            Document => {
                if forward {
                    s.text.len()
                } else {
                    0
                }
            }
            Paragraph => s.paragraph_edge(forward),
            Line => {
                let r = line
                    .map(|l| l.range.clone())
                    .unwrap_or_else(|| paragraph(&s.text, s.cursor));
                if forward { r.end } else { r.start }
            }
            Row | Page => {
                let step = if unit == Page {
                    (crate::scale::units(self.bounds.size.height) / self.line_height())
                        .floor()
                        .max(1.) as usize
                } else {
                    1
                };
                let x = *self
                    .column
                    .get_or_insert_with(|| line.map_or(px(0.), |r| r.x(s.cursor)));
                let last = self.rows.len().saturating_sub(1);
                if !forward && i == 0 {
                    return (0, false);
                }
                if forward && i >= last {
                    return (s.text.len(), false);
                }
                let target = if forward {
                    (i + step).min(last)
                } else {
                    i.saturating_sub(step)
                };
                let row = &self.rows[target];
                let to = row.hit(x);
                return (to, to == row.range.end);
            }
        };
        (pos, unit == Line && forward)
    }

    pub(super) fn execute(
        &mut self,
        cmd: Command,
        shift: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use Command::*;
        use Unit::*;
        let range = self.buffer.current.selection();
        let at = self.buffer.current.cursor;
        if self.masked && matches!(cmd, Copy | Cut) {
            return;
        }
        if self.readonly && !matches!(cmd, Move(..) | SelectAll | Copy) {
            return;
        }
        match cmd {
            Move(unit, forward) => {
                let (to, upstream) = if unit == Character && !shift && !range.is_empty() {
                    (if forward { range.end } else { range.start }, false)
                } else {
                    self.destination(unit, forward)
                };
                let column = self.column;
                self.select(to, shift);
                self.buffer.current.upstream = upstream;
                if matches!(unit, Row | Page) {
                    self.column = column
                }
            }
            SelectAll => self.select_all(cx),
            Copy | Cut => {
                if !range.is_empty() {
                    crate::copy::write(self.value()[range].into(), cx);
                    if cmd == Cut {
                        self.buffer.edit(None, "");
                        self.changed(cx)
                    }
                }
            }
            Paste | PastePlain => {
                #[cfg(target_os = "linux")]
                if cmd == Paste
                    && self.mode == Mode::Composer
                    && let Some(files) = cx.try_global::<ClipboardFiles>()
                {
                    let paths = (files.0)();
                    if !paths.is_empty() {
                        cx.emit(EditorEvent::Attach(vec![ClipboardEntry::ExternalPaths(
                            ExternalPaths(paths.into_iter().collect()),
                        )]));
                        return;
                    }
                }
                if let Some(item) = cx.read_from_clipboard() {
                    if cmd == PastePlain {
                        if let Some(t) = item.text() {
                            self.insert(&t, cx)
                        }
                    } else {
                        self.paste(item, w, cx)
                    }
                }
            }
            History(redo) => {
                if self.buffer.history(redo) {
                    self.changed(cx)
                }
            }
            Delete(..) | Kill => {
                let r = if !range.is_empty() {
                    range
                } else {
                    let other = if let Delete(unit, forward) = cmd {
                        let to = self.destination(unit, forward).0;
                        // At the edge of a line only the break beside it is left.
                        if unit == Line && to == at {
                            self.buffer.current.adjacent(forward)
                        } else {
                            to
                        }
                    } else {
                        let end = paragraph(self.value(), at).end;
                        if at == end {
                            self.buffer.current.adjacent(true)
                        } else {
                            end
                        }
                    };
                    at.min(other)..at.max(other)
                };
                if !r.is_empty() {
                    if cmd == Kill && !self.masked {
                        self.killed = self.value()[r.clone()].into()
                    }
                    self.buffer.edit(Some(r), "");
                    self.changed(cx)
                }
            }
            Yank => {
                if !self.killed.is_empty() {
                    self.insert(&self.killed.clone(), cx)
                }
            }
            OpenLine if self.mode != Mode::Field => {
                self.buffer.edit(None, "\n");
                self.select(range.start, false);
                self.changed(cx)
            }
            Transpose if range.is_empty() => {
                let mid = if at == self.value().len() || self.value()[at..].starts_with('\n') {
                    self.buffer.current.adjacent(false)
                } else {
                    at
                };
                if let (Some(a), Some(b)) = (
                    self.value()[..mid].graphemes(true).next_back(),
                    self.value()[mid..].graphemes(true).next(),
                ) && a != "\n"
                    && b != "\n"
                {
                    self.buffer
                        .edit(Some(mid - a.len()..mid + b.len()), &format!("{b}{a}"));
                    self.changed(cx)
                }
            }
            _ => {}
        }
    }
    pub(super) fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        if !self.accepts(text) {
            return;
        }
        self.buffer.edit(None, &self.normalize(text));
        self.changed(cx)
    }
}
