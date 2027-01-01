// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Share the platform input connection between composer and single-line fields.
//! Subscribe to EditorEvent for intent. Owners decide when to clear a submitted draft.
mod buffer;
mod commands;
mod composer;
mod pointer;
#[cfg(test)]
mod tests;
use commands::*;
pub use pointer::click_range;
mod layout;
use crate::scale::px;
use crate::{
    icons::icon,
    rows::{button, text},
    theme::{DARK, Palette},
};
use buffer::*;
use gpui::{prelude::*, *};
use layout::*;
use std::ops::Range;
#[cfg(test)]
use std::prelude::v1::test;
use unicode_segmentation::UnicodeSegmentation;

/// The hint of a skill the team gives, shown with the team icon.
pub const TEAM_SKILL: &str = "team skill";

/// Optional system file list reader for regular paste in a composer.
#[cfg(target_os = "linux")]
pub struct ClipboardFiles(pub fn() -> Vec<std::path::PathBuf>);
#[cfg(target_os = "linux")]
impl Global for ClipboardFiles {}

pub enum EditorEvent {
    Changed,
    Submit(String),
    RemoveAttachment(usize),
    Attach(Vec<ClipboardEntry>),
    Suggest(String),
}
impl EventEmitter<EditorEvent> for Editor {}
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Composer,
    Field,
    /// Fixed-height multiline form input, with no composer controls.
    TextArea(u16),
}
/// Fields embedded in a larger control use the host's borders and padding.
/// The same metrics drive line shaping, caret placement and hit testing.
#[derive(Clone, Copy, PartialEq)]
pub struct Inline {
    pub size: f32,
    pub weight: FontWeight,
    pub line: f32,
    pub height: f32,
}

pub struct Editor {
    pub inline: Option<Inline>,
    /// Tracking for single-line ASCII labels, in logical pixels.
    pub letter_spacing: f32,
    /// Line spacing for a framed, proportional textarea, in logical pixels.
    pub textarea_line_height: f32,
    handle: FocusHandle,
    mode: Mode,
    label: String,
    pub palette: Palette,
    pub attachments: Vec<String>,
    /// Include the leading slash or at sign in each candidate.
    pub candidates: Vec<String>,
    /// Description and argument hint, keyed by the token including its prefix.
    pub descriptions: std::collections::HashMap<String, (String, String)>,
    suggestion_scroll: ScrollHandle,
    /// Document ID and title. A mention tags the message without inserting the title.
    pub documents: Vec<(String, String)>,
    /// A preset replaces the #token with its full body.
    pub presets: Vec<(String, String)>,
    /// Optional fixed-width face for source text.
    pub code_face: Option<&'static str>,
    pub placeholder: Option<&'static str>,
    pub disabled: bool,
    pub masked: bool,
    /// Align the field contents, caret, selection and hit testing together.
    pub centered: bool,
    pub numeric: bool,
    /// Optional transformation of inserted text before it enters undo history.
    pub input_filter: Option<fn(&str) -> String>,
    /// Optional upper limit for a growing multiline field, in logical pixels.
    pub grow_to: Option<f32>,
    blink: usize,
    caret_hidden: bool,
    pub error: Option<String>,
    /// A staged handoff may be submitted without a message.
    pub allow_empty: bool,
    pub send_label: &'static str,
    buffer: Buffer,
    rows: Vec<Row>,
    bounds: Bounds<Pixels>,
    scroll: Point<Pixels>,
    active: usize,
    dismissed: bool,
    drag: Option<pointer::Drag>,
    menu: Option<Point<Pixels>>,
    killed: String,
    column: Option<Pixels>,
    pub(crate) readonly: bool,
    pub(crate) toolbar: bool,
    pub(crate) compact: bool,
    on_field: bool,
    takes_files: bool,
    /// Keep the field border and reserve the left inset for a leading icon.
    pub leading_icon: bool,
    mac: bool,
    manual_scroll: bool,
}

/// Shared by the task card and Pano composer.
pub fn card_edge(p: Palette, focused: bool) -> u32 {
    match (focused, p.stage == DARK.stage) {
        (true, true) => 0xffffff,
        (true, false) => p.ink,
        (false, true) => p.rail,
        (false, false) => p.line,
    }
}

/// Apply focus feedback to the padded container. GPUI's in_focus checks
/// ancestors, so it cannot follow a child editor. Keep a single tab stop.
#[derive(IntoElement)]
pub struct Frame<D: Styled + IntoElement + 'static>(pub D, pub Entity<Editor>, pub Feedback);

#[derive(Clone, Copy)]
pub enum Feedback {
    Border(u32),
    Ring(u32),
    Field(bool),
    Search(Palette),
}

impl<D: Styled + IntoElement + 'static> Styled for Frame<D> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl<D: Styled + IntoElement + 'static> RenderOnce for Frame<D> {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        self.0
            .when(self.1.focus_handle(cx).is_focused(w), |d| match self.2 {
                Feedback::Border(color) => d.border_color(rgb(color)),
                Feedback::Search(p) => d.border_color(rgb(if p.stage == DARK.stage {
                    0x52525c
                } else {
                    p.muted
                })),
                Feedback::Ring(color) => d.shadow(crate::theme::ring((color << 8) | 255, 2.)),
                Feedback::Field(dark) => d
                    .border_color(rgb(if dark { 0xd4d4d8 } else { 0x101828 }))
                    .shadow(crate::theme::ring(
                        if dark { 0xffffff1a } else { 0x1018281a },
                        2.,
                    )),
            })
    }
}

