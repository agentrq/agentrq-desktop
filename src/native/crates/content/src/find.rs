// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Search the same units that Page::text lays out, before any rows are mounted.
//! Ranges stay in the original UTF-8 text, even when case mappings change length.
use super::*;
use regex::Regex;
use std::sync::Arc;

#[derive(Clone)]
pub enum Text {
    Label(usize, &'static str, String),
    Markdown(Document),
    Plain(&'static str, String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub(super) source: Source,
    block: usize,
    part: usize,
    range: Range<usize>,
}

impl Text {
    pub fn matches(&self, query: &Regex, out: &mut Vec<Hit>) {
        let mut scan = |source, block, part, text: &str| {
            out.extend(query.find_iter(text).map(|m| Hit {
                source,
                block,
                part,
                range: m.range(),
            }));
        };
        match self {
            Self::Label(i, name, text) => scan(Source::Label(*i, name), 0, 0, text),
            Self::Plain(name, text) => scan(Source::Plain(name), 0, 0, text),
            Self::Markdown(doc) => {
                let source = Source::Markdown(doc.id);
                for (i, (_, b)) in doc.blocks.iter().enumerate() {
                    match &b.kind {
                        Kind::Rule | Kind::Image(_) => {}
                        Kind::Table(rows) => {
                            for (part, cell) in rows.iter().flatten().enumerate() {
                                scan(source, i, part, &cell.text);
                            }
                        }
                        Kind::Code(_) => {
                            if !b.diagram {
                                scan(source, i, 0, &b.formatted.as_ref().unwrap_or(&b.line).text);
                            }
                        }
                        _ => {
                            if b.indent > 0
                                && let Some((_, body)) = b.line.list_item()
                            {
                                scan(source, i, 1, &body.text);
                            } else {
                                scan(source, i, 0, &b.line.text);
                            }
                        }
                    }
                }
            }
        }
    }
}

pub type Reveal = Rc<dyn Fn(Point<Pixels>, Pixels, &mut Window, &mut App)>;

#[derive(Clone, Default)]
pub struct Highlights {
    pub hits: Arc<[Hit]>,
    pub active: Option<usize>,
    pub reveal: Option<Reveal>,
    pub horizontal: Option<ScrollHandle>,
}

impl Highlights {
    pub(crate) fn current_in(&self, doc: &Document) -> bool {
        self.active
            .is_some_and(|i| self.hits[i].source == Source::Markdown(doc.id))
    }

    pub(crate) fn active_label(&self, node: usize) -> bool {
        self.active.is_some_and(
            |i| matches!(self.hits[i].source, Source::Label(j, "label" | "help") if node == j),
        )
    }

    pub fn contains_label(&self, node: usize, name: &'static str) -> bool {
        self.hits
            .iter()
            .any(|h| h.source == Source::Label(node, name))
    }
    pub fn field(
        &self,
        node: usize,
        name: &'static str,
        value: String,
        size: f32,
        line: f32,
        color: u32,
    ) -> Div {
        let source = Source::Label(node, name);
        if !self.hits.iter().any(|hit| hit.source == source) {
            return ui::rows::text(value, size, line, color);
        }
        let text = StyledText::new(value.clone()).with_highlights(self.styles(source, &value));
        let layout = text.layout().clone();
        let mut root = div()
            .text_size(px(size))
            .line_height(px(line))
            .text_color(rgb(color))
            .child(text);
        if let Some(i) = self.active
            && self.hits[i].source == source
            && let Some(show) = self.reveal.clone()
        {
            let start = self.hits[i].range.start;
            root = root.on_children_prepainted(move |_, w, cx| {
                if let Some(at) = layout.position_for_index(start) {
                    show(at, layout.line_height(), w, cx)
                }
            });
        }
        root
    }
    /// Reveal a match beyond the ellipsis without wrapping the heading or moving the feed.
    pub fn title(&self, title: String) -> AnyElement {
        let text = StyledText::new(title.clone())
            .with_highlights(self.styles(Source::Plain("title"), &title));
        let (Some(i), Some(handle)) = (self.active, &self.horizontal) else {
            return text.into_any_element();
        };
        let scroll = handle.clone();
        let range = self.hits[i].range.clone();
        let layout = text.layout().clone();
        // A block child is measured at the viewport width even when its
        // glyphs overflow. Keep the whole line in the scrollable content.
        div()
            .flex()
            .w_full()
            .whitespace_nowrap()
            .on_children_prepainted(move |_, w, _| {
                let bounds = scroll.bounds();
                let Some(start) = layout.position_for_index(range.start) else {
                    return;
                };
                let end = layout.position_for_index(range.end).unwrap_or(start);
                let right = end.x.min(start.x + bounds.size.width);
                let dx =
                    (bounds.left() - start.x).max(px(0.)) - (right - bounds.right()).max(px(0.));
                if dx.abs() >= px(1.) {
                    let mut offset = scroll.offset();
                    offset.x += dx;
                    scroll.set_offset(offset);
                    w.request_animation_frame();
                }
            })
            .id("find-title")
            .overflow_x_scroll()
            .track_scroll(handle)
            .child(div().flex_none().child(text))
            .into_any_element()
    }

    fn styles<'a>(
        &'a self,
        source: Source,
        value: &'a str,
    ) -> impl Iterator<Item = (Range<usize>, HighlightStyle)> + 'a {
        self.hits
            .iter()
            .enumerate()
            .filter(move |(_, h)| h.source == source && value.get(h.range.clone()).is_some())
            .map(|(i, h)| {
                (
                    h.range.clone(),
                    HighlightStyle {
                        color: Some(rgb(0x18181b).into()),
                        background_color: Some(rgb(background(self.active == Some(i))).into()),
                        ..Default::default()
                    },
                )
            })
    }
}

