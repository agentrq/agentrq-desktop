// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V036 · Account totals are supplied by the server, including forks exactly once.
use super::*;
use chrono::{Datelike, Days, Local, Months, NaiveDate};
use gpui::{PathBuilder, canvas, point, relative};
use ui::charts::{Chart, ChartSvg, Granularity, HeatmapChart, Plot, Sample, Scale};
pub(super) const RANGES: [(&str, &str); 6] = [
    ("1d", "1D"),
    ("7d", "7D"),
    ("week", "WK"),
    ("30d", "30D"),
    ("month", "MO"),
    ("custom", "CUST"),
];
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Range {
    key: String,
    from: Option<NaiveDate>,
    end: NaiveDate,
    aggregate: String,
}
impl Range {
    fn new(key: &str, from: &str, to: &str, aggregate: &str) -> Option<Self> {
        let (from, end) = if key == "custom" {
            let a = from.parse::<NaiveDate>().ok()?;
            let b = to.parse::<NaiveDate>().ok()?;
            if a > b {
                return None;
            }
            (Some(a), b)
        } else {
            (None, Local::now().date_naive())
        };
        Some(Self {
            key: key.into(),
            from,
            end,
            aggregate: aggregate.into(),
        })
    }
    fn days(&self) -> usize {
        match self.key.as_str() {
            "week" | "7d" => 7,
            "30d" | "month" => 30,
            _ => self
                .from
                .map_or(0, |a| (self.end - a).num_days() as usize + 1),
        }
    }
    pub(super) fn params(&self) -> Vec<(&'static str, String)> {
        let mut q = vec![("range", self.key.clone())];
        if let Some(a) = self.from {
            for (name, day) in [("from", a), ("to", self.end)] {
                q.push((
                    name,
                    day.and_time(chrono::NaiveTime::MIN)
                        .and_utc()
                        .timestamp()
                        .to_string(),
                ))
            }
        }
        q
    }
    pub(super) fn aggregate(&self) -> &str {
        &self.aggregate
    }
}
async fn account(api: Api, range: Range) -> ApiResult<Value> {
    let mut stats = r::get_stats();
    let mut latency = r::get_stats_latency().query("aggregate", range.aggregate());
    for (k, v) in range.params() {
        stats = stats.query(k, &v);
        latency = latency.query(k, &v)
    }
    let mut data = json!(stats.send(&api).await?);
    match latency.send(&api).await {
        Ok(report) => data["latency"] = json!(report),
        Err(error) => data["latencyError"] = json!(failure(error)),
    }
    Ok(data)
}
fn demo(range: &Range, account: bool) -> Value {
    let mut data = json!({"summary":{"tasksCompleted":12,"tasksScheduled":1,"messages":45,"manualApprovals":3,"autoApprovals":5,"denies":1},
        "timeseries":{},"heatmap":{},"latency":{}});
    data["latency"]["summary"] = json!({"closed":0});
    if !account {
        data["summary"] = Value::Null;
    }
    if account {
        data["workspaces"] =
            json!([{"workspaceId":"w0","name":"Observatory","tasksCompleted":12,"messages":45}])
    }
    for (key, values) in [
        ("tasksCompleted", [1, 3, 0, 2, 1, 4, 1]),
        ("messages", [4, 12, 2, 7, 4, 10, 6]),
    ] {
        let series = values
            .iter()
            .enumerate()
            .filter_map(|(i, count)| {
                range
                    .end
                    .checked_sub_days(Days::new(6 - i as u64))
                    .map(|d| json!({"date":d.to_string(),"bucket":d.to_string(),"count":count}))
            })
            .collect::<Vec<_>>();
        data["timeseries"][key] = json!(series);
        data["heatmap"][key] = json!(series);
    }
    data
}
fn number(d: &Value, k: &str) -> u64 {
    d[k].as_u64().unwrap_or_default()
}
fn panel(title: &str, subtitle: &str, color: u32, p: Palette) -> Div {
    card(p)
        .rounded(px(4.))
        .shadow(ui::theme::shadow_sm())
        .p(px(24.))
        .gap(px(24.))
        .child(
            row()
                .gap(px(8.))
                .child(div().size(px(8.)).rounded_full().bg(rgb(color)))
                .child(tag(title, 11., p.ink))
                .child(fill())
                .child(tag(subtitle, 9., p.muted)),
        )
}
fn chart(
    t: &mut Desktop,
    data: &Value,
    range: &Range,
    title: &str,
    key: &str,
    color: u32,
    heat: bool,
    p: Palette,
    cx: &mut Cx,
) -> Div {
    let view = t
        .work
        .charts
        .entry((title.to_string(), t.dark))
        .or_insert_with(|| {
            let plot = if heat {
                let map = &data["heatmap"];
                let dt = |k: &str| {
                    map[k]
                        .as_i64()
                        .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
                        .map(|d| d.naive_utc())
                };
                let end = dt("rangeEnd").unwrap_or_else(|| {
                    range.end.and_hms_opt(23, 59, 59).expect("valid end of day")
                });
                let start = dt("rangeStart").unwrap_or_else(|| {
                    end.checked_sub_days(Days::new(range.days().saturating_sub(1) as u64))
                        .unwrap_or(end)
                });
                Plot::Heat(HeatmapChart {
                    start,
                    end,
                    granularity: if map["granularity"] == "hour" {
                        Granularity::Hour {
                            weekday_labels: range.key == "week",
                            clock24: AccountClock::current(cx).0,
                        }
                    } else {
                        Granularity::Day
                    },
                    scale: if !t.dark {
                        Scale::Gray
                    } else if key == "messages" {
                        Scale::Violet
                    } else {
                        Scale::Yellow
                    },
                    data: list(map, key)
                        .iter()
                        .map(|b| (string(b, "bucket").into(), number(b, "count")))
                        .collect(),
                })
            } else {
                let samples = list(&data["timeseries"], key)
                    .iter()
                    .map(|v| Sample {
                        label: string(v, "date").into(),
                        count: number(v, "count"),
                    })
                    .collect();
                Plot::Line(ChartSvg {
                    data: samples,
                    color,
                    fixed: (range.days() > 0).then_some((range.days(), range.end)),
                })
            };
            cx.new(|cx| Chart::new(title, plot, p, cx))
        })
        .clone();
    let subtitle = if heat {
        if data["heatmap"]["granularity"] == "hour" {
            "By hour"
        } else {
            "By day"
        }
    } else if key == "messages" {
        "Total messages"
    } else {
        "Daily trend"
    };
    panel(title, subtitle, color, p).child(div().h(px(224.)).child(view))
}
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',')
        }
        out.push(c);
    }
    out
}
fn activity(ws: &Value) -> u64 {
    number(ws, "tasksCompleted").saturating_add(number(ws, "messages"))
}
fn share(ws: &Value, busiest: u64) -> f32 {
    if busiest == 0 {
        0.
    } else {
        (100. * activity(ws) as f64 / busiest as f64).round() as f32 / 100.
    }
}
fn metric_label(label: &str, p: Palette) -> Div {
    tag(
        label,
        10.,
        if p.stage == theme::DARK.stage {
            p.quiet
        } else {
            p.muted
        },
    )
}
fn tag(label: &str, size: f32, color: u32) -> Div {
    ui::rows::tracked(
        &label.to_uppercase(),
        size,
        size / 10.,
        color,
        FontWeight::BLACK,
    )
}
fn breakdown(data: &Value, color: u32, compact: bool, p: Palette, cx: &Cx) -> Div {
    let workspaces = list(data, "workspaces");
    let busiest = workspaces.iter().map(activity).max().unwrap_or(0);
    let section = panel("By workspace", "Busiest first", color, p);
    if workspaces.is_empty() {
        return section.child(
            row()
                .justify_center()
                .py(px(32.))
                .border_1()
                .border_color(rgb(p.line))
                .child(tag("No activity in this range", 10., p.muted)),
        );
    }
    let line = || {
        row().px(px(8.)).gap(px(16.)).border_b_1().border_color(rgb(
            if p.stage == theme::LIGHT.stage {
                0xf3f4f6
            } else {
                p.line
            },
        ))
    };
    let mut rows = column().child(
        line()
            .pb(px(8.))
            .child(tag("Workspace", 9., p.muted).flex_1())
            .children(
                ["Completed", "Messages"].map(|s| tag(s, 9., p.muted).w(px(80.)).justify_end()),
            )
            .when(!compact, |d| d.child(tag("Share", 9., p.muted).w(px(112.))))
            .child(div().w(px(16.))),
    );
    for ws in workspaces {
        let name = string(ws, "name");
        let deleted = name.is_empty();
        let line = line()
            .h(px(41.5))
            .w_full()
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.))
                    .child(
                        div()
                            .size(px(6.))
                            .flex_none()
                            .rounded_full()
                            .bg(rgb(if deleted { p.rail } else { color })),
                    )
                    .child(
                        text(
                            if deleted { "Deleted workspace" } else { name }.to_owned(),
                            11.,
                            16.5,
                            if deleted { p.muted } else { p.button },
                        )
                        .font_weight(FontWeight::BLACK)
                        .truncate()
                        .when(deleted, |d| d.italic()),
                    ),
            )
            .children(["tasksCompleted", "messages"].map(|key| {
                text(grouped(number(ws, key)), 11., 16.5, p.ink)
                    .w(px(80.))
                    .text_right()
                    .font_weight(FontWeight::BLACK)
            }))
            .when(!compact, |d| {
                d.child(
                    div()
                        .w(px(112.))
                        .h(px(6.))
                        .bg(rgb(if p.stage == theme::LIGHT.stage {
                            0xf3f4f6
                        } else {
                            p.line
                        }))
                        .rounded(px(3.))
                        .child(
                            div()
                                .w(relative(share(ws, busiest)))
                                .h_full()
                                .rounded(px(3.))
                                .bg(rgb(color)),
                        ),
                )
            })
            .child(row().w(px(16.)).justify_end().when(!deleted, |d| {
                d.child(icon(
                    r#"<path stroke-width="2.5" d="M9 5l7 7-7 7"/>"#,
                    14.,
                    p.rail,
                ))
            }));
        rows = if deleted {
            rows.child(line)
        } else {
            let to = format!("/workspaces/{}/analytics", string(ws, "workspaceId"));
            rows.child(
                button(
                    to.clone(),
                    format!("Analytics for {name}"),
                    p,
                    cx,
                    move |t, _, _| t.visit(to.clone()),
                )
                .role(Role::Link)
                .child(line),
            )
        }
    }
    section.child(rows)
}

