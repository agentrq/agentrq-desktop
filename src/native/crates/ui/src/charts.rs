// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Native ChartSVG and HeatmapChart. Bucket dates and hours use the caller's clock.
use crate::scale::px;
use crate::{
    rows::text,
    theme::{DARK, Palette},
};
use chrono::{Datelike, Days, NaiveDate, NaiveDateTime};
use gpui::{prelude::*, *};
use std::collections::HashMap;

/// A labelled value emitted when a chart point is activated.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub label: String,
    pub count: u64,
}
impl EventEmitter<Sample> for Chart {}
/// Time series and optional fixed calendar range for a line plot.
/// Interactive line chart or heatmap with keyboard navigation.
pub struct ChartSvg {
    pub data: Vec<Sample>,
    pub color: u32,
    /// The number of calendar days shown, including the end date.
    pub fixed: Option<(usize, NaiveDate)>,
}
/// Colour ramp for heatmap cells.
#[derive(Clone, Copy)]
pub enum Scale {
    Gray,
    Yellow,
    Violet,
    Custom(u32),
}
/// Calendar interval represented by a heatmap cell.
#[derive(Clone, Copy)]
pub enum Granularity {
    Day,
    Hour { weekday_labels: bool, clock24: bool },
}
/// Counts keyed by date or hour within the displayed range.
pub struct HeatmapChart {
    pub data: HashMap<String, u64>,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
    pub granularity: Granularity,
    pub scale: Scale,
}
/// Data and geometry for a chart.
pub enum Plot {
    Line(ChartSvg),
    Heat(HeatmapChart),
}
pub struct Chart {
    pub plot: Plot,
    pub palette: Palette,
    label: String,
    focus: FocusHandle,
    hover: Option<usize>,
    cursor: usize,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct XY(f32, f32);
fn day(s: &str) -> String {
    match s.get(..10).and_then(|d| d.parse::<NaiveDate>().ok()) {
        Some(d) if s.len() == 10 => d.format("%m-%d").to_string(),
        Some(_) if s.as_bytes().get(10) == Some(&b' ') && s.get(11..16).is_some() => {
            s[11..16].into()
        }
        _ => s.to_owned(),
    }
}
fn compact(n: u64) -> String {
    match n {
        1_000_000.. => format!("{:.1}M", n as f64 / 1e6),
        1000.. => format!("{:.1}k", n as f64 / 1e3),
        _ => n.to_string(),
    }
}
impl ChartSvg {
    fn geometry(&self) -> (Vec<XY>, Vec<(f32, String)>, u64) {
        let n = self.data.len();
        let max = self
            .data
            .iter()
            .map(|d| d.count)
            .max()
            .map_or(0, |m| m.max(1));
        let mut labels = vec![];
        let mut points = vec![];
        if let Some((len, last)) = self.fixed.filter(|(len, _)| *len > 0) {
            let gap = self
                .data
                .last()
                .and_then(|d| d.label.parse::<NaiveDate>().ok())
                .map_or(0, |d| (last - d).num_days().max(0) as usize);
            let offset = len.saturating_sub(n).saturating_sub(gap);
            let step = 100. / len.max(n) as f32;
            for (i, s) in self.data.iter().enumerate() {
                points.push(XY(
                    (i as f32 + offset as f32 + 0.5) * step,
                    82. - 64. * s.count as f32 / max as f32,
                ));
            }
            let k = if len <= 7 {
                3
            } else if len <= 14 {
                4
            } else {
                6
            };
            for i in 0..k {
                let f = i as f32 / (k - 1) as f32;
                let back = ((1. - f) * (len - 1) as f32).round() as u64;
                if let Some(date) = last.checked_sub_days(Days::new(back)) {
                    let label = date.format("%m-%d").to_string();
                    if !labels.iter().any(|(_, l)| l == &label) {
                        labels.push(((f * (len - 1) as f32 + 0.5) * 100. / len as f32, label))
                    }
                }
            }
        } else {
            for (i, s) in self.data.iter().enumerate() {
                let x = if n == 1 {
                    50.
                } else {
                    5. + 90. * i as f32 / (n - 1) as f32
                };
                points.push(XY(x, 82. - 64. * s.count as f32 / max as f32));
                if n <= 7
                    || i % n.div_ceil(6) == 0
                    || i + 1 == n && labels.last().is_some_and(|(x, _)| *x < 85.)
                {
                    labels.push((x, day(&s.label)))
                }
            }
        }
        (points, labels, max)
    }
}

// Solve the tridiagonal system for a continuous cubic spline. The x samples
// are uniformly spaced, so only the vertical controls need a solve.
fn controls(points: &[XY]) -> Vec<(f32, f32)> {
    let n = points.len().saturating_sub(1);
    if n < 2 {
        return vec![];
    }
    let mut diag = vec![4.; n];
    let mut rhs: Vec<_> = points
        .windows(2)
        .map(|s| 4. * s[0].1 + 2. * s[1].1)
        .collect();
    diag[0] = 2.;
    diag[n - 1] = 7.;
    rhs[0] = points[0].1 + 2. * points[1].1;
    rhs[n - 1] = 8. * points[n - 1].1 + points[n].1;
    for i in 1..n {
        let m = (if i == n - 1 { 2. } else { 1. }) / diag[i - 1];
        diag[i] -= m;
        rhs[i] -= m * rhs[i - 1]
    }
    for i in (0..n).rev() {
        rhs[i] = (rhs[i] - rhs.get(i + 1).copied().unwrap_or(0.)) / diag[i]
    }
    (0..n)
        .map(|i| {
            let second = if i + 1 < n {
                2. * points[i + 1].1 - rhs[i + 1]
            } else {
                (points[n].1 + rhs[i]) / 2.
            };
            (rhs[i].clamp(10., 85.), second.clamp(10., 85.))
        })
        .collect()
}

/// The dotted lines at a card chart's quarters, behind its line or bars.
pub fn card_guides(p: Palette) -> impl IntoElement {
    canvas(|_, _, _| (), move |b, _, w, _| draw_guides(b, p, w))
        .absolute()
        .top_0()
        .left_0()
        .size_full()
}
fn draw_guides(bounds: Bounds<Pixels>, p: Palette, w: &mut Window) {
    let mut grid = PathBuilder::stroke(px(1.)).dash_array(&[px(2.), px(3.)]);
    for y in [0.25, 0.5, 0.75] {
        let at = bounds.origin + point(px(0.), bounds.size.height * y);
        grid.move_to(at);
        grid.line_to(at + point(bounds.size.width, px(0.)))
    }
    if let Ok(path) = grid.build() {
        w.paint_path(
            path,
            if p.stage == DARK.stage {
                rgba(0x27272a66)
            } else {
                rgb(p.line)
            },
        )
    }
}

/// Card series can contain fractions, so use the same curve after normalization.
pub fn card_line(values: Vec<f32>, color: u32, p: Palette) -> impl IntoElement {
    let n = values.len();
    let points = values
        .into_iter()
        .enumerate()
        .map(|(i, value)| {
            XY(
                if n == 1 {
                    50.
                } else {
                    5. + 90. * i as f32 / (n - 1) as f32
                },
                82. - 64. * value,
            )
        })
        .collect::<Vec<_>>();
    canvas(
        |_, _, _| (),
        move |b, _, w, _| draw(b, &points, None, color, p, w),
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
fn draw(
    bounds: Bounds<Pixels>,
    points: &[XY],
    active: Option<usize>,
    color: u32,
    p: Palette,
    w: &mut Window,
) {
    let pos = |x: f32, y: f32| {
        bounds.origin
            + point(
                bounds.size.width * (x / 100.),
                bounds.size.height * (y / 100.),
            )
    };
    draw_guides(bounds, p, w);
    let Some(&XY(x, y)) = points.first() else {
        return;
    };
    let mut line = PathBuilder::stroke(px(1.));
    if points.len() == 1 {
        line.move_to(pos(x - 5., y));
        line.line_to(pos(x + 5., y))
    } else {
        line.move_to(pos(x, y));
        if points.len() == 2 {
            line.line_to(pos(points[1].0, points[1].1))
        }
        for (pair, (a, b)) in points.windows(2).zip(controls(points)) {
            let dx = (pair[1].0 - pair[0].0) / 3.;
            line.cubic_bezier_to(
                pos(pair[1].0, pair[1].1),
                pos(pair[0].0 + dx, a),
                pos(pair[1].0 - dx, b),
            )
        }
    }
    if let Ok(path) = line.build() {
        w.paint_path(path, rgb(color))
    }
    if let Some(XY(x, y)) = active.and_then(|i| points.get(i)).copied() {
        let mut guide = PathBuilder::stroke(px(1.)).dash_array(&[px(2.), px(3.)]);
        guide.move_to(pos(x, 15.));
        guide.line_to(pos(x, 85.));
        if let Ok(path) = guide.build() {
            w.paint_path(path, rgb(p.rail))
        }
        w.paint_quad(
            fill(
                Bounds::new(pos(x, y) - point(px(3.), px(3.)), size(px(6.), px(6.))),
                rgb(color),
            )
            .corner_radii(px(3.)),
        )
    }
}

fn level(count: u64, max: u64) -> usize {
    if count == 0 || max == 0 {
        0
    } else {
        (4 * count as u128).div_ceil(max as u128).min(4) as usize
    }
}
impl Scale {
    fn color(self, l: usize, dark: bool) -> Rgba {
        if l == 0 {
            return if dark {
                rgba(0x27272a99)
            } else {
                rgb(0xf3f4f6)
            };
        }
        let base = match self {
            Scale::Custom(c) => c,
            Scale::Yellow if dark => 0xaec477,
            Scale::Violet if dark => 0xa8a3d9,
            _ if dark => return rgb([0, 0x52525c, 0x71717b, 0xd4d4d8, 0xfafafa][l]),
            _ => return rgb([0, 0xd1d5dc, 0x6a7282, 0x364153, 0][l]),
        };
        rgba((base << 8) | [0, 64, 128, 191, 255][l])
    }
}
#[derive(Default)]
struct Grid {
    headers: Vec<String>,
    rows: Vec<String>,
    cells: Vec<Option<Sample>>,
}
impl HeatmapChart {
    fn grid(&self) -> Grid {
        let mut grid = Grid::default();
        if self.start > self.end {
            return grid;
        }
        let start = self.start.date();
        let end = self.end.date();
        let (first, step) = match self.granularity {
            Granularity::Day => {
                grid.rows = ["", "Mon", "", "Wed", "", "Fri", ""]
                    .map(String::from)
                    .into();
                (
                    start
                        .checked_sub_days(Days::new(start.weekday().num_days_from_sunday().into()))
                        .unwrap_or(start),
                    7,
                )
            }
            Granularity::Hour { clock24, .. } => {
                grid.rows = (0..24)
                    .map(|h| {
                        if h % 6 != 0 {
                            String::new()
                        } else if clock24 {
                            format!("{h:02}")
                        } else {
                            let hour = if h % 12 == 0 { 12 } else { h % 12 };
                            format!("{hour}{}", if h < 12 { "a" } else { "p" })
                        }
                    })
                    .collect();
                (start, 1)
            }
        };
        for d in first.iter_days().take_while(|d| *d <= end).step_by(step) {
            let mut header = String::new();
            for r in 0..grid.rows.len() {
                let (key, label, enabled) = match self.granularity {
                    Granularity::Hour {
                        weekday_labels,
                        clock24,
                    } => {
                        header = d
                            .format(if weekday_labels { "%a" } else { "%b %-d" })
                            .to_string();
                        let dt = d
                            .and_hms_opt(r as u32, 0, 0)
                            .expect("hourly grids have exactly 24 rows");
                        (
                            dt.format("%Y-%m-%d %H:00").to_string(),
                            dt.format(if clock24 {
                                "%b %-d %H:00"
                            } else {
                                "%b %-d %-I:00 %p"
                            })
                            .to_string(),
                            dt >= self.start && dt <= self.end,
                        )
                    }
                    Granularity::Day => {
                        let Some(date) = d.checked_add_days(Days::new(r as u64)) else {
                            grid.cells.push(None);
                            continue;
                        };
                        if date.day() == 1 && date >= start && date < end {
                            header = date.format("%b").to_string()
                        }
                        (
                            date.to_string(),
                            date.format("%b %-d").to_string(),
                            date >= start && date <= end,
                        )
                    }
                };
                grid.cells.push(enabled.then(|| Sample {
                    label,
                    count: self.data.get(&key).copied().unwrap_or(0),
                }));
            }
            grid.headers.push(header)
        }
        grid
    }
}

// Keep text inside the plot at the first and last fifth of its width.
fn anchor(x: f32) -> (f32, f32) {
    if x < 20. {
        (x, 0.)
    } else if x > 80. {
        (0., 100. - x)
    } else {
        ((2. * x - 100.).max(0.), (100. - 2. * x).max(0.))
    }
}
fn at_x(x: f32) -> Div {
    let (left, right) = anchor(x);
    div()
        .absolute()
        .flex()
        .when(x < 20., |d| d.left(relative(left / 100.)))
        .when(x > 80., |d| d.right(relative(right / 100.)))
        .when((20. ..=80.).contains(&x), |d| {
            d.left(relative(left / 100.))
                .right(relative(right / 100.))
                .justify_center()
        })
}
#[std::prelude::v1::test]
fn align_labels_toward_the_plot_interior() {
    assert_eq!(anchor(5.), (5., 0.));
    assert_eq!(anchor(95.), (0., 5.));
    for x in [20., 38., 50., 71., 80.] {
        let (l, r) = anchor(x);
        assert_eq!((l + 100. - r) * 0.5, x);
    }
}
fn label(s: String, p: Palette) -> Div {
    text(s.to_uppercase(), 9., 9., p.muted)
        .font_weight(FontWeight::BLACK)
        .whitespace_nowrap()
}
fn empty(p: Palette) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(label("No data points".into(), p))
}
fn next(cells: &[Option<Sample>], index: usize, delta: isize) -> usize {
    let Some(i) = index.checked_add_signed(delta) else {
        return index;
    };
    if cells.get(i).is_some_and(Option::is_some) {
        i
    } else {
        index
    }
}
impl Chart {
    /// Create a focusable plot with an accessible label.
    pub fn new(
        label: impl Into<String>,
        plot: Plot,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            plot,
            palette,
            label: label.into(),
            focus: cx.focus_handle().tab_stop(true),
            hover: None,
            cursor: 0,
        }
    }
    fn hit(&self, i: usize, s: &Sample, cx: &Context<Self>) -> Stateful<Div> {
        let value = s.clone();
        div()
            .id(i)
            .role(Role::ListBoxOption)
            .aria_selected(self.cursor == i)
            .when(self.cursor == i, |d| d.aria_active_descendant())
            .aria_label(format!("{} {}", s.label, s.count))
            .cursor_pointer()
            .on_hover(cx.listener(move |v, inside, _, cx| {
                if *inside {
                    v.hover = Some(i)
                } else if v.hover == Some(i) {
                    v.hover = None
                }
                cx.notify()
            }))
            .on_click(cx.listener(move |v, _, w, cx| {
                v.cursor = i;
                w.focus(&v.focus, cx);
                cx.emit(value.clone());
                cx.notify()
            }))
    }
    fn line(&self, chart: &ChartSvg, active: Option<usize>, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let (points, labels, max) = chart.geometry();
        if points.is_empty() {
            return empty(p);
        }
        let color = chart.color;
        let mut area = div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden();
        for (i, XY(x, _)) in points.iter().enumerate() {
            let left = if i == 0 {
                0.
            } else {
                (x + points[i - 1].0) / 2.
            };
            let right = points.get(i + 1).map_or(100., |pt| (pt.0 + x) / 2.);
            area = area.child(
                self.hit(i, &chart.data[i], cx)
                    .absolute()
                    .left(relative(left / 100.))
                    .w(relative((right - left) / 100.))
                    .h_full(),
            )
        }
        let tip = active.and_then(|i| {
            points.get(i).map(|pt| {
                let sample = &chart.data[i];
                at_x(pt.0).top(relative(pt.1 / 100.)).mt(px(-27.)).child(
                    text(
                        format!("{}: {}", sample.label, sample.count),
                        10.,
                        16.,
                        0xffffff,
                    )
                    .whitespace_nowrap()
                    .bg(rgb(0x101828))
                    .rounded(px(4.))
                    .px(px(10.))
                    .py(px(4.)),
                )
            })
        });
        let graph = canvas(
            |_, _, _| (),
            move |b, _, w, _| draw(b, &points, active, color, p, w),
        )
        .absolute()
        .size_full();
        let axis = div().relative().h(px(22.)).w_full().children(
            labels
                .into_iter()
                .map(|(x, s)| at_x(x).bottom_0().child(label(s, p))),
        );
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                area.child(graph).children(tip).child(
                    div()
                        .absolute()
                        .top(relative(0.15))
                        .bottom(relative(0.15))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .children([max, max.div_ceil(2), 0].map(|n| label(compact(n), p))),
                ),
            )
            .child(axis)
    }
    fn heat(
        &self,
        heat: &HeatmapChart,
        grid: &Grid,
        active: Option<usize>,
        cx: &Context<Self>,
    ) -> Div {
        let p = self.palette;
        if grid.headers.is_empty() {
            return empty(p);
        }
        let max = heat.data.values().copied().max().unwrap_or(0);
        let column = || div().flex().flex_col().gap(px(3.)).min_h_0();
        let mut body = div().size_full().flex().gap(px(3.)).child(
            column().w(px(24.)).pt(px(20.)).children(
                grid.rows
                    .iter()
                    .map(|s| label(s.clone(), p).flex_1().flex().items_center()),
            ),
        );
        for (col, title) in grid.headers.iter().enumerate() {
            let mut group = column().flex_1().min_w_0().child(
                div().relative().h(px(17.)).flex_none().child(
                    label(title.clone(), p)
                        .absolute()
                        .when(col + 2 >= grid.headers.len(), |d| d.right_0()),
                ),
            );
            for row in 0..grid.rows.len() {
                let i = col * grid.rows.len() + row;
                let sample = &grid.cells[i];
                let l = level(sample.as_ref().map_or(0, |s| s.count), max);
                let cell = match sample {
                    Some(s) => self.hit(i, s, cx),
                    None => div().id(i).opacity(0.3),
                };
                group = group.child(
                    cell.flex_1()
                        .min_h_0()
                        .rounded(px(4.))
                        .bg(heat.scale.color(l, p.stage == DARK.stage))
                        .when(active == Some(i), |d| d.border_1().border_color(rgb(p.ink))),
                )
            }
            body = body.child(group)
        }
        body
    }
}
impl Plot {
    fn sample<'a>(&'a self, cells: &'a [Option<Sample>], index: usize) -> Option<&'a Sample> {
        match self {
            Self::Line(line) => line.data.get(index),
            Self::Heat(_) => cells.get(index)?.as_ref(),
        }
    }
}

