// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A streamed unified patch. Both layouts refer to the same lines.
use gpui::{prelude::*, *};
use std::{cell::OnceCell, rc::Rc};
use ui::{scale::px, theme::Palette};

/// A unified diff with lazily computed file layouts.
#[derive(Default)]
pub struct Patch(Vec<File>);
struct File {
    path: String,
    hunks: Vec<Hunk>,
    layouts: [OnceCell<Layout>; 2],
}
struct Layout {
    state: ListState,
    rows: Rc<Vec<DiffRow>>,
}
enum DiffRow {
    Header(String),
    Unified(Line),
    Pair(Option<Line>, Option<Line>),
}
struct Hunk {
    header: String,
    lines: Vec<Line>,
}
#[derive(Clone)]
struct Line {
    sign: char,
    old: Option<u64>,
    new: Option<u64>,
    text: SharedString,
}

/// Keep the last two components of an absolute path.
pub fn short_path(s: &str) -> &str {
    if s.starts_with('/')
        && let Some((i, _)) = s.rmatch_indices('/').nth(1).filter(|(i, _)| *i > 0)
    {
        return &s[i + 1..];
    }
    s
}
fn start(s: &str) -> Option<(u64, u64)> {
    let range = s.strip_prefix("@@ -")?.split_once(" @@")?.0;
    let (a, b) = range.split_once(" +")?;
    let number = |part: &str| {
        let mut parts = part.split(',');
        let n = parts.next()?.parse().ok()?;
        if let Some(count) = parts.next() {
            count.parse::<u64>().ok()?;
        }
        parts.next().is_none().then_some(n)
    };
    Some((number(a)?, number(b)?))
}
impl Patch {
    /// Read files and hunks from a unified diff.
    pub fn parse(source: &str) -> Self {
        let mut files = Vec::<File>::new();
        let mut input = source.lines().peekable();
        let (mut old, mut new) = (0u64, 0u64);
        while let Some(line) = input.next() {
            if line.starts_with("--- ")
                && let Some(path) = input.peek().and_then(|s| s.strip_prefix("+++ "))
            {
                files.push(File {
                    path: path.into(),
                    hunks: vec![],
                    layouts: Default::default(),
                });
                input.next();
                continue;
            }
            let Some(file) = files.last_mut() else {
                continue;
            };
            if let Some(pair) = start(line) {
                (old, new) = pair;
                file.hunks.push(Hunk {
                    header: line.into(),
                    lines: vec![],
                });
                continue;
            }
            if let Some(hunk) = file.hunks.last_mut()
                && let Some(sign @ ('+' | '-' | ' ')) = line.chars().next()
            {
                let advance = |n: &mut u64| {
                    let result = *n;
                    *n = n.saturating_add(1);
                    result
                };
                hunk.lines.push(Line {
                    sign,
                    old: (sign != '+').then(|| advance(&mut old)),
                    new: (sign != '-').then(|| advance(&mut new)),
                    text: line[1..].into(),
                });
            }
        }
        Self(files)
    }

