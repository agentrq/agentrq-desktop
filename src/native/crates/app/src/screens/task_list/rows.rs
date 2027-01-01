// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Task row metadata, menu actions and inline permission previews.
use super::*;

pub(in crate::shell) fn made_ago(
    task: &Task,
    narrow: bool,
    now: chrono::DateTime<chrono::Utc>,
) -> String {
    let age = if let Some(created) = task.created {
        let elapsed = now.signed_duration_since(created);
        if task.status == "cron" || elapsed.num_days() >= 7 {
            let date = created
                .with_timezone(&chrono::Local)
                .format("%b %-d")
                .to_string();
            return if narrow { date } else { date.to_uppercase() };
        }
        if elapsed.num_minutes() < 1 {
            return if narrow { "now" } else { "JUST NOW" }.into();
        }
        crate::records::relative(elapsed.num_seconds())
    } else {
        task.age.clone()
    };
    if narrow || age.is_empty() {
        age
    } else {
        format!("{} AGO", age.to_uppercase())
    }
}

pub(in crate::shell) fn row_info(task: &Task, p: Palette) -> Div {
    let clock = if p.stage == theme::DARK.stage {
        p.muted
    } else {
        p.quiet
    };
    let mut info = row().gap(px(8.)).flex_none();
    if let Some(tip) = blocker_hint(task) {
        info = info.child(
            row()
                .id("waiting-on")
                .gap(px(4.))
                .tooltip(ui::tooltip::title(tip))
                .child(icon(icons::WAITING_ICON, 12., p.quiet))
                .child(text(
                    format!("Waiting on {}", task.waiting_on),
                    10.,
                    15.,
                    p.quiet,
                )),
        );
    }
    match task.status.as_str() {
        "cron" if !task.schedule.is_empty() => info.child(
            row()
                .gap(px(6.))
                .child(icon(
                    r#"<path stroke-width="2" d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z"/>"#,
                    12.,
                    clock,
                ))
                .child(text(task.run_label(), 9., 14., clock).font_weight(FontWeight::MEDIUM)),
        ),
        "paused" => info.child(text(
            "PAUSED",
            9.,
            14.,
            if p.stage == theme::DARK.stage {
                0xff8904
            } else {
                0xf54900
            },
        )),
        _ => info,
    }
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
        row().flex_none().gap(px(4.)).children(bar)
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

pub(in crate::shell) fn answer_row(
    task: &Task,
    path: String,
    p: Palette,
    cx: &Context<Desktop>,
) -> Div {
    let mut detail = column().gap(px(6.)).pl(px(18.)).pb(px(12.));
    let mut actions = row().gap(px(8.));
    let mut allow = true;
    if let Some(prompt) = &task.permission {
        let (preview, can_allow) = permission_preview(prompt, p);
        allow = can_allow;
        detail = detail.child(preview);
        if !allow {
            actions = actions.child(review_permission(task, path, p, cx));
        }
    }
    for (label, yes) in [
        (
            if task.permission.is_some() {
                "Allow"
            } else {
                "Assign to agent"
            },
            true,
        ),
        ("Deny", false),
    ] {
        if yes && !allow {
            continue;
        }
        let k = task.key.clone();
        let request = task
            .permission
            .as_ref()
            .map(|q| (q.message.clone(), q.request.clone()));
        actions = actions.child(
            answer(format!("{label}-{}", k.id), label, p, cx, move |t, _, _| {
                if let Some((id, req)) = &request {
                    t.dispatch(Command::Permission(k.clone(), id.clone(), req.clone(), yes))
                } else {
                    t.dispatch(Command::Change(k.clone(), Change::Proposal(yes)))
                }
            })
            .px(px(12.))
            .py(px(6.))
            .bg(rgb(if yes { p.ink } else { 0xb42318 }))
            .text_color(rgb(if yes { p.stage } else { 0xffffff }))
            .child(label),
        )
    }
    detail.child(actions)
}
