// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The popover of a task option: its schedule, blockers, completion and taker.
use super::*;

pub(super) fn options(
    t: &mut Desktop,
    root: &str,
    target: &str,
    data: &Value,
    original: &Value,
    p: Palette,
    cx: &mut Cx,
) -> Div {
    let heading = |title: &str| {
        caps(title, p.quiet)
            .font_weight(FontWeight::BOLD)
            .pb(px(8.))
            .border_b_1()
            .border_color(rgb(p.line))
    };
    let mut panel = column().p(px(16.)).gap(px(10.));
    let row = actions();
    match t.work.get("option") {
        "Fork" => {
            panel = panel.p(px(4.)).gap(px(2.));
            for (id, name, detail) in takers(&t.board, root) {
                let selected = id == target;
                panel = panel.child(taker_row(id, name, detail, selected, p, cx));
            }
        }
        "Schedule" => {
            let saved = string(original, "cronSchedule");
            let mode = t.work.or("schedule-mode", strategy(saved)).to_owned();
            let entity = cx.weak_entity();
            panel = panel
                .gap(px(12.))
                .child(heading("Execution Strategy"))
                .child(segmented(
                    "strategy",
                    "Execution Strategy",
                    vec!["None".into(), "One-time".into(), "Repeated".into()],
                    match mode.as_str() {
                        "onetime" => 1,
                        "repeated" => 2,
                        _ => 0,
                    },
                    SegmentStyle::Stretch,
                    p,
                    move |index, _, cx| {
                        let _ = entity.update(cx, |d, cx| {
                            d.work
                                .set("schedule-mode", ["none", "onetime", "repeated"][index]);
                            cx.notify();
                        });
                    },
                ));
            let mut fields = column().min_h(px(100.)).gap(px(8.)).mt(px(4.)).mb(px(4.));
            if mode == "onetime" {
                let initial = if strategy(saved) == "onetime" {
                    scheduled_task_instances::due(original)
                        .map(|dt| {
                            dt.with_timezone(&Local)
                                .format("%Y-%m-%dT%H:%M")
                                .to_string()
                        })
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                let (date, time) = initial.split_once('T').unwrap_or(("", ""));
                let date = date_input(t, "Launch date", date, 12., p, cx);
                let clock = clock_input(t, "Launch time", time, 12., p, cx);
                fields = fields
                    .child(ui::rows::tracked(
                        "LAUNCH DATE/TIME",
                        9.,
                        0.9,
                        p.quiet,
                        FontWeight::SEMIBOLD,
                    ))
                    .child(
                        super::row()
                            .gap(px(8.))
                            .border_1()
                            .border_color(rgb(p.line))
                            .rounded(px(4.))
                            .px(px(12.))
                            .py(px(8.))
                            .child(div().flex_1().min_w_0().child(date))
                            .child(clock),
                    );
            } else if mode == "repeated" {
                let key = base(&t.path).to_owned();
                let stored = strategy(saved) == "repeated";
                let select = t
                    .work
                    .schedules
                    .entry(key)
                    .or_insert_with(|| {
                        let items = FREQUENCIES
                            .into_iter()
                            .filter(|(id, _)| *id != "saved" || stored)
                            .map(|(id, name)| Choice {
                                id: id.into(),
                                name: name.into(),
                                detail: String::new(),
                            })
                            .collect();
                        let e = cx.new(|cx| {
                            Select::new(
                                SelectKind::Select,
                                "Frequency",
                                items,
                                if stored { "saved" } else { "daily" },
                                p,
                                cx,
                            )
                            .compact()
                        });
                        cx.subscribe(&e, |t, _, _, cx| {
                            t.work.set("option", "Schedule");
                            t.work.set("schedule-mode", "repeated");
                            cx.notify();
                        })
                        .detach();
                        e
                    })
                    .clone();
                let preset = select
                    .read(cx)
                    .selected()
                    .expect("one of the presets is always picked")
                    .id
                    .clone();
                let mut line = super::row().items_start().gap(px(12.)).child(
                    column()
                        .flex_1()
                        .gap(px(6.))
                        .child(ui::rows::tracked(
                            "FREQUENCY",
                            9.,
                            0.9,
                            p.quiet,
                            FontWeight::SEMIBOLD,
                        ))
                        .child(
                            div()
                                .border_1()
                                .border_color(rgb(p.line))
                                .rounded(px(4.))
                                .py(px(1.5))
                                .child(select),
                        ),
                );
                if !matches!(
                    preset.as_str(),
                    "15min" | "30min" | "hourly" | "2hour" | "saved"
                ) {
                    let clock = clock_input(t, "Repeat time", "09:00", 10., p, cx);
                    line = line.child(
                        column()
                            .w(px(110.))
                            .gap(px(6.))
                            .child(ui::rows::tracked(
                                "TIME",
                                9.,
                                0.9,
                                p.quiet,
                                FontWeight::SEMIBOLD,
                            ))
                            .child(
                                div()
                                    .border_1()
                                    .border_color(rgb(p.line))
                                    .rounded(px(4.))
                                    .px(px(8.))
                                    .py(px(6.))
                                    .child(clock),
                            ),
                    );
                }
                fields = fields.child(line);
                // The "Wait for" button goes away here, so say what becomes of
                // tasks already picked.
                if !t.work.get("blockers").is_empty() {
                    fields = fields.child(hint(
                        "A repeating task waits for nothing, so the picked tasks are left out.",
                        p,
                    ));
                }
                if preset == "custom" {
                    let days = t.work.or("active-days", "12345");
                    let mut buttons = actions();
                    for (day, name) in "0123456"
                        .chars()
                        .zip(["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"])
                    {
                        buttons =
                            buttons.child(chip(name, days.contains(day), p, cx, move |t, _, _| {
                                t.work.set(
                                    "active-days",
                                    toggle_day(t.work.or("active-days", "12345"), day),
                                )
                            }));
                    }
                    fields = fields.child(caps("Active Days", p.quiet)).child(buttons);
                }
            }
            panel = panel.child(fields);
            if mode != "none" {
                let line = schedule_line(t, original, cx).unwrap_or_default();
                let preview = if line.is_empty() {
                    String::new()
                } else if saved == line {
                    scheduled_task_instances::relative_due(original)
                } else {
                    scheduled_task_instances::relative_due(&json!({"cronSchedule":line}))
                };
                panel = panel.child(
                    actions()
                        .justify_between()
                        .border_t_1()
                        .border_color(rgb(p.line))
                        .pt(px(12.))
                        .child(
                            text(
                                if line.is_empty() {
                                    "----".to_owned()
                                } else {
                                    line
                                },
                                9.,
                                14.,
                                p.quiet,
                            )
                            .font_family(ui::fonts::system_mono()),
                        )
                        .child(
                            text(
                                preview_label(preview),
                                9.,
                                14.,
                                if t.dark { 0x00bcff } else { 0x0084d1 },
                            )
                            .font_weight(FontWeight::BOLD),
                        ),
                );
            }
            return panel;
        }
        "Wait for" => {
            panel = panel.child(heading("Wait for")).child(text(
                "No agent is given this task until these are completed.",
                10.,
                14.,
                p.muted,
            ));
            let ids = t
                .work
                .get("blockers")
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            let tasks = waitable(&t.board.tasks, data);
            for (i, id) in ids.iter().enumerate() {
                let task = tasks.iter().find(|task| &task.key.id == id);
                let title = task
                    .map(|task| task.title.clone())
                    .unwrap_or_else(|| t.work.or(&format!("blocker-title-{id}"), id).to_owned());
                let dot = task.map_or(p.muted, |task| task.tone().color(p));
                let omit = id.clone();
                panel = panel.child(
                    super::row()
                        .when(i == 0, |d| d.mt(px(8.)))
                        .gap(px(8.))
                        .px(px(8.))
                        .py(px(4.))
                        .child(div().flex_none().size(px(6.)).rounded_full().bg(rgb(dot)))
                        .child(
                            text(title.clone(), 12., 16., p.ink)
                                .font_weight(FontWeight::MEDIUM)
                                .flex_1()
                                .min_w_0()
                                .truncate(),
                        )
                        .child(
                            button(
                                format!("remove-{id}"),
                                format!("Do not wait for {title}"),
                                p,
                                cx,
                                move |t, _, _| {
                                    let next = t
                                        .work
                                        .get("blockers")
                                        .split_whitespace()
                                        .filter(|k| *k != omit)
                                        .collect::<Vec<_>>()
                                        .join(" ");
                                    t.work.set("blockers", next);
                                },
                            )
                            .child(icon(
                                r#"<path stroke-width="2.5" d="M6 18L18 6M6 6l12 12"/>"#,
                                12.,
                                p.muted,
                            )),
                        ),
                );
            }
            if ids.len() < 20
                && let Some((None, list)) = &t.blockers
            {
                list.update(cx, |list, _| list.exclude(ids));
                panel = panel.child(div().mt(px(8.)).child(list.clone()));
            }
        }
        "On completion" => {
            panel = panel.child(heading("On completion"));
            let kind = t.work.or(
                "completion-kind",
                if list(data, "events").is_empty() {
                    "workflowId"
                } else {
                    "eventId"
                },
            );
            let workflow = kind == "workflowId";
            let entity = cx.weak_entity();
            panel = panel.child(segmented(
                "completion-kind",
                "On completion",
                vec!["Event".into(), "Workflow".into()],
                usize::from(workflow),
                SegmentStyle::Stretch,
                p,
                move |index, _, cx| {
                    let _ = entity.update(cx, |t, cx| {
                        let key = base(&t.path);
                        t.work.completions.remove(key);
                        t.work
                            .set("completion-kind", ["eventId", "workflowId"][index]);
                        t.work.set("trigger", "none");
                        cx.notify();
                    });
                },
            ));
            let mut items = vec![Choice {
                id: "none".into(),
                name: "None".into(),
                detail: String::new(),
            }];
            // A workflow with no start event cannot run: it is listed as
            // such, or its absence would look like a fault.
            let mut idle = vec![];
            for v in list(data, if workflow { "workflows" } else { "events" }) {
                let id = format!("{kind}:{}", string(v, "id"));
                let mut name = string(v, "name").to_owned();
                if workflow && string(v, "startEventId").is_empty() {
                    name.push_str(" (no start event)");
                    idle.push(id.clone());
                }
                items.push(Choice {
                    id,
                    name,
                    detail: String::new(),
                });
            }
            let selected = t.work.or("trigger", "none").to_owned();
            let select = t
                .work
                .completions
                .entry(base(&t.path).to_owned())
                .or_insert_with(|| {
                    let e = cx.new(|cx| {
                        Select::new(
                            SelectKind::Select,
                            if workflow { "Workflow" } else { "Event" },
                            items,
                            &selected,
                            p,
                            cx,
                        )
                        .compact()
                        .disabling(&idle)
                    });
                    cx.subscribe(&e, |t, _, picked, cx| {
                        t.work.set("option", "On completion");
                        t.work.set("trigger", picked.0.clone());
                        cx.notify();
                    })
                    .detach();
                    e
                })
                .clone();
            // The compact select in the web's boxed field.
            panel = panel.child(
                div()
                    .py(px(2.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(if t.dark { 0x09090b } else { 0xf9fafb }))
                    .child(select),
            );
            if workflow {
                panel = panel.child(text(
                    "Runs the whole pipeline, not just one event",
                    10.,
                    14.,
                    p.muted,
                ));
            }
        }
        _ => return div(),
    }
    panel.child(row)
}
