// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The tools under a new task's instructions.
use super::*;

/// New Task and the Pano composer share the same draft, picker and submission rules.
#[allow(clippy::too_many_arguments)]
pub(super) fn task_tools(
    t: &mut Desktop,
    home: String,
    target: String,
    data: &Value,
    original: &Value,
    editing: bool,
    compact: bool,
    pano: bool,
    busy: bool,
    body: &Entity<Editor>,
    attach: fn(&mut Desktop, &mut Window, &mut Cx),
    p: Palette,
    cx: &mut Cx,
) -> Div {
    #[cfg(not(feature = "voice"))]
    let _ = (body, busy);
    let assigned = original["assignee"].as_str().unwrap_or("agent");
    let agent = t.work.or("assignee", assigned) == "agent";
    let picker_space = if target == "new" { &home } else { &target };
    if agent {
        t.offer_terminal(picker_space, crate::agent_picker::Purpose::Task, true, cx);
    }
    for (key, field) in CHOICE {
        t.field(key, string(original, field), 1, p, cx);
    }
    let mut toolbar = row()
        .flex_wrap()
        .gap(px(if compact { 2. } else { 8. }))
        .min_w_0()
        .flex_shrink(1.);
    if !editing {
        toolbar = toolbar.child(
            button("attach", "Attach files", p, cx, attach).tooltip(ui::tooltip::title("Attach files"))
                .h(px(28.))
                .w(px(if compact { 24. } else { 28. }))
                .justify_center()
                .child(icon(
                    r#"<path stroke-width="2" d="M15.172 7l-6.586 6.586a2 2 0 102.828 2.828l6.414-6.586a4 4 0 00-5.656-5.656l-6.415 6.585a6 6 0 108.486 8.486L20.5 13"/>"#,
                    16.,
                    p.quiet,
                )),
        );
        #[cfg(feature = "voice")]
        {
            toolbar = toolbar.child(t.microphone(
                body,
                if target == "new" { &home } else { &target },
                true,
                compact,
                busy,
                p,
                cx,
            ));
        }
    }
    if compact {
        toolbar = toolbar.child(
            button("assignee", "Switch assignee", p, cx, move |t, _, _| {
                t.work
                    .set("assignee", if agent { "human" } else { "agent" })
            })
            .hint(
                if agent {
                    "For the agent: switch to human"
                } else {
                    "For a human: switch to agent"
                },
                Side::Top,
                p,
            )
            .size(px(27.))
            .bg(rgb(p.line))
            .justify_center()
            .child(icon(
                if agent { icons::AGENT } else { icons::PERSON },
                14.,
                p.quiet,
            )),
        )
    } else {
        if !editing {
            toolbar = toolbar.child(
                div()
                    .flex_none()
                    .mx(px(4.))
                    .w(px(1.))
                    .h(px(16.))
                    .bg(rgb(p.line)),
            );
        }
        let mut group = bar(p).h(px(30.));
        for (label, v) in [("AGENT", "agent"), ("HUMAN", "human")] {
            let active = t.work.or("assignee", assigned) == v;
            group = group.child(
                button(label, label, p, cx, move |t, _, _| {
                    t.work.set("assignee", v)
                })
                .hint(
                    if v == "agent" {
                        "Assign to Agent"
                    } else {
                        "Assign to Human"
                    },
                    Side::Top,
                    p,
                )
                .h(px(24.))
                .px(px(10.))
                .when(active, |d| {
                    d.bg(rgb(p.stage)).shadow(ui::theme::shadow_sm())
                })
                .child(
                    text(label, 10., 14., if active { p.ink } else { p.quiet })
                        .font_weight(FontWeight::BOLD),
                ),
            )
        }
        toolbar = toolbar.child(group)
    }
    if agent && offers_clear(data, &target) {
        let on = t
            .work
            .enabled("Clear context", original["clearContext"] == true);
        toolbar = toolbar.child(
            button("clear-context", "Clear context", p, cx, move |t, _, _| {
                t.work.set("Clear context", (!on).to_string())
            })
            .hint(
                if on {
                    "Clear context: the agent will be sent /clear before it picks this task up"
                } else {
                    "Start this task on a clean context — sends /clear to the agent first"
                },
                Side::Top,
                p,
            )
            .size(px(28.))
            .justify_center()
            .rounded(px(6.))
            .bg(rgb(if on { p.ink } else { p.hover }))
            .child(icon(
                // An eraser: a broom at this size reads as a pen, which is "edit".
                r#"<path stroke-width="2.5" d="M8 20H20M14.5 4.5l5 5a1.5 1.5 0 010 2.12l-7.4 7.4a1.5 1.5 0 01-2.12 0l-5-5a1.5 1.5 0 010-2.12l7.4-7.4a1.5 1.5 0 012.12 0zM8 9l7 7"/>"#,
                14.,
                if on { p.stage } else { p.quiet },
            )),
        );
    }
    for (opt, svg) in [
        ("Fork", icons::FORK),
        ("YOLO", icons::FLAME),
        (
            "Schedule",
            r#"<path stroke-width="2" d="M8 7V3m8 4V3m-9 8h10M5 21h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z"/>"#,
        ),
        (
            "Wait for",
            r#"<g stroke-width="2.5"><circle cx="12" cy="12" r="9"/><path d="M6 6l12 12"/></g>"#,
        ),
        (
            "On completion",
            r#"<path stroke-width="2.5" d="M13 10V3L4 14h7v7l9-11h-7z"/>"#,
        ),
        ("Default", r#"<path d="M5 20l7-16 7 16M8 14h8"/>"#),
    ] {
        if pano && opt == "Fork"
            || editing && matches!(opt, "Fork" | "Wait for" | "On completion")
            || !agent && matches!(opt, "YOLO" | "Default")
            || opt == "On completion" && !has_triggers(data)
            || opt == "Wait for" && t.work.get("schedule-mode") == "repeated"
        {
            continue;
        }
        let on = if opt == "Default" {
            t.popup == Some(Popup::Agent)
        } else if opt == "YOLO" {
            t.work.enabled(opt, original["allowAllCommands"] == true)
        } else {
            t.work.get("option") == opt
        };
        // The web marks a button for what is set, not for its open popover.
        let active = on && matches!(opt, "Default" | "YOLO")
            || opt == "Fork" && target != home
            || opt == "Wait for" && !t.work.get("blockers").is_empty()
            || opt == "On completion" && t.work.get("trigger").contains(':')
            || opt == "Schedule"
                && t.work
                    .or("schedule-mode", strategy(string(original, "cronSchedule")))
                    != "none";
        let (color, fill, border) = match (opt, active, t.dark) {
            // The agent chip stays light while its picker is open.
            ("Default", false, false) => (0x4a5565, 0xf3f4f6, p.line),
            ("Default", false, true) => (0xd4d4d8, p.line, 0x3f3f46),
            ("Default", true, false) => (p.ink, 0xe5e7eb, p.line),
            ("Default", true, true) => (p.ink, 0x3f3f46, p.line),
            ("Wait for", true, false) => (0xbb4d00, 0xfffbeb, 0xfee685),
            ("Wait for", true, true) => (0xffb900, 0x392415, 0x973c00),
            ("Schedule", true, false) => (0x1447e6, 0xeff6ff, 0xbedbff),
            ("Schedule", true, true) => (0x51a2ff, 0x172442, 0x193cb8),
            ("On completion", true, false) => (0x8200db, 0xfaf5ff, 0xe9d4ff),
            ("On completion", true, true) => (0xc27aff, 0x2b1a3f, 0x6e11b0),
            (_, true, _) => (p.stage, p.ink, p.line),
            (_, false, _) => (p.quiet, if t.dark { p.line } else { 0xf3f4f6 }, p.line),
        };
        let space = picker_space.clone();
        let tip = match opt {
            "Fork" if target == "new" => Some("Goes to a new fork".into()),
            "Fork" => t.board.space(&target).map(|space| {
                let name = t.board.space(&space.parent).map_or_else(
                    || sidebar::sidebar_name(&space.name),
                    |parent| sidebar::short_name(space, parent),
                );
                format!("Goes to {name}")
            }),
            "YOLO" => Some(
                if on {
                    "YOLO Active: Agent will execute all commands without approval"
                } else {
                    "YOLO Mode: Skip approval for sensitive commands"
                }
                .to_owned(),
            ),
            "Schedule" => Some(
                schedule_line(t, original, cx)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Set Schedule".into()),
            ),
            "On completion" => Some(completion_hint(data, t.work.get("trigger"))),
            "Wait for" => Some(match t.work.get("blockers").split_whitespace().count() {
                0 => "Wait for other tasks".into(),
                1 => "Waits for 1 task".into(),
                n => format!("Waits for {n} tasks"),
            }),
            _ => None,
        };
        let mut item = button(opt, opt, p, cx, move |t, w, cx| {
            t.blockers = None;
            if opt == "Wait for" && !on {
                let ids = t.work.get("blockers").split_whitespace();
                let ids = ids.map(str::to_owned).collect();
                t.work.set("option", opt);
                t.pick_blocker(None, ids, p, w, cx)
            } else if opt == "YOLO" {
                t.work.set(opt, (!on).to_string())
            } else if opt == "Default" {
                t.work.set("option", "");
                let draft = task_choice(t, &space, cx);
                // A saved blank model/effort means the task's own defaults.
                // Only an untouched form follows a late session answer.
                let live = if t.work.value("Agent", cx).is_empty() {
                    draft.clone()
                } else {
                    Pick::default()
                };
                t.open_agent_panel(
                    space.clone(),
                    crate::agent_picker::Purpose::Task,
                    draft,
                    live,
                    p,
                    cx,
                )
            } else {
                t.work.set("option", if on { "" } else { opt })
            }
        })
        .when(opt != "YOLO", |button| {
            button.opener(
                on,
                cx.listener(move |t, _, w, cx| {
                    if opt == "Default" {
                        t.close_menu(&(), w, cx);
                    } else {
                        t.blockers = None;
                        t.work.set("option", "");
                        cx.notify();
                    }
                }),
            )
        })
        // The open popover says it, and the tooltip would lie over it.
        .when_some(tip.filter(|_| !on), |d, tip| d.hint(tip, Side::Top, p))
        .h(px(28.))
        .min_w(px(28.))
        .gap(px(5.))
        .justify_center()
        .border_1()
        .border_color(rgb(border))
        .bg(rgb(fill));
        let mut reserve_terminal = false;
        if opt == "Default" {
            let selection = task_choice(t, picker_space, cx);
            reserve_terminal = !compact && selection.agent == crate::agent_picker::TERMINAL;
            let live = t.picker_agent(
                picker_space,
                &selection.agent,
                crate::agent_picker::Purpose::Task,
            );
            let (name, label) = chip_names(live, &selection, &t.registry);
            let tip = format!("{name} · {label}");
            let anchor = t.agent_anchor.clone();
            item = item
                .aria_label(format!("Agent: {tip}"))
                .aria_expanded(on)
                .when(!on, |d| d.hint(tip.clone(), Side::Top, p))
                .child(
                    div()
                        .on_children_prepainted(move |children, _, _| {
                            if let Some(b) = children.first() {
                                anchor.set((b.left(), b.top()))
                            }
                        })
                        .child(ui::agent_logo(
                            &format!("{} {name}", selection.agent),
                            14.,
                            p,
                            false,
                            false,
                            p.stage,
                        )),
                );
            if !compact {
                item = item
                    .pl(px(8.))
                    .pr(px(6.))
                    .gap(px(6.))
                    .child(
                        text(label.to_owned(), 10., 15., color)
                            .font_weight(FontWeight::SEMIBOLD)
                            .max_w(px(140.))
                            .truncate(),
                    )
                    .child(icon(
                        if on {
                            r#"<path stroke-width="2.5" d="M5 15l7-7 7 7"/>"#
                        } else {
                            r#"<path stroke-width="2.5" d="M19 9l-7 7-7-7"/>"#
                        },
                        12.,
                        p.muted,
                    ));
            }
        } else {
            item = item.child(icon(svg, 14., color));
            if opt == "Wait for" && !t.work.get("blockers").is_empty() {
                item = item.px(px(6.)).child(text(
                    t.work
                        .get("blockers")
                        .split_whitespace()
                        .count()
                        .to_string(),
                    10.,
                    14.,
                    color,
                ));
            }
            if !compact && opt == "YOLO" {
                item = item
                    .px(px(10.))
                    .child(text(opt, 10., 14., color).font_weight(FontWeight::SEMIBOLD));
            }
        }
        if on && t.commands.is_none() && matches!(opt, "Wait for" | "Schedule" | "On completion") {
            let width: f32 = match opt {
                "Wait for" => 340.,
                "On completion" => 260.,
                _ => 320.,
            };
            let popup = column()
                .id("task-option-menu")
                .occlude()
                .w(px(if compact { width.min(288.) } else { width }))
                .max_h(px(360.))
                .overflow_y_scroll()
                .rounded(px(12.))
                .border_1()
                .border_color(rgb(p.line))
                .bg(rgb(p.stage))
                .shadow(ui::theme::shadow_2xl())
                .on_mouse_down_out(cx.listener(move |t, _, _, cx| {
                    // A nested list can be completely outside this panel. Keep
                    // the parent mounted through mouse-up so the option can fire.
                    let path = base(&t.path);
                    let picking = match opt {
                        "Schedule" => {
                            t.work
                                .schedules
                                .get(path)
                                .is_some_and(|v| v.read(cx).is_open())
                                || t.work
                                    .clocks
                                    .iter()
                                    .any(|((k, _), v)| k == path && v.read(cx).is_open(cx))
                                || t.work
                                    .dates
                                    .iter()
                                    .any(|((k, _), v)| k == path && v.read(cx).is_open())
                        }
                        "On completion" => t
                            .work
                            .completions
                            .get(path)
                            .is_some_and(|v| v.read(cx).is_open()),
                        _ => false,
                    };
                    if t.work.get("option") == opt && !picking {
                        t.work.set("option", "");
                        cx.notify();
                    }
                }))
                .child(options(t, &home, &target, data, original, p, cx));
            let right = opt == "On completion";
            let menu = ui::Layer::offset(
                if right {
                    gpui::Anchor::BottomRight
                } else {
                    gpui::Anchor::BottomLeft
                },
                gpui::point(px(if right { 28. } else { 0. }), px(-12.)),
                popup,
            );
            toolbar = toolbar.child(div().relative().child(menu).child(item))
        } else if reserve_terminal {
            // This is the last item on a wrapping row. Reserve the chip's
            // maximum footprint so an arriving model name cannot add a row.
            toolbar = toolbar.child(row().w(px(194.)).flex_none().child(item))
        } else {
            toolbar = toolbar.child(item)
        }
    }

    toolbar
}