const METRICS: [(&str, &str); 4] = [
    ("startToClose", "Start → close"),
    ("worked", "Worked"),
    ("blocked", "Blocked"),
    ("needsInput", "Needs input"),
];
fn minutes(point: &Value, key: &str) -> Option<f64> {
    point[key]["seconds"].as_f64().map(|n| n / 60.)
}
fn duration(value: Option<f64>) -> String {
    match value {
        None => "—".into(),
        Some(v) if v < 10. => ((v * 10.).round() / 10.).to_string(),
        Some(v) => grouped(v.round() as u64),
    }
}
fn scale(max: f64) -> (f64, usize) {
    if max <= 0. {
        return (0.25, 4);
    }
    let raw = max / 5.;
    let base = 10f64.powf(raw.log10().floor());
    let step = [1., 2., 5., 10.]
        .map(|n| n * base)
        .into_iter()
        .find(|s| *s >= raw)
        .unwrap_or(base * 10.);
    (step, (max / step - 1e-9).ceil() as usize)
}
fn bucket(point: &Value, granularity: &str, clock: AccountClock) -> String {
    let Some(d) = chrono::DateTime::from_timestamp(number(point, "periodStart") as i64, 0) else {
        return String::new();
    };
    match granularity {
        "hour" => d
            .with_timezone(&Local)
            .format(clock.time_format())
            .to_string(),
        "month" => d.format("%b %Y").to_string(),
        _ => d.format("%b %-d").to_string(),
    }
}
// Positions are fractions of the available plot. Reserve 9% between labels.
fn spread(labels: &mut [(f32, String)]) {
    labels.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut floor = 0f32;
    for (y, _) in labels.iter_mut() {
        *y = y.max(floor);
        floor = *y + 0.09;
    }
    let mut ceiling = 1f32;
    for (y, _) in labels.iter_mut().rev() {
        *y = y.min(ceiling);
        ceiling = *y - 0.09;
    }
}
fn plot(t: &Desktop, latency: &Value, colors: [u32; 4], p: Palette, cx: &Cx) -> Div {
    let points = list(latency, "points");
    let n = points.len();
    let x = |i: usize| (i as f32 + 0.5) / n as f32;
    let values = METRICS.map(|(key, _)| points.iter().map(|v| minutes(v, key)).collect::<Vec<_>>());
    let (step, ticks) = scale(
        values
            .iter()
            .flatten()
            .flatten()
            .copied()
            .fold(0., f64::max),
    );
    let y = |v: f64| 1. - (v / (step * ticks as f64)) as f32;
    let active = t
        .work
        .get("hover-period")
        .parse::<usize>()
        .ok()
        .filter(|i| *i < n);
    let mut legend = row().flex_wrap().gap_x(px(16.)).gap_y(px(4.));
    let mut graph = div().relative().h(px(224.)).w_full();
    for i in 0..=ticks {
        let v = step * i as f64;
        graph = graph.child(
            div()
                .absolute()
                .top(relative(y(v)))
                .w_full()
                .h(px(1.))
                .bg(rgb(if i == 0 {
                    p.rail
                } else if t.dark {
                    p.line
                } else {
                    0xf3f4f6
                }))
                .child(
                    text(duration(Some(v)), 9., 9., p.muted)
                        .absolute()
                        .right_full()
                        .w(px(40.))
                        .text_right()
                        .whitespace_nowrap()
                        .mr(px(8.))
                        .mt(px(-4.5))
                        .font_weight(FontWeight::BLACK),
                ),
        );
    }
    let mut ends = vec![];
    for (idx, (_, label)) in METRICS.iter().enumerate() {
        let color = colors[idx];
        let dashed = idx >= 2;
        let mark = row().w(px(16.)).gap(px(3.)).children(
            (0..if dashed { 3 } else { 1 }).map(|_| div().flex_1().h(px(2.)).bg(rgb(color))),
        );
        legend = legend.child(
            row()
                .gap(px(6.))
                .child(mark)
                .child(tag(label, 10., p.quiet)),
        );
        let line = &values[idx];
        if let Some(&last) = line.iter().rev().flatten().next() {
            ends.push((y(last), duration(Some(last))))
        }
        let mut segments = Vec::new();
        let mut prev = false;
        for (i, val) in line.iter().enumerate() {
            let Some(val) = val else {
                prev = false;
                continue;
            };
            let (a, b) = (x(i), y(*val));
            let next = line.get(i + 1).is_some_and(Option::is_some);
            if active == Some(i) || (!prev && !next) {
                graph = graph.child(
                    div()
                        .absolute()
                        .left(relative(a))
                        .top(relative(b))
                        .ml(px(-6.))
                        .mt(px(-6.))
                        .size(px(12.))
                        .rounded_full()
                        .bg(rgb(color))
                        .border_2()
                        .border_color(rgb(p.stage)),
                );
            }
            if prev || next {
                segments.push((a, b, prev))
            }
            prev = true;
        }
        if !segments.is_empty() {
            graph = graph.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, w, _| {
                        let mut path = PathBuilder::stroke(px(2.));
                        if dashed {
                            path = path.dash_array(&[px(6.), px(4.)]);
                        }
                        for &(a, b, join) in &segments {
                            let pos = bounds.origin
                                + point(bounds.size.width * a, bounds.size.height * b);
                            if join {
                                path.line_to(pos)
                            } else {
                                path.move_to(pos)
                            }
                        }
                        if let Ok(path) = path.build() {
                            w.paint_path(path, rgb(color))
                        }
                    },
                )
                .absolute()
                .size_full(),
            );
        }
    }
    if ends.is_empty() {
        graph = graph.child(
            row().size_full().justify_center().child(
                text("NO CLOSED TASKS IN THIS RANGE", 10., 15., p.muted)
                    .italic()
                    .font_weight(FontWeight::BLACK),
            ),
        );
    } else if !t.work.compact {
        spread(&mut ends);
        for (pos, label) in ends {
            graph = graph.child(
                text(label, 9., 13., p.quiet)
                    .absolute()
                    .left_full()
                    .w(px(40.))
                    .whitespace_nowrap()
                    .ml(px(8.))
                    .top(relative(pos))
                    .mt(px(-6.5))
                    .font_weight(FontWeight::BLACK),
            );
        }
    }
    let mut labels = div().relative().h(px(16.)).mt(px(4.));
    for (i, v) in points.iter().enumerate() {
        let date = bucket(v, string(latency, "granularity"), AccountClock::current(cx));
        if (n - 1 - i) % n.div_ceil(6) == 0 {
            labels = labels.child(
                text(date.to_uppercase(), 9., 14., p.muted)
                    .font_weight(FontWeight::BLACK)
                    .absolute()
                    .left(relative(x(i)))
                    .w(px(60.))
                    .ml(px(-30.))
                    .text_center(),
            );
        }
        let title = format!("{date} · {} closed", number(v, "closed"));
        let rows = METRICS.map(|(key, label)| {
            let val = minutes(v, key);
            format!(
                "{label}  {}{}",
                duration(val),
                if val.is_some() { " min" } else { "" }
            )
        });
        graph = graph.child(
            div()
                .id(("period", i))
                .role(Role::Group)
                .aria_label(format!("{title}, {}", rows.join(", ")))
                .absolute()
                .left(relative(i as f32 / n as f32))
                .w(relative(1. / n as f32))
                .h_full()
                .on_hover(cx.listener(move |t, inside, _, cx| {
                    if *inside {
                        t.work.set("hover-period", i.to_string());
                    } else if t.work.get("hover-period") == i.to_string() {
                        t.work.set("hover-period", "");
                    }
                    cx.notify();
                })),
        );
        if active == Some(i) {
            graph = graph.child(
                div()
                    .absolute()
                    .left(relative(x(i)))
                    .h_full()
                    .w(px(1.))
                    .bg(rgb(p.rail))
                    .child(
                        column()
                            .absolute()
                            .ml(px(if x(i) > 0.6 { -176. } else { 8. }))
                            .w(px(168.))
                            .bg(rgb(0x101828))
                            .rounded(px(4.))
                            .p(px(9.))
                            .child(text(title, 10., 16., 0xffffff).font_weight(FontWeight::BLACK))
                            .children(rows.into_iter().enumerate().map(|(j, s)| {
                                row()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .size(px(8.))
                                            .rounded_full()
                                            .bg(rgb(colors[j]))
                                            .border_1()
                                            .border_color(rgb(0xffffff)),
                                    )
                                    .child(text(s, 10., 16., 0xffffff))
                            })),
                    ),
            );
        }
    }
    column().min_w_0().gap(px(12.)).child(legend).child(
        column()
            .ml(px(48.))
            .when(!t.work.compact, |d| d.mr(px(40.)))
            .child(graph)
            .child(labels),
    )
}
fn latency(t: &mut Desktop, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let summary = &data["latency"]["summary"];
    let green = if t.dark { 0xaec477 } else { 0x27272a };
    let violet = if t.dark { 0xa8a3d9 } else { 0x71717a };
    let tabs = stats_tabs(
        "aggregate",
        "Task latency",
        false,
        [("p50", "P50"), ("min", "MIN"), ("max", "MAX")],
        t.work.or("aggregate", "p50"),
        p,
        cx,
    );
    let body = card(p)
        .rounded(px(4.))
        .shadow(ui::theme::shadow_sm())
        .p(px(24.))
        .gap(px(24.))
        .child(
            actions()
                .gap(px(8.))
                .gap_y(px(12.))
                .child(div().size(px(8.)).rounded_full().bg(rgb(green)))
                .child(tag("Task latency", 11., p.ink))
                .child(tag(
                    &format!("Minutes · {} closed", grouped(number(summary, "closed"))),
                    9.,
                    p.muted,
                ))
                .child(fill())
                .child(tabs),
        )
        .when_some(data["latencyError"].as_str(), |body, reason| {
            body.child(
                text(reason.to_owned(), 12., 18., 0xef4444)
                    .id("latency-error")
                    .role(Role::Alert)
                    .aria_label(reason.to_owned()),
            )
        });
    if summary.is_null() {
        return body.child(chip("Retry latency", false, p, cx, |t, _, _| {
            t.work.refresh()
        }));
    }
    let colors = [green, violet, green, violet];
    let mut grid = column().gap(px(12.)).min_w_0();
    for i in [0, 2] {
        let mut band = row().items_stretch().gap(px(12.));
        for j in i..i + 2 {
            let (key, label) = METRICS[j];
            let count = number(&summary[key], "count");
            let value = minutes(summary, key);
            band = band.child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.))
                    .p(px(16.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .rounded(px(4.))
                    .child(
                        row()
                            .items_start()
                            .gap(px(6.))
                            .child(
                                div()
                                    .size(px(8.))
                                    .mt(px(2.))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(rgb(colors[j])),
                            )
                            .child(if key == "startToClose" {
                                // Keep the arrow with Start while allowing Close to wrap.
                                row().min_w_0().flex_1().flex_wrap().gap_x(px(3.)).children(
                                    ["Start →", "Close"].map(|s| {
                                        metric_label(s, p).line_height(px(12.5)).flex_none()
                                    }),
                                )
                            } else {
                                metric_label(label, p).line_height(px(12.5)).min_w_0()
                            }),
                    )
                    .child(
                        row()
                            .items_baseline()
                            .gap(px(4.))
                            .child(
                                text(duration(value), 24., 24., p.ink)
                                    .font_weight(FontWeight::BLACK),
                            )
                            .when(value.is_some(), |d| {
                                d.child(
                                    text("min", 10., 15., p.muted).font_weight(FontWeight::BLACK),
                                )
                            }),
                    )
                    .child(tag(
                        &format!(
                            "{} task{}",
                            grouped(count),
                            if count == 1 { "" } else { "s" }
                        ),
                        9.,
                        p.muted,
                    )),
            );
        }
        grid = grid.child(band);
    }
    let aggregate = t.work.or("aggregate", "p50").to_owned();
    let graph = plot(t, &data["latency"], colors, p, cx)
        .id("task-latency")
        .role(Role::Group)
        .aria_label(format!("Task latency in minutes, {aggregate}"));
    let stack = t.work.stack;
    body.child(
        div()
            .flex()
            .gap(px(24.))
            .when(stack, |d| d.flex_col())
            .child(grid.when(!stack, |d| d.flex_1()))
            .child(graph.when(!stack, |d| d.flex_1().flex_grow(2.2))),
    )
}
// A failed range request must leave the filters describing the report still
// on screen. Keep the last successful response through rapid successive clicks.
pub(super) struct PreviousReport {
    data: Value,
    filters: [String; 4],
}