impl Focusable for Editor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.handle.clone()
    }
}
impl Editor {
    #[cfg(feature = "test-support")]
    pub fn text_bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }

    /// Create a focusable editor with an accessible label and the requested input mode.
    pub fn new(mode: Mode, label: impl Into<String>, p: Palette, cx: &mut Context<Self>) -> Self {
        Self {
            handle: cx.focus_handle().tab_stop(true),
            label: label.into(),
            placeholder: None,
            mode,
            palette: p,
            attachments: vec![],
            candidates: vec![],
            descriptions: Default::default(),
            suggestion_scroll: Default::default(),
            documents: vec![],
            presets: vec![],
            code_face: None,
            inline: None,
            letter_spacing: 0.,
            textarea_line_height: 22.75,
            disabled: false,
            masked: false,
            centered: false,
            numeric: false,
            input_filter: None,
            grow_to: None,
            blink: 0,
            caret_hidden: false,
            error: None,
            allow_empty: false,
            send_label: "Send",
            buffer: Buffer::default(),
            rows: vec![],
            bounds: Default::default(),
            scroll: Default::default(),
            active: 0,
            dismissed: false,
            drag: None,
            menu: None,
            killed: String::new(),
            column: None,
            readonly: false,
            toolbar: false,
            compact: false,
            on_field: false,
            takes_files: false,
            leading_icon: false,
            mac: cfg!(target_os = "macos"),
            manual_scroll: false,
        }
    }
    /// A reused field can change purpose while keeping its draft and focus.
    pub fn set_label(&mut self, label: &str, cx: &mut Context<Self>) {
        if self.label != label {
            label.clone_into(&mut self.label);
            cx.notify();
        }
    }

    /// Create a compact single-line editor that masks its value.
    pub fn secret(label: impl Into<String>, p: Palette, cx: &mut Context<Self>) -> Self {
        let mut v = Self::new(Mode::Field, label, p, cx);
        v.masked = true;
        v.compact = true;
        v.inline = Some(Inline {
            size: 14.,
            weight: FontWeight::NORMAL,
            line: 18.,
            height: 18.,
        });
        v
    }
    /// A paste of files is told as an attachment, as in a composer.
    pub fn take_files(&mut self) {
        self.takes_files = true;
    }
    fn attaching(&self) -> bool {
        self.takes_files || self.mode == Mode::Composer
    }
    /// The field around it is the caller's, its background and focus too.
    pub fn on_field(&mut self) {
        self.on_field = true;
    }
    /// The text alone, for a caller that draws the field around it.
    pub fn unframed(&mut self) {
        self.compact = true;
    }
    fn reset_caret(&mut self) {
        self.caret_hidden = false;
        self.blink = self.blink.wrapping_add(1);
    }
    fn accepts(&self, s: &str) -> bool {
        !self.numeric
            || s.chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-'))
    }
    /// Limit future input just like an HTML maxlength, without changing the saved value.
    pub fn limit_input(&mut self, units: usize) {
        self.buffer.max_utf16 = Some(units);
    }
    /// Borrow the underlying text, including the unmasked value of a secret field.
    pub fn value(&self) -> &str {
        &self.buffer.current.text
    }
    /// The selected bytes of `value()`, empty at the caret when nothing is.
    pub fn selection(&self) -> std::ops::Range<usize> {
        self.buffer.current.selection()
    }
    /// Replaces a byte range as one undoable edit, leaving the caret after it.
    pub fn type_over(&mut self, range: std::ops::Range<usize>, text: &str, cx: &mut Context<Self>) {
        if !self.disabled
            && self
                .buffer
                .edit(Some(range), &self.normalize(text))
                .is_some()
        {
            self.changed(cx);
        }
    }
    /// Select the entire buffer.
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.select_range(0..self.value().len(), cx)
    }
    /// Select a byte range, e.g. the inside of newly inserted formatting.
    pub fn select_range(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        if self.value().get(range.clone()).is_none() {
            return;
        }
        self.select(range.start, false);
        self.select(range.end, true);
        self.publish_selection(cx);
        cx.notify();
    }
    /// Replace the value and reset selection, suggestions and undo history.
    pub fn set_value(&mut self, value: &str, cx: &mut Context<Self>) {
        self.reset_caret();
        self.column = None;
        self.drag = None;
        self.menu = None;
        self.killed.clear();
        self.buffer = Buffer::default();
        self.buffer.current.text = self.normalize(value);
        if !matches!(self.mode, Mode::TextArea(_)) {
            self.buffer.current.cursor = self.value().len();
            self.buffer.current.anchor = self.value().len();
        }
        self.manual_scroll = false;
        self.active = 0;
        self.dismissed = false;
        cx.notify()
    }
    /// Insert a phrase at the live selection as one undoable draft edit.
    pub fn insert_phrase(&mut self, phrase: &str, cx: &mut Context<Self>) {
        if !self.disabled && self.buffer.insert_phrase(&self.normalize(phrase)) {
            self.changed(cx);
        }
    }
    fn normalize(&self, s: &str) -> String {
        let s = s.replace("\r\n", "\n").replace('\r', "\n");
        if let Some(filter) = self.input_filter {
            return filter(&s);
        }
        if self.mode == Mode::Field {
            s.replace('\n', " ")
        } else {
            s
        }
    }
    fn changed(&mut self, cx: &mut Context<Self>) {
        self.reset_caret();
        self.column = None;
        self.manual_scroll = false;
        self.active = 0;
        self.dismissed = false;
        cx.emit(EditorEvent::Changed);
        cx.notify()
    }
    fn options(&self) -> Vec<String> {
        if self.dismissed || self.buffer.marked.is_some() {
            return vec![];
        }
        let Some(range) = self.buffer.current.token() else {
            return vec![];
        };
        let inline = range.start > 0;
        let prefix = self.value()[range.clone()].to_lowercase();
        if prefix.starts_with('/') && prefix[1..].contains('/') {
            return vec![];
        }
        if self.documents.is_empty()
            && prefix.starts_with('#')
            && (range.end != self.value().len()
                || !prefix[1..]
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-'))
        {
            return vec![];
        }
        if !self.documents.is_empty() {
            let Some(query) = prefix.strip_prefix('#') else {
                return vec![];
            };
            if query.contains('#') || query.encode_utf16().count() > 40 {
                return vec![];
            }
            let mut docs = self
                .documents
                .iter()
                .filter_map(|(id, title)| {
                    let name = title.to_lowercase();
                    name.contains(query)
                        .then_some((!name.starts_with(query), id))
                })
                .collect::<Vec<_>>();
            docs.sort_by_key(|(other, _)| *other);
            return docs.into_iter().take(6).map(|(_, id)| id.clone()).collect();
        }
        let mut starts = Vec::new();
        let mut contains = Vec::new();
        for v in self
            .candidates
            .iter()
            .chain(self.presets.iter().map(|(n, _)| n))
        {
            if inline
                && v.starts_with('/')
                && self
                    .descriptions
                    .get(v)
                    .is_some_and(|(_, hint)| hint != "skill")
            {
                continue;
            }
            let name = v.to_lowercase();
            if name.starts_with(&prefix) {
                starts.push(v.clone())
            } else if prefix.starts_with(['/', '#'])
                && name.starts_with(&prefix[..1])
                && name.contains(&prefix[1..])
            {
                contains.push(v.clone())
            }
        }
        starts.extend(contains);
        starts
    }
    fn choose(&mut self, item: String, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(mut range) = self.buffer.current.token() {
            if item.starts_with('/') && self.documents.is_empty() {
                range.end += self.value()[range.end..]
                    .split(|ch: char| ch == '/' || ch.is_whitespace())
                    .next()
                    .unwrap_or_default()
                    .len();
            }
            if !self.documents.is_empty() {
                self.buffer.edit(Some(range), "");
            } else if let Some((_, body)) = self.presets.iter().find(|(name, _)| name == &item) {
                self.buffer.edit(Some(range), body);
            } else {
                let argument = self
                    .descriptions
                    .get(&item)
                    .is_none_or(|(_, hint)| !hint.is_empty());
                let existing = self.value()[range.end..]
                    .chars()
                    .next()
                    .filter(|ch| ch.is_whitespace());
                let gap = if argument && existing.is_none() {
                    " "
                } else {
                    ""
                };
                let end = range.start + item.len();
                self.buffer.edit(Some(range), &format!("{item}{gap}"));
                if argument && let Some(space) = existing {
                    self.select(end + space.len_utf8(), false);
                }
            }
            self.changed(cx);
            self.dismissed = true;
            cx.emit(EditorEvent::Suggest(item));
            w.focus(&self.handle, cx)
        }
    }
    fn can_submit(&self) -> bool {
        !self.disabled
            && self.buffer.marked.is_none()
            && (self.mode == Mode::Field
                || self.allow_empty
                || !self.value().trim().is_empty()
                || !self.attachments.is_empty())
    }
    fn submit(&self, cx: &mut Context<Self>) {
        if self.can_submit() {
            cx.emit(EditorEvent::Submit(self.value().to_owned()))
        }
    }
    fn row(&self, index: usize) -> usize {
        let i = self
            .rows
            .partition_point(|line| line.range.start <= index)
            .saturating_sub(1);
        if self.buffer.current.upstream
            && self.buffer.current.cursor == index
            && i > 0
            && self.rows[i - 1].range.end == index
        {
            i - 1
        } else {
            i
        }
    }
    fn line_height(&self) -> f32 {
        if let Some(style) = self.inline {
            style.line
        } else if self.code_face.is_some() {
            19.5
        } else if matches!(self.mode, Mode::TextArea(_)) {
            self.textarea_line_height
        } else {
            LINE
        }
    }
    fn position(&self, index: usize) -> Point<Pixels> {
        let row = self.row(index);
        point(
            self.rows.get(row).map_or(px(0.), |r| r.x(index)),
            px(row as f32 * self.line_height()),
        )
    }
    fn hit(&self, pos: Point<Pixels>) -> usize {
        let rel = pos - self.bounds.origin + self.scroll;
        let i = (crate::scale::units(rel.y) / self.line_height()).floor() as usize;
        self.rows
            .get(i)
            .map_or(self.value().len(), |r| r.hit(rel.x))
    }
    fn select(&mut self, to: usize, extend: bool) {
        if !self.value().is_char_boundary(to) {
            return;
        }
        self.reset_caret();
        self.column = None;
        self.buffer.break_typing();
        self.buffer.current.upstream = false;
        self.buffer.current.cursor = to;
        if !extend {
            self.buffer.current.anchor = to
        }
        self.manual_scroll = false;
        self.active = 0;
        self.dismissed = false;
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let mac = self.mac;
        if self.disabled {
            return;
        }
        if self.buffer.marked.is_some() {
            cx.stop_propagation();
            return;
        }
        let key = k.key.as_str();
        let m = k.modifiers;
        let options = self.options();
        // Single-line searches leave plain vertical arrows to their result list.
        if self.mode == Mode::Field
            && options.is_empty()
            && matches!(key, "up" | "down")
            && m == Modifiers::default()
        {
            return;
        }
        if self.menu.take().is_some() && key == "escape" {
            cx.notify()
        } else if let Some(cmd) = command(k, mac).filter(|_| {
            options.is_empty()
                || !matches!(key, "up" | "down")
                || m.shift
                || m.alt
                || m.control
                || m.platform
        }) {
            self.execute(cmd, m.shift, w, cx);
            if matches!(cmd, Command::Move(..)) {
                self.publish_selection(cx)
            }
        } else if (m.control || m.platform) && key == "enter" && self.mode == Mode::Composer {
            self.submit(cx)
        } else if m.control || m.alt || m.platform {
            return;
        } else if !options.is_empty()
            && !(key == "enter" && m.shift)
            && matches!(key, "up" | "down" | "enter" | "tab" | "escape")
        {
            let n = options.len();
            match key {
                "escape" => self.dismissed = true,
                "enter" | "tab" => self.choose(options[self.active % n].clone(), w, cx),
                "up" => self.active = (self.active + n - 1) % n,
                _ => self.active = (self.active + 1) % n,
            }
            if matches!(key, "up" | "down") {
                self.suggestion_scroll.scroll_to_item(self.active);
            }
        } else if self.mode == Mode::Composer && key == "tab" && self.buffer.code_tab(m.shift) {
            self.changed(cx)
        } else if key == "enter" && !self.compact {
            if self.mode == Mode::Composer && !m.shift {
                self.buffer.newline();
                self.changed(cx)
            } else if self.mode == Mode::Field {
                self.submit(cx)
            } else {
                self.insert("\n", cx)
            }
        } else {
            return;
        }
        w.prevent_default();
        cx.stop_propagation();
        cx.notify()
    }
    fn replace(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        if self.disabled || self.readonly || !self.accepts(s) {
            return None;
        }
        let bytes = match r {
            Some(r) => Some(self.buffer.current.bytes(r)?),
            None => None,
        };
        let inserted = self.buffer.edit(bytes, &self.normalize(s))?;
        self.changed(cx);
        Some(inserted)
    }
}
/// Whether a paste is of files. A spreadsheet or a document puts a picture of
/// the selection beside its text, and then the text is what was meant.
pub(super) fn attaches(entries: &[ClipboardEntry]) -> bool {
    let files = |v: &ClipboardEntry| matches!(v, ClipboardEntry::ExternalPaths(_));
    let words = |v: &ClipboardEntry| matches!(v, ClipboardEntry::String(s) if !s.text().is_empty());
    entries.iter().any(files)
        || !entries.iter().any(words)
            && entries
                .iter()
                .any(|v| matches!(v, ClipboardEntry::Image(_)))
}