    /// Render the patch in split or unified mode.
    pub fn view(&self, id: &str, split: bool, p: Palette, dark: bool) -> Div {
        // The web's greys: the file's name, its lines and the bands between.
        let (path_ink, path_fill, line_ink) = if dark {
            (0xd4d4d8, rgba(0x27272acc), 0xe4e4e7)
        } else {
            (0x364153, rgba(0xf9fafbff), 0x1e2939)
        };
        let band = rgba(if dark { 0x18181b99 } else { 0xf9fafb99 });
        let blank = rgb(if dark { 0x18181b } else { 0xf9fafb });
        let header = move |s: String| {
            div()
                .px(px(8.))
                .py(px(4.))
                .border_b_1()
                .border_color(rgb(p.line))
                .bg(path_fill)
                .text_color(rgb(path_ink))
                .child(s)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .text_size(px(10.))
            .line_height(px(15.))
            .font_family(ui::fonts::system_mono())
            .text_color(rgb(line_ink))
            .children(self.0.iter().enumerate().map(|(i, file)| {
                let layout = file.layout(split);
                let rows = layout.rows.clone();
                let render = move |index: usize| {
                    let row = || div().flex().w_full();
                    let number = |n: Option<u64>| {
                        div()
                            .w(px(32.))
                            .flex_none()
                            .px(px(4.))
                            .text_right()
                            .text_color(rgb(p.muted))
                            .child(n.map(|n| n.to_string()).unwrap_or_default())
                    };
                    let shade = |l: Option<&Line>| match l.map(|l| l.sign) {
                        Some('+') => rgb(if dark { 0x13322d } else { 0xecfdf5 }),
                        Some('-') => rgb(if dark { 0x391f22 } else { 0xfef2f2 }),
                        None => blank,
                        _ => rgba(0),
                    };
                    match &rows[index] {
                        DiffRow::Header(h) => div()
                            .px(px(8.))
                            .py(px(2.))
                            .bg(band)
                            .text_color(rgb(p.muted))
                            .child(h.clone()),
                        DiffRow::Pair(a, b) => {
                            let half = |l: Option<&Line>, left: bool| {
                                div()
                                    .flex()
                                    .w_1_2()
                                    .min_w_0()
                                    .bg(shade(l))
                                    .when(!left, |d| d.border_l_1().border_color(rgb(p.line)))
                                    .when_some(l, |d, l| {
                                        d.child(number(if left { l.old } else { l.new })).child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .pr(px(8.))
                                                .child(l.text.clone()),
                                        )
                                    })
                            };
                            row()
                                .child(half(a.as_ref(), true))
                                .child(half(b.as_ref(), false))
                        }
                        DiffRow::Unified(l) => row()
                            .bg(shade(Some(l)))
                            .child(number(l.old))
                            .child(number(l.new))
                            .child(
                                div()
                                    .w(px(12.))
                                    .flex_none()
                                    .text_color(rgb(match l.sign {
                                        '+' => {
                                            if dark {
                                                0x34d399
                                            } else {
                                                0x047857
                                            }
                                        }
                                        '-' => {
                                            if dark {
                                                0xf87171
                                            } else {
                                                0xb91c1c
                                            }
                                        }
                                        _ => p.muted,
                                    }))
                                    .child(l.sign.to_string()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .pr(px(8.))
                                    .child(l.text.clone()),
                            ),
                    }
                };
                let body = div().id(format!("patch-{id}-{i}")).overflow_x_scroll();
                let body = if layout.rows.len() > 100 {
                    body.child(
                        gpui::list(layout.state.clone(), move |i, _, _| {
                            render(i).into_any_element()
                        })
                        .w_full()
                        .h(px(420.)),
                    )
                } else {
                    body.max_h(px(420.))
                        .overflow_y_scroll()
                        .children((0..layout.rows.len()).map(render))
                };
                div()
                    .border_1()
                    .border_color(rgb(p.line))
                    .rounded(px(4.))
                    .overflow_hidden()
                    .child(
                        header(short_path(&file.path).into())
                            .truncate()
                            .id(format!("patch-path-{id}-{i}"))
                            .tooltip(ui::tooltip::title(file.path.clone())),
                    )
                    .child(body)
            }))
    }
}
impl File {
    fn layout(&self, split: bool) -> &Layout {
        self.layouts[usize::from(split)].get_or_init(|| {
            let mut rows = vec![];
            for h in &self.hunks {
                rows.push(DiffRow::Header(h.header.clone()));
                if split {
                    rows.extend(
                        h.split()
                            .into_iter()
                            .map(|(a, b)| DiffRow::Pair(a.cloned(), b.cloned())),
                    );
                } else {
                    rows.extend(h.lines.iter().cloned().map(DiffRow::Unified));
                }
            }
            Layout {
                state: ListState::new(rows.len(), ListAlignment::Top, px(90.)),
                rows: Rc::new(rows),
            }
        })
    }
}
impl Hunk {
    fn split(&self) -> Vec<(Option<&Line>, Option<&Line>)> {
        let mut rows = vec![];
        let mut rest = self.lines.as_slice();
        while let Some(first) = rest.first() {
            if first.sign == ' ' {
                rows.push((Some(first), Some(first)));
                rest = &rest[1..];
                continue;
            }
            let (removed, next) = rest.split_at(rest.iter().take_while(|l| l.sign == '-').count());
            let (added, next) = next.split_at(next.iter().take_while(|l| l.sign == '+').count());
            rows.extend(
                (0..removed.len().max(added.len())).map(|i| (removed.get(i), added.get(i))),
            );
            rest = next;
        }
        rows
    }
}
#[std::prelude::v1::test]
fn hunks_and_unbalanced_replacements() {
    let p = Patch::parse(
        "ignored\n--- a\n+++ /src/lib/a\n@@ -1,3 +2,2 @@ name\n keep\n--- x\n-b\n+c\n…\n@@ -8 +12 @@\n+tail\n--- b\n+++ c",
    );
    assert_eq!(p.0.len(), 2);
    assert_eq!(short_path(&p.0[0].path), "lib/a");
    assert_eq!(short_path("a/b/c"), "a/b/c");
    let file = &p.0[0];
    assert_eq!(file.layout(false).rows.len(), 7);
    assert_eq!(file.layout(true).rows.len(), 6);
    assert!(std::ptr::eq(file.layout(true), file.layout(true)));
    let h = &file.hunks;
    let r = h[0].split();
    assert_eq!(r.len(), 3);
    assert_eq!(r[1].0.unwrap().text, "-- x");
    assert_eq!(r[1].1.unwrap().new, Some(3));
    assert_eq!(r[2].0.unwrap().old, Some(3));
    assert!(r[2].1.is_none());
    assert_eq!(h[1].lines[0].new, Some(12));
    assert_eq!(start("@@ -1,x +1 @@"), None);
}