const FILTERS: [&str; 4] = ["range", "aggregate", "From", "To"];

fn refresh_report(work: &mut Pages) {
    if let Some(data) = work.data.take() {
        let mut filters = FILTERS.map(|key| work.get(key).to_owned());
        if waiting_for_dates(&filters[0], &filters[2], &filters[3]) {
            filters[0] = work.or("previous-range", "7d").to_owned();
        }
        work.previous_report = Some(PreviousReport { data, filters });
    }
    work.refresh();
}

fn stats_tabs<const N: usize>(
    key: &'static str,
    label: &str,
    stretch: bool,
    items: [(&'static str, &'static str); N],
    selected: &str,
    p: Palette,
    cx: &Cx,
) -> gpui::Stateful<Div> {
    let weak = cx.weak_entity();
    ui::forms::segmented(
        key,
        label,
        items.iter().map(|(_, label)| (*label).into()).collect(),
        items
            .iter()
            .position(|(id, _)| *id == selected)
            .unwrap_or(0),
        if stretch {
            ui::forms::SegmentStyle::Stretch
        } else {
            ui::forms::SegmentStyle::Default
        },
        p,
        move |index, _, cx| {
            let _ = weak.update(cx, |t, cx| {
                let value = items[index].0;
                if key == "range" && value == "custom" {
                    let previous = t.work.or("range", "7d").to_owned();
                    t.work.set("previous-range", previous);
                }
                if !waiting_for_dates(value, t.work.get("From"), t.work.get("To")) {
                    refresh_report(&mut t.work);
                }
                t.work.set(key, value);
                t.work.set("calendar", "");
                cx.notify();
            });
        },
    )
    .flex_nowrap()
    .max_w_full()
    .h(px(39.))
}

