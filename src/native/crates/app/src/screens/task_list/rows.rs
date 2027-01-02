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

fn agent_tip(task: &Task, space: Option<&Space>) -> String {
    let name = crate::conversation::agent_name(space, &[], &task.agent);
    let verb = if task.status == "ongoing" {
        "is working"
    } else {
        "worked"
    };
    let mut tip = format!("{name} {verb}");
    let mut separator = "\n";
    for field in [&task.agent_model, &task.agent_effort] {
        if !field.is_empty() {
            tip.push_str(separator);
            tip.push_str(field);
            separator = " · ";
        }
    }
    tip
}

#[test]
fn task_agent_uses_the_reported_run_and_omits_missing_fields() {
    let mut task = crate::records::summary(
        serde_json::from_value(serde_json::json!({
            "id":"t","workspaceId":"w","agent":"claude-code","status":"ongoing",
            "agentModel":"Opus 5.6","agentEffort":"High"
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        agent_tip(&task, None),
        "Claude Code is working\nOpus 5.6 · High"
    );
    for status in [
        "blocked",
        "completed",
        "cron",
        "rejected",
        "notstarted",
        "paused",
    ] {
        task.status = status.into();
        assert_eq!(
            agent_tip(&task, None),
            "Claude Code worked\nOpus 5.6 · High"
        );
    }
    let mut space = Space::default();
    space.agents.push(
        crate::records::agent(&serde_json::json!({
            "agent":"runner","name":"claude-code","title":"Attached"
        }))
        .unwrap(),
    );
    assert_eq!(
        agent_tip(&task, Some(&space)),
        "Attached worked\nOpus 5.6 · High"
    );
    task.agent_model.clear();
    assert_eq!(agent_tip(&task, None), "Claude Code worked\nHigh");
    task.agent_effort.clear();
    assert_eq!(agent_tip(&task, None), "Claude Code worked");
    task.agent_model = "Opus".into();
    assert_eq!(agent_tip(&task, None), "Claude Code worked\nOpus");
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
        meta = meta
            .child(fork_label())
            .when(!said.is_empty(), |d| d.child(text("·", 11., 16., p.quiet)))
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
    let mut line = row()
        .debug_selector(|| format!("task-content-{}", task.key.id))
        .gap(px(8.))
        .w_full()
        .min_w_0()
        .child(title);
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
            d.child(ui::tooltip::LiveHint {
                id: format!("agent-tip-{}", task.key.id).into(),
                control: ui::agent_logo(&task.agent, 14., p, false, false, p.stage)
                    .id("row-agent")
                    .role(Role::Image)
                    .aria_label(task.agent.clone())
                    .debug_selector(|| "task-agent".into()),
                label: agent_tip(task, space).into(),
                side: Side::Left,
                palette: p,
            })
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
        .px(px(8.))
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
    let picked = std::rc::Rc::new(task.clone());
    let mut bar = Vec::new();
    let mut add = |title: &'static str, path: &'static str, action: RowAction| {
        let picked = picked.clone();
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
                        t.picked = Some((*picked).clone());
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
            .group_hover(group, move |d| {
                d.bg(rgb(if p.stage == theme::DARK.stage {
                    0x1f1f22
                } else {
                    0xf9fafb
                }))
            })
            .children(bar)
    }
}

/// Keep values as written (especially large numbers). Ambiguous duplicate
/// names or malformed JSON stay verbatim, so no argument silently vanishes.
fn command_text(input: &str) -> Option<String> {
    use serde_json::{Deserializer, Value};
    if !serde_json::from_str::<Value>(input).ok()?.is_object() {
        return None;
    }
    let mut rest = input.trim().strip_prefix('{')?.trim_start();
    let mut fields = Vec::new();
    let mut seen = HashSet::new();
    while rest != "}" {
        let mut keys = Deserializer::from_str(rest).into_iter::<String>();
        let key = keys.next()?.ok()?;
        if !seen.insert(key.clone()) {
            return None;
        }
        rest = rest[keys.byte_offset()..]
            .trim_start()
            .strip_prefix(':')?
            .trim_start();
        let mut values = Deserializer::from_str(rest).into_iter::<Value>();
        let value = values.next()?.ok()?;
        fields.push((key, value, &rest[..values.byte_offset()]));
        rest = rest[values.byte_offset()..].trim_start();
        if let Some(tail) = rest.strip_prefix(',') {
            rest = tail.trim_start()
        }
    }
    let mut lines = Vec::new();
    let primary = [
        "command",
        "file_path",
        "filePath",
        "notebook_path",
        "path",
        "url",
    ]
    .into_iter()
    .find_map(|key| {
        fields
            .iter()
            .position(|(k, v, _)| k == key && v.as_str().is_some_and(|s| !s.trim().is_empty()))
    });
    if let Some(i) = primary {
        lines.push(crate::records::visible(fields[i].1.as_str()?));
    }
    for (i, (key, _, raw)) in fields.into_iter().enumerate() {
        if Some(i) == primary {
            continue;
        }
        let name = if !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
        {
            key
        } else {
            serde_json::to_string(&key).ok()?
        };
        lines.push(crate::records::visible(&format!("{name}: {raw}")));
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

#[test]
fn command_line_preserves_arguments_and_never_drops_duplicate_fields() {
    assert_eq!(
        command_text(r#"{"command":"npm test","timeout":5}"#).as_deref(),
        Some("npm test\ntimeout: 5")
    );
    assert_eq!(
        command_text(r#"{ "depth": 123456789101112131415, "wide":true }"#).as_deref(),
        Some("depth: 123456789101112131415\nwide: true")
    );
    assert_eq!(
        command_text(r#"{"path":"a","unusual key":"b"}"#).as_deref(),
        Some("a\n\"unusual key\": \"b\"")
    );
    for raw in ["cargo test", "{}", "{", r#"{"command":"a","command":"b"}"#] {
        assert_eq!(command_text(raw), None);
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
        let command = command_text(&q.input);
        let (input, whole) = compact_input(command.as_deref().unwrap_or(&q.input));
        allow = q.whole && whole && !input.is_empty() && !q.tool.is_empty();
        let mut preview = column().flex_1().min_w_0().gap(px(4.)).py(px(4.));
        // A long tool name can be truncated beside the task title.
        if q.tool.encode_utf16().count() > 16 || input.is_empty() {
            preview = preview.child(
                text(q.tool.clone(), 11., 16., p.ink)
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_normal(),
            );
        }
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
            .pl(px(8.))
            .pr(px(4.))
            .py(px(0.))
            .mb(px(8.))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(6.))
            .bg(rgb(if p.stage == theme::DARK.stage {
                0x09090b
            } else {
                0xf9fafb
            }))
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
                    let feed_task =
                        if t.board.task(&k).is_none() && t.path.starts_with("/workspaces/") {
                            t.work.pending_feed_task(&k)
                        } else {
                            None
                        };
                    let Some(current) = t.board.task(&k).or(feed_task.as_ref()) else {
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
    let review=button(format!("review-{id}"),"Review",p,cx,move|t,_,cx|{
        cx.stop_propagation();t.visit(path.clone())
    }).size(px(24.)).justify_center().tooltip(ui::tooltip::title("Review"))
      .child(icon(r#"<path stroke-width="2" d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="2.75" stroke-width="2"/>"#,16.,p.quiet));
    line.child(controls.child(review))
}

#[test]
fn task_needs_follow_the_newest_word_and_unanswered_card() {
    use serde_json::json;
    let make =
        |messages: serde_json::Value| {
            crate::records::summary(serde_json::from_value(json!({
        "id":"t","workspaceId":"w","status":"ongoing","agent":"runner","messages":messages
    })).unwrap()).unwrap()
        };
    let card = |id: &str, status: &str| json!({"id":id,"metadata":{"type":"permission_request","status":status,"toolName":"Shell","inputPreview":"cargo test","requestId":id}});
    let q = json!({"text":"Which one?  ","sender":"agent","createdAt":"2026-12-30T12:12:00Z"});
    let usage = json!({"metadata":{"type":"usage"}});
    let task = make(json!([q, usage]));
    assert_eq!(task.agent, "runner");
    assert_eq!(said(&task), "Asks you");
    assert!(task.last_word.is_some());
    let mut report = make(json!([usage]));
    report.keep_last_word(&task);
    assert_eq!(said(&report), "Asks you");
    for m in [
        json!({"sender":"human","text":"Question?"}),
        json!({"sender":"agent"}),
        json!({"sender":"agent","text":"Pick?","metadata":{"type":"elicitation_request","status":"pending","expiresAt":"2020-01-01T00:00:00Z"}}),
    ] {
        assert_eq!(said(&make(json!([m]))), "");
    }
    let mut t = make(json!([card("1", "pending"), card("2", "pending")]));
    assert_eq!(t.permission.as_ref().unwrap().request, "2");
    assert_eq!(said(&t), "Asks to use Shell");
    let next = make(json!([card("1", "pending"), card("2", "approved")]));
    assert_ne!(answer_id(&t), answer_id(&next));
    assert_eq!(next.permission.unwrap().request, "1");
    t.permission = None;
    t.status = "notstarted".into();
    assert_eq!(said(&t), "For you");
    t.pending = false;
    t.asks = true;
    t.status = "rejected".into();
    assert_eq!(said(&t), "Rejected");
    t.status = "completed".into();
    assert_eq!(said(&t), "");
    t.status = "paused".into();
    t.schedule = "0 * * * *".into();
    t.asks = false;
    assert_eq!(said(&t), "Hourly");
    assert_eq!(made_ago(&t, chrono::Utc::now()), "");
}

#[gpui::test]
fn stationary_pointer_tracks_task_changes(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new("/tasks/active".into(), true, false);
        d.board.tasks.truncate(1);
        d
    });
    cx.simulate_resize(gpui::size(px(1050.), px(720.)));
    let draw = |cx: &mut gpui::VisualTestContext| {
        cx.run_until_parked();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.debug_bounds("visible-tip")
    };
    cx.simulate_accessibility_activation();
    draw(cx);
    cx.update(|w,_| {
        let tree: serde_json::Value = serde_json::from_str(&w.debug_a11y_tree_json().unwrap()).unwrap();
        assert!(tree["nodes"].as_object().unwrap().values().any(|node| node["aria"]["role"]=="Image" && node["aria"]["label"]=="codex-acp"));
    });
    let icon = cx.debug_bounds("task-agent").unwrap();
    cx.simulate_mouse_move(icon.center(), None, Default::default());
    cx.cx
        .dispatcher
        .advance_clock(std::time::Duration::from_millis(1));
    let first = draw(cx).unwrap();
    assert_eq!(first.right(), icon.left() - px(12.));
    app.update(cx, |d, cx| {
        d.board.tasks[0].agent_model = "Opus".into();
        cx.notify();
    });
    assert_eq!(draw(cx).unwrap().size.height, first.size.height + px(16.));
    app.update(cx, |d, cx| {
        d.board.tasks[0].agent.clear();
        cx.notify();
    });
    assert!(draw(cx).is_none());
    assert!(cx.debug_bounds("task-agent").is_none());
}

#[gpui::test]
fn removing_a_task_closes_its_hint_on_each_list(cx: &mut gpui::TestAppContext) {
    for (route, status) in [
        ("/workspaces/w0", "ongoing"),
        ("/tasks/active", "ongoing"),
        ("/tasks/ongoing", "blocked"),
        ("/tasks/notstarted", "notstarted"),
        ("/tasks/pending", "blocked"),
        ("/tasks/completed", "completed"),
        ("/tasks/scheduled", "cron"),
        ("/teams/red/tasks/active", "ongoing"),
    ] {
        let (app, win) = cx.add_window_view(|_, _| {
            let mut d = Desktop::new(route.into(), true, false);
            d.board.tasks.truncate(1);
            let task = &mut d.board.tasks[0];
            task.status = status.into();
            task.pending = route == "/tasks/pending";
            if status == "cron" {
                task.schedule = "0 * * * *".into();
            }
            d
        });
        win.simulate_resize(gpui::size(px(1050.), px(720.)));
        win.update(|w, cx| w.draw(cx).clear(cx));
        let icon = win.debug_bounds("task-agent").expect(route);
        win.simulate_mouse_move(icon.center(), None, Default::default());
        win.cx
            .dispatcher
            .advance_clock(std::time::Duration::from_millis(1));
        win.run_until_parked();
        win.update(|w, cx| w.draw(cx).clear(cx));
        assert!(win.debug_bounds("visible-tip").is_some(), "{route}");
        app.update(win, |d, cx| {
            d.board.tasks.clear();
            cx.notify();
        });
        win.run_until_parked();
        win.update(|w, cx| w.draw(cx).clear(cx));
        assert!(win.debug_bounds("visible-tip").is_none(), "{route}");
        win.update(|w, _| w.remove_window());
    }
}
