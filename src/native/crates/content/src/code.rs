// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::{Line, Page, View};
use crate::markdown::Style;
use gpui::{prelude::*, *};
use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::{LazyLock, mpsc::RecvTimeoutError},
    time::{Duration, Instant},
};
use syntect::{
    easy::HighlightLines, highlighting::ThemeSet, parsing::SyntaxSet, util::LinesWithEndings,
};
use ui::scale::px;

static SYNTAX: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);
static THEMES: LazyLock<ThemeSet> = LazyLock::new(ThemeSet::load_defaults);

pub(crate) fn highlight(lang: &str, text: &str) -> Line {
    let mono = Style {
        mono: true,
        ..Default::default()
    };
    let mut result = Line::default();
    let Some(syntax) = SYNTAX
        .find_syntax_by_token(lang)
        .filter(|_| text.len() <= 256 * 1024)
    else {
        result.push(text, &mono);
        return result;
    };
    let mut light = HighlightLines::new(syntax, &THEMES.themes["base16-ocean.light"]);
    let mut dark = HighlightLines::new(syntax, &THEMES.themes["base16-ocean.dark"]);
    for line in LinesWithEndings::from(text) {
        if line.len() <= 4096
            && let (Ok(a), Ok(b)) = (
                light.highlight_line(line, &SYNTAX),
                dark.highlight_line(line, &SYNTAX),
            )
            && a.len() == b.len()
        {
            for ((l, s), (d, _)) in a.into_iter().zip(b) {
                let rgb = |c: syntect::highlighting::Color| u32::from_be_bytes([0, c.r, c.g, c.b]);
                result.push(
                    s,
                    &Style {
                        colors: Some([rgb(l.foreground), rgb(d.foreground)]),
                        ..mono.clone()
                    },
                )
            }
        } else {
            result.push(line, &mono)
        }
    }
    result
}
pub(crate) fn pretty(lang: &str, text: &str) -> Option<Line> {
    if lang != "json" || text.len() > 256 * 1024 {
        return None;
    }
    // Validate, then change whitespace only. Parsing back through a map
    // would silently reorder keys and discard duplicate fields.
    serde_json::from_str::<serde_json::Value>(text).ok()?;
    let mut depth: usize = 0;
    let mut result = String::new();
    let mut quoted = false;
    let mut escaped = false;
    let mut previous = ' ';
    for c in text.chars() {
        if quoted {
            result.push(c);
            if escaped {
                escaped = false
            } else if c == '\\' {
                escaped = true
            } else if c == '"' {
                quoted = false;
                previous = c
            }
            continue;
        }
        if c.is_ascii_whitespace() {
            continue;
        }
        let close = matches!(c, ']' | '}');
        if close {
            depth = depth.checked_sub(1)?
        }
        if previous == ',' || matches!(previous, '[' | '{') != close {
            result.push('\n');
            result.extend(std::iter::repeat_n(' ', depth * 2));
        }
        result.push(c);
        match c {
            '"' => quoted = true,
            ':' => result.push(' '),
            '[' | '{' => {
                depth += 1;
                if depth > 100 {
                    return None;
                }
            }
            _ => {}
        }
        previous = c;
        if result.len() > 4 * 1024 * 1024 {
            return None;
        }
    }
    Some(highlight(lang, &result))
}
/// The frame around a code block or a table in a message, as the pinned
/// `.rich-block` draws it: washes over whatever it lies on.
pub(crate) struct Frame {
    pub edge: Rgba,
    pub fill: Rgba,
    pub head: Rgba,
    pub rule: Rgba,
    pub label: Rgba,
}
pub(crate) fn frame(dark: bool) -> Frame {
    let [edge, fill, head, rule, label] = if dark {
        [0xffffff14, 0xffffff08, 0xffffff09, 0xffffff12, 0xffffff0f]
    } else {
        [0x18181b1a, 0x18181b08, 0x18181b09, 0x18181b14, 0x18181b0d]
    };
    Frame {
        edge: rgba(edge),
        fill: rgba(fill),
        head: rgba(head),
        rule: rgba(rule),
        label: rgba(label),
    }
}
impl View {
    /// A button that answers the agent: see [`ui::rows::once`].
    pub(crate) fn answer(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        self.pressable(id, label, move |e, w, cx| {
            if e.click_count() <= 1 {
                click(w, cx)
            }
        })
    }
    pub(crate) fn button(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        self.pressable(id, label, move |_, w, cx| click(w, cx))
    }
    fn pressable(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let p = self.palette;
        let label = label.into();
        ui::rows::button(id, label.clone(), p, move |e, w, cx| {
            cx.stop_propagation();
            click(e, w, cx)
        })
        .px(px(7.))
        .py(px(5.))
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(rgb(p.quiet))
        .child(label)
    }
}
// The rich toolbar follows its nearest page container (36 rem).
#[derive(IntoElement)]
struct CodeCopy(ui::copy::CopyButton, Option<f32>);