fn waiting_for_dates(range: &str, from: &str, to: &str) -> bool {
    range == "custom" && (from.is_empty() || to.is_empty())
}
#[test]
fn a_partial_window_keeps_the_previous_report() {
    assert!(waiting_for_dates("custom", "", "2026-01-12"));
    assert!(waiting_for_dates("custom", "2026-01-10", ""));
    assert!(!waiting_for_dates("custom", "2026-01-10", "2026-01-12"));
    assert!(!waiting_for_dates("7d", "", ""));
}
fn calendar_step(date: NaiveDate, key: &str) -> Option<NaiveDate> {
    match key {
        "left" => date.pred_opt(),
        "right" => date.succ_opt(),
        "up" => date.checked_sub_days(Days::new(7)),
        "down" => date.checked_add_days(Days::new(7)),
        "pageup" => date.checked_sub_months(Months::new(1)),
        "pagedown" => date.checked_add_months(Months::new(1)),
        _ => None,
    }
}
#[test]
fn calendar_handles_short_months_and_year_boundaries() {
    for (start, key, end) in [
        ("2024-01-31", "pagedown", "2024-02-29"),
        ("2024-03-31", "pageup", "2024-02-29"),
        ("2024-01-01", "left", "2023-12-31"),
        ("2023-12-31", "right", "2024-01-01"),
        ("2024-03-01", "up", "2024-02-23"),
        ("2024-02-23", "down", "2024-03-01"),
    ] {
        assert_eq!(
            calendar_step(start.parse().unwrap(), key)
                .unwrap()
                .to_string(),
            end
        );
    }
    assert_eq!(calendar_step(NaiveDate::MIN, "left"), None);
    assert_eq!(calendar_step(NaiveDate::MAX, "tab"), None);
}

