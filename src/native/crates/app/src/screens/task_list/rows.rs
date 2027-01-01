// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Task row metadata, menu actions and inline permission previews.
use super::*;

pub(in crate::shell) fn made_ago(task: &Task, now: chrono::DateTime<chrono::Utc>) -> String {
    if task.status == "paused" && !task.schedule.is_empty() {
        return String::new();
    }
    if work::listed_as(&task.status, &task.schedule) == "cron" {
        return task.run_label().to_lowercase();
    }
    let at = task.last_word.or(if task.status == "notstarted" {
        task.created
    } else {
        task.updated.or(task.created)
    });
    let Some(at) = at else {
        return task.age.clone();
    };
    let age = now.signed_duration_since(at);
    match age.num_seconds() {
        ..=59 => "now".into(),
        604800.. => at
            .with_timezone(&chrono::Local)
            .format("%b %-d")
            .to_string(),
        n => crate::records::relative(n),
    }
}

fn said(task: &Task) -> String {
    if let Some(q) = &task.permission {
        return format!(
            "Asks to use {}",
            if q.tool.is_empty() { "a tool" } else { &q.tool }
        );
    }
    if task.pending || (task.status == "notstarted" && task.human) {
        return if task.status == "notstarted" {
            "For you"
        } else {
            "Asks you"
        }
        .into();
    }
    if task.asks && !matches!(task.status.as_str(), "completed" | "rejected") {
        return "Asks you".into();
    }
    if task.status == "rejected" {
        return "Rejected".into();
    }
    if work::listed_as(&task.status, &task.schedule) == "cron" {
        return task.cadence();
    }
    String::new()
}

