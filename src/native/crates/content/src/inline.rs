// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Mixed-size Markdown lines. GPUI's StyledText has a single font size.
//! Shape each span at its own size and charge the trailing action to its
//! last glyph so even an emergency break cannot strand the action.
use super::{Action, Layouts, Line, SendAction, copy_target, markdown::Style};
use gpui::{prelude::*, *};
use std::{ops::Range, rc::Rc};
use ui::{
    scale::{px, units},
    theme::{Palette, face},
};

pub(super) struct Appearance {
    pub weight: u16,
    pub color: u32,
    pub palette: Palette,
    pub paper: bool,
    pub selected: Range<usize>,
    pub marks: Vec<(Range<usize>, bool)>,
}

fn font_for(s: &Style, weight: u16) -> Font {
    let mut font = face(s.mono, if s.bold { 700 } else { weight });
    if s.mono {
        font.family = ui::fonts::system_mono().into();
    }
    if s.italic {
        font.style = FontStyle::Italic;
    }
    font
}

impl Appearance {
    pub fn runs(&self, r: Range<usize>, s: &Style, text: &str) -> Vec<TextRun> {
        let mut x = r.start;
        let mut runs = Vec::new();
        let dark = self.palette.stage == ui::theme::DARK.stage;
        let mut index = self.marks.partition_point(|(m, _)| m.end <= x);
        while x < r.end {
            let mut y = r.end;
            for edge in [self.selected.start, self.selected.end] {
                if edge > x {
                    y = y.min(edge);
                }
            }
            let mut mark = None;
            if let Some((range, active)) = self.marks.get(index) {
                if range.start > x {
                    y = y.min(range.start);
                } else {
                    mark = Some(*active);
                    y = y.min(range.end);
                    if y == range.end {
                        index += 1;
                    }
                }
            }
            let y = text.floor_char_boundary(y);
            if y <= x {
                break;
            }
            let selected = self.selected.contains(&x);
            runs.push(TextRun {
                len: y - x,
                font: font_for(s, self.weight),
                color: rgb(if selected || mark.is_some() {
                    0
                } else {
                    s.colors.map_or(self.color, |c| c[usize::from(dark)])
                })
                .into(),
                background_color: if let Some(active) = mark {
                    Some(rgb(crate::find::background(active)).into())
                } else if selected {
                    Some(rgb(0xfef08a).into())
                } else if s.mono && !s.inline && s.colors.is_none() {
                    Some(rgb(self.palette.hover).into())
                } else {
                    None
                },
                underline: s
                    .link
                    .as_ref()
                    .filter(|url| !url.starts_with('/'))
                    .map(|_| UnderlineStyle {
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
        runs
    }
}

fn action(line: &Line, i: usize) -> Option<String> {
    let (range, style) = &line.runs[i];
    if let Some(link) = &style.link {
        if link.starts_with('/') {
            return None;
        }
        return (line.runs.get(i + 1).and_then(|r| r.1.link.as_ref()) != Some(link))
            .then(|| copy_target(link));
    }
    let text = &line.text[range.clone()];
    (style.inline && !text.trim().is_empty()).then(|| text.to_owned())
}

fn font_size(s: &Style, em: Pixels) -> Pixels {
    if s.inline { em * 0.84 } else { em }
}
fn padding(s: &Style, em: Pixels) -> Pixels {
    if s.inline {
        font_size(s, em) * 0.38 + px(1.)
    } else {
        px(0.)
    }
}

pub(super) fn natural_width(
    line: &Line,
    system: &WindowTextSystem,
    em: Pixels,
    weight: u16,
) -> Pixels {
    line.runs
        .iter()
        .enumerate()
        .map(|(i, (r, s))| {
            let mut run = TextStyle::default().to_run(r.len());
            run.font = font_for(s, weight);
            let width = system
                .layout_line(
                    line.text[r.clone()].to_owned(),
                    font_size(s, em),
                    &[run],
                    None,
                )
                .width;
            width
                + padding(s, em) * 2.
                + if action(line, i).is_some() {
                    em * (0.2 + 1.15 + 0.05)
                } else {
                    px(0.)
                }
        })
        .sum()
}

struct Cluster {
    at: usize,
    width: Pixels,
    soft: bool,
    newline: bool,
    space: bool,
}

pub(super) struct Measure {
    clusters: Vec<Cluster>,
    end: usize,
    height: Pixels,
    em: Pixels,
}

impl Measure {
    fn new(
        line: &Line,
        text: &WindowTextSystem,
        em: Pixels,
        height: Pixels,
        weight: u16,
        buttons: &[Pixels],
    ) -> Self {
        let segmenter =
            icu_segmenter::LineSegmenter::new_for_non_complex_scripts(Default::default());
        let mut breaks = segmenter.segment_str(&line.text).peekable();
        let mut clusters = vec![];
        for (i, (range, style)) in line.runs.iter().enumerate() {
            let mut start = range.start;
            let pad = padding(style, em);
            for part in line.text[range.clone()].split_inclusive('\n') {
                let body = part.trim_end_matches('\n');
                let end = start + body.len();
                if !body.is_empty() {
                    let mut run = TextStyle::default().to_run(body.len());
                    run.font = font_for(style, weight);
                    let layout =
                        text.layout_line(body.to_owned(), font_size(style, em), &[run], None);
                    let mut glyphs = layout.runs.iter().flat_map(|r| r.glyphs.iter()).peekable();
                    let mut advances = Vec::new();
                    while let Some(g) = glyphs.next() {
                        let next = glyphs.peek().map_or(layout.width, |n| n.position.x);
                        advances.push((g.index, next - g.position.x));
                    }
                    // A platform can return glyphs in visual order or several per cluster.
                    advances.sort_by_key(|a| a.0);
                    if advances.is_empty() {
                        advances.push((0, layout.width));
                    }
                    let first = clusters.len();
                    for (index, width) in advances {
                        let at = start + index;
                        if clusters.len() > first
                            && clusters.last().is_some_and(|c: &Cluster| c.at == at)
                        {
                            clusters.last_mut().unwrap().width += width;
                            continue;
                        }
                        while breaks.next_if(|&b| b < at).is_some() {}
                        let soft = breaks.next_if_eq(&at).is_some()
                            && (!style.inline
                                || at == range.start
                                || line.text[..at].ends_with(' '));
                        clusters.push(Cluster {
                            at,
                            width,
                            soft,
                            newline: false,
                            space: !style.inline && line.text.as_bytes()[at] == b' ',
                        });
                    }
                    if start == range.start {
                        clusters[first].width += pad;
                    }
                    if end == range.end {
                        clusters.last_mut().unwrap().width += pad + buttons[i];
                    }
                }
                if part.ends_with('\n') {
                    clusters.push(Cluster {
                        at: end,
                        width: px(0.),
                        soft: false,
                        newline: true,
                        space: false,
                    });
                }
                start += part.len();
            }
        }
        Self {
            clusters,
            height,
            end: line.text.len(),
            em,
        }
    }

    fn wrap(&self, limit: Pixels, mut row: impl FnMut(Range<usize>, Pixels)) -> Size<Pixels> {
        let mut size = size(px(0.), px(0.));
        let mut start = 0;
        let mut width = px(0.);
        let mut candidate = None;
        for c in &self.clusters {
            if c.newline {
                row(start..c.at, size.height);
                size.height += self.height;
                size.width = size.width.max(width);
                start = c.at + 1;
                width = px(0.);
                candidate = None;
                continue;
            }
            if c.soft && c.at > start {
                candidate = Some((c.at, width));
            }
            if !c.space && width + c.width > limit && c.at > start {
                let (at, used) = candidate.take().unwrap_or((c.at, width));
                row(start..at, size.height);
                size.width = size.width.max(used);
                size.height += self.height;
                start = at;
                width -= used;
                if width + c.width > limit && c.at > start {
                    row(start..c.at, size.height);
                    size.width = size.width.max(width);
                    size.height += self.height;
                    start = c.at;
                    width = px(0.);
                }
            }
            width += c.width;
        }
        row(start..self.end, size.height);
        size.width = size.width.max(width).min(limit);
        size.height += self.height;
        size
    }
}

pub(super) struct Paragraph {
    line: Line,
    offset: usize,
    style: Appearance,
    layouts: Layouts,
    send: SendAction,
    buttons: Vec<Option<String>>,
}

impl Paragraph {
    pub fn new(
        line: &Line,
        offset: usize,
        style: Appearance,
        layouts: Layouts,
        send: SendAction,
    ) -> Self {
        Self {
            line: line.clone(),
            offset,
            style,
            layouts,
            send,
            buttons: vec![],
        }
    }

    fn open(&self, at: usize, value: String) -> AnyElement {
        let send = self.send.clone();
        let label = format!("Open {value}");
        let p = self.style.palette;
        ui::scale::target(div(), ("inline-link", self.offset + at))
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
            .child(label)
            .into_any_element()
    }
}

const UNBOUNDED: Size<AvailableSpace> = Size {
    width: AvailableSpace::MaxContent,
    height: AvailableSpace::MaxContent,
};

impl Element for Paragraph {
    type RequestLayoutState = Rc<Measure>;
    type PrepaintState = Vec<AnyElement>;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        w: &mut Window,
        _: &mut App,
    ) -> (LayoutId, Rc<Measure>) {
        let style = w.text_style();
        let em = style.font_size.to_pixels(w.rem_size());
        let height = w.pixel_snap(style.line_height.to_pixels(em.into(), w.rem_size()));
        let mut widths = vec![];
        for i in 0..self.line.runs.len() {
            let value = action(&self.line, i);
            widths.push(if value.is_some() {
                em * 0.2 + w.pixel_snap(ui::copy::inline_size(units(em))) + em * 0.05
            } else {
                px(0.)
            });
            self.buttons.push(value);
        }
        let measure = Rc::new(Measure::new(
            &self.line,
            w.text_system(),
            em,
            height,
            self.style.weight,
            &widths,
        ));
        let layout = measure.clone();
        let id =
            w.request_measured_layout(gpui::Style::default(), move |known, available, _, _| {
                let limit = known
                    .width
                    .or(match available.width {
                        AvailableSpace::Definite(x) => Some(x),
                        _ => None,
                    })
                    .unwrap_or(Pixels::MAX);
                layout.wrap(limit, |_, _| {})
            });
        (id, measure)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        m: &mut Rc<Measure>,
        w: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let mut children = vec![];
        let dark = self.style.palette.stage == ui::theme::DARK.stage && !self.style.paper;
        // Use the shaped line's metrics, as StyledText does. Some platforms
        // report the font descent with the opposite sign from the line's.
        let mut base = TextStyle::default().to_run(1);
        base.font = face(false, self.style.weight);
        let body = w.text_system().layout_line("M", m.em, &[base], None);
        let baseline = (m.height + body.ascent - body.descent) * 0.5;
        m.wrap(bounds.size.width, |row, y| {
            let mut pos = bounds.origin + point(px(0.), y);
            let first = self.line.runs.partition_point(|(r, _)| r.end <= row.start);
            for (i, (range, s)) in self.line.runs.iter().enumerate().skip(first) {
                if range.start >= row.end {
                    break;
                }
                let r = range.start.max(row.start)..range.end.min(row.end);
                if r.is_empty() {
                    continue;
                }
                let font_size = font_size(s, m.em);
                let pad = padding(s, m.em);
                let value = self.line.text[r.clone()].to_owned();
                let mut runs = self.style.runs(r.clone(), s, &self.line.text);
                let task_link = s.link.as_deref().is_some_and(|url| url.starts_with('/'));
                let dotted = task_link.then(|| {
                    for run in &mut runs {
                        run.color.a *= 0.75;
                    }
                    runs[0].color
                });
                let shaped = w
                    .text_system()
                    .layout_line(value.clone(), font_size, &runs, None);
                let width = shaped.width;
                let text = StyledText::new(value).with_runs(runs);
                self.layouts
                    .borrow_mut()
                    .push((self.offset + r.start, text.layout().clone()));
                let text = if let Some(link) = &s.link {
                    if r.start == range.start && (i == 0 || self.line.runs[i - 1].1.link != s.link)
                    {
                        let mut open = self.open(r.start, link.clone());
                        open.prepaint_as_root(pos, UNBOUNDED, w, cx);
                        children.push(open);
                    }
                    let send = self.send.clone();
                    let link = link.clone();
                    InteractiveText::new(("link", self.offset + r.start), text)
                        .on_click(vec![0..r.len()], move |_, w, cx| {
                            send(Action::Link(link.clone()), w, cx)
                        })
                        .into_any_element()
                } else {
                    text.into_any_element()
                };
                let left = if r.start == range.start { pad } else { px(0.) };
                let right = if r.end == range.end { pad } else { px(0.) };
                let mut origin = pos;
                if s.inline {
                    let ascent = shaped.ascent;
                    let descent = shaped.descent;
                    let vertical = font_size * 0.12 + px(1.);
                    let mut chip = div()
                        .w(left + width + right)
                        .h(ascent + descent + vertical * 2.)
                        .rounded(px(4.))
                        .border(px(1.))
                        .border_color(rgba(if dark { 0xffffff2e } else { 0x0000001f }))
                        .bg(rgba(if dark { 0xffffff14 } else { 0x0000000f }))
                        .into_any_element();
                    chip.prepaint_as_root(
                        pos + point(px(0.), baseline - ascent - vertical),
                        UNBOUNDED,
                        w,
                        cx,
                    );
                    children.push(chip);
                    origin.y += baseline - (m.height + ascent - descent) * 0.5;
                }
                origin.x += left;
                if let Some(color) = dotted {
                    // GPUI's built-in underline is solid or wavy. Draw the
                    // dots per wrapped fragment at the shaped baseline.
                    let mut rule = canvas(
                        |_, _, _| (),
                        move |bounds, _, w, _| {
                            let mut x = bounds.left();
                            while x < bounds.right() {
                                w.paint_quad(fill(
                                    Bounds::new(point(x, bounds.top()), size(px(1.), px(1.))),
                                    color,
                                ));
                                x += px(2.);
                            }
                        },
                    )
                    .w(width)
                    .h(px(1.))
                    .into_any_element();
                    rule.prepaint_as_root(
                        origin + point(px(0.), baseline + px(2.)),
                        UNBOUNDED,
                        w,
                        cx,
                    );
                    children.push(rule);
                }
                let mut part = div()
                    .when(task_link, |d| {
                        d.debug_selector(|| "inline-task-link".into())
                            .cursor_pointer()
                    })
                    .whitespace_nowrap()
                    .text_size(font_size)
                    .line_height(m.height)
                    .child(text)
                    .into_any_element();
                part.prepaint_as_root(origin, UNBOUNDED, w, cx);
                children.push(part);
                pos.x += left + width + right;
                if r.end == range.end
                    && let Some(value) = self.buttons[i].take()
                {
                    // Preserve the hit target, including the distinct offset for a code chip.
                    let size = w.pixel_snap(ui::copy::inline_size(units(m.em)));
                    let top = if s.link.is_some() {
                        pos.y + baseline + m.em * 0.12 - size
                    } else {
                        origin.y + (m.height - size) * 0.5 + m.em * (0.95 / 48.)
                    };
                    // StyledText centers the shaped line, then snaps its baseline to
                    // a device pixel. Use that run's face and size, including mono.
                    let text_baseline = w.pixel_snap(
                        w.pixel_snap(origin.y) + (m.height + shaped.ascent - shaped.descent) * 0.5,
                    );
                    let system = w.text_system();
                    let font = system.resolve_font(&font_for(s, self.style.weight));
                    let mut x_height = system.x_height(font, font_size);
                    if x_height == px(0.) {
                        // DejaVu Sans Mono omits sxHeight. Its x is 1120/2048 em,
                        // almost identical to bundled Inter's 1118/2048.
                        x_height =
                            system.x_height(system.resolve_font(&face(false, 400)), font_size);
                    }
                    let middle = text_baseline - x_height * 0.5;
                    let p = self.style.palette;
                    let mut button = ui::copy::button(
                        ("inline-action", self.offset + range.end),
                        format!("Copy {value}"),
                        value,
                        p,
                    )
                    .ink(self.style.color)
                    .inline(
                        units(m.em),
                        p.stage == ui::theme::DARK.stage,
                        middle - w.pixel_snap(top),
                    )
                    .into_any_element();
                    pos.x += m.em * 0.2;
                    button.prepaint_as_root(point(pos.x, top), UNBOUNDED, w, cx);
                    pos.x += size + m.em * 0.05;
                    children.push(button);
                }
            }
        });
        children
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Rc<Measure>,
        children: &mut Vec<AnyElement>,
        w: &mut Window,
        cx: &mut App,
    ) {
        for child in children {
            child.paint(w, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Document, View};
    use ::core::prelude::v1::test;

    #[test]
    fn only_nonblank_code_and_link_ends_have_actions() {
        let doc = Document::parse("`  ` [`a` and **b**](https://example.org) `é`\n\n```\nx\n```");
        let actions: Vec<_> = doc
            .blocks
            .iter()
            .flat_map(|(_, block)| {
                let line = &block.line;
                (0..line.runs.len()).filter_map(move |i| action(line, i))
            })
            .collect();
        assert_eq!(actions, ["https://example.org", "é"]);
    }

    struct Example {
        view: View,
        document: Document,
        card: Option<crate::card::Card>,
        width: f32,
    }

    impl Render for Example {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(self.width)).child(match &self.card {
                Some(card) => card.view(&self.view, w, cx),
                None => self.document.view(&self.view),
            })
        }
    }

    fn text_card(text: &str) -> crate::card::Card {
        crate::card::Surface {
            id: "example".into(),
            components: vec![serde_json::json!({
                "id": "root", "component": "Text", "text": text
            })],
            model: Default::default(),
            status: Default::default(),
        }
        .compile()
    }

    #[gpui::test]
    fn action_follows_code_and_precedes_the_next_character(cx: &mut TestAppContext) {
        // CoreText works on the test thread without launching AppKit.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        let mut real = TestAppContext::build_with_text_system(
            cx.dispatcher.clone(),
            None,
            #[cfg(target_os = "linux")]
            gpui_platform::current_platform(true).text_system(),
            #[cfg(target_os = "macos")]
            std::sync::Arc::new(gpui_platform_apple::AppleTextSystem::new()),
        );
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        let cx = &mut real;
        ui::fonts::install(cx.text_system());
        let (article, cx) = cx.add_window_view(|_, cx| Example {
            view: View::new(ui::theme::LIGHT, Rc::new(|_, _, _| {}), cx),
            document: Document::default(),
            card: None,
            width: 500.,
        });
        let mut worst = [0_f32; 2];
        for (source, em) in [
            ("See [routes.rs](https://example.org).", 14.),
            ("**[routes.rs](https://example.org)**", 12.),
            ("## [routes.rs](https://example.org)", 13.),
            ("- [routes.rs](https://example.org)", 13.),
            ("| File |\n|---|\n| [routes.rs](https://example.org) |", 13.),
            ("| [routes.rs](https://example.org) |\n|---|\n| body |", 14.),
            ("> [routes.rs](https://example.org)", 14.),
            ("> `routes.rs`", 14.),
            ("card:[routes.rs](https://example.org)", 13.),
            ("card:`routes.rs`", 13.),
            ("Use `routes.rs`, then check", 13.),
            ("Read `routes.rs`.", 14.),
            ("## See `routes.rs`, too", 13.),
            ("- Try `routes.rs` next", 13.),
            ("**Use `routes.rs`!**", 12.),
            ("[`routes.rs`](https://example.org), now", 13.),
            ("| File |\n|---|\n| `routes.rs`. |", 13.),
            ("| `routes.rs`, etc |\n|---|\n| body |", 14.),
            ("End of line `routes.rs`", 11.),
            ("See `routes.rs`\nnext", 15.),
            ("Check `rust-skills` and `routes.rs`, too.", 13.),
            ("Try `a_very_long_identifier_ending_in_routes.rs`.", 10.),
        ] {
            for (zoom, theme) in [
                (0.8, ui::theme::LIGHT),
                (1., ui::theme::DARK),
                (1.5, ui::theme::LIGHT),
            ] {
                ui::scale::configure(zoom, 1.);
                for (scale, width) in [(1., 133.), (1., 520.), (2., 133.), (2., 520.)] {
                    cx.simulate_scale_factor_change(scale);
                    cx.update(|w, cx| {
                        article.update(cx, |article, cx| {
                            article.document = Document::parse(source);
                            article.card = source.strip_prefix("card:").map(text_card);
                            article.width = width;
                            article.view.palette = theme;
                            article.view.markdown_size = Some(em);
                            cx.notify();
                        });
                        w.refresh();
                    });
                    cx.run_until_parked();
                    cx.update(|w, cx| w.draw(cx).clear(cx));
                    let button = cx.debug_bounds("inline-copy-button").expect(source);
                    let icon = cx.debug_bounds("inline-copy-icon").expect(source);
                    cx.simulate_click(point(px(1.), button.center().y), Default::default());
                    cx.update(|w, cx| {
                        let selection = article.read(cx).view.selection.borrow();
                        let text = &selection.text;
                        let end = text.plain.find("routes.rs").expect(source) + "routes.rs".len();
                        let lines = text.lines.borrow();
                        let (_, code) = lines
                            .iter()
                            .find(|(at, l)| *at + l.len() == end)
                            .expect(source);
                        let last = code.position_for_index(code.len()).unwrap();
                        let context =
                            format!("{source} zoom={zoom} width={width} {last:?} {button:?}");
                        assert!(last.x <= button.left(), "{context}");
                        let line = code.line_layout_for_index(0).unwrap();
                        let actual = line.font_size();
                        let baseline = w.pixel_snap(
                            last.y + (code.line_height() + line.ascent() - line.descent()) * 0.5,
                        );
                        let mut x_height = w.text_system().x_height(line.runs()[0].font_id, actual);
                        if x_height == gpui::px(0.) {
                            // Measured directly from the unscaled lowercase x outline.
                            assert!(source.contains('`'), "{context}");
                            x_height = actual * (1120. / 2048.);
                        }
                        let middle = baseline - x_height * 0.5;
                        let ink = icon.top() + icon.size.height * (11.5 / 24.);
                        let error = f32::from((ink - middle).abs());
                        if scale == 2. {
                            let max = &mut worst[usize::from(source.contains('`'))];
                            *max = max.max(error);
                        }
                        assert!(
                            error <= 0.5,
                            "{context} scale={scale} icon={icon:?} ink={ink:?} middle={middle:?}"
                        );
                        assert!(button.right() <= px(width) + gpui::px(1.), "{context}");
                        let parent = if source.starts_with("##") {
                            em * 1.15
                        } else if source.starts_with('|') {
                            em * 0.92
                        } else {
                            em
                        };
                        let factor = if source.contains('`') { 0.84 } else { 1. };
                        assert_eq!(
                            button.size.height,
                            w.pixel_snap(px(1.15 * parent)),
                            "{context}"
                        );
                        assert!(
                            (actual - px(parent * factor)).abs() < gpui::px(0.001),
                            "{context} size={actual:?}"
                        );
                        if !text.plain[end..].is_empty() && !text.plain[end..].starts_with('\n') {
                            let (_, after) = lines.iter().find(|(at, _)| *at == end).expect(source);
                            let next = after.position_for_index(0).unwrap();
                            assert!(
                                next.y >= button.bottom() || next.x >= button.right(),
                                "{context} {next:?}"
                            );
                            assert_eq!(code.line_height(), after.line_height());
                        }
                    });
                }
            }
        }
        ui::scale::configure(1., 1.);
        // Keep the measured Retina errors visible in the platform test log.
        use std::io::Write;
        writeln!(
            std::io::stdout(),
            "2x maximum inline copy offset (pt): links {:.3}, code {:.3}",
            worst[0],
            worst[1]
        )
        .unwrap();
    }
}