fn pick_day(t: &mut Desktop, field: &str, day: Option<NaiveDate>) {
    t.work.set("calendar", "");
    let other = if field == "From" { "To" } else { "From" };
    if day.is_none() || !t.work.get(other).is_empty() {
        refresh_report(&mut t.work);
    }
    t.work
        .set(field, day.map(|d| d.to_string()).unwrap_or_default());
}
fn date_input(t: &Desktop, field: &'static str, p: Palette, cx: &Cx) -> Div {
    let value = t.work.get(field);
    let today = Local::now().date_naive();
    let active = t.work.get("calendar") == field;
    let date = value.parse().unwrap_or(today);
    let label = if value.is_empty() {
        "mm/dd/yyyy".into()
    } else {
        date.format("%m/%d/%Y").to_string()
    };
    let mut body=div().relative().w(px(96.)).child(
        button(field,format!("{field} {label}"),p,cx,move|t,_,_|{
            t.work.set("calendar",if active {""} else {field});
            t.work.set("cursor-date",date.to_string());
        }).opener(active,cx.listener(|t,_,_,cx|{t.work.set("calendar","");cx.notify()})).w_full().h(px(24.)).justify_between()
        .child(text(label,10.,15.,p.ink).font_weight(FontWeight::BLACK))
        .child(ui::icons::icon(r#"<g stroke-width="2"><rect x="3" y="5" width="18" height="16" rx="2"/><path d="M3 10h18M7 3v4m10-4v4"/></g>"#,13.,p.quiet)));
    if !active {
        return body;
    }
    let cursor = t
        .work
        .get("cursor-date")
        .parse::<NaiveDate>()
        .unwrap_or(date);
    let first = cursor.with_day(1).expect("every month has a first day");
    let mut header = row().justify_between();
    for (key, arrow) in [("pageup", "‹"), ("pagedown", "›")] {
        if key == "pagedown" {
            header = header.child(
                text(cursor.format("%B %Y").to_string(), 13., 20., p.ink)
                    .font_weight(FontWeight::BOLD),
            );
        }
        header = header.child(
            button(
                key,
                if key == "pageup" {
                    "Previous month"
                } else {
                    "Next month"
                },
                p,
                cx,
                move |t, _, _| {
                    if let Some(day) = calendar_step(cursor, key) {
                        t.work.set("cursor-date", day.to_string());
                    }
                },
            )
            .size(px(28.))
            .justify_center()
            .child(arrow),
        );
    }
    let mut popup = column()
        .id("analytics-calendar")
        .gap(px(4.))
        .p(px(12.))
        .mt(px(28.))
        .bg(rgb(p.stage))
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(p.line))
        .shadow_lg()
        .occlude()
        .on_mouse_down_out(cx.listener(|t, _, _, cx| {
            t.work.set("calendar", "");
            cx.notify()
        }))
        .child(header)
        .child(
            row().children(
                ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
                    .map(|s| text(s, 11., 18., p.muted).w(px(32.)).text_center()),
            ),
        );
    let offset = first.weekday().num_days_from_monday() as usize;
    for week in 0..6 {
        let mut days = row();
        let mut any = false;
        for i in week * 7..week * 7 + 7 {
            let Some(day) = first.with_day((i + 1usize).saturating_sub(offset) as u32) else {
                days = days.child(div().w(px(32.)));
                continue;
            };
            any = true;
            days = days.child(
                button(("day", i), day.to_string(), p, cx, move |t, _, _| {
                    pick_day(t, field, Some(day))
                })
                .size(px(32.))
                .justify_center()
                .when(cursor == day, |d| d.bg(rgb(p.ink)))
                .child(text(
                    day.day().to_string(),
                    12.,
                    16.,
                    if day == cursor { p.stage } else { p.ink },
                )),
            );
        }
        if any {
            popup = popup.child(days);
        }
    }
    popup = popup.child(
        row()
            .justify_between()
            .child(
                button("today", "Today", p, cx, move |t, _, _| {
                    pick_day(t, field, Some(today))
                })
                .child(text("Today", 12., 20., p.button)),
            )
            .child(
                button("clear", "Clear", p, cx, move |t, _, _| {
                    pick_day(t, field, None)
                })
                .child(text("Clear", 12., 20., p.button)),
            ),
    );
    body = body.child(ui::Layer::popup(popup));
    body.capture_key_down(cx.listener(move |t, e: &gpui::KeyDownEvent, _, cx| {
        match e.keystroke.key.as_str() {
            "escape" => t.work.set("calendar", ""),
            "tab" => {
                t.work.set("calendar", "");
                cx.notify();
                return;
            }
            "enter" | "space" => pick_day(t, field, Some(cursor)),
            "delete" | "backspace" => pick_day(t, field, None),
            key => {
                if let Some(day) = calendar_step(cursor, key) {
                    t.work.set("cursor-date", day.to_string())
                } else {
                    return;
                }
            }
        }
        cx.stop_propagation();
        cx.notify();
    }))
}
pub(super) fn report<F: Future<Output = ApiResult<Value>> + Send + 'static>(
    t: &mut Desktop,
    p: Palette,
    small: bool,
    cx: &mut Cx,
    header: Div,
    account: bool,
    team: bool,
    read: impl FnOnce(Api, Range) -> F + Send + 'static,
) -> Div {
    if !t.work.error.is_empty()
        && let Some(previous) = t.work.previous_report.take()
    {
        for (key, value) in FILTERS.into_iter().zip(previous.filters) {
            t.work.set(key, value);
        }
        t.work.data = Some(previous.data);
    }
    let selected = t.work.or("range", "7d").to_owned();
    let tabs =
        stats_tabs("range", "Range", small, RANGES, &selected, p, cx).when(small, |d| d.w_full());
    let filters = actions()
        .gap(px(8.))
        .child(tabs)
        .when(selected == "custom", |d| {
            d.child(
                row()
                    .px(px(8.))
                    .gap(px(8.))
                    .child(date_input(t, "From", p, cx))
                    .child(text("–", 10., 16., p.quiet))
                    .child(date_input(t, "To", p, cx))
                    .child(
                        button("apply", "Apply", p, cx, |t, _, _| {
                            refresh_report(&mut t.work)
                        })
                        .size(px(24.))
                        .justify_center()
                        .child(ui::icons::icon(
                            r#"<path stroke-width="3" d="m5 13 4 4L19 7"/>"#,
                            16.,
                            p.quiet,
                        )),
                    ),
            )
        });
    let mut page = scroll("analytics").gap(px(32.)).child(filters);
    let shell = column()
        .size_full()
        .px(px(if small { 24. } else { 16. }))
        .pt(crate::screens::page_top(32.))
        .pr(px(if small { 24. } else { 16. }))
        .child(header);
    let requested = if waiting_for_dates(&selected, t.work.get("From"), t.work.get("To")) {
        t.work.or("previous-range", "7d")
    } else {
        &selected
    };
    let Some(range) = Range::new(
        requested,
        t.work.get("From"),
        t.work.get("To"),
        t.work.or("aggregate", "p50"),
    ) else {
        return shell.child(page.child(hint("Choose a valid date range.", p)));
    };
    let settings = range.clone();
    let Some(mut data) = t.load(
        if t.demo {
            demo(&range, account)
        } else {
            Value::Null
        },
        move |api| read(api, settings),
        cx,
    ) else {
        return shell.child(page.pb_0().gap_0().child(t.pending(p)));
    };
    // Keep the last accepted series when only the aggregation was refused.
    // A new date range must never show latency from the previous window.
    if let Some(previous) = t.work.previous_report.take()
        && data["latencyError"].is_string()
        && previous.filters[1] != t.work.get("aggregate")
        && [0, 2, 3]
            .into_iter()
            .all(|i| previous.filters[i] == t.work.get(FILTERS[i]))
    {
        t.work.set("aggregate", previous.filters[1].clone());
        data["latency"] = previous.data["latency"].clone();
        t.work.data = Some(data.clone());
    }
    if !data["summary"].is_object()
        && !data["timeseries"].is_object()
        && !data["heatmap"].is_object()
    {
        return shell.child(page.child(hint("No activity in this range.", p)));
    }
    let (green, purple) = if t.dark {
        (0xaec477, 0xa8a3d9)
    } else {
        (0x27272a, 0x27272a)
    };
    let summary = [
        ("tasksCompleted", "Completed", green),
        ("tasksScheduled", "Scheduled", p.muted),
        ("messages", "Messages", purple),
        ("manualApprovals", "Manual", p.muted),
        ("autoApprovals", "Auto", p.muted),
        ("denies", "Denies", p.muted),
    ];
    let mut cards = column().gap(px(16.)).flex_shrink_0();
    for chunk in summary.chunks(if small {
        2
    } else if t.work.stack {
        3
    } else {
        6
    }) {
        let mut band = row().gap(px(16.));
        for &(key, label, color) in chunk {
            band = band.child(
                card(p)
                    .shadow(ui::theme::shadow_sm())
                    .flex_1()
                    .min_w_0()
                    .h(px(93.))
                    .rounded(px(4.))
                    .py(px(20.))
                    .pl(px(20.))
                    .pr(px(4.))
                    .gap(px(6.))
                    .child(
                        row()
                            .gap(px(6.))
                            .child(div().size(px(6.)).rounded_full().bg(rgb(color)))
                            .child(metric_label(label, p).flex_none()),
                    )
                    .child(
                        text(grouped(number(&data["summary"], key)), 30., 30., p.ink)
                            .font_weight(FontWeight::BLACK),
                    ),
            )
        }
        cards = cards.child(band)
    }
    if data["summary"].is_object() {
        page = page.child(cards)
    }
    if account {
        page = page.child(breakdown(&data, green, t.work.compact, p, cx))
    }
    if !team {
        page = page.child(latency(t, &data, p, cx))
    }
    for heat in [true, false] {
        let mut panels = div()
            .flex()
            .flex_shrink_0()
            .gap(px(24.))
            .when(t.work.stack, |d| d.flex_col());
        for (title, key, color) in [
            (
                if heat {
                    "Task Activity Heatmap"
                } else {
                    "Task Completion Velocity"
                },
                "tasksCompleted",
                green,
            ),
            (
                if heat {
                    "Message Activity Heatmap"
                } else {
                    "Communication Volume"
                },
                "messages",
                purple,
            ),
        ] {
            panels = panels.child(
                chart(t, &data, &range, title, key, color, heat, p, cx)
                    .min_w_0()
                    .when(!t.work.stack, |d| d.flex_1()),
            )
        }
        page = page.child(panels)
    }
    shell.child(page)
}
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    report(
        t,
        p,
        small,
        cx,
        heading("Analytics", small, p)
            .line_height(px(32.))
            .mb(px(32.)),
        true,
        false,
        account,
    )
}
#[test]
fn date_windows() {
    assert!(Range::new("custom", "2026-04-03", "2026-04-02", "min").is_none());
    let custom = Range::new("custom", "2026-04-03", "2026-04-03", "max").unwrap();
    assert_eq!(custom.days(), 1);
    assert_eq!(custom.params().len(), 3);
    for (key, n) in [
        ("1d", 0),
        ("7d", 7),
        ("week", 7),
        ("month", 30),
        ("30d", 30),
    ] {
        let range = Range::new(key, "", "", "p50").unwrap();
        assert_eq!(range.days(), n);
        assert_eq!(range.params().len(), 1);
        assert_eq!(demo(&range, true)["summary"]["tasksCompleted"], 12);
        assert!(demo(&range, false)["workspaces"].is_null());
    }
}