impl RenderOnce for CodeCopy {
    fn render(self, w: &mut Window, _: &mut App) -> impl IntoElement {
        let width = self
            .1
            .unwrap_or_else(|| ui::scale::units(w.viewport_size().width));
        self.0.when(width > 576., |b| b.caption("Copy"))
    }
}

impl Page<'_> {
    pub(crate) fn code(&mut self, i: usize, lang: &str, block: &crate::Block) -> Div {
        let raw = &block.line;
        let formatted = block.formatted.as_ref();
        let v = self.view;
        let p = v.palette;
        let dark = p.stage == ui::theme::DARK.stage;
        let look = frame(dark);
        let modes = v.raw.clone();
        let show_raw =
            modes.borrow().contains(&i) && !(formatted.is_some() && self.current_block());
        let line = formatted.filter(|_| !show_raw).unwrap_or(raw);
        let copy = raw.text.clone();
        let lines = line.text.lines().count();
        let numbered = lines > 1;
        let numbers = (1..=lines)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let mut actions = div().flex();
        let mut drawing = None;
        let mut error = None;
        let mut expand = None;
        if preview_diagram(block, v.workspace_document) {
            if !show_raw {
                match cached_diagram(lang, &raw.text, dark) {
                    Slot::Drawn(drawn) => drawing = Some(drawn),
                    Slot::Failed(reason) => error = Some(reason),
                    Slot::Drawing => actions = actions.child(Redraw),
                }
            }
            let state = modes.clone();
            actions = actions.child(ui::forms::segmented(
                ("diagram-mode", i),
                "Diagram view",
                vec!["Preview".into(), "Code".into()],
                usize::from(show_raw),
                ui::forms::SegmentStyle::Default,
                p,
                move |index, w, _| {
                    if index == 1 {
                        state.borrow_mut().insert(i);
                    } else {
                        state.borrow_mut().remove(&i);
                    }
                    w.refresh()
                },
            ));
            let send = v.send.clone();
            let language = lang.to_owned();
            let source = raw.text.clone();
            // The toolbar is right-aligned. Changing this label when a diagram
            // finishes would move Copy between mouse-down and mouse-up.
            let button = v.button(("preview", i), "Expand", move |w, cx| {
                send(
                    crate::Action::AttachmentPreview {
                        language: language.clone(),
                        source: source.clone(),
                    },
                    w,
                    cx,
                )
            });
            // The web's arrows, drawn before the word.
            let arrows = ui::icons::icon(
                r#"<path stroke-width="2" d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"/>"#,
                14.,
                p.quiet,
            );
            expand = Some(
                button
                    .debug_selector(|| "diagram-expand".into())
                    .flex()
                    .flex_row_reverse()
                    .items_center()
                    .gap(px(5.))
                    .child(arrows),
            );
        }
        if formatted.is_some() {
            let selection = v.selection.clone();
            actions = actions.child(v.button(
                ("json", i),
                if show_raw { "Formatted" } else { "Raw" },
                move |w, _| {
                    if !modes.borrow_mut().insert(i) {
                        modes.borrow_mut().remove(&i);
                    }
                    *selection.borrow_mut() = Default::default();
                    w.refresh()
                },
            ))
        }
        let copy_ink = if dark && !v.pano { 0xa1a1aa } else { 0x71717a };
        actions = actions.child(CodeCopy(
            ui::copy::button(("copy", i), "Copy code", copy, p)
                .markdown()
                .icon_size(14.)
                .ink(copy_ink)
                .px(px(7.2))
                .h(px(26.))
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(rgb(copy_ink)),
            v.container_width,
        ));
        let actions = actions.children(expand);
        div()
            .w_full()
            .rounded(px(12.))
            .overflow_hidden()
            .border_1()
            .map(|d| {
                if v.pano {
                    d.border_color(rgb(if dark { 0x303033 } else { 0xe2e2e2 }))
                        .bg(rgb(if dark { 0x1f1f22 } else { 0xf8f8f8 }))
                } else {
                    d.border_color(look.edge).bg(look.fill)
                }
            })
            .text_size(px(12.))
            .line_height(px(19.8))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .min_h(px(36.))
                    .pl(px(10.))
                    .pr(px(6.))
                    // GPUI clips to a rectangle, not to the frame's corners.
                    .rounded_t(px(11.))
                    .map(|d| {
                        if v.pano {
                            d.bg(rgb(if dark { 0x27272a } else { 0xf0f0f1 }))
                        } else {
                            d.bg(look.head).border_b_1().border_color(look.rule)
                        }
                    })
                    .text_color(rgb(p.quiet))
                    .child(
                        div()
                            .when(!v.pano, |d| {
                                d.rounded_full()
                                    .px(px(8.))
                                    .py(px(1.))
                                    .bg(look.label)
                                    .text_size(px(11.5))
                                    .line_height(px(16.))
                                    .font_family(ui::fonts::system_mono())
                            })
                            .child(lang.to_owned()),
                    )
                    .child(actions),
            )
            .when_some(error, |d, reason| {
                d.child(
                    div()
                        .px(px(12.))
                        .pt(px(10.))
                        .text_size(px(11.))
                        .text_color(rgb(if dark { 0xfde68a } else { 0xb45309 }))
                        .whitespace_normal()
                        .child(reason),
                )
            })
            .when_some(drawing.clone(), |d, (image, width, height)| {
                let zoom = *v.zoom.borrow().get(&i).unwrap_or(&0);
                let scale = 1.25_f32.powi(i32::from(zoom));
                let mut controls = div()
                    .absolute()
                    .right(px(22.))
                    .bottom(px(18.))
                    .flex()
                    .gap(px(4.));
                for (label, name, delta) in [("−", "Zoom out", -1), ("+", "Zoom in", 1)] {
                    let amounts = v.zoom.clone();
                    let target = (zoom + delta).clamp(0, 5);
                    controls = controls.child(
                        ui::rows::button((name, i), name, p, move |_, w, cx| {
                            amounts.borrow_mut().insert(i, target);
                            w.refresh();
                            cx.stop_propagation();
                        })
                        .justify_center()
                        .size(px(28.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(rgb(p.line))
                        .bg(rgb(p.stage))
                        .text_color(rgb(p.ink))
                        .when(zoom == target, |b| b.opacity(0.4))
                        .child(label),
                    );
                }
                d.child(
                    div()
                        .relative()
                        .child(
                            div()
                                .id(("drawing", i))
                                .overflow_scroll()
                                .max_h(px(560.))
                                .flex()
                                .px(px(16.))
                                .py(px(12.))
                                .child(
                                    img(image)
                                        .mx_auto()
                                        .w(px(width * scale))
                                        .h(px(height * scale))
                                        .flex_none(),
                                ),
                        )
                        .child(controls),
                )
            })
            .when(drawing.is_none(), |d| {
                d.child(
                    self.horizontal(div().id(("code", i)).flex().overflow_x_scroll())
                        .py(px(12.))
                        .pr(px(16.))
                        .pl(px(if numbered { 12. } else { 16. }))
                        .gap(px(16.))
                        .whitespace_nowrap()
                        // Beside the code and never in it, so that neither a
                        // selection nor the copy button takes the numbers.
                        .when(numbered, |d| {
                            d.child(
                                div()
                                    .debug_selector(move || format!("code-numbers-{i}"))
                                    .flex_none()
                                    .font_family(ui::fonts::system_mono())
                                    .text_color(if dark {
                                        rgba(0xffffff4d)
                                    } else {
                                        rgba(0x18181b59)
                                    })
                                    .text_right()
                                    .child(numbers),
                            )
                        })
                        .child(self.text(line, 400, p.ink, "\n")),
                )
            })
    }
}
#[::core::prelude::v1::test]
fn json_modes() {
    assert!(pretty("json", "{").is_none());
    let l = pretty("json", r#"{"n":12}"#).unwrap();
    assert_eq!(l.text, "{\n  \"n\": 12\n}");
    assert!(l.runs.iter().any(|(_, s)| s.colors.is_some()));
    assert_eq!(highlight("unknown", "1\n2").text, "1\n2");
}

#[::core::prelude::v1::test]
fn json_preserves_tokens() {
    let input = r#"{"z":9007199254740993,"z":"a, \"b","a":[{},[]]}"#;
    let line = pretty("json", input).unwrap();
    assert_eq!(
        line.text,
        "{\n  \"z\": 9007199254740993,\n  \"z\": \"a, \\\"b\",\n  \"a\": [\n    {},\n    []\n  ]\n}"
    );
    assert!(pretty("json", &format!("{}{}", "[".repeat(101), "]".repeat(101))).is_none())
}

type Drawing = (std::sync::Arc<Image>, f32, f32);
#[derive(Clone)]
enum Slot {
    Drawn(Drawing),
    Failed(String),
    Drawing,
}
/// Paints its view again shortly, to pick up a drawing that was not ready.
#[derive(IntoElement)]
struct Redraw;
impl RenderOnce for Redraw {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let view = w.current_view();
        cx.spawn(async move |cx| {
            cx.background_executor().timer(SOON).await;
            cx.update(|cx| cx.notify(view));
        })
        .detach();
        div()
    }
}
/// How long a frame waits for a new drawing. Most are ready by then, and the
/// message does not change under the reader.
const SOON: Duration = Duration::from_millis(150);