/// The compact column below a split view keeps the fork. A phone omits it.
pub(in crate::shell) fn task_line(
    t: &Desktop,
    task: &Task,
    space: Option<&Space>,
    narrow: bool,
    split: bool,
    forks: bool,
    actions: Option<Div>,
    p: Palette,
) -> Div {
    let small = narrow || split;
    let fork = space.filter(|s| !s.parent.is_empty()).map(|s| {
        let parent = t.board.space(&s.parent).map_or("", |w| &w.name);
        s.name
            .strip_prefix(parent)
            .unwrap_or(&s.name)
            .trim_start_matches('-')
            .to_string()
    });
    let named = task
        .permission
        .as_ref()
        .is_some_and(|q| q.tool.encode_utf16().count() <= 16);
    let mut meta = row().when(named, |d| d.flex_none()).min_w_0().gap(px(6.));
    if let Some(tip) = blocker_hint(task) {
        meta = meta.child(
            row()
                .id("waiting-on")
                .gap(px(4.))
                .tooltip(ui::tooltip::title(tip))
                .child(icon(icons::WAITING_ICON, 12., p.quiet))
                .child(text(
                    format!("Waiting on {}", task.waiting_on),
                    11.,
                    16.,
                    p.quiet,
                )),
        );
    }
    let said = said(task);
    let second =
        small && (!said.is_empty() || blocker_hint(task).is_some() || split && fork.is_some());
    let fork_label = || {
        row()
            .gap(px(6.))
            .min_w_0()
            .when_some(fork.clone(), |d, name| {
                d.child(icon(icons::FORK, 12., p.quiet))
                    .child(text(name, if small { 11. } else { 12. }, 16., p.quiet).truncate())
            })
    };
    if split && fork.is_some() {
        meta = meta.child(fork_label())
    }
    if !said.is_empty() {
        let ink = if task.status == "rejected" {
            if t.dark { 0xff6467 } else { 0xe7000b }
        } else if task.pending || task.asks {
            if t.dark { 0xffb900 } else { 0xbb4d00 }
        } else {
            p.quiet
        };
        meta = meta.child(
            text(said.clone(), if small { 11. } else { 12. }, 16., ink)
                .min_w_0()
                .truncate()
                .id("said")
                .tooltip(ui::tooltip::title(said.clone())),
        );
    }
    let mut title = row().flex_1().relative().min_w_0().gap(px(10.)).child(
        text(
            task.title.clone(),
            13.,
            20.,
            if t.dark { 0xf4f4f5 } else { 0x1e2939 },
        )
        .font_weight(FontWeight::MEDIUM)
        .min_w_0()
        .truncate()
        .when(!named && !small && !said.is_empty(), |d| {
            d.max_w(gpui::relative(0.6)).flex_none()
        }),
    );
    let second_line = if small {
        second.then_some(meta)
    } else {
        title = title.child(meta);
        None
    };
    if let Some(actions) = actions {
        title = title.child(actions.absolute().right_0())
    }
    let mut line = row().gap(px(8.)).w_full().min_w_0().child(title);
    if task.status == "paused" {
        line = line.child(text(
            "Paused",
            11.,
            16.,
            if t.dark { 0xff8904 } else { 0xf54900 },
        ))
    }
    if !t.team().is_empty() && !task.owner.is_empty() {
        line = line.child(
            row()
                .id("owner")
                .tooltip(ui::tooltip::title(task.owner.clone()))
                .flex_none()
                .gap(px(4.))
                .child(ui::rows::avatar(
                    &task.owner,
                    p,
                    16.,
                    t.connection.picture(&t.profile, &task.owner_picture),
                ))
                .when(!small, |d| {
                    d.w(px(128.))
                        .child(text(task.owner.clone(), 12., 16., p.quiet).truncate())
                }),
        );
    }
    if !small && forks {
        line = line.child(fork_label().w(px(160.)).flex_none())
    }
    let agent = row()
        .w(px(16.))
        .flex_none()
        .justify_center()
        .when(!task.agent.is_empty(), |d| {
            d.child(
                ui::agent_logo(&task.agent, 14., p, false, false, p.stage)
                    .id("row-agent")
                    .tooltip(ui::tooltip::title(task.agent.clone())),
            )
        });
    let scheduled = work::listed_as(&task.status, &task.schedule) == "cron";
    let now = chrono::Utc::now();
    let when = text(made_ago(task, now), 11., 16., p.quiet)
        .text_right()
        .font(ui::theme::tabular(400))
        .flex_none()
        .when(!scheduled || !small, |d| {
            d.w(px(if scheduled {
                64.
            } else if small {
                28.
            } else {
                36.
            }))
        })
        .truncate()
        .id("when")
        .when(
            scheduled
                && task.status != "paused"
                && task.due(now) != chrono::DateTime::<chrono::Utc>::MAX_UTC,
            |d| {
                d.tooltip(ui::tooltip::title(format!(
                    "Runs next {}",
                    task.due(now)
                        .with_timezone(&chrono::Local)
                        .format("%b %-d, %H:%M")
                )))
            },
        );
    column()
        .w_full()
        .min_w_0()
        .min_h(px(32.))
        .py(px(4.))
        .justify_center()
        .child(line.child(agent).child(when))
        .children(second_line)
}

#[derive(Clone, Copy)]
enum RowAction {
    Order(Option<f64>),
    Spin,
    Move,
    Edit,
    Delete,
}