impl Render for Chart {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let grid = match &self.plot {
            Plot::Heat(h) => h.grid(),
            Plot::Line(_) => Grid::default(),
        };
        let stride = grid.rows.len().max(1) as isize;
        if self.plot.sample(&grid.cells, self.cursor).is_none() {
            self.cursor = grid.cells.iter().position(Option::is_some).unwrap_or(0)
        }
        let active = self
            .hover
            .or_else(|| self.focus.is_focused(w).then_some(self.cursor));
        let area = match &self.plot {
            Plot::Line(line) => self.line(line, active, cx),
            Plot::Heat(heat) => self.heat(heat, &grid, active, cx),
        };
        let selected = active
            .and_then(|i| self.plot.sample(&grid.cells, i))
            .map(|s| format!("{} · {}", s.label, s.count));
        div()
            .id("plot")
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .role(Role::ListBox)
            .focus_visible(crate::rows::focus_ring)
            .aria_label(self.label.clone())
            .aria_value(selected.clone().unwrap_or_default())
            .child(area)
            .when_some(
                selected.filter(|_| matches!(self.plot, Plot::Heat(_))),
                |d, s| {
                    d.child(
                        text(s, 10., 16., 0xffffff)
                            .absolute()
                            .top_0()
                            .right_0()
                            .bg(rgb(0x101828))
                            .rounded(px(4.))
                            .px(px(10.))
                            .py(px(4.)),
                    )
                },
            )
            .on_key_down(cx.listener(move |v, e: &KeyDownEvent, _, cx| {
                if e.keystroke.modifiers != Modifiers::default() {
                    return;
                }
                let delta = match e.keystroke.key.as_str() {
                    "left" => -stride,
                    "right" => stride,
                    "up" => -1,
                    "down" => 1,
                    "enter" | "space" => {
                        if let Some(s) = v.plot.sample(&grid.cells, v.cursor) {
                            cx.emit(s.clone())
                        }
                        0
                    }
                    _ => return,
                };
                v.hover = None;
                v.cursor = match &v.plot {
                    Plot::Line(line) => v
                        .cursor
                        .checked_add_signed(delta)
                        .filter(|&i| i < line.data.len())
                        .unwrap_or(v.cursor),
                    Plot::Heat(_) => next(&grid.cells, v.cursor, delta),
                };
                cx.notify();
                cx.stop_propagation()
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ChartSvg, Granularity, HeatmapChart, Sample, Scale, XY, compact, controls, day, level, next,
    };
    fn sample(label: &str, count: u64) -> Sample {
        Sample {
            label: label.into(),
            count,
        }
    }
    #[test]
    fn line_samples_come_from_the_series_and_stop_at_its_end() {
        let plot = super::Plot::Line(ChartSvg {
            data: vec![sample("Today", 9)],
            color: 0,
            fixed: None,
        });
        assert_eq!(plot.sample(&[], 0), Some(&sample("Today", 9)));
        assert_eq!(plot.sample(&[], 1), None);
    }
    #[test]
    fn axes_and_spline() {
        let mut series = ChartSvg {
            data: vec![],
            color: 0,
            fixed: None,
        };
        assert_eq!(series.geometry(), (vec![], vec![], 0));
        series.data.push(sample("2026-03-01", 0));
        assert_eq!(
            series.geometry(),
            (vec![XY(50., 82.)], vec![(50., "03-01".into())], 1)
        );
        series.data.push(sample("2026-03-02", 20));
        assert_eq!(series.geometry().0, vec![XY(5., 82.), XY(95., 18.)]);
        assert!(controls(&series.geometry().0).is_empty());
        series.fixed = Some((5, "2026-03-03".parse().unwrap()));
        let (points, labels, max) = series.geometry();
        assert_eq!(points, vec![XY(50., 82.), XY(70., 18.)]);
        assert_eq!(labels.len(), 3);
        assert_eq!(max, 20);
        series.fixed = None;
        series.data = vec![sample("flat", 2); 18];
        let (points, labels, _) = series.geometry();
        assert_eq!(labels.last().unwrap().0, 95.);
        for (a, b) in controls(&points) {
            assert!((a - 18.).abs() < 0.001 && (b - 18.).abs() < 0.001)
        }
        assert_eq!(day("2024-01-01 09:15"), "09:15");
        assert_eq!([1, 2000, 1500000].map(compact), ["1", "2.0k", "1.5M"]);
    }
    #[test]
    fn empty_partial_and_hourly_buckets() {
        assert_eq!([0, 1, 2, 3, 4].map(|n| level(n, 4)), [0, 1, 2, 3, 4]);
        assert_eq!(level(u64::MAX, u64::MAX), 4);
        assert_eq!(level(12, 0), 0);
        assert_eq!(
            Scale::Custom(0xff0000).color(1, false),
            gpui::rgba(0xff000040)
        );
        assert_eq!(Scale::Violet.color(4, true), gpui::rgb(0xa8a3d9));
        assert_eq!(Scale::Yellow.color(4, true), gpui::rgb(0xaec477));
        assert_eq!(Scale::Gray.color(0, false), gpui::rgb(0xf3f4f6));
        let mut heat = HeatmapChart {
            data: [("2024-02-29".into(), 8), ("2024-02-29 23:00".into(), 4)].into(),
            start: "2024-02-29T23:00:00".parse().unwrap(),
            end: "2024-03-02T01:00:00".parse().unwrap(),
            granularity: Granularity::Day,
            scale: Scale::Gray,
        };
        let grid = heat.grid();
        assert_eq!(grid.headers, ["Mar"]);
        assert_eq!(grid.cells[4], Some(sample("Feb 29", 8)));
        assert_eq!(next(&grid.cells, 4, -1), 4);
        assert_eq!(next(&grid.cells, 4, 1), 5);
        assert_eq!(next(&grid.cells, 0, -1), 0);
        heat.granularity = Granularity::Hour {
            weekday_labels: true,
            clock24: true,
        };
        let grid = heat.grid();
        assert_eq!(grid.headers, ["Thu", "Fri", "Sat"]);
        assert_eq!(grid.cells[23], Some(sample("Feb 29 23:00", 4)));
        assert!(grid.cells[22].is_none() && grid.cells[50].is_none());
        assert_eq!(grid.rows[0], "00");
        assert_eq!(grid.rows[6], "06");
        heat.granularity = Granularity::Hour {
            weekday_labels: false,
            clock24: false,
        };
        let grid = heat.grid();
        assert_eq!(
            grid.rows
                .iter()
                .filter(|v| !v.is_empty())
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["12a", "6a", "12p", "6p"]
        );
        assert_eq!(grid.cells[23], Some(sample("Feb 29 11:00 PM", 4)));
        heat.end = heat.start - chrono::Duration::hours(1);
        assert!(heat.grid().cells.is_empty());
        let plot = super::Plot::Heat(heat);
        assert_eq!(
            plot.sample(&grid.cells, 23),
            Some(&sample("Feb 29 11:00 PM", 4))
        );
        assert_eq!(plot.sample(&grid.cells, 22), None);
    }
}