impl EntityInputHandler for Editor {
    fn paste(&mut self, item: ClipboardItem, _w: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.readonly {
            return;
        }
        if self.attaching() && attaches(item.entries()) {
            cx.emit(EditorEvent::Attach(item.into_entries().collect()));
        } else if let Some(text) = item.text() {
            self.insert(&text, cx);
        }
    }
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        if self.masked {
            return None;
        }
        Some(self.value()[self.buffer.current.bytes(r)?].to_owned())
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.value().encode_utf16().count())
    }
    fn set_selected_text_range(&mut self, r: Range<usize>, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(bytes) = self.buffer.current.bytes(r) {
            self.select(bytes.start, false);
            self.select(bytes.end, true);
            cx.notify()
        }
    }
    fn text_input_configuration(
        &mut self,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> TextInputConfiguration {
        TextInputConfiguration {
            suggestions: self.mode != Mode::Field && self.code_face.is_none() && !self.masked,
            ..Default::default()
        }
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let s = &self.buffer.current;
        Some(UTF16Selection {
            range: s.utf16(s.selection()),
            reversed: s.cursor < s.anchor,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.buffer
            .marked
            .clone()
            .map(|r| self.buffer.current.utf16(r))
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.marked = None;
        cx.notify()
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if r.is_none()
            && self.buffer.marked.is_none()
            && !self.disabled
            && !self.readonly
            && self.accepts(s)
        {
            self.buffer.type_text(&self.normalize(s));
            self.changed(cx)
        } else {
            self.replace(r, s, cx);
        }
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        sel: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(inserted) = self.replace(r, s, cx) {
            let text = &self.value()[inserted.clone()];
            if let Some(sel) = sel
                && let (Some(a), Some(b)) = (byte(text, sel.start), byte(text, sel.end))
            {
                self.buffer.current.anchor = inserted.start + a;
                self.buffer.current.cursor = inserted.start + b;
            }
            self.buffer.marked = Some(inserted)
        }
    }
    fn bounds_for_range(
        &mut self,
        r: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let r = self.buffer.current.bytes(r)?;
        let mut start = self.position(r.start);
        let end = self.position(r.end);
        let width = if start.y == end.y {
            let w = (end.x - start.x).abs();
            start.x = start.x.min(end.x);
            w
        } else {
            px(1.)
        };
        Some(Bounds::new(
            self.bounds.origin + start - self.scroll,
            size(width.max(px(1.)), px(self.line_height())),
        ))
    }
    fn character_index_for_point(
        &mut self,
        pos: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.value().get(..self.hit(pos))?.encode_utf16().count())
    }
}

impl Editor {
    fn paint(&mut self, bounds: Bounds<Pixels>, w: &mut Window, cx: &mut App) {
        let focus = self.handle.is_focused(w);
        let selection = self.buffer.current.selection();
        let origin = bounds.origin - self.scroll;
        for (i, row) in self.rows.iter().enumerate() {
            let pos = origin + point(px(0.), px(i as f32 * self.line_height()));
            if pos.y + px(self.line_height()) < bounds.top() || pos.y > bounds.bottom() {
                continue;
            }
            if focus {
                for (r, a, b) in &row.cells {
                    let x = pos.x + (*a).min(*b);
                    let width = (*a - *b).abs();
                    if r.start < selection.end && selection.start < r.end {
                        w.paint_quad(fill(
                            Bounds::new(point(x, pos.y), size(width, px(self.line_height()))),
                            rgba(0x3584e455),
                        ))
                    }
                    if self
                        .buffer
                        .marked
                        .as_ref()
                        .is_some_and(|m| m.contains(&r.start))
                    {
                        w.paint_quad(fill(
                            Bounds::new(
                                point(x, pos.y + px(self.line_height() - 1.)),
                                size(width, px(1.)),
                            ),
                            rgb(self.palette.ink),
                        ))
                    }
                }
            }
            let _ = row
                .line
                .paint(pos, px(self.line_height()), TextAlign::Left, None, w, cx);
        }
        self.caret_hidden = false;
        if focus && !self.readonly && selection.is_empty() {
            let caret = Bounds::new(
                origin + self.position(selection.start),
                size(px(1.), px(self.line_height())),
            );
            if !self.disabled && self.buffer.marked.is_none() {
                self.caret_hidden =
                    crate::motion::Cadence::Caret(self.blink).phase(caret, w, cx) % 2 == 1;
            }
            if !self.caret_hidden {
                w.paint_quad(fill(caret, rgb(self.palette.ink)))
            }
        }
    }
}
impl Render for Editor {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let composer = self.mode == Mode::Composer;
        let multi = self.mode != Mode::Field;
        let focus = self.handle.is_focused(w);
        if !focus {
            self.buffer.break_typing();
        }
        let width = self.bounds.size.width.max(px(1.));
        let display = if self.masked {
            "•".repeat(self.value().graphemes(true).count())
        } else {
            self.value().to_owned()
        };
        self.rows = rows(
            &display,
            width,
            self.mode,
            self.code_face,
            self.inline,
            self.letter_spacing,
            p.button,
            w,
            cx,
        );
        if self.masked {
            // The renderer and accessibility tree only receive bullets. Hit testing
            // still indexes the original graphemes, including multi-byte input.
            let row = &mut self.rows[0];
            let value = &self.buffer.current.text;
            row.range = 0..value.len();
            for ((range, _, _), (i, g)) in row.cells.iter_mut().zip(value.grapheme_indices(true)) {
                *range = i..i + g.len();
            }
        }
        let line_height = self.line_height();
        let total = px(line_height * self.rows.len() as f32);
        let height = if let Some(style) = self.inline
            && self.grow_to.is_none()
        {
            px(style.height.max(style.line))
        } else if let Mode::TextArea(lines) = self.mode {
            let minimum = px(line_height * f32::from(lines.max(1)));
            self.grow_to.map_or(minimum, |limit| {
                total.clamp(minimum, px(limit).max(minimum))
            })
        } else if multi {
            total.clamp(px(28.), px(132.))
        } else {
            px(LINE)
        };
        let caret = self.position(self.buffer.current.cursor);
        if !self.manual_scroll {
            self.scroll.y = self
                .scroll
                .y
                .min(caret.y)
                .max(caret.y + px(line_height) - height);
        }
        self.scroll.y = self.scroll.y.clamp(px(0.), (total - height).max(px(0.)));
        self.scroll.x = if self.centered && !multi && self.rows[0].line.width < width {
            (self.rows[0].line.width - width) / 2.
        } else if multi || !focus || self.rows[0].line.width < width {
            px(0.)
        } else {
            self.scroll
                .x
                .max(px(0.))
                .min(caret.x)
                .max(caret.x + px(1.) - width)
        };
        self.autoscroll(w, cx);
        let view = cx.entity();
        let handle = self.handle.clone();
        let input = canvas(
            |_, _, _| (),
            move |bounds, _, w, cx| {
                view.update(cx, |this, cx| {
                    if this.bounds.size.width != bounds.size.width {
                        // Rows were wrapped at the previous width. A notification
                        // during paint can be consumed by the current frame.
                        let editor = view.downgrade();
                        w.on_next_frame(move |_, cx| {
                            let _ = editor.update(cx, |_, cx| cx.notify());
                        });
                    }
                    this.bounds = bounds;
                    this.paint(bounds, w, cx);
                    if this.drag.is_some() {
                        this.listen_drag(&view, w)
                    }
                    if !this.disabled && !this.readonly {
                        w.handle_input(&handle, ElementInputHandler::new(bounds, view.clone()), cx)
                    }
                });
            },
        )
        .w_full()
        .h(height);
        let field = crate::scale::target(div(), "editor")
            .role(if self.masked {
                Role::PasswordInput
            } else if multi {
                Role::MultilineTextInput
            } else {
                Role::TextInput
            })
            .aria_label(self.label.clone())
            .when_some(self.error.clone(), |d, error| {
                d.aria_description(error)
                    .a11y_synthetic_children(crate::rows::invalid)
            })
            .when(self.readonly, |d| d.aria_description("Read only"))
            .when(self.disabled, |d| {
                d.aria_description("Disabled")
                    .a11y_synthetic_children(crate::rows::disabled)
            })
            .aria_value(display)
            .when(!self.disabled, |d| {
                d.key_context("NativeEditor")
                    .track_focus(&self.handle)
                    .cursor_text()
                    .on_key_down(cx.listener(Self::key))
                    .on_scroll(cx.listener(move |v, e: &ScrollEvent, _, cx| {
                        let y = (v.scroll.y - e.delta.pixel_delta(px(line_height)).y)
                            .clamp(px(0.), (total - height).max(px(0.)));
                        if v.scroll.y != y {
                            v.scroll.y = y;
                            v.manual_scroll = true;
                            cx.stop_propagation();
                            cx.notify()
                        }
                    }))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::pointer_down))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|v, e: &MouseDownEvent, w, cx| {
                            w.focus(&v.handle, cx);
                            let at = v.hit(e.position);
                            if !v.buffer.current.selection().contains(&at) {
                                v.select(at, false)
                            }
                            v.menu = Some(e.position);
                            w.prevent_default();
                            cx.stop_propagation();
                            cx.notify()
                        }),
                    )
                    .when(cfg!(target_os = "linux"), |d| {
                        d.on_mouse_down(
                            MouseButton::Middle,
                            cx.listener(|v, e: &MouseDownEvent, w, cx| {
                                #[cfg(target_os = "linux")]
                                if !v.readonly
                                    && let Some(text) =
                                        cx.read_from_primary().and_then(|i| i.text())
                                {
                                    w.focus(&v.handle, cx);
                                    v.select(v.hit(e.position), false);
                                    v.insert(&text, cx);
                                    cx.stop_propagation()
                                }
                            }),
                        )
                    })
                    .on_mouse_up(MouseButton::Left, cx.listener(|v, _, _, _| v.drag = None))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(|v, _, _, _| v.drag = None))
            })
            .overflow_hidden()
            .relative()
            .when_some(
                self.placeholder.filter(|_| self.value().is_empty()),
                |d, hint| {
                    d.child(
                        crate::rows::text(
                            hint,
                            self.inline.map_or(14., |v| v.size),
                            line_height,
                            if self.centered {
                                0x6a7282
                            } else if self.toolbar {
                                if p.stage == DARK.stage {
                                    0x71717b
                                } else {
                                    0x99a1af
                                }
                            } else if p.stage == DARK.stage {
                                0x52525c
                            } else {
                                p.muted
                            },
                        )
                        .when_some(self.code_face, |d, face| d.font_family(face))
                        .when(self.centered, |d| d.text_center())
                        .absolute()
                        .inset_0(),
                    )
                },
            )
            .child(input)
            .when_some(self.menu, |d, pos| d.child(self.context_menu(pos, cx)));
        if self.compact {
            return div().w_full().min_w_0().child(field);
        }
        let dark = p.stage == DARK.stage;
        let options = if !self.disabled {
            self.options()
        } else {
            vec![]
        };
        let amount = crate::motion::transition(
            "field-focus",
            f32::from(focus && !self.disabled),
            crate::motion::CONTROL,
            w,
            cx,
        );
        let edge = if dark || !composer { p.rail } else { p.line };
        let highlight = if self.leading_icon {
            p.ink
        } else if composer {
            p.accent
        } else {
            p.focus_edge()
        };
        let borderless = self.inline.is_some() && !self.leading_icon;
        let mut root = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .rounded(px(if composer { 4. } else { 8. }))
            .border_1()
            .border_color(rgb(edge).blend(rgb(highlight).alpha(amount)))
            .bg(rgb(if dark && composer {
                p.line
            } else if dark {
                0x09090b
            } else {
                p.stage
            }))
            .when(amount > 0. && !composer && !borderless, |d| {
                d.shadow(crate::theme::ring(
                    if dark { 0xffffff1a } else { 0x1018281a },
                    2. * amount,
                ))
            })
            .when(borderless, |d| d.border_0().bg(rgb(p.stage)))
            .when(borderless && self.on_field, |d| d.bg(rgba(0)))
            .when(self.disabled && self.inline.is_none(), |d| d.opacity(0.5))
            .child(
                div()
                    .px(px(if composer { 14. } else { 12. }))
                    .pt(px(if composer { 12. } else { 10. }))
                    .pb(px(if composer { 6. } else { 10. }))
                    .when(borderless && !composer, |d| d.p_0())
                    .when(self.leading_icon, |d| d.pl(px(40.)))
                    .child(field),
            );
        let mut menu = None;
        if !options.is_empty() {
            let active = self.active % options.len();
            menu = Some(
                div()
                    .id("suggestions")
                    .role(Role::ListBox)
                    .aria_label(if !self.documents.is_empty() {
                        "Suggestions"
                    } else if options[0].starts_with('#') {
                        "Presets"
                    } else {
                        "Commands and skills"
                    })
                    .track_scroll(&self.suggestion_scroll)
                    .w_full()
                    .max_h(px(208.))
                    .overflow_y_scroll()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(if dark { 0x3f3f46 } else { p.line }))
                    .shadow(crate::theme::shadow_sm())
                    .bg(rgb(if dark { 0x27272a } else { 0xffffff }))
                    .children(options.into_iter().enumerate().map(|(i, item)| {
                        let label = self
                            .documents
                            .iter()
                            .find(|(id, _)| *id == item)
                            .map_or_else(|| item.clone(), |(_, title)| format!("#{title}"));
                        let (description, hint) =
                            self.descriptions.get(&item).cloned().unwrap_or_default();
                        button(
                            i,
                            label.clone(),
                            p,
                            cx.listener(move |v, _, w, cx| v.choose(item.clone(), w, cx)),
                        )
                        .rounded(px(0.))
                        .role(Role::ListBoxOption)
                        .aria_selected(i == active)
                        .on_hover(cx.listener(move |v, inside, _, cx| {
                            if *inside && v.active != i {
                                v.active = i;
                                cx.notify()
                            }
                        }))
                        .when(i == active, |d| {
                            d.bg(rgb(if dark { 0x353539 } else { 0xf3f4f6 }))
                        })
                        .px(px(12.))
                        .h(px(30.))
                        .gap(px(8.))
                        .w_full()
                        .child(
                            text(label, 12., 18., p.ink)
                                .font_weight(FontWeight::BOLD)
                                .truncate(),
                        )
                        .child(
                            text(description, 11., 16.5, p.quiet)
                                .font_weight(FontWeight::MEDIUM)
                                .flex_1()
                                .min_w_0()
                                .truncate(),
                        )
                        .when(!hint.is_empty(), |d| match hint.as_str() {
                            "Workspace preset" => {
                                d.child(icon(crate::icons::WORKSPACE_ICON, 14., p.muted))
                            }
                            "Account preset" => d.child(icon(crate::icons::PERSON, 14., p.muted)),
                            TEAM_SKILL => d.child(icon(crate::icons::TEAM, 14., p.muted)).child(
                                text("skill", 10., 15., p.muted).font_weight(FontWeight::MEDIUM),
                            ),
                            _ => d.child(
                                text(hint, 10., 15., p.muted)
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate(),
                            ),
                        })
                    })),
            )
        }
        if composer {
            let send = icon(
                r#"<path stroke-width="2.5" d="M5 10l7-7m0 0l7 7m-7-7v18"/>"#,
                14.,
                p.stage,
            );
            let enabled = self.can_submit();
            let action = if enabled {
                button(
                    "send",
                    self.send_label,
                    p,
                    cx.listener(|this, _, _, cx| this.submit(cx)),
                )
            } else {
                div()
                    .id("send")
                    .role(Role::Button)
                    .aria_label(self.send_label)
                    .aria_description("Disabled")
                    .a11y_synthetic_children(crate::rows::disabled)
                    .opacity(0.3)
            };
            root = root.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .pt(px(4.))
                    .pb(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_wrap()
                            .when(!self.attachments.is_empty(), |d| d.pb(px(30.)))
                            .gap(px(8.))
                            .children(self.attachments.iter().enumerate().map(|(i, file)| {
                                button(
                                    ("remove", i),
                                    format!("Remove {file}"),
                                    p,
                                    cx.listener(move |v, _, _, cx| {
                                        if !v.disabled {
                                            cx.emit(EditorEvent::RemoveAttachment(i))
                                        }
                                    }),
                                )
                                .border_1()
                                .border_color(rgb(p.rail))
                                .px(px(6.))
                                .min_w_0()
                                .child(text(format!("{file} ×"), 12., 22., p.quiet).truncate())
                            })),
                    )
                    .child(
                        action
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .size(px(24.))
                            .bg(rgb(p.accent))
                            .child(send),
                    ),
            )
        }
        if let Some(menu) = menu {
            if composer && self.documents.is_empty() {
                return div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(menu)
                    .child(root);
            }
            return root.child(menu);
        }
        root
    }
}

