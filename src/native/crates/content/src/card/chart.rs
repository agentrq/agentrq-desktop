// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A card's charts: bars and lines drawn here, and the interactive plots.
use super::{array, string};
use gpui::{prelude::*, *};
use serde_json::Value as V;
use ui::scale::px;
#[derive(IntoElement)]
struct InteractivePlot {
    index: usize,
    label: String,
    plot: ui::charts::Plot,
    palette: ui::theme::Palette,
}
impl RenderOnce for InteractivePlot {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            index,
            label,
            plot,
            palette,
        } = self;
        let mut plot = Some(plot);
        let chart = w.use_keyed_state(("card-plot", index), cx, |_, cx| {
            ui::charts::Chart::new(
                label,
                plot.take().expect("the state is made once"),
                palette,
                cx,
            )
        });
        if let Some(next) = plot {
            chart.update(cx, |v, _| {
                v.plot = next;
                v.palette = palette;
            });
        }
        chart
    }
}
fn heatmap(points: &[(&str, f64)], scale: ui::charts::Scale) -> Option<(ui::charts::Plot, bool)> {
    use chrono::{Duration, NaiveDate, NaiveDateTime};
    use ui::charts::*;
    let hour = points.first()?.0.len() == 16;
    let parsed = points
        .iter()
        .filter_map(|(s, count)| {
            let dt = if hour {
                if !s.ends_with(":00") {
                    return None;
                }
                NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").ok()?
            } else {
                s.parse::<NaiveDate>().ok()?.and_hms_opt(0, 0, 0)?
            };
            Some((dt, *s, *count))
        })
        .collect::<Vec<_>>();
    let end = parsed.iter().map(|t| t.0).max()?;
    let limit = if hour {
        Duration::hours(31 * 24 - 1)
    } else {
        Duration::days(365)
    };
    let start = parsed
        .iter()
        .map(|t| t.0)
        .min()?
        .max(end.checked_sub_signed(limit)?);
    let data = parsed
        .into_iter()
        .filter(|(at, _, _)| *at >= start)
        .map(|(_, s, n)| (s.into(), n.ceil() as u64))
        .collect();
    Some((
        Plot::Heat(HeatmapChart {
            data,
            start,
            end,
            scale,
            granularity: if hour {
                Granularity::Hour {
                    weekday_labels: false,
                    clock24: true,
                }
            } else {
                Granularity::Day
            },
        }),
        hour,
    ))
}
fn axis(v: f64) -> String {
    if v >= 1e6 {
        format!("{:.1}M", v / 1e6)
    } else if v >= 1000. {
        format!("{:.1}k", v / 1000.)
    } else {
        v.to_string()
    }
}
pub(super) fn chart(c: &V, p: ui::theme::Palette, i: usize) -> Div {
    use ui::charts::*;
    use ui::rows::text;
    let points = array(&c["data"])
        .iter()
        .filter_map(|x| Some((x["label"].as_str()?, x["value"].as_f64()?)))
        .filter(|(s, x)| !s.is_empty() && *x >= 0.)
        .take(744)
        .collect::<Vec<_>>();
    let custom = c["color"]
        .as_str()
        .filter(|s| s.len() == 7)
        .and_then(|s| u32::from_str_radix(s.strip_prefix('#')?, 16).ok());
    let dark = p.stage == ui::theme::DARK.stage;
    let messages = c["color"] == "messages";
    let color = custom.unwrap_or(if !dark {
        0x27272a
    } else if messages {
        0xa8a3d9
    } else {
        0xaec477
    });
    let title = string(&c["label"]);
    let label = chart_summary(&title, &points);
    let mut figure = div()
        .flex()
        .flex_col()
        .line_height(px(15.))
        .w_full()
        .min_w_0();
    if !title.is_empty() {
        figure = figure.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .mb(px(12.))
                .child(div().size(px(8.)).rounded_full().bg(rgb(color)))
                .child(
                    ui::rows::tracked(&title.to_uppercase(), 10., 1., p.ink, FontWeight::BLACK)
                        .truncate(),
                ),
        );
    }
    let heat = c["variant"] == "heatmap";
    let bars = c["variant"] == "bar";
    let active = if heat {
        let scale = custom.map(Scale::Custom).unwrap_or(if !dark {
            Scale::Gray
        } else if messages {
            Scale::Violet
        } else {
            Scale::Yellow
        });
        heatmap(&points, scale)
    } else if !bars && points.iter().all(|(_, v)| v.fract() == 0.) {
        Some((
            Plot::Line(ChartSvg {
                data: points
                    .iter()
                    .map(|(s, n)| Sample {
                        label: (*s).into(),
                        count: *n as u64,
                    })
                    .collect(),
                color,
                fixed: None,
            }),
            false,
        ))
    } else {
        None
    };
    if let Some((plot, hours)) = active {
        return figure.child(div().h(px(if hours { 224. } else { 160. })).w_full().child(
            InteractivePlot {
                index: i,
                label,
                plot,
                palette: p,
            },
        ));
    }
    if heat || points.is_empty() {
        return figure.child(
            text("No data points", 10., 15., p.muted)
                .italic()
                .h(px(160.))
                .text_center(),
        );
    }
    let max = points.iter().map(|x| x.1).fold(0f64, f64::max);
    let values = points
        .iter()
        .map(|x| (x.1 / max.max(f64::EPSILON)) as f32)
        .collect::<Vec<_>>();
    let mut plot = div()
        .relative()
        .flex()
        .h(px(138.))
        .pl(px(24.))
        .gap(px(3.))
        .id(("chart", i))
        .role(Role::Image)
        .aria_label(label);
    if !bars {
        plot = plot.child(ui::charts::card_line(values.clone(), color, p))
    } else {
        plot = plot.child(ui::charts::card_guides(p))
    }
    if max > 0. {
        for (y, name) in [(0.18, axis(max)), (0.82, "0".into())] {
            plot = plot.child(
                text(name, 9., 9., p.muted)
                    .absolute()
                    .left_0()
                    .top(relative(y))
                    .mt(px(-4.5))
                    .font_weight(FontWeight::BLACK),
            );
        }
    }
    for (index, (&value, (name, n))) in values.iter().zip(&points).enumerate() {
        plot = plot.child(
            div()
                .id(("value", index))
                .relative()
                .flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .justify_center()
                .cursor_pointer()
                .tooltip(ui::tooltip::title(format!("{name}: {n}")))
                .when(bars, |d| {
                    d.child(
                        div()
                            .absolute()
                            .bottom(relative(0.18))
                            .w(relative(0.6))
                            .max_w(px(32.))
                            .h(relative(value * 0.64))
                            .when(value > 0., |d| d.min_h(px(1.)))
                            .rounded_t(px(2.))
                            .bg(rgb(color)),
                    )
                }),
        );
    }
    let step = if points.len() <= 7 {
        1
    } else {
        points.len().div_ceil(6)
    };
    figure
        .child(plot)
        .child(div().flex().pl(px(24.)).h(px(22.)).items_end().children(
            points.chunks(step).enumerate().map(|(j, group)| {
                let name = group[0].0;
                div()
                    .flex()
                    .min_w_0()
                    .w(relative(group.len() as f32 / points.len() as f32))
                    .when(group.len() == 1, |d| d.justify_center())
                    .child(
                        text(name.to_uppercase(), 9., 9., p.muted)
                            .font_weight(FontWeight::BLACK)
                            .truncate(),
                    )
                    .id(("tick", j))
                    .tooltip(ui::tooltip::title(name.to_owned()))
            }),
        ))
}
#[std::prelude::v1::test]
fn calendar_buckets_and_axis() {
    use ui::charts::*;
    assert!(heatmap(&[("bad", 1.)], Scale::Gray).is_none());
    let Some((Plot::Heat(grid), true)) = heatmap(
        &[("2025-01-01 02:00", 2.), ("2026-01-01 02:00", 4.)],
        Scale::Yellow,
    ) else {
        panic!()
    };
    assert_eq!(grid.data.len(), 1);
    assert!(matches!(
        heatmap(&[("2026-03-18", 3.)], Scale::Violet),
        Some((_, false))
    ));
    assert_eq!(
        [axis(1.), axis(1500.), axis(2000000.)],
        ["1", "1.5k", "2.0M"]
    );
}
fn chart_summary(label: &str, points: &[(&str, f64)]) -> String {
    let mut shown = points
        .iter()
        .take(24)
        .map(|(s, n)| format!("{s}: {n}"))
        .collect::<Vec<_>>();
    if points.len() > 24 {
        shown.push(format!("and {} more", points.len() - 24));
    }
    match (label.is_empty(), shown.is_empty()) {
        (true, true) => "No data points".into(),
        (false, true) => label.into(),
        (true, false) => shown.join(", "),
        _ => format!("{label}. {}", shown.join(", ")),
    }
}
#[std::prelude::v1::test]
fn chart_summaries_are_bounded() {
    assert_eq!(chart_summary("", &[]), "No data points");
    assert_eq!(chart_summary("Tasks", &[]), "Tasks");
    assert_eq!(chart_summary("", &[("A", 0.)]), "A: 0");
    assert_eq!(chart_summary("Tasks", &[("A", 1.)]), "Tasks. A: 1");
    assert!(chart_summary("", &[("A", 1.); 26]).ends_with("and 2 more"));
}