#[test]
fn dashboard_display() {
    assert_eq!(share(&json!({}), 0), 0.);
    assert_eq!(share(&json!({"tasksCompleted":1,"messages":1}), 3), 0.67);
    assert_eq!(
        duration(minutes(&json!({"worked":{"seconds":null}}), "worked")),
        "—"
    );
    assert_eq!(
        duration(minutes(&json!({"worked":{"seconds":93.5}}), "worked")),
        "1.6"
    );
    assert_eq!(duration(Some(12345.6)), "12,346");
    assert_eq!(duration(Some(0.)), "0");
    assert_eq!(scale(0.), (0.25, 4));
    assert_eq!(scale(19.), (5., 4));
    let local = chrono::DateTime::from_timestamp(0, 0)
        .unwrap()
        .with_timezone(&Local);
    assert_eq!(
        bucket(&json!({}), "hour", AccountClock(false)),
        local.format("%I:%M %p").to_string()
    );
    assert_eq!(bucket(&json!({}), "day", AccountClock(true)), "Jan 1");
    assert_eq!(bucket(&json!({}), "month", AccountClock(true)), "Jan 1970");
    let mut labels = [
        (1., String::new()),
        (1., String::new()),
        (0., String::new()),
    ];
    spread(&mut labels);
    assert_eq!(labels.map(|v| (v.0 * 100.).round()), [0., 91., 100.]);
}