struct Cached {
    lang: String,
    source: String,
    dark: bool,
    used: Instant,
    state: std::result::Result<Slot, crate::diagram::Drawn>,
}
/// Forget drawings no longer on screen beyond the newest few. One message can
/// show more than that: dropping those would draw them again on every frame.
fn forget(cache: &mut VecDeque<Cached>, now: Instant) {
    let mut kept = 0;
    cache.retain(|c| {
        kept += 1;
        kept < 8 || now.duration_since(c.used) < Duration::from_secs(10)
    });
}

thread_local! {
    static DIAGRAMS: RefCell<VecDeque<Cached>> = const { RefCell::new(VecDeque::new()) };
}

// Only the first frame may wait for a drawing. Later frames poll the same job.
fn diagram_job<'a>(
    cache: &'a mut VecDeque<Cached>,
    lang: &str,
    source: &str,
    dark: bool,
) -> Option<(&'a mut Cached, Duration)> {
    let now = Instant::now();
    if let Some(at) = cache
        .iter()
        .position(|c| c.lang == lang && c.source == source && c.dark == dark)
    {
        cache[at].used = now;
        return Some((&mut cache[at], Duration::ZERO));
    }
    let drawn = crate::diagram::start(lang, source, dark)?;
    forget(cache, now);
    cache.push_front(Cached {
        lang: lang.into(),
        source: source.into(),
        dark,
        used: now,
        state: Err(drawn),
    });
    Some((&mut cache[0], SOON))
}