#[cfg(test)]
#[gpui::test]
fn task_preset_replaces_only_the_current_word(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        Editor::new(Mode::TextArea(4), "Instructions", crate::theme::LIGHT, cx)
    });
    cx.update(|w, app| {
        view.update(app, |v, cx| {
            v.replace_text_in_range(None, "Plan #Rev", w, cx);
            assert!(v.options().is_empty());
            v.presets.push(("#review".into(), "Check\n✓".into()));
            assert_eq!(v.options(), ["#review"]);
            v.choose("#review".into(), w, cx);
            assert_eq!(v.value(), "Plan Check\n✓");
            v.buffer.history(false);
            assert_eq!(v.value(), "Plan #Rev");
        })
    });
}

#[cfg(test)]
#[gpui::test]
fn typing_over_a_word_keeps_what_follows(cx: &mut TestAppContext) {
    let (view, cx) =
        cx.add_window_view(|_, cx| Editor::new(Mode::Composer, "Note", crate::theme::LIGHT, cx));
    cx.update(|_, app| {
        view.update(app, |v, cx| {
            v.set_value("ask @no about this", cx);
            v.select(7, false);
            assert_eq!(v.selection(), 7..7);
            v.type_over(4..v.selection().start, "@north ", cx);
            assert_eq!(v.value(), "ask @north  about this");
            assert_eq!(v.selection(), 11..11);
            v.disabled = true;
            v.type_over(0..3, "", cx);
            assert_eq!(v.value(), "ask @north  about this");
        })
    });
}

