// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V036 · Account totals are supplied by the server, including forks exactly once.
use super::*;
use chrono::{Days, Local, NaiveDate};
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
                    day.and_hms_opt(0, 0, 0)
                        .unwrap()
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
    data["latency"] = json!(latency.send(&api).await.ok());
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
fn panel(title: &str, color: u32, p: Palette) -> Div {
    card(p)
        .rounded(px(4.))
        .shadow_none()
        .p(px(24.))
        .gap(px(16.))
        .child(
            row()
                .gap(px(8.))
                .child(div().size(px(8.)).rounded_full().bg(rgb(color)))
                .child(caps(title, p.ink).font_weight(FontWeight::BLACK)),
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
                let end =
                    dt("rangeEnd").unwrap_or_else(|| range.end.and_hms_opt(23, 59, 59).unwrap());
                let start = dt("rangeStart").unwrap_or_else(|| {
                    end.checked_sub_days(Days::new(range.days().saturating_sub(1) as u64))
                        .unwrap_or(end)
                });
                Plot::Heat(HeatmapChart {
                    start,
                    end,
                    granularity: if map["granularity"] == "hour" {
                        Granularity::Hour {
                            weekday_labels: true,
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
    panel(title, color, p).child(view)
}
fn breakdown(data: &Value, color: u32, p: Palette, cx: &Cx) -> Div {
    let mut rows = panel("By workspace", color, p).child(
        row()
            .gap(px(14.))
            .child(hint("WORKSPACE", p).flex_1())
            .child(hint("COMPLETED", p))
            .child(hint("MESSAGES", p)),
    );
    for ws in list(data, "workspaces") {
        let line = row()
            .gap(px(12.))
            .h(px(40.))
            .border_t_1()
            .border_color(rgb(p.line))
            .child(
                caption(
                    ws["name"]
                        .as_str()
                        .unwrap_or("Deleted workspace")
                        .to_owned(),
                    p,
                )
                .truncate()
                .flex_1(),
            )
            .child(
                caption(number(ws, "tasksCompleted").to_string(), p)
                    .w(px(64.))
                    .text_right(),
            )
            .child(
                caption(number(ws, "messages").to_string(), p)
                    .w(px(72.))
                    .text_right(),
            );
        let id = string(ws, "workspaceId");
        rows = if string(ws, "name").is_empty() {
            rows.child(line)
        } else {
            let to = format!("/workspaces/{id}/analytics");
            rows.child(
                button(
                    to.clone(),
                    string(ws, "name").to_owned(),
                    p,
                    cx,
                    move |t, _, _| t.visit(to.clone()),
                )
                .child(line.flex_1().child("›")),
            )
        }
    }
    rows
}
fn latency(t: &mut Desktop, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let summary = &data["latency"]["summary"];
    let green = if t.dark { 0xaec477 } else { 0x27272a };
    let violet = if t.dark { 0xa8a3d9 } else { 0x71717a };
    let mut tabs = bar(p);
    for key in ["p50", "min", "max"] {
        let on = t.work.or("aggregate", "p50") == key;
        tabs = tabs.child(
            button(key, key.to_uppercase(), p, cx, move |t, _, _| {
                t.work.set("aggregate", key);
                t.work.refresh()
            })
            .w(px(62.))
            .h(px(28.))
            .justify_center()
            .when(on, |d| {
                d.bg(rgb(p.stage)).border_1().border_color(rgb(p.rail))
            })
            .child(
                text(
                    key.to_uppercase(),
                    10.,
                    16.,
                    if on { p.ink } else { p.muted },
                )
                .font_weight(FontWeight::BOLD),
            ),
        )
    }
    let mut body = card(p)
        .rounded(px(4.))
        .shadow_none()
        .p(px(24.))
        .gap(px(24.))
        .child(
            actions()
                .gap(px(10.))
                .child(div().size(px(8.)).rounded_full().bg(rgb(green)))
                .child(caps("Task latency", p.ink).font_weight(FontWeight::BLACK))
                .child(
                    text(
                        format!("MINUTES · {} CLOSED", number(summary, "closed")),
                        9.,
                        14.,
                        p.muted,
                    )
                    .font_weight(FontWeight::BLACK),
                )
                .child(fill())
                .child(tabs),
        );
    if summary.is_null() {
        return body.child(chip("Retry latency", false, p, cx, |t, _, _| {
            t.work.refresh()
        }));
    }
    let metrics = [
        ("startToClose", "Start → close", green),
        ("worked", "Worked", violet),
        ("blocked", "Blocked", green),
        ("needsInput", "Needs input", violet),
    ];
    let mut grid = column().gap(px(12.));
    let chosen = t.work.or("metric", "startToClose").to_string();
    for chunk in metrics.chunks(if t.work.stack { 2 } else { 4 }) {
        let mut band = row().gap(px(12.));
        for &(key, name, color) in chunk {
            let count = number(&summary[key], "count");
            let value = if count == 0 {
                "—".into()
            } else {
                format!("{:.1}", number(&summary[key], "seconds") as f64 / 60.)
            };
            let item = column()
                .gap(px(4.))
                .child(
                    row()
                        .gap(px(6.))
                        .child(div().size(px(7.)).rounded_full().bg(rgb(color)))
                        .child(
                            text(name.to_uppercase(), 10., 14., p.quiet)
                                .font_weight(FontWeight::BLACK),
                        ),
                )
                .child(text(value, 24., 28., p.ink).font_weight(FontWeight::BLACK))
                .child(
                    text(format!("{count} TASKS"), 9., 14., p.muted).font_weight(FontWeight::BOLD),
                );
            band = band.child(
                button(key, name, p, cx, move |t, _, _| t.work.set("metric", key))
                    .flex_1()
                    .min_w_0()
                    .p(px(16.))
                    .h(px(96.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .child(item),
            )
        }
        grid = grid.child(band)
    }
    body = body.child(grid);
    let points = list(&data["latency"], "points");
    if number(summary, "closed") == 0 || points.is_empty() {
        return body.child(
            column()
                .h(px(168.))
                .justify_center()
                .items_center()
                .child(hint("NO CLOSED TASKS IN THIS RANGE", p)),
        );
    }
    let (_, name, color) = metrics
        .iter()
        .find(|m| m.0 == chosen)
        .copied()
        .unwrap_or(metrics[0]);
    let chart = t
        .work
        .charts
        .entry((format!("latency-{chosen}"), t.dark))
        .or_insert_with(|| {
            let data = points
                .iter()
                .map(|point| Sample {
                    label: chrono::DateTime::from_timestamp(number(point, "periodStart") as i64, 0)
                        .map(|d| d.format("%b %d %H:%M").to_string())
                        .unwrap_or_default(),
                    count: number(&point[&chosen], "seconds"),
                })
                .collect();
            cx.new(|cx| {
                Chart::new(
                    name,
                    Plot::Line(ChartSvg {
                        data,
                        color,
                        fixed: None,
                    }),
                    p,
                    cx,
                )
            })
        })
        .clone();
    body.child(hint(format!("{name} · seconds"), p))
        .child(chart)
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
    let selected = t.work.or("range", "7d").to_owned();
    let mut tabs = row()
        .border_1()
        .border_color(rgb(p.line))
        .rounded(px(8.))
        .p(px(4.))
        .h(px(39.))
        .gap(px(3.))
        .flex_shrink_0();
    for (id, label) in RANGES {
        tabs = tabs.child(
            button(id, label, p, cx, move |t, _, _| {
                t.work.set("range", id);
                t.work.refresh()
            })
            .h(px(29.))
            .justify_center()
            .flex_1()
            .when(id == selected, |d| {
                d.bg(rgb(if t.dark { p.line } else { p.stage }))
                    .border_1()
                    .border_color(rgb(p.rail))
                    .shadow_sm()
            })
            .child(
                text(
                    label,
                    10.,
                    14.,
                    if id == selected { p.ink } else { p.muted },
                )
                .font_weight(FontWeight::SEMIBOLD),
            ),
        )
    }
    let mut page = scroll("analytics")
        .gap(px(32.))
        .child(row().child(tabs.w(px(366.)).max_w_full()));
    let custom = selected == "custom";
    if custom {
        let a = t.field("From", "", 1, p, cx);
        let b = t.field("To", "", 1, p, cx);
        page = page.child(
            column()
                .gap(px(4.))
                .child(hint("From and to · YYYY-MM-DD", p))
                .child(
                    row()
                        .gap(px(6.))
                        .child(fill().child(a))
                        .child(fill().child(b))
                        .child(chip("Apply", true, p, cx, |t, _, cx| {
                            for key in ["From", "To"] {
                                t.work.set(key, t.work.value(key, cx))
                            }
                            t.work.refresh()
                        })),
                ),
        )
    }
    let shell = column()
        .size_full()
        .px(px(if small { 24. } else { 16. }))
        .pt(px(if small { 24. } else { 8. }))
        .pr(px(if small { 30. } else { 22. }))
        .child(header);
    let Some(range) = Range::new(
        &selected,
        t.work.get("From"),
        t.work.get("To"),
        t.work.or("aggregate", "p50"),
    ) else {
        return shell.child(page.child(hint("Choose a valid date range.", p)));
    };
    let settings = range.clone();
    let Some(data) = t.load(
        if t.demo {
            demo(&range, account)
        } else {
            Value::Null
        },
        move |api| read(api, settings),
        cx,
    ) else {
        return shell.child(page.child(t.pending(p)));
    };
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
                    .shadow_none()
                    .flex_1()
                    .min_w_0()
                    .h(px(93.))
                    .rounded(px(4.))
                    .p(px(20.))
                    .gap(px(6.))
                    .child(
                        row()
                            .gap(px(6.))
                            .child(div().size(px(6.)).rounded_full().bg(rgb(color)))
                            .child(caps(label, p.quiet).font_weight(FontWeight::BLACK)),
                    )
                    .child(
                        text(number(&data["summary"], key).to_string(), 30., 30., p.ink)
                            .font_weight(FontWeight::BLACK),
                    ),
            )
        }
        cards = cards.child(band)
    }
    if data["summary"].is_object() {
        page = page.child(cards)
    }
    if account && !list(&data, "workspaces").is_empty() {
        page = page.child(breakdown(&data, green, p, cx))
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
        heading("Analytics", small, p).mb(px(32.)),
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
