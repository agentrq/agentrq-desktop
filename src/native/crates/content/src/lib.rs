// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Immutable parsed documents and local interaction state. Hosts resolve media
//! and handle navigation, never pass untrusted paths directly to the OS.
pub mod activity;
pub mod card;
mod code;
pub mod diagram;
pub mod diff;
mod icons;
mod markdown;
pub mod preview;
mod toolbar;
use gpui::{prelude::*, *};
pub use markdown::*;
use std::{cell::RefCell, ops::Range, rc::Rc};
pub use toolbar::{Quote, appended_quote, quote_text};
use ui::scale::px;
use ui::theme::{Palette, face};

/// An interaction for the owning window to handle.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    AttachmentPreview {
        language: String,
        source: String,
    },
    Source(bool),
    Inspect(String),
    Decide {
        id: String,
        answer: activity::Decision,
    },
    Card(card::Interaction),
    Media(String),
    Link(String),
}
/// Dispatch a content interaction in its originating window.
pub type SendAction = Rc<dyn Fn(Action, &mut Window, &mut App)>;
/// Resolve a permitted image reference to a native source.
pub type ResolveImage = Rc<dyn Fn(&str) -> Option<ImageSource>>;
/// Host callbacks and persistent interaction state for one content view.
#[derive(Clone)]
pub struct View {
    text_system: std::sync::Arc<TextSystem>,
    editors: Rc<RefCell<card::Editors>>,
    clocks: Rc<RefCell<card::Clocks>>,
    /// The card field the keyboard is in.
    focused: Rc<RefCell<Option<(String, String)>>>,
    touched: Rc<RefCell<std::collections::HashSet<(String, String)>>>,
    dialog: card::DialogSlot,
    tabs: Rc<RefCell<std::collections::HashMap<usize, usize>>>,
    raw: Rc<RefCell<std::collections::HashSet<usize>>>,
    zoom: Rc<RefCell<std::collections::HashMap<usize, i8>>>,
    pub palette: Palette,
    pub send: SendAction,
    pub image: ResolveImage,
    /// Deferred, host-owned loading and preview for markdown attachments.
    pub inline_image: Option<Rc<dyn Fn(&str, &str) -> AnyElement>>,
    /// Attachment names and server URLs belonging to the enclosing message.
    pub media: Vec<(String, String)>,
    pub conversation: bool,
    /// Use the 13px Markdown scale of the workspace memory and skill readers.
    pub workspace_document: bool,
    pub pano: bool,
    pub clock24: bool,
    pub audio: Option<Rc<dyn Fn(&str, Palette) -> Option<AnyElement>>>,
    pub poster: Option<Rc<dyn Fn(&str) -> Option<AnyElement>>>,
    /// Whether selected text gets a toolbar to copy it, and `quote` to reply
    /// with it.
    pub tools: bool,
    pub quote: Option<Quote>,
    /// Told when the toolbar copied the selection.
    pub copied: Option<Rc<dyn Fn(&mut App)>>,
    focus: FocusHandle,
    selection: Rc<RefCell<Selection>>,
}
#[derive(Clone, Copy, PartialEq)]
enum Source {
    Markdown(u64),
    Plain(&'static str),
}
#[derive(Default)]
struct Selection {
    anchor: usize,
    end: usize,
    drag: bool,
    origin: Range<usize>,
    clicks: usize,
    /// One view draws several documents, which share its focus: the offsets
    /// are in this one, and so is the text a copy takes.
    document: Option<Source>,
    text: Rc<Copyable>,
    /// Where a finished selection ends, from the document's own corner, and
    /// how tall that line is: the toolbar goes under it. None while dragging.
    tools: Option<(Point<f32>, f32)>,
}
/// Where each line of a document was drawn, by the offset it starts at.
type Layouts = Rc<Vec<(usize, TextLayout)>>;
thread_local! {
    /// The view whose selection is the page's one: another view's is not shown.
    static SELECTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
fn select_in(view: &Rc<RefCell<Selection>>) {
    SELECTED.set(Rc::as_ptr(view) as usize)
}
fn selected_in(view: &Rc<RefCell<Selection>>) -> bool {
    SELECTED.get() == Rc::as_ptr(view) as usize
}
/// A drawn document's text, and the ranges of it that are controls.
#[derive(Default)]
struct Copyable {
    plain: String,
    controls: Vec<Range<usize>>,
    /// The lines as they were drawn, and the document's own corner.
    lines: Layouts,
    corner: Rc<std::cell::Cell<Point<Pixels>>>,
}
impl Selection {
    /// Puts the toolbar under the end of a finished selection.
    fn offer(&mut self) {
        self.tools = None;
        let range = self.range();
        if selected_text(&self.text.plain, range.clone(), &self.text.controls)
            .trim()
            .is_empty()
        {
            return;
        }
        let last = self.text.lines.iter().filter(|(at, _)| *at < range.end);
        let Some((start, layout)) = last.max_by_key(|l| l.0) else {
            return;
        };
        let end = (range.end - start).min(layout.len());
        let origin = self.text.corner.get();
        if let Some(at) = layout.position_for_index(end) {
            let end = point(
                ui::scale::units(at.x - origin.x),
                ui::scale::units(at.y - origin.y),
            );
            self.tools = Some((end, ui::scale::units(layout.line_height())));
        }
    }
    /// Moves the free end of the selection as an arrow key does.
    fn step(&mut self, key: &str, word: bool) -> bool {
        let text = &self.text.plain;
        let at = text.floor_char_boundary(self.end.min(text.len()));
        let next = |i: usize| text[i..].chars().next().map(|c| i + c.len_utf8());
        let previous = |i: usize| text[..i].chars().next_back().map(|c| i - c.len_utf8());
        let mut to = match key {
            "left" => previous(at),
            "right" => next(at),
            "home" => Some(0),
            "end" => Some(text.len()),
            _ => return false,
        }
        .unwrap_or(at);
        if word && matches!(key, "left" | "right") {
            let forward = key == "right";
            let blank = |i: usize| {
                let c = if forward {
                    text[i..].chars().next()
                } else {
                    text[..i].chars().next_back()
                };
                c.map(|c| c.is_whitespace())
            };
            // Over the spaces, then to the end of the word.
            for spaces in [true, false] {
                while blank(to) == Some(spaces) {
                    to = if forward { next(to) } else { previous(to) }.unwrap_or(to);
                }
            }
        }
        self.end = to;
        true
    }
    fn extend(&mut self, at: usize, cx: &App) {
        let end = ui::editor::click_range(&self.text.plain, at, self.clicks);
        (self.anchor, self.end) = if end.start < self.origin.start {
            (self.origin.end, end.start)
        } else {
            (self.origin.start, end.end)
        };
        #[cfg(target_os = "linux")]
        if !self.range().is_empty() {
            let value = selected_text(&self.text.plain, self.range(), &self.text.controls);
            cx.write_to_primary(ClipboardItem::new_string(value))
        }
    }
    fn range(&self) -> Range<usize> {
        self.anchor.min(self.end)..self.anchor.max(self.end)
    }
}
impl View {
    fn run_font(&self, mono: bool, weight: u16) -> Font {
        let mut font = face(mono, weight);
        if mono {
            font.family = ui::fonts::system_mono().into();
        }
        font
    }
    /// Create an independent view with the given palette and action handler.
    pub fn new(palette: Palette, send: SendAction, cx: &mut App) -> Self {
        Self {
            text_system: cx.text_system().clone(),
            palette,
            send,
            dialog: Default::default(),
            tabs: Default::default(),
            editors: Default::default(),
            clocks: Default::default(),
            focused: Default::default(),
            touched: Default::default(),
            raw: Default::default(),
            zoom: Default::default(),
            conversation: false,
            workspace_document: false,
            pano: false,
            clock24: true,
            audio: None,
            poster: None,
            tools: false,
            quote: None,
            copied: None,
            image: Rc::new(|_| None),
            inline_image: None,
            media: vec![],
            focus: cx.focus_handle(),
            selection: Default::default(),
        }
    }
}
fn copy_target(link: &str) -> String {
    if let Some((scheme, name)) = link.split_once(':') {
        if scheme.eq_ignore_ascii_case("memory") {
            return name.trim_start_matches('/').trim().to_lowercase();
        }
        if scheme.eq_ignore_ascii_case("file")
            && let Ok(url) = url::Url::parse(link)
            && url.host_str().is_none_or(|host| host == "localhost")
        {
            let path = percent_encoding::percent_decode_str(url.path())
                .decode_utf8()
                .unwrap_or_else(|_| url.path().into());
            // A drive letter gets a leading slash in a file URL on every platform.
            if let [b'/', drive, b':', ..] = path.as_bytes()
                && drive.is_ascii_alphabetic()
            {
                return path[1..].to_owned();
            }
            return path.into_owned();
        }
    }
    link.to_owned()
}

fn table_text(rows: &[Vec<Line>]) -> String {
    let mut text = String::new();
    for (r, row) in rows.iter().enumerate() {
        if r > 0 {
            text.push('\n');
        }
        for (j, cell) in row.iter().enumerate() {
            if j > 0 {
                text.push('\t');
            }
            text.push_str(&cell.text);
        }
    }
    text
}

#[std::prelude::v1::test]
fn table_copy_keeps_empty_cells_and_rows() {
    let rows = [
        vec![Line::plain("a"), Line::default()],
        vec![],
        vec![Line::default(), Line::plain("é")],
    ];
    assert_eq!(table_text(&rows), "a\t\n\n\té");
    assert_eq!(table_text(&[]), "");
}

// A full-width table distributes extra space in proportion to each
// column's widest cell, including padding and the inner vertical rules.
fn table_widths(rows: &[Vec<Line>], system: &std::sync::Arc<TextSystem>) -> Vec<f32> {
    let text = WindowTextSystem::new(system.clone());
    let mut widths = vec![0_f32; rows.iter().map(Vec::len).max().unwrap_or_default()];
    for (r, row) in rows.iter().enumerate() {
        for (j, (cell, width)) in row.iter().zip(&mut widths).enumerate() {
            let mut run = TextStyle::default().to_run(cell.text.len());
            run.font = face(false, if r == 0 { 500 } else { 400 });
            let layout = text.layout_line(cell.text.clone(), px(12.88), &[run], None);
            let padding = 2. * 11.59 + f32::from(j > 0);
            *width = width.max(ui::scale::units(layout.width) + padding);
        }
    }
    let total: f32 = widths.iter().sum();
    for width in &mut widths {
        *width /= total;
    }
    widths
}

#[cfg(all(test, target_os = "linux"))]
#[std::prelude::v1::test]
fn table_columns_share_the_widest_cell_across_rows() {
    let cx = ui::headless::context();
    let mut rows = vec![
        vec![Line::plain("Step"), Line::plain("Owner")],
        vec![Line::plain("Notes"), Line::plain("Lin")],
    ];
    let widths = table_widths(&rows, cx.text_system());
    assert!(widths[0] < widths[1]);
    assert!((widths.iter().sum::<f32>() - 1.).abs() < 0.001);
    rows.push(vec![Line::plain("A substantially longer task")]);
    assert!(table_widths(&rows, cx.text_system())[0] > 0.7);
    assert!(table_widths(&[], cx.text_system()).is_empty());
}

struct Page<'a> {
    view: &'a View,
    /// The selection, when it is in this document.
    selected: Range<usize>,
    plain: String,
    layouts: Vec<(usize, TextLayout)>,
    controls: Vec<Range<usize>>,
}
impl Page<'_> {
    fn text(&mut self, line: &Line, weight: u16, color: u32, sep: &str) -> AnyElement {
        if !self.plain.is_empty() {
            self.plain.push_str(sep)
        }
        let offset = self.plain.len();
        let mut display = String::with_capacity(line.text.len());
        let mut targets = vec![];
        let sel = self.selected.clone();
        let mut runs = Vec::with_capacity(line.runs.len());
        let mut links = vec![];
        let mut urls = vec![];
        for (idx, (r, s)) in line.runs.iter().enumerate() {
            let start = display.len();
            display.push_str(&line.text[r.clone()]);
            let mut font = self
                .view
                .run_font(s.mono, if s.bold { 700 } else { weight });
            if s.italic {
                font.style = FontStyle::Italic
            }
            if let Some(link) = &s.link {
                links.push(start..display.len());
                urls.push(link.clone());
                if idx == 0 || line.runs[idx - 1].1.link.as_ref() != Some(link) {
                    targets.push((start, false, link.clone()));
                }
            }
            let mut x = offset + start;
            let end = offset + display.len();
            for y in [sel.start.min(end), sel.end.min(end), end] {
                // An update may leave an offset inside a character.
                let y = offset + display.floor_char_boundary(y.saturating_sub(offset));
                if y <= x {
                    continue;
                }
                runs.push(TextRun {
                    len: y - x,
                    font: font.clone(),
                    // Selected text is black on yellow in either theme, as in the web.
                    color: rgb(if sel.contains(&x) {
                        0x000000
                    } else {
                        s.colors.map_or(color, |pair| {
                            pair[usize::from(self.view.palette.stage == ui::theme::DARK.stage)]
                        })
                    })
                    .into(),
                    background_color: if sel.contains(&x) {
                        Some(rgb(0xfef08a).into())
                    } else if s.mono && s.colors.is_none() {
                        Some(rgb(self.view.palette.hover).into())
                    } else {
                        None
                    },
                    underline: s.link.as_ref().map(|_| UnderlineStyle {
                        thickness: px(1.),
                        ..Default::default()
                    }),
                    strikethrough: s.strike.then(|| StrikethroughStyle {
                        thickness: px(1.),
                        color: None,
                    }),
                });
                x = y;
            }
            let last_link = s.link.is_some()
                && line.runs.get(idx + 1).and_then(|r| r.1.link.as_ref()) != s.link.as_ref();
            if last_link
                || (s.inline && s.link.is_none() && !line.text[r.clone()].trim().is_empty())
            {
                let at = display.len();
                // Reserve a nonbreaking inline box. Exclude this range from clipboard text.
                display.push_str("\u{a0}\u{2003}\u{2009}");
                self.controls.push(offset + at..offset + display.len());
                let value = s
                    .link
                    .as_ref()
                    .map_or_else(|| line.text[r.clone()].to_owned(), |link| copy_target(link));
                targets.push((at, true, value));
                runs.push(TextRun {
                    len: display.len() - at,
                    font: self.view.run_font(false, 400),
                    color: rgb(color).into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                });
            }
        }
        self.plain.push_str(&display);
        let text = StyledText::new(display).with_runs(runs);
        let layout = text.layout().clone();
        self.layouts.push((offset, layout.clone()));
        if targets.is_empty() {
            return text.into_any_element();
        }
        let send = self.view.send.clone();
        let content = if links.is_empty() {
            text.into_any_element()
        } else {
            InteractiveText::new(("link", offset), text)
                .on_click(links, move |i, w, cx| {
                    send(Action::Link(urls[i].clone()), w, cx);
                })
                .into_any_element()
        };
        let mut container = div().relative().child(content);
        let p = self.view.palette;
        for (at, copy, value) in targets {
            let id = ("inline-action", offset + at);
            if !copy {
                let send = self.view.send.clone();
                let label = format!("Open {value}");
                // No pointer rectangle over the text. Only keyboard focus reveals this label.
                container = container.child(
                    ui::scale::target(div(), id)
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_0()
                        .overflow_hidden()
                        .role(Role::Link)
                        .aria_label(label.clone())
                        .focusable()
                        .tab_stop(true)
                        .bg(rgb(p.stage))
                        .text_color(rgb(p.ink))
                        .focus_visible(|s| ui::rows::focus_ring(s.w_auto().h_auto()))
                        .on_key_down(move |e, w, cx| {
                            if e.keystroke.modifiers == Modifiers::default()
                                && matches!(e.keystroke.key.as_str(), "enter" | "space")
                            {
                                send(Action::Link(value.clone()), w, cx);
                                cx.stop_propagation()
                            }
                        })
                        .child(label),
                );
                continue;
            }
            // The text is prepainted first, so wrapped positions are final. Lay out a
            // real button here instead of hit-testing the byte index of a space.
            let layout = layout.clone();
            container = container.child(
                canvas(
                    move |_, w, cx| {
                        let pt = layout.position_for_index(at)?;
                        let pos =
                            point(pt.x + px(2.), pt.y + (layout.line_height() - px(17.)) * 0.5);
                        let mut button = ui::copy::button(id, format!("Copy {value}"), value, p)
                            .ink(color)
                            .inline()
                            .into_any_element();
                        let space = AvailableSpace::Definite(px(17.));
                        button.prepaint_as_root(pos, size(space, space), w, cx);
                        Some(button)
                    },
                    |_, button, w, cx| {
                        if let Some(mut button) = button {
                            button.paint(w, cx)
                        }
                    },
                )
                .absolute()
                .inset_0(),
            );
        }
        container.into_any_element()
    }
    fn table(&mut self, rows: &[Vec<Line>], i: usize) -> AnyElement {
        let p = self.view.palette;
        let widths = table_widths(rows, &self.view.text_system);
        let chat = self.view.conversation;
        let paper = self.view.pano && p.stage != ui::theme::DARK.stage;
        let dark = p.stage == ui::theme::DARK.stage;
        let edge = if !chat {
            p.line
        } else if dark {
            0x27272a
        } else {
            0xe0e0e0
        };
        let mut table = div()
            .when(paper, |d| {
                d.rounded(px(12.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgba(0x0000001a))
                    .bg(rgba(0xffffff73))
            })
            .when(chat, |d| {
                d.rounded(px(12.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(edge))
                    .bg(rgb(if dark { 0x111113 } else { 0xf8f8f8 }))
            })
            .w_full()
            .min_w(px(widths.len() as f32 * 100.))
            .text_size(px(12.88))
            .line_height(px(21.25));
        for (r, row) in rows.iter().enumerate() {
            let mut tr = div().flex().w_full().when(r == 0, |d| {
                // GPUI clips to a rectangle, so the fill rounds its own corners
                // inside the 1 px border.
                d.when(chat, |d| d.rounded_t(px(11.))).bg(rgb(if !chat {
                    p.hover
                } else if dark {
                    0x1a1a1d
                } else {
                    0xefeff0
                }))
            });
            for (j, (line, width)) in row.iter().zip(&widths).enumerate() {
                let mut td = div()
                    .w(relative(*width))
                    .min_w_0()
                    .px(px(11.59))
                    .py(px(if chat { 6.4 } else { 7.73 }))
                    .border_color(rgb(edge))
                    .when(j > 0, |d| d.border_l_1())
                    .when(r + 1 < rows.len(), |d| d.border_b_1());
                td = td.child(self.text(
                    line,
                    if r == 0 { 500 } else { 400 },
                    if r == 0 { p.quiet } else { p.ink },
                    if j == 0 { "\n" } else { "\t" },
                ));
                tr = tr.child(td)
            }
            table = table.child(tr)
        }
        let value = table_text(rows);
        div()
            .relative()
            .group("markdown-table")
            .child(div().id(("table", i)).overflow_x_scroll().child(table))
            .child(
                div()
                    .id(("table-actions", i))
                    .opacity(0.)
                    .group_hover("markdown-table", |s| s.opacity(1.))
                    .in_focus(|s| s.opacity(1.))
                    .child(
                        ui::copy::button(("copy-table", i), "Copy table", value, p).size(px(24.)),
                    )
                    .absolute()
                    .right(px(5.))
                    .top(px(4.))
                    .size(px(24.)),
            )
            .into_any_element()
    }
}
fn heading_size(level: u8, workspace_document: bool) -> f32 {
    // The settings readers use 1.3, 1.15, 1.05 and 1em on a 13px base.
    let sizes = if workspace_document {
        [16.9, 14.95, 13.65, 13.]
    } else {
        [18.2, 16.35, 14.7, 14.]
    };
    match level {
        1..=3 => sizes[usize::from(level - 1)],
        _ => sizes[3],
    }
}

#[std::prelude::v1::test]
fn workspace_headings_follow_the_reader_without_resizing_other_documents() {
    assert_eq!(
        [1, 2, 3, 4, 5, 6].map(|n| heading_size(n, true)),
        [16.9, 14.95, 13.65, 13., 13., 13.]
    );
    assert_eq!(
        [1, 2, 3, 4].map(|n| heading_size(n, false)),
        [18.2, 16.35, 14.7, 14.]
    );
}

impl Document {
    /// Render the document with the default fenced code controls.
    pub fn view(&self, v: &View) -> Div {
        self.view_with_code(v, |_, _| None)
    }

    /// A host can render a fenced block in place. Unrecognized blocks stay copyable code.
    pub fn view_with_code(
        &self,
        v: &View,
        mut render: impl FnMut(&str, &str) -> Option<Div>,
    ) -> Div {
        let p = v.palette;
        let id = Source::Markdown(self.id);
        let mut page = Page::new(v, id);
        let mut root = div()
            .w_full()
            .track_focus(&v.focus)
            .text_color(rgb(p.ink))
            .text_size(px(if v.conversation { 13. } else { 14. }))
            .line_height(px(if v.conversation { 21.45 } else { 23.1 }))
            .cursor_text();
        let mut bottom: f32 = 0.;
        for (i, (_, b)) in self.blocks.iter().enumerate() {
            let mut row = div().w_full();
            let (mut top, mut after) = (7.7, 7.7);
            let mut weight = 400;
            let mut show_label = true;
            let mut body = &b.line;
            let unmarked;
            match &b.kind {
                Kind::Heading(n) => {
                    let size = heading_size(*n, v.workspace_document);
                    top = size;
                    after = size * 0.4;
                    weight = 700;
                    row = row.text_size(px(size)).line_height(px(size * 1.3))
                }
                Kind::Rule => row = row.border_t_1().border_color(rgb(p.line)),
                Kind::Table(rows) => {
                    top = 10.5;
                    after = top;
                    row = row.child(page.table(rows, i))
                }
                Kind::Image(url) => {
                    if let Some(src) = (v.image)(url) {
                        show_label = false;
                        row = row.child(img(src).max_w_full().rounded(px(4.)))
                    } else if let Some(resolve) = &v.inline_image {
                        show_label = false;
                        row = row.child(
                            div()
                                .id(("markdown-picture", i))
                                .child(resolve(url, &b.line.text)),
                        )
                    }
                }
                Kind::Code(lang) => {
                    top = 10.5;
                    after = top;
                    row = match render(lang, &b.line.text) {
                        Some(card) => row.child(card.id(("embedded", i))),
                        None => page.code(i, lang, &b.line, b.formatted.as_ref()),
                    }
                }
                _ => {}
            }
            if b.indent > 0 {
                top = if i > 0 && self.blocks[i - 1].1.indent > 0 {
                    3.5
                } else {
                    7.
                };
                after = if self
                    .blocks
                    .get(i + 1)
                    .is_some_and(|(_, next)| next.indent > 0)
                {
                    3.5
                } else {
                    7.
                };
                let indent = 21. * b.indent as f32;
                if let Some((marker, rest)) = b.line.list_item() {
                    unmarked = rest;
                    body = &unmarked;
                    // List markers sit outside the wrapping box, including multi-digit numbers.
                    row = row.flex().child(
                        div()
                            .w(px(indent))
                            .flex_none()
                            .text_right()
                            .whitespace_nowrap()
                            .child(page.text(&marker, weight, p.ink, "\n")),
                    );
                } else {
                    row = row.pl(px(indent));
                }
            }
            if b.quote > 0 {
                top = 8.4;
                after = top;
                row = row
                    .border_l(px(3.))
                    .border_color(rgb(0xd1d5db))
                    .pl(px(11.9 * b.quote as f32))
                    .py(px(4.2))
            }
            if show_label && !b.line.text.is_empty() && !matches!(b.kind, Kind::Code(_)) {
                let item = page.text(
                    body,
                    weight,
                    if b.quote > 0 { 0x6b7280 } else { p.ink },
                    if std::ptr::eq(body, &b.line) {
                        "\n"
                    } else {
                        ""
                    },
                );
                row = row.child(div().flex_1().min_w_0().child(item))
            }
            if i != 0 {
                row = row.mt(px(bottom.max(top)))
            }
            bottom = after;
            root = if let Kind::Heading(level) = &b.kind {
                root.child(
                    row.id(("heading", i))
                        .role(Role::Heading)
                        .aria_level(*level as usize)
                        .aria_label(b.line.text.clone()),
                )
            } else {
                root.child(row)
            };
        }
        page.selectable(id, root)
    }
}
impl View {
    /// Whether the selected text this view offers its toolbar on is here.
    pub fn offering(&self) -> bool {
        selected_in(&self.selection) && self.selection.borrow().tools.is_some()
    }
    /// Give the literal parts of a message the same selection behavior as its rendered body.
    pub fn plain(&self, part: &'static str, text: &str, ink: u32) -> Div {
        let id = Source::Plain(part);
        let mut page = Page::new(self, id);
        let body = page.text(&Line::plain(text), 400, ink, "");
        page.selectable(id, div().track_focus(&self.focus).cursor_text().child(body))
    }
}
impl<'a> Page<'a> {
    fn new(view: &'a View, id: Source) -> Self {
        let selection = view.selection.borrow();
        Self {
            view,
            selected: if selection.document == Some(id) && selected_in(&view.selection) {
                selection.range()
            } else {
                0..0
            },
            plain: String::new(),
            layouts: vec![],
            controls: vec![],
        }
    }
    fn selectable(self, id: Source, root: Div) -> Div {
        let v = self.view;
        let layouts = Rc::new(self.layouts);
        // The document's own corner, which the toolbar is placed from.
        let corner = Rc::new(std::cell::Cell::new(Point::<Pixels>::default()));
        let text = Rc::new(Copyable {
            plain: self.plain,
            controls: self.controls,
            lines: layouts.clone(),
            corner: corner.clone(),
        });
        let drawn_lines = layouts.clone();
        let hit = move |pos: Point<Pixels>| {
            let mut nearest = (f32::MAX, 0);
            for (start, l) in drawn_lines.iter() {
                let b = l.bounds();
                let dx = (b.left() - pos.x).max(pos.x - b.right()).max(px(0.));
                let dy = (b.top() - pos.y).max(pos.y - b.bottom()).max(px(0.));
                let dist = f32::from(dx) + f32::from(dy) * 100.;
                if dist < nearest.0 {
                    nearest = (
                        dist,
                        start + l.index_for_position(pos).unwrap_or_else(|n| n),
                    )
                }
            }
            nearest.1
        };
        let focus = v.focus.clone();
        let s = v.selection.clone();
        let down = s.clone();
        let drag = s.clone();
        let up = s.clone();
        let out = s.clone();
        let away = s.clone();
        let begin = hit.clone();
        let quoting = v.quote.is_some();
        let drawn = corner.clone();
        let mut root = root
            .relative()
            .child(
                canvas(
                    move |bounds, _, _| drawn.set(bounds.origin),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .on_mouse_down(MouseButton::Left, move |e, w, cx| {
                focus.focus(w, cx);
                let anchor = begin(e.position);
                let origin = ui::editor::click_range(&text.plain, anchor, e.click_count);
                select_in(&down);
                let mut selection = down.borrow_mut();
                *selection = Selection {
                    anchor,
                    end: anchor,
                    clicks: e.click_count,
                    origin,
                    drag: true,
                    document: Some(id),
                    text: text.clone(),
                    tools: None,
                };
                selection.extend(anchor, cx);
                w.refresh()
            })
            .on_mouse_move(move |e, w, cx| {
                let mut selection = drag.borrow_mut();
                if selection.drag
                    && selection.document == Some(id)
                    && e.pressed_button == Some(MouseButton::Left)
                {
                    selection.extend(hit(e.position), cx);
                    w.refresh()
                }
            })
            .on_mouse_up(MouseButton::Left, move |_, w, _| {
                let mut selection = up.borrow_mut();
                if selection.drag && selection.document == Some(id) {
                    selection.drag = false;
                    selection.offer();
                    w.refresh()
                }
            })
            .on_mouse_up_out(MouseButton::Left, move |_, w, _| {
                // Every other document is "outside" too: only its own lets go.
                let mut selection = out.borrow_mut();
                if selection.drag && selection.document == Some(id) {
                    selection.drag = false;
                    selection.offer();
                    w.refresh()
                }
            })
            // A press anywhere else drops the selection, but not one on the
            // toolbar, which is drawn over whatever follows the document.
            .on_mouse_down_out(move |e, w, _| {
                let mut selection = away.borrow_mut();
                if selection.document != Some(id) {
                    return;
                }
                let Some((end, line)) = selection.tools else {
                    return;
                };
                let at = toolbar::place(end, line, quoting);
                let bar = corner.get() + point(px(at.x), px(at.y));
                if !Bounds::new(bar, toolbar::size(quoting)).contains(&e.position) {
                    selection.end = selection.anchor;
                    selection.tools = None;
                    w.refresh()
                }
            })
            .on_key_down(move |e, w, cx| {
                let keys = &e.keystroke;
                let command = keys.modifiers.control || keys.modifiers.platform;
                let mut selection = s.borrow_mut();
                // Whichever document hears the key, the selection says which
                // one is meant.
                if command && keys.key == "c" {
                    let t = selected_text(
                        &selection.text.plain,
                        selection.range(),
                        &selection.text.controls,
                    );
                    if !t.is_empty() {
                        ui::copy::write(t, cx);
                        cx.stop_propagation()
                    }
                    return;
                }
                if command && keys.key == "a" {
                    select_in(&s);
                    selection.anchor = 0;
                    selection.end = selection.text.plain.len();
                } else if keys.key == "escape" && selection.tools.is_some() {
                    selection.end = selection.anchor;
                } else if !(keys.modifiers.shift
                    && selection.document.is_some()
                    && selection.step(&keys.key, command || keys.modifiers.alt))
                {
                    return;
                }
                selection.drag = false;
                selection.offer();
                w.refresh();
                cx.stop_propagation()
            });
        let selection = v.selection.borrow();
        if v.tools
            && selected_in(&v.selection)
            && selection.document == Some(id)
            && let Some((end, line)) = selection.tools
        {
            let at = toolbar::place(end, line, quoting);
            let text = selected_text(
                &selection.text.plain,
                selection.range(),
                &selection.text.controls,
            );
            let clear = v.selection.clone();
            root = root.child(toolbar::toolbar(
                at,
                text,
                v.quote.clone(),
                v.copied.clone(),
                v.palette,
                Rc::new(move || {
                    let mut selection = clear.borrow_mut();
                    selection.end = selection.anchor;
                    selection.tools = None;
                }),
            ));
        }
        root
    }
}
#[::core::prelude::v1::test]
fn backwards_selection() {
    assert_eq!(
        Selection {
            anchor: 7,
            end: 1,
            ..Default::default()
        }
        .range(),
        1..7
    )
}

fn selected_text(text: &str, range: Range<usize>, controls: &[Range<usize>]) -> String {
    let mut result = String::new();
    let mut start = range.start;
    for skip in controls {
        if skip.end <= start {
            continue;
        }
        if skip.start >= range.end {
            break;
        }
        result.push_str(text.get(start..skip.start).unwrap_or_default());
        start = skip.end;
    }
    result.push_str(text.get(start..range.end).unwrap_or_default());
    result
}
#[::core::prelude::v1::test]
fn copy_ignores_controls() {
    assert_eq!(selected_text("url___\nnext", 1..10, &[3..6]), "rl\nnex");
    assert_eq!(selected_text("url___", 2..4, &[3..6]), "l");
}
#[cfg(test)]
mod view_tests {
    use super::{Document, View};
    use ::core::prelude::v1::test;
    use gpui::{
        Context, IntoElement, MouseButton, ParentElement, Render, Styled, TestAppContext, Window,
        div, point, px,
    };
    use std::rc::Rc;

    #[test]
    fn link_clipboard_values() {
        for (link, expected) in [
            ("file:///tmp/caf%C3%A9%201.md#page", "/tmp/café 1.md"),
            ("file://localhost/C:/a%20b", "C:/a b"),
            ("file://remote/name", "file://remote/name"),
            ("file:///tmp/%FF", "/tmp/%FF"),
            ("MEMORY://Notes", "notes"),
            ("memory:Plan", "plan"),
            ("/workspaces/w0", "/workspaces/w0"),
            ("https://example.org/?k=2", "https://example.org/?k=2"),
        ] {
            assert_eq!(super::copy_target(link), expected)
        }
    }

    #[gpui::test]
    fn copy_button_covers_its_box_and_never_opens_a_link(cx: &mut TestAppContext) {
        struct Article(View, Document);
        impl Render for Article {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.1.view(&self.0)
            }
        }
        for (source, expected, plain) in [
            (
                "See [notes](https://example.org) now",
                "https://example.org",
                "See notes now",
            ),
            ("See `café` now", "café", "See café now"),
            ("| A | B |\n|---|---|\n| x | y |", "A\tB\nx\ty", ""),
            (
                "```mermaid\ngraph LR\nA --> B\n```",
                "graph LR\nA --> B",
                "",
            ),
        ] {
            let (_, cx) = cx.add_window_view(move |_, cx| {
                Article(
                    View::new(
                        ui::theme::LIGHT,
                        Rc::new(|_, _, _| panic!("opened link")),
                        cx,
                    ),
                    Document::parse(source),
                )
            });
            cx.simulate_accessibility_activation();
            cx.update(|w, cx| w.draw(cx).clear(cx));
            let b = cx.debug_bounds("copy-button").unwrap();
            let clipboard = |cx: &gpui::VisualTestContext| {
                cx.read_from_clipboard()
                    .and_then(|item| item.text())
                    .unwrap_or_default()
            };
            if !plain.is_empty() {
                cx.simulate_mouse_down(
                    point(px(1.), b.center().y),
                    MouseButton::Left,
                    Default::default(),
                );
                cx.simulate_mouse_move(b.center(), MouseButton::Left, Default::default());
                let end = point(px(500.), b.center().y);
                cx.simulate_mouse_move(end, MouseButton::Left, Default::default());
                cx.simulate_mouse_up(end, MouseButton::Left, Default::default());
                cx.simulate_keystrokes("ctrl-c");
                assert_eq!(clipboard(cx), plain);
            }
            for pt in [
                b.origin + point(px(1.), px(1.)),
                b.center(),
                b.bottom_right() - point(px(1.), px(1.)),
            ] {
                cx.update(|_, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(String::new()))
                });
                cx.simulate_click(pt, Default::default());
                cx.run_until_parked();
                assert_eq!(clipboard(cx), expected, "{pt:?}");
            }
            let copied = |cx: &mut gpui::VisualTestContext| {
                cx.update(|w, cx| {
                    w.draw(cx).clear(cx);
                    w.debug_a11y_tree_json().unwrap().contains("Copied")
                })
            };
            assert!(copied(cx));
            cx.cx
                .dispatcher
                .advance_clock(std::time::Duration::from_millis(1501));
            cx.run_until_parked();
            assert!(!copied(cx));
        }
    }

    #[gpui::test]
    fn keyboard_opens_and_copies_inline_links(cx: &mut TestAppContext) {
        struct Article(View, Document);
        impl Render for Article {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.1.view(&self.0)
            }
        }
        let opened = Rc::new(std::cell::RefCell::new(Vec::new()));
        let events = opened.clone();
        let (_, cx) = cx.add_window_view(move |_, cx| {
            Article(
                View::new(
                    ui::theme::LIGHT,
                    Rc::new(move |a, _, _| events.borrow_mut().push(a)),
                    cx,
                ),
                Document::parse("# Title\n\nRead [the notes](https://example.org/notes)"),
            )
        });
        cx.update(|w, cx| w.focus_next(cx));
        cx.simulate_keystrokes("enter");
        assert_eq!(
            opened.borrow().as_slice(),
            &[super::Action::Link("https://example.org/notes".into())]
        );
        cx.update(|w, cx| w.focus_next(cx));
        cx.simulate_keystrokes("space");
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("space").unwrap(),
        });
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some("https://example.org/notes")
        );
        // The targets are for the keyboard: a click on the words they cover
        // must not leave a link focused, and unseen, for the next Enter.
        for y in (0..120).step_by(3) {
            cx.update(|w, cx| w.blur(cx));
            cx.simulate_click(point(px(4.), px(y as f32)), Default::default());
            cx.simulate_keystrokes("enter");
        }
        assert_eq!(opened.borrow().len(), 1);
    }

    #[gpui::test]
    fn raw_message_selection_copies_across_lines_with_markup(cx: &mut TestAppContext) {
        const BODY: &str = "**café**\nsee [notes](url)";
        struct Message(View);
        impl Render for Message {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.0
                    .plain("body", BODY, 0)
                    .w_full()
                    .text_size(px(13.))
                    .line_height(px(20.))
            }
        }
        let (_, cx) = cx.add_window_view(|_, cx| {
            Message(View::new(ui::theme::LIGHT, Rc::new(|_, _, _| {}), cx))
        });
        cx.simulate_mouse_down(point(px(0.), px(8.)), MouseButton::Left, Default::default());
        let end = point(px(500.), px(29.));
        cx.simulate_mouse_move(end, MouseButton::Left, Default::default());
        cx.simulate_mouse_up(end, MouseButton::Left, Default::default());
        cx.simulate_keystrokes("ctrl-c");
        assert_eq!(
            cx.read_from_clipboard().and_then(|i| i.text()).as_deref(),
            Some(BODY)
        );
    }

    #[gpui::test]
    fn selected_text_offers_quote_and_copy(cx: &mut TestAppContext) {
        struct Two(View, View);
        impl Render for Two {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let first = self.0.plain("body", "alpha beta\ngamma", 0).w(px(400.));
                let second = self.1.plain("body", "delta", 0).w(px(400.));
                div()
                    .size_full()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .child(div().h(px(100.)).child(first))
                    .child(div().h(px(100.)).child(second))
            }
        }
        let quoted = Rc::new(std::cell::RefCell::new(Vec::new()));
        let events = quoted.clone();
        let (_, cx) = cx.add_window_view(|_, cx| {
            let view = |cx: &mut Context<Two>| {
                let mut view = View::new(ui::theme::LIGHT, Rc::new(|_, _, _| {}), cx);
                let events = events.clone();
                view.tools = true;
                view.quote = Some(Rc::new(move |text, _, _| events.borrow_mut().push(text)));
                view
            };
            Two(view(cx), view(cx))
        });
        let drag = |cx: &mut gpui::VisualTestContext, from: f32, to: f32| {
            let start = point(px(0.), px(from));
            let end = point(px(390.), px(to));
            cx.simulate_mouse_down(start, MouseButton::Left, Default::default());
            cx.simulate_mouse_move(end, MouseButton::Left, Default::default());
            cx.simulate_mouse_up(end, MouseButton::Left, Default::default());
            cx.run_until_parked();
        };
        let press = |cx: &mut gpui::VisualTestContext, name: &'static str| {
            let at = cx.debug_bounds(name).expect(name).center();
            cx.simulate_click(at, Default::default());
            cx.run_until_parked();
        };
        // Across lines, quoted whole; the press leaves the selection alone
        // until the button has had it.
        drag(cx, 8., 29.);
        press(cx, "selection-quote");
        assert_eq!(quoted.borrow().as_slice(), ["alpha beta\ngamma"]);
        assert!(cx.debug_bounds("selection-toolbar").is_none());
        // Only the view selected in last has a toolbar.
        drag(cx, 8., 29.);
        drag(cx, 108., 108.);
        press(cx, "selection-quote");
        assert_eq!(quoted.borrow().last().unwrap(), "delta");
        assert!(cx.debug_bounds("selection-toolbar").is_none());
        // By keyboard: select all, grow and shrink it, and dismiss it.
        cx.simulate_click(point(px(2.), px(8.)), Default::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("selection-toolbar").is_none());
        cx.simulate_keystrokes("ctrl-a");
        cx.run_until_parked();
        assert!(cx.debug_bounds("selection-toolbar").is_some());
        cx.simulate_keystrokes("shift-home shift-right shift-ctrl-right shift-left ctrl-c");
        assert_eq!(
            cx.read_from_clipboard().and_then(|i| i.text()).as_deref(),
            Some("alph")
        );
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(cx.debug_bounds("selection-toolbar").is_none());
        // A press elsewhere drops it too.
        cx.simulate_keystrokes("ctrl-a");
        cx.run_until_parked();
        cx.simulate_click(point(px(600.), px(400.)), Default::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("selection-toolbar").is_none());
    }

    #[gpui::test]
    fn copy_takes_the_document_the_selection_is_in(cx: &mut TestAppContext) {
        struct Two(View, Document, Document);
        impl Render for Two {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .size_full()
                    .child(div().h(px(100.)).child(self.1.view(&self.0)))
                    .child(div().h(px(100.)).child(self.2.view(&self.0)))
            }
        }
        let (_, cx) = cx.add_window_view(|_, cx| {
            Two(
                View::new(ui::theme::DARK, Rc::new(|_, _, _| {}), cx),
                Document::parse("alpha"),
                Document::parse("bravo omega"),
            )
        });
        for y in [10., 110.] {
            cx.simulate_mouse_down(point(px(0.), px(y)), MouseButton::Left, Default::default());
            cx.simulate_mouse_move(
                point(px(900.), px(y)),
                MouseButton::Left,
                Default::default(),
            );
            cx.simulate_mouse_up(
                point(px(900.), px(y)),
                MouseButton::Left,
                Default::default(),
            );
            cx.run_until_parked();
            cx.simulate_keystrokes("ctrl-c");
            let copied = cx.read_from_clipboard().and_then(|item| item.text());
            assert_eq!(
                copied.as_deref(),
                Some(if y < 100. { "alpha" } else { "bravo omega" })
            );
        }
        // Select all is the selection's document too, and a drag may end
        // outside it.
        let copy = |cx: &mut gpui::VisualTestContext, keys: &str| {
            cx.simulate_keystrokes(keys);
            cx.read_from_clipboard().and_then(|item| item.text())
        };
        assert_eq!(copy(cx, "ctrl-a ctrl-c").as_deref(), Some("bravo omega"));
        cx.simulate_mouse_down(
            point(px(0.), px(10.)),
            MouseButton::Left,
            Default::default(),
        );
        cx.simulate_mouse_move(
            point(px(900.), px(10.)),
            MouseButton::Left,
            Default::default(),
        );
        cx.simulate_mouse_up(
            point(px(900.), px(150.)),
            MouseButton::Left,
            Default::default(),
        );
        cx.simulate_mouse_move(
            point(px(0.), px(10.)),
            MouseButton::Left,
            Default::default(),
        );
        cx.run_until_parked();
        assert_eq!(copy(cx, "ctrl-c").as_deref(), Some("alpha"));
        for (count, expected) in [(2, "bravo"), (3, "bravo omega")] {
            let position = point(px(6.), px(110.));
            cx.simulate_event(gpui::MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: count,
                first_mouse: false,
            });
            cx.simulate_mouse_up(position, MouseButton::Left, Default::default());
            assert_eq!(copy(cx, "cmd-c").as_deref(), Some(expected));
        }
    }
}