#[cfg(test)]
#[gpui::test]
fn input_connection(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|w, cx| {
        let mut editor = Editor::new(Mode::Composer, "Message", crate::theme::LIGHT, cx);
        editor.candidates = vec!["@A".into(), "/help".into()];
        w.focus(&editor.handle, cx);
        editor
    });
    cx.simulate_resize(size(px(300.), px(340.)));
    cx.update(|w, app| {
        view.update(app, |v, cx| {
            assert!(!v.can_submit());
            v.replace_text_in_range(None, "👩‍💻\r\n", w, cx);
            v.replace_and_mark_text_in_range(None, "ni", Some(1..2), w, cx);
            assert_eq!(v.selected_text_range(false, w, cx).unwrap().range, 7..8);
            assert_eq!(v.marked_text_range(w, cx), Some(6..8));
            v.replace_and_mark_text_in_range(None, "に", None, w, cx);
            v.unmark_text(w, cx);
            assert_eq!(v.value(), "👩‍💻\nに");
            assert_eq!(v.text_for_range(0..5, &mut None, w, cx).unwrap(), "👩‍💻");
            assert!(v.replace(Some(0..1), "", cx).is_none());
            v.buffer.history(false);
            assert_eq!(v.value(), "👩‍💻\n");
            v.replace_text_in_range(None, "/h", w, cx);
            assert_eq!(v.options(), ["/help"]);
            v.choose("/help".into(), w, cx);
            assert!(v.can_submit());
        })
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.update(|w, app| {
        view.update(app, |v, cx| {
            assert_eq!(v.rows.len(), 2);
            let b = v.bounds_for_range(6..6, v.bounds, w, cx).unwrap();
            assert_eq!(b.top(), v.bounds.top() + px(LINE));
            assert_eq!(v.character_index_for_point(b.origin, w, cx), Some(6));
            v.mode = Mode::TextArea(8);
            assert_eq!(v.line_height(), 22.75);
            v.textarea_line_height = 20.;
            assert_eq!(v.line_height(), 20.);
            assert_eq!(v.position(v.rows[1].range.start).y, px(20.));
            v.code_face = Some(crate::fonts::system_mono());
            assert_eq!(v.line_height(), 19.5);
            assert_eq!(
                rows(
                    "ab\ncd",
                    px(240.),
                    v.mode,
                    v.code_face,
                    v.inline,
                    0.,
                    v.palette.button,
                    w,
                    cx
                )
                .len(),
                2
            );
            v.code_face = None;
            v.inline = Some(Inline {
                size: 24.,
                weight: FontWeight::BLACK,
                line: 33.,
                height: 33.,
            });
            assert_eq!(v.line_height(), 33.);
            let shaped = rows(
                "Title",
                px(300.),
                Mode::Field,
                None,
                v.inline,
                0.,
                v.palette.button,
                w,
                cx,
            );
            assert_eq!(shaped[0].line.font_size, px(24.));
            let tracked = rows(
                "Title",
                px(300.),
                Mode::Field,
                None,
                v.inline,
                -0.5,
                v.palette.button,
                w,
                cx,
            );
            let end = tracked[0].x(5);
            assert_eq!(end, shaped[0].x(5) - px(2.5));
            assert_eq!(tracked[0].hit(end), 5);
            v.inline = None;
            v.set_value("a\r\nb", cx);
            assert_eq!(v.value(), "a\nb");
            v.mode = Mode::Field;
            v.set_value("a\nb", cx);
            assert_eq!(v.value(), "a b");
            v.disabled = true;
            assert!(!v.can_submit());
            assert!(v.replace(None, "x", cx).is_none());
        })
    });
}

#[cfg(test)]
#[gpui::test]
fn composer_sends_only_with_the_command_key(cx: &mut TestAppContext) {
    let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = sent.clone();
    let (view, cx) = cx.add_window_view(|w, cx| {
        let mut editor = Editor::new(Mode::Composer, "Message", crate::theme::LIGHT, cx);
        editor.set_value("first", cx);
        w.focus(&editor.handle, cx);
        editor
    });
    cx.update(|_, app| {
        app.subscribe(&view, move |_, event, _| {
            if let EditorEvent::Submit(text) = event {
                seen.borrow_mut().push(text.clone())
            }
        })
        .detach();
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_keystrokes("enter");
    assert!(sent.borrow().is_empty());
    view.read_with(cx, |v, _| assert_eq!(v.value(), "first\n"));
    cx.simulate_keystrokes("shift-enter");
    view.read_with(cx, |v, _| assert_eq!(v.value(), "first\n\n"));
    cx.simulate_keystrokes("ctrl-enter");
    cx.simulate_keystrokes("cmd-enter");
    assert_eq!(*sent.borrow(), ["first\n\n", "first\n\n"]);
}

#[cfg(test)]
#[gpui::test]
fn centered_secret_uses_the_same_origin_for_hits_and_caret(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|w, cx| {
        let mut field = Editor::secret("Token", crate::theme::LIGHT, cx);
        field.centered = true;
        field.set_value("éa", cx);
        w.focus(&field.handle, cx);
        field
    });
    cx.simulate_resize(size(px(320.), px(64.)));
    for _ in 0..2 {
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }
    cx.update(|w, app| {
        view.update(app, |v, cx| {
            let left = v.bounds_for_range(0..0, v.bounds, w, cx).unwrap().left();
            let right = v.bounds_for_range(2..2, v.bounds, w, cx).unwrap().left();
            assert!(((left + right) / 2. - v.bounds.center().x).abs() < px(1.));
            assert_eq!(v.hit(point(left, v.bounds.top())), 0);
            assert_eq!(v.hit(point(right, v.bounds.top())), 3);
            v.set_value(&"x".repeat(100), cx);
        })
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.update(|_, app| assert!(view.read(app).scroll.x >= px(0.)));
}