pub(in crate::shell) fn row_actions(
    task: &Task,
    queue: &[&Task],
    spin: bool,
    revealed: bool,
    group: &'static str,
    p: Palette,
    cx: &Context<Desktop>,
) -> Div {
    let mut bar = Vec::new();
    let mut add = |title: &'static str, path: &'static str, action: RowAction| {
        let picked = task.clone();
        let weight = if matches!(action, RowAction::Order(_)) {
            3
        } else {
            2
        };
        let svg = format!(r#"<path stroke-width="{weight}" d="{path}"/>"#);
        let label = match action {
            RowAction::Order(_) if title == "Move Up" => "Up",
            RowAction::Order(_) => "Down",
            RowAction::Spin => "Spin up",
            RowAction::Move => "Move",
            RowAction::Edit => "Edit",
            RowAction::Delete => "Delete",
        };
        let dark = p.stage == theme::DARK.stage;
        let ink = match (dark, action) {
            (true, RowAction::Delete) => 0xf87171,
            (false, RowAction::Delete) => 0xef4444,
            (true, _) => 0xe4e4e7,
            (false, _) => 0x374151,
        };
        let palette = if matches!(action, RowAction::Delete) {
            p.on(theme::Interaction::Danger)
        } else {
            p
        };
        bar.push(
            button(title, title, palette, cx, move |t, w, cx| {
                cx.stop_propagation();
                if revealed {
                    t.work.close_row();
                }
                let key = picked.key.clone();
                match action {
                    RowAction::Order(Some(order)) => {
                        t.dispatch(Command::Change(key, Change::Order(order)))
                    }
                    RowAction::Order(None) => {}
                    RowAction::Spin => t.spin(key, picked.title.clone(), p, cx),
                    RowAction::Edit => {
                        t.visit(format!("/workspaces/{}/tasks/{}/edit", key.space, key.id))
                    }
                    RowAction::Move | RowAction::Delete => {
                        t.selected = key;
                        t.picked = Some(picked.clone());
                        if matches!(action, RowAction::Move) {
                            t.move_dialog(false, p, w, cx);
                        } else {
                            t.popup = Some(Popup::Delete);
                        }
                    }
                }
            })
            .justify_center()
            .when(revealed, |d| {
                d.w(px(56.))
                    .min_w_0()
                    .h_full()
                    .flex_col()
                    .gap(px(4.))
                    .rounded_none()
                    .bg(rgb(if dark { 0x27272a } else { 0xf3f4f6 }))
                    .child(icon(&svg, 16., ink))
                    .child(text(label, 10., 15., ink).font_weight(FontWeight::MEDIUM))
            })
            .when(!revealed, |d| {
                d.size(px(22.))
                    .opacity(0.)
                    .group_hover(group, |d| d.opacity(1.))
                    .child(icon(&svg, 14., p.quiet))
            })
            .focus_visible(move |d| d.opacity(1.).bg(rgb(p.stage)))
            .tooltip(ui::tooltip::title(title)),
        );
    };
    if queue.len() > 1 {
        add(
            "Move Up",
            "M5 15l7-7 7 7",
            RowAction::Order(actions::step(queue, &task.key, -1)),
        );
        add(
            "Move Down",
            "M19 9l-7 7-7-7",
            RowAction::Order(actions::step(queue, &task.key, 1)),
        );
    }
    if spin {
        add(
            "Spin up in a fork",
            "M13 10V3L4 14h7v7l9-11h-7z",
            RowAction::Spin,
        );
    }
    add(
        "Move Task",
        "M7.5 21L3 16.5m0 0L7.5 12M3 16.5h13.5m0-13.5L21 7.5m0 0L16.5 12M21 7.5H7.5",
        RowAction::Move,
    );
    if matches!(task.status.as_str(), "notstarted" | "cron") {
        add(
            "Edit Task",
            "M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z",
            RowAction::Edit,
        );
    }
    add(
        "Delete Task",
        "M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16",
        RowAction::Delete,
    );
    if revealed {
        row()
            .h_full()
            .w(px(56. * bar.len() as f32))
            .max_w_full()
            .gap(px(1.))
            .bg(rgb(p.stage))
            .children(bar)
    } else {
        row()
            .flex_none()
            .gap(px(2.))
            .pl(px(12.))
            .bg(rgb(if p.stage == theme::DARK.stage {
                0x1f1f22
            } else {
                0xf9fafb
            }))
            .opacity(0.)
            .group_hover(group, |d| d.opacity(1.))
            .children(bar)
    }
}

fn compact_input(input: &str) -> (String, bool) {
    let mut column = 0;
    let mut row = 1;
    for (i, c) in input.char_indices() {
        if c == '\n' {
            row += 1;
            column = 0;
        } else {
            column += 1;
            if column > 80 {
                row += 1;
                column = 1;
            }
        }
        if row > 4 {
            return (format!("{}…", &input[..i]), false);
        }
    }
    (input.to_owned(), true)
}
#[test]
fn permission_preview_never_approves_a_hidden_tail() {
    assert!(compact_input(&"é".repeat(320)).1);
    assert!(!compact_input(&"é".repeat(321)).1);
    assert_eq!(
        compact_input("1\n2\n3\n4\n5"),
        ("1\n2\n3\n4…".into(), false)
    );
    assert!(compact_input("one\ntwo").1);
}

pub(in crate::shell) fn permission_preview(prompt: &Permission, p: Palette) -> (Div, bool) {
    let (input, fits) = compact_input(&prompt.input);
    let allow = prompt.whole && fits && !input.is_empty();
    let mut detail = column()
        .min_w_0()
        .gap(px(6.))
        .child(text(prompt.tool.clone(), 10., 15., p.ink).font_weight(FontWeight::SEMIBOLD));
    if !input.is_empty() {
        detail = detail.child(
            text(input, 10., 15., p.button)
                .font_family(ui::fonts::system_mono())
                .p(px(8.))
                .bg(rgb(p.hover)),
        )
    }
    if !allow {
        detail = detail.child(text(
            if prompt.input.is_empty() {
                "The agent did not send what it will do. Open the task to decide."
            } else {
                "This is not all of it. Open the task to read the rest."
            },
            10.,
            15.,
            if p.stage == theme::DARK.stage {
                0xfe9a00
            } else {
                0xbb4d00
            },
        ));
    }
    if !prompt.description.is_empty() {
        detail = detail.child(text(
            format!("The agent's own words: {}", prompt.description),
            10.,
            15.,
            p.quiet,
        ))
    }
    (detail, allow)
}

pub(in crate::shell) fn review_permission(
    task: &Task,
    path: String,
    p: Palette,
    cx: &Context<Desktop>,
) -> Stateful<Div> {
    button(
        format!("review-permission-{}", task.key.id),
        "Open to review",
        p,
        cx,
        move |t, _, cx| {
            cx.stop_propagation();
            t.visit(path.clone())
        },
    )
    .px(px(8.))
    .py(px(4.))
    .child(text("Open to review", 11., 16., p.ink))
}
pub(in crate::shell) fn blocker_hint(t: &Task) -> Option<String> {
    if !matches!(t.status.as_str(), "notstarted" | "cron" | "paused") || t.waiting_on <= 0 {
        return None;
    }
    Some(if t.waiting_on == 1 {
        "No agent is given it until the task it waits on is completed".to_owned()
    } else {
        format!(
            "No agent is given it until the {} tasks it waits on are completed",
            t.waiting_on
        )
    })
}
#[test]
fn only_waitable_tasks_show_blockers() {
    let mut t = Task {
        status: "cron".into(),
        ..Default::default()
    };
    assert_eq!(blocker_hint(&t), None);
    t.waiting_on = 1;
    assert!(blocker_hint(&t).unwrap().ends_with("is completed"));
    t.waiting_on = 2;
    assert!(blocker_hint(&t).unwrap().contains("2 tasks"));
    t.status = "completed".into();
    assert_eq!(blocker_hint(&t), None);
}

/// Whether a row takes the answer itself. One to an agent that is away would
/// not reach it.
pub(super) fn answers_here(board: &Board, task: &Task) -> bool {
    (task.proposal || task.permission.is_some())
        && board.space(&task.key.space).is_some_and(|w| w.connected)
}
#[test]
fn rows_answer_only_for_an_agent_that_is_there() {
    let mut board = Board::demo();
    board.spaces[0].connected = true;
    let mut task = board.tasks[0].clone();
    task.key.space = board.spaces[0].id.clone();
    task.proposal = false;
    task.permission = None;
    assert!(!answers_here(&board, &task));
    task.proposal = true;
    assert!(answers_here(&board, &task));
    board.spaces[0].connected = false;
    assert!(!answers_here(&board, &task));
}

fn answer_id(task: &Task) -> String {
    // GPUI carries pointer-down and keyboard focus across frames by element id.
    // A replacement card, even in the same task, must have a fresh identity.
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    task.permission.hash(&mut h);
    format!("{}:{}:{}", task.key.space, task.key.id, h.finish())
}

pub(in crate::shell) fn answer_row(
    task: &Task,
    path: String,
    p: Palette,
    cx: &Context<Desktop>,
) -> Div {
    let mut line = row().w_full().gap(px(6.)).pb(px(4.));
    let mut allow = task.proposal;
    if let Some(q) = &task.permission {
        let (input, whole) = compact_input(&q.input);
        allow = q.whole && whole && !input.is_empty() && !q.tool.is_empty();
        let mut preview = column().flex_1().min_w_0().gap(px(2.));
        // Keep the full name in the command block, including when hover controls
        // obscure the title line. Never truncate the text above a verdict.
        preview = preview.child(
            text(q.tool.clone(), 11., 16., p.ink)
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_normal(),
        );
        if !input.is_empty() {
            preview = preview.child(
                text(input, 11., 16., p.button)
                    .font_family(ui::fonts::system_mono())
                    .whitespace_normal(),
            );
        }
        if !allow {
            preview = preview.child(
                text(
                    if q.input.is_empty() {
                        "The agent did not send what it will do. Open the task to decide."
                    } else {
                        "This is not all of it. Open the task to read the rest."
                    },
                    11.,
                    16.,
                    p.quiet,
                )
                .whitespace_normal(),
            );
        }
        if !q.description.is_empty() {
            preview = preview.child(
                text(
                    format!("The agent's own words: {}", q.description),
                    11.,
                    16.,
                    p.quiet,
                )
                .whitespace_normal(),
            )
        }
        line = line
            .items_start()
            .p(px(6.))
            .rounded(px(6.))
            .bg(rgb(p.hover))
            .child(preview);
    } else {
        line = line.justify_end()
    }
    let id = answer_id(task);
    let mut controls = row().flex_none().gap(px(2.));
    if task.permission.is_some() || task.proposal {
        for yes in [true, false] {
            if yes && !allow {
                continue;
            }
            let k = task.key.clone();
            let request = task.permission.clone();
            let label = if !yes {
                "Deny"
            } else if request.is_some() {
                "Allow"
            } else {
                "Assign to agent"
            };
            let svg = if yes {
                r#"<path stroke-width="2" d="M5 12.5l4.5 4.5L19 7.5"/>"#
            } else {
                r#"<path stroke-width="2" d="M6 6l12 12M18 6L6 18"/>"#
            };
            let dark = p.stage == theme::DARK.stage;
            let ink = match (dark, yes) {
                (true, true) => 0x05df72,
                (false, true) => 0x00a63e,
                (true, false) => 0xff6467,
                _ => 0xe7000b,
            };
            controls = controls.child(
                answer(format!("{label}-{id}"), label, p, cx, move |t, _, cx| {
                    cx.stop_propagation();
                    if t.connection.offline
                        || !t.team().is_empty()
                        || t.board.archived.contains(&k.space)
                    {
                        return;
                    }
                    let Some(current) = t.board.task(&k) else {
                        return;
                    };
                    if !current.pending
                        || !answers_here(&t.board, current)
                        || current.permission != request
                    {
                        return;
                    }
                    if let Some(q) = &request {
                        let target = (q.message.clone(), q.request.clone());
                        if t.connection.answering.get(&k) == Some(&target) {
                            return;
                        }
                        t.connection.answering.insert(k.clone(), target);
                        t.dispatch(Command::Permission(
                            k.clone(),
                            q.message.clone(),
                            q.request.clone(),
                            yes,
                        ));
                    } else if current.proposal {
                        t.dispatch(Command::Change(k.clone(), Change::Proposal(yes)));
                    }
                })
                .size(px(24.))
                .justify_center()
                .tooltip(ui::tooltip::title(label))
                .child(icon(svg, 16., ink)),
            );
        }
    }
    line.child(controls.child(button(format!("review-{id}"),"Review",p,cx,move|t,_,cx|{
        cx.stop_propagation();t.visit(path.clone())
    }).size(px(24.)).justify_center().tooltip(ui::tooltip::title("Review"))
      .child(icon(r#"<path stroke-width="2" d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="2.75" stroke-width="2"/>"#,16.,p.quiet))))
}