fn cached_diagram(lang: &str, source: &str, dark: bool) -> Slot {
    let image = |png: Vec<u8>| {
        let size = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as f32 / 2.;
        let (w, h) = (size(16), size(20));
        (
            std::sync::Arc::new(Image::from_bytes(ImageFormat::Png, png)),
            w,
            h,
        )
    };
    DIAGRAMS.with_borrow_mut(|cache| {
        let Some((entry, wait)) = diagram_job(cache, lang, source, dark) else {
            return Slot::Failed(crate::diagram::FAILED.into());
        };
        if let Err(drawn) = &entry.state {
            match drawn.recv_timeout(wait) {
                Err(RecvTimeoutError::Timeout) => return Slot::Drawing,
                done => {
                    entry.state = Ok(match done {
                        Ok(Ok(png)) => Slot::Drawn(image(png)),
                        Ok(Err(reason)) => Slot::Failed(reason),
                        Err(_) => Slot::Failed(crate::diagram::FAILED.into()),
                    })
                }
            }
        }
        entry.state.as_ref().cloned().unwrap_or(Slot::Drawing)
    })
}

#[::core::prelude::v1::test]
fn a_slow_diagram_does_not_hold_the_frame() {
    let mut cache = VecDeque::new();
    let source = "graph LR\nA --> B";
    let (_, first) = diagram_job(&mut cache, "mermaid", source, false).unwrap();
    assert_eq!(first, SOON);
    let (_, next) = diagram_job(&mut cache, "mermaid", source, false).unwrap();
    assert_eq!(next, Duration::ZERO);
    assert_eq!(cache.len(), 1);
    assert!(matches!(cached_diagram("d2", "a", false), Slot::Failed(_)));
}

