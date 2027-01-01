// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::{Line, Page, View};
use crate::markdown::Style;
use gpui::{prelude::*, *};
use std::sync::LazyLock;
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
impl Page<'_> {
    pub(crate) fn code(
        &mut self,
        i: usize,
        lang: &str,
        raw: &Line,
        formatted: Option<&Line>,
    ) -> Div {
        let v = self.view;
        let p = v.palette;
        let dark = p.stage == ui::theme::DARK.stage;
        let modes = v.raw.clone();
        let show_raw = modes.borrow().contains(&i);
        let line = formatted.filter(|_| !show_raw).unwrap_or(raw);
        let copy = raw.text.clone();
        let numbers = (1..=line.text.lines().count())
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let mut actions = div().flex();
        let mut drawing = None;
        let mut expand = None;
        if preview_language(lang, &raw.text, v.pano, v.workspace_document) {
            if !show_raw {
                drawing = cached_diagram(lang, &raw.text);
            }
            let state = modes.clone();
            actions = actions.child(ui::forms::segmented(
                ("diagram-mode", i),
                "Diagram view",
                vec!["Preview".into(), "Code".into()],
                usize::from(show_raw || drawing.is_none()),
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
            expand = Some(v.button(
                ("preview", i),
                if drawing.is_some() || show_raw {
                    "Expand"
                } else {
                    "Open in preview"
                },
                move |w, cx| {
                    send(
                        crate::Action::AttachmentPreview {
                            language: language.clone(),
                            source: source.clone(),
                        },
                        w,
                        cx,
                    )
                },
            ));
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
        actions = actions.child(
            ui::copy::button(("copy", i), "Copy code", copy, p)
                .caption("Copy")
                .px(px(7.))
                .py(px(5.))
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(rgb(p.quiet)),
        );
        let actions = actions.children(expand);
        div()
            .w_full()
            .rounded(px(12.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(if dark { 0x303033 } else { 0xe2e2e2 }))
            .bg(rgb(if !dark {
                0xf8f8f8
            } else if v.conversation {
                0x111113
            } else {
                0x1f1f22
            }))
            .text_size(px(12.))
            .line_height(px(19.8))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .min_h(px(36.))
                    .px(px(8.))
                    // GPUI clips to a rectangle, not to the frame's corners.
                    .rounded_t(px(11.))
                    .bg(rgb(if !dark {
                        0xf0f0f1
                    } else if v.conversation {
                        0x1a1a1d
                    } else {
                        0x27272a
                    }))
                    .text_color(rgb(p.quiet))
                    .child(
                        div()
                            .when(v.conversation, |d| {
                                d.rounded_full()
                                    .px(px(8.))
                                    .bg(rgb(if dark { 0x27272a } else { 0xe3e3e3 }))
                                    .text_size(px(10.))
                                    .font_family(ui::fonts::system_mono())
                            })
                            .child(lang.to_owned()),
                    )
                    .child(actions),
            )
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
                        .when(dark, |d| d.bg(rgb(0xffffff)))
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
                    div()
                        .id(("code", i))
                        .flex()
                        .overflow_x_scroll()
                        .p(px(if v.conversation { 13. } else { 12. }))
                        .gap(px(14.))
                        .whitespace_nowrap()
                        .when(
                            !v.conversation
                                || show_raw && formatted.is_none() && line.text.lines().count() > 1,
                            |d| {
                                d.child(
                                    div()
                                        .font_family(ui::fonts::system_mono())
                                        .text_color(rgb(p.muted))
                                        .text_right()
                                        .child(numbers),
                                )
                            },
                        )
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
fn cached_diagram(lang: &str, source: &str) -> Option<Drawing> {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    if source.len() > crate::preview::LIMIT {
        return None;
    }
    thread_local! {static CACHE:RefCell<VecDeque<(String,String,Option<Drawing>)>>=const{RefCell::new(VecDeque::new())};}
    CACHE.with_borrow_mut(|cache| {
        if let Some((_, _, value)) = cache.iter().find(|(l, s, _)| l == lang && s == source) {
            return value.clone();
        }
        let drawing = crate::diagram::raster(lang, source).map(|png| {
            let size = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as f32 / 2.;
            let (w, h) = (size(16), size(20));
            (
                std::sync::Arc::new(Image::from_bytes(ImageFormat::Png, png)),
                w,
                h,
            )
        });
        cache.truncate(7);
        cache.push_front((lang.into(), source.into(), drawing.clone()));
        drawing
    })
}

fn preview_language(lang: &str, text: &str, pano: bool, workspace_document: bool) -> bool {
    if lang == "math" && workspace_document {
        return false;
    }
    if pano || lang == "math" {
        return matches!(lang, "math" | "mermaid")
            && !text.trim().is_empty()
            && text.encode_utf16().count() <= 20_000;
    }
    matches!(
        lang,
        "mmd" | "mermaid" | "plantuml" | "dot" | "graphviz" | "d2"
    )
}

#[::core::prelude::v1::test]
fn only_math_fences_preview_formulas() {
    for pano in [false, true] {
        assert!(preview_language("math", "x", pano, false));
        assert!(!preview_language("math", " ", pano, false));
        assert!(!preview_language("math", &"😀".repeat(10_001), pano, false));
        for lang in ["latex", "tex", "katex"] {
            assert!(!preview_language(lang, "x", pano, false));
        }
    }
    assert!(!preview_language("math", "x", false, true));
}