#[cfg(all(test, target_os = "linux"))]
#[::core::prelude::v1::test]
fn a_match_beyond_the_title_ellipsis_is_painted() {
    struct Title(ScrollHandle);
    impl Render for Title {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let title = format!("{}quartz", "observations ".repeat(8));
            let mut hits = Vec::new();
            Text::Plain("title", title.clone()).matches(&Regex::new("quartz").unwrap(), &mut hits);
            let highlights = Highlights {
                hits: hits.into(),
                active: Some(0),
                horizontal: Some(self.0.clone()),
                ..Default::default()
            };
            div().size_full().flex().child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(25.))
                    .text_size(px(20.))
                    .line_height(px(25.))
                    .child(highlights.title(title)),
            )
        }
    }
    let mut cx = ui::headless::context();
    let window = cx
        .open_window(size(px(260.), px(32.)), |_, cx| {
            cx.new(|_| Title(ScrollHandle::new()))
        })
        .unwrap();
    cx.simulate_window_scale_factor_change(window.into(), 1.);
    cx.update_window(window.into(), |_, w, cx| {
        for _ in 0..3 {
            w.draw(cx).clear(cx);
        }
        let frame = w.render_to_image().unwrap();
        assert!(
            frame
                .pixels()
                .any(|p| p.0[..3] == background(true).to_be_bytes()[1..]),
            "active highlight is outside the title"
        );
    })
    .unwrap();
}

pub(super) fn background(current: bool) -> u32 {
    if current { 0xff9638 } else { 0xffeb84 }
}

impl View {
    /// Includes outgoing bubbles, which are owned by the window's keyed state.
    pub fn selected_text(w: &Window) -> Option<String> {
        let selected = SELECTED.with_borrow(|slot| {
            let (focus, weak) = slot.as_ref()?;
            if !focus.is_focused(w) {
                return None;
            }
            weak.upgrade()
        })?;
        let selection = selected.borrow();
        if selection.range().is_empty() {
            return None;
        }
        selection
            .text
            .plain
            .get(selection.range())
            .map(str::to_owned)
    }
}

impl Page<'_> {
    pub(super) fn current_block(&self) -> bool {
        let h = &self.view.find;
        h.active
            .is_some_and(|i| h.hits[i].source == self.source && h.hits[i].block == self.block)
    }

    pub(super) fn horizontal(&mut self, d: Stateful<Div>) -> Stateful<Div> {
        if !self.current_block() {
            return d;
        }
        let handle = self.view.find.horizontal.clone().unwrap_or_default();
        let d = d.track_scroll(&handle);
        self.horizontal = Some(handle);
        d
    }

    pub(super) fn marks(&mut self, offset: usize) -> Vec<(Range<usize>, bool)> {
        let part = self.part;
        self.part += 1;
        let h = &self.view.find;
        let mut marks = Vec::new();
        // Each document's hits are contiguous in paint order. Walk them
        // once, even for a table with a match in every cell.
        while let Some(hit) = h.hits.get(self.next_hit) {
            if hit.source != self.source || (hit.block, hit.part) > (self.block, part) {
                break;
            }
            let index = self.next_hit;
            self.next_hit += 1;
            if hit.block == self.block && hit.part == part {
                let active = Some(index) == h.active;
                if active {
                    self.active = Some(offset + hit.range.start)
                }
                marks.push((hit.range.clone(), active))
            }
        }
        marks
    }

    pub(super) fn reveal_match(&self, root: Div) -> Div {
        let (Some(offset), Some(reveal)) = (self.active, self.view.find.reveal.clone()) else {
            return root;
        };
        let lines = self.layouts.clone();
        let horizontal = self.horizontal.clone();
        root.on_children_prepainted(move |_, w, cx| {
            for (start, line) in lines.borrow().iter() {
                if *start <= offset
                    && offset < *start + line.len()
                    && let Some(at) = line.position_for_index(offset - *start)
                {
                    if let Some(scroll) = &horizontal {
                        let bounds = scroll.bounds();
                        if at.x < bounds.left() || at.x + px(36.) > bounds.right() {
                            let mut delta = scroll.offset();
                            delta.x += bounds.left() + px(16.) - at.x;
                            scroll.set_offset(delta);
                            w.request_animation_frame();
                        }
                    }
                    reveal(at, line.line_height(), w, cx);
                    break;
                }
            }
        })
    }
}

#[::core::prelude::v1::test]
fn find_searches_visible_code_until_a_diagram_fence_closes() {
    let query = Regex::new("needle").unwrap();
    for (lang, closed_hits) in [("mermaid", 0), ("math", 0), ("dot", 1)] {
        for (end, expected) in [("", 1), ("\n```", closed_hits)] {
            let doc = Document::parse(&format!("```{lang}\nneedle{end}"));
            let mut hits = Vec::new();
            Text::Markdown(doc).matches(&query, &mut hits);
            assert_eq!(hits.len(), expected, "{lang} {end:?}");
        }
    }
}