#[::core::prelude::v1::test]
fn a_drawing_error_belongs_only_to_its_source() {
    let preview = |source| {
        let start = Instant::now();
        loop {
            match cached_diagram("mermaid", source, false) {
                Slot::Drawing if start.elapsed() < Duration::from_secs(10) => {
                    std::thread::sleep(SOON)
                }
                slot => return slot,
            }
        }
    };
    assert!(
        matches!(preview("unknown diagram"), Slot::Failed(reason) if reason.starts_with("Line 1,") && !reason.contains('\n'))
    );
    assert!(matches!(preview("graph TD\nA --> B"), Slot::Drawn(_)));
}

// Keep a renderer pending until the test chooses the frame it finishes on.
#[cfg(test)]
pub(super) fn pending_diagram(
    source: &str,
) -> std::sync::mpsc::Sender<std::result::Result<Vec<u8>, String>> {
    let (send, drawn) = std::sync::mpsc::channel();
    DIAGRAMS.with_borrow_mut(|cache| {
        cache.push_front(Cached {
            lang: "mermaid".into(),
            source: source.into(),
            dark: false,
            used: Instant::now(),
            state: Err(drawn),
        });
    });
    send
}

#[::core::prelude::v1::test]
fn drawings_on_screen_are_kept() {
    let start = Instant::now();
    let entry = |used| Cached {
        lang: "math".into(),
        source: "x".into(),
        dark: false,
        used,
        state: Ok(Slot::Failed(String::new())),
    };
    let mut cache: VecDeque<_> = (0..20).map(|_| entry(start)).collect();
    forget(&mut cache, start + Duration::from_secs(1));
    assert_eq!(cache.len(), 20);
    cache[15].used = start + Duration::from_secs(60);
    forget(&mut cache, start + Duration::from_secs(61));
    assert_eq!(cache.len(), 8);
}

fn preview_diagram(block: &crate::Block, workspace_document: bool) -> bool {
    block.diagram
        && !(workspace_document && matches!(&block.kind, crate::Kind::Code(lang) if lang == "math"))
}

#[::core::prelude::v1::test]
fn only_math_fences_preview_formulas() {
    for lang in ["math", "latex", "tex", "katex"] {
        let doc = crate::Document::parse(&format!("```{lang}\nx\n```"));
        let block = &doc.blocks[0].1;
        assert_eq!(preview_diagram(block, false), lang == "math");
        assert!(!preview_diagram(block, true));
    }
}