#[tokio::test]
async fn account_and_latency_use_the_same_window_and_keep_totals_on_latency_failure() {
    use super::test_server::{TestServer, reply};
    let server = TestServer::start(|req| {
        assert_eq!(req.method, "GET");
        match req.target.as_str() {
            "/api/v1/stats?range=7d" => reply("200 OK", &[], r#"{"summary":{"tasksCompleted":4}}"#),
            "/api/v1/stats/latency?aggregate=p50&range=7d" => {
                reply("200 OK", &[], r#"{"summary":{"closed":3}}"#)
            }
            "/api/v1/stats?range=custom&from=86400&to=172800" => {
                reply("200 OK", &[], r#"{"summary":{"messages":9}}"#)
            }
            "/api/v1/stats/latency?aggregate=max&range=custom&from=86400&to=172800" => {
                reply("500 Internal Server Error", &[], "{}")
            }
            _ => reply("403 Forbidden", &[], "{}"),
        }
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let week = account(api.clone(), Range::new("7d", "", "", "p50").unwrap())
        .await
        .unwrap();
    assert_eq!(week["summary"]["tasksCompleted"], 4);
    assert_eq!(week["latency"]["summary"]["closed"], 3);
    let custom = Range::new("custom", "1970-01-02", "1970-01-03", "max").unwrap();
    let partial = account(api.clone(), custom).await.unwrap();
    assert_eq!(partial["summary"]["messages"], 9);
    assert!(partial["latency"].is_null());
    assert!(partial["latencyError"].as_str().unwrap().contains("500"));
    assert!(
        account(api, Range::new("30d", "", "", "min").unwrap())
            .await
            .is_err()
    );
    let requests = server.requests();
    assert_eq!(requests.len(), 5);
    assert_eq!(
        requests[3].target,
        "/api/v1/stats/latency?aggregate=max&range=custom&from=86400&to=172800"
    );
}
