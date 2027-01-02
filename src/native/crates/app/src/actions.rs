// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Actions shared by the list, pending reviews and the conversation.
use super::*;
use client::{
    api::{Api, Result},
    routes as r,
};
use serde_json::{Value, json};
use ui::editor::{Editor, Mode};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Change {
    Rename(String),
    Move(String),
    MoveToFork(String),
    Delete,
    Order(f64),
    Proposal(bool),
    Fork(String),
    Stop,
    EndTurn,
    Deliver(String),
    Elicit(String, String, Option<Value>),
}
impl Change {
    /// Whether a screen keeps something until it knows what became of this.
    pub(crate) fn awaited(&self) -> bool {
        matches!(
            self,
            Self::Move(_)
                | Self::Deliver(_)
                | Self::Stop
                | Self::EndTurn
                | Self::Fork(_)
                | Self::Rename(_)
                | Self::MoveToFork(_)
        )
    }
}
pub(super) async fn create_fork(api: &Api, workspace: &str, name: String) -> Result<String> {
    r::post_workspaces_id_forks(
        workspace,
        &r::PostWorkspacesIdForksBody {
            name: Some(name),
            ..Default::default()
        },
    )
    .send(api)
    .await?
    .workspace
    .and_then(|w| w.id)
    .ok_or(client::api::Error::Invalid("Missing fork id"))
}

pub(super) async fn move_to(api: &Api, k: &Key, dest: &str) -> Result<()> {
    r::patch_workspaces_id_tasks_task_id_workspace(&k.space, &k.id, &Default::default())
        .json(&json!({"workspace":{"value":dest}}))
        .send(api)
        .await?;
    Ok(())
}

pub(crate) async fn submit(api: &Api, k: &Key, change: Change) -> Result<Option<String>> {
    let (s, id) = (&k.space, &k.id);
    match change {
        Change::Rename(title) => {
            r::patch_workspaces_id_tasks_task_id_title(s, id, &Default::default())
                .json(&json!({"title":{"value":title}}))
                .send(api)
                .await?;
        }
        Change::Order(order) => {
            r::patch_workspaces_id_tasks_task_id_order(s, id, &Default::default())
                .json(&json!({"order":{"value":order}}))
                .send(api)
                .await?;
        }
        Change::MoveToFork(name) => {
            let dest = create_fork(api, &k.space, name).await?;
            move_to(api, k, &dest).await.map_err(|e| {
                client::api::Error::Network(format!("Fork created, move failed. {e}"))
            })?;
            return Ok(Some(format!("/workspaces/{dest}/tasks/{id}")));
        }
        Change::Move(dest) => {
            move_to(api, k, &dest).await?;
            return Ok(Some(format!("/workspaces/{dest}/tasks/{id}")));
        }
        Change::Delete => {
            r::delete_workspaces_id_tasks_task_id(s, id)
                .send(api)
                .await?;
            return Ok(Some("/tasks/active".into()));
        }
        Change::Proposal(true) => {
            r::patch_workspaces_id_tasks_task_id_assignee(s, id, &Default::default())
                .json(&json!({"assignee":{"value":"agent"}}))
                .send(api)
                .await?;
        }
        Change::Proposal(false) => {
            r::post_workspaces_id_tasks_task_id_respond(s, id, &Default::default())
                .json(&json!({"response":{"action":"reject"}}))
                .send(api)
                .await?;
        }
        Change::Fork(message) => {
            let fork = r::post_workspaces_id_tasks_task_id_fork(s, id, &Default::default())
                .json(&json!({"messageId":message}))
                .send(api)
                .await?;
            return Ok(fork
                .task
                .and_then(|t| Some(format!("/workspaces/{}/tasks/{}", t.workspace_id?, t.id?))));
        }
        Change::Stop => {
            r::post_workspaces_id_tasks_task_id_stop(s, id)
                .send(api)
                .await?;
        }
        Change::EndTurn => {
            r::post_workspaces_id_tasks_task_id_end_turn(s, id)
                .send(api)
                .await?;
        }
        Change::Deliver(mid) => {
            let response =
                r::post_workspaces_id_tasks_task_id_messages_message_id_send(s, id, &mid)
                    .send(api)
                    .await?;
            if let Some(into) = crate::worker::destination(k, response.task) {
                return Ok(Some(format!("/workspaces/{into}/tasks/{id}")));
            }
        }
        Change::Elicit(request, action, content) => {
            r::post_workspaces_id_tasks_task_id_elicitation(
                s,
                id,
                &r::PostWorkspacesIdTasksTaskIdElicitationBody {
                    request_id: Some(request),
                    action: Some(action),
                    content,
                    ..Default::default()
                },
            )
            .acknowledgement()
            .send(api)
            .await?;
        }
    }
    Ok(None)
}

#[derive(Default)]
pub(super) struct Moving {
    pending: bool,
    family: bool,
    destination: String,
    fork: Option<Entity<Editor>>,
}
const NEW_FORK: &str = "__new_fork__";
struct Destination {
    id: String,
    label: String,
    fork: bool,
}
fn destinations(board: &Board, current: &str, query: &str) -> [Vec<Destination>; 2] {
    let mut spaces = board
        .spaces
        .iter()
        .filter(|s| !board.archived.contains(&s.id))
        .collect::<Vec<_>>();
    spaces.sort_by_cached_key(|s| s.name.to_lowercase());
    let mut groups = [vec![], vec![]];
    let q = query.trim().to_lowercase();
    for root in spaces
        .iter()
        .filter(|s| s.parent.is_empty() || !spaces.iter().any(|w| w.id == s.parent))
    {
        let family = root.id == current
            || spaces
                .iter()
                .any(|s| s.parent == root.id && s.id == current);
        let all = family || root.name.to_lowercase().contains(&q);
        let children = spaces
            .iter()
            .filter(|s| s.parent == root.id && (all || s.name.to_lowercase().contains(&q)))
            .collect::<Vec<_>>();
        if !all && children.is_empty() {
            continue;
        }
        let list = &mut groups[usize::from(!family)];
        list.push(Destination {
            id: root.id.clone(),
            label: root.name.clone(),
            fork: false,
        });
        for s in children {
            list.push(Destination {
                id: s.id.clone(),
                label: sidebar::short_name(s, root),
                fork: true,
            });
        }
        if root.id == current && root.parent.is_empty() {
            list.push(Destination {
                id: NEW_FORK.into(),
                label: "New fork of this workspace…".into(),
                fork: true,
            });
        }
    }
    if groups[0].len() < 2 {
        groups[0].clear()
    }
    groups
}
#[test]
fn move_search_keeps_parent_context_and_filters_archived() {
    let mut board = Board::default();
    for (id, parent) in [("a", ""), ("b", "a"), ("c", ""), ("d", "c"), ("e", "")] {
        board.spaces.push(Space {
            id: id.into(),
            name: id.into(),
            parent: parent.into(),
            ..Default::default()
        });
    }
    board.archived.insert("e".into());
    let [a, b] = destinations(&board, "a", "d");
    assert_eq!(a[2].id, NEW_FORK);
    assert_eq!(b[0].id, "c");
    assert!(b[1].fork);
    let [a, b] = destinations(&board, "b", "");
    assert_eq!((a.len(), b.len()), (2, 2));
}
fn fork_title(s: &str) -> String {
    let name = sidebar::sidebar_name(s);
    name[..name.len().min(128)]
        .trim_end_matches('-')
        .to_string()
}
#[gpui::test]
fn failed_fork_move_keeps_the_exact_editor(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let (app, win) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    win.update(|w, cx| {
        app.update(cx, |d, cx| {
            d.selected = key.clone();
            d.move_dialog(true, theme::LIGHT, w, cx);
            d.moving
                .fork
                .as_ref()
                .unwrap()
                .update(cx, |e, cx| e.set_value("Keep This Name", cx));
            let change = Change::MoveToFork("keep-this-name".into());
            assert!(change.awaited());
            d.moving.pending = true;
            d.fork_move_answered(&key, Err(client::api::Error::Timeout));
            assert!(d.popup == Some(Popup::Move) && !d.moving.pending);
            assert_eq!(
                d.moving.fork.as_ref().unwrap().read(cx).value(),
                "Keep This Name"
            );
            d.moving.pending = true;
            d.fork_move_answered(&key, Ok(()));
            assert!(d.popup.is_none());
        })
    });
}
#[test]
fn fork_titles_are_nonempty_slugs_or_disabled() {
    assert_eq!(fork_title(" Ship: now! "), "ship-now");
    assert!(fork_title("!!!").is_empty());
    assert_eq!(fork_title(&"x".repeat(140)).len(), 128);
}
pub(super) fn step(tasks: &[&Task], key: &Key, direction: isize) -> Option<f64> {
    let i = tasks
        .iter()
        .position(|t| t.key == *key)?
        .checked_add_signed(direction)?;
    let order = tasks.get(i)?.order;
    Some(
        i.checked_add_signed(direction)
            .and_then(|i| tasks.get(i))
            .map_or(order + direction as f64, |next| (order + next.order) / 2.),
    )
}
#[test]
fn order_crosses_neighbour() {
    let mut b = Board::demo();
    for (i, t) in b.tasks.iter_mut().enumerate() {
        t.order = i as f64 * 10.
    }
    let tasks = b.tasks.iter().collect::<Vec<_>>();
    assert_eq!(step(&tasks, &tasks[0].key, -1), None);
    assert_eq!(step(&tasks, &tasks[1].key, -1), Some(-1.));
    assert_eq!(step(&tasks, &tasks[1].key, 1), Some(25.));
    assert_eq!(step(&tasks, &tasks[2].key, 1), Some(31.));
}
impl Desktop {
    pub(super) fn open_terminal(&mut self, key: &Key) {
        self.dismiss();
        if self.demo {
            self.visit("/sessions/demo".into());
            return;
        }
        let chosen = self
            .board
            .task(key)
            .map(|t| t.chosen.as_str())
            .unwrap_or_default();
        let agent = self
            .board
            .space(&key.space)
            .and_then(|s| s.current(chosen))
            .map_or(chosen, |a| a.id.as_str());
        self.request += 1;
        self.dispatch(Command::Terminal(key.clone(), agent.into(), self.request))
    }

    fn record(&self, key: &Key) -> Option<&Task> {
        self.board
            .task(key)
            .or_else(|| self.picked.as_ref().filter(|t| t.key == *key))
    }

    pub(super) fn fork_move_answered(&mut self, key: &Key, result: Result<()>) {
        let current =
            self.popup == Some(Popup::Move) && self.selected == *key && self.moving.pending;
        if current {
            self.moving.pending = false;
            if result.is_ok() {
                self.dismiss();
            }
        }
        if let Err(e) = result {
            self.toast = Some(e.to_string());
        }
    }
    pub(super) fn move_dialog(
        &mut self,
        fork: bool,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self
            .record(&self.selected)
            .map(|task| task.title.clone())
            .unwrap_or_default();
        let [family, other] = destinations(&self.board, &self.selected.space, "");
        let search = cx.new(|cx| {
            let mut e = Editor::new(Mode::Field, "Search workspaces", p, cx);
            e.placeholder = Some("Search workspaces");
            e
        });
        let name = cx.new(|cx| {
            let mut e = Editor::new(Mode::Field, "Fork name", p, cx);
            e.set_value(&fork_title(&title), cx);
            e
        });
        for field in [&search, &name] {
            cx.subscribe(field, |_, _, _: &ui::editor::EditorEvent, cx| cx.notify())
                .detach();
        }
        let show = fork
            || other.is_empty()
            || family
                .iter()
                .any(|s| s.id != self.selected.space && s.id != NEW_FORK);
        if !show {
            w.focus(&search.focus_handle(cx), cx);
        }
        self.rename = Some(search);
        self.moving = Moving {
            pending: false,
            family: show,
            destination: if fork { NEW_FORK.into() } else { String::new() },
            fork: Some(name),
        };
        self.popup = Some(Popup::Move);
    }
    pub(super) fn task_menu(&self, p: Palette, narrow: bool, cx: &Context<Self>) -> Div {
        let key = &self.selected;
        let Some(task) = self.record(key) else {
            return div().child("Task unavailable");
        };
        let mut menu = column().gap(px(4.)).child(
            text(task.title.clone(), 14., 22., p.button)
                .truncate()
                .font_weight(FontWeight::BOLD),
        );
        let p = p.on(theme::Interaction::Row);
        let item = |label: &'static str, change: Change| {
            let k = key.clone();
            button(label, label, p, cx, move |t, _, _| {
                t.dismiss();
                if matches!(change, Change::Stop) {
                    t.stop_turn(&k)
                } else {
                    t.dispatch(Command::Change(k.clone(), change.clone()))
                }
            })
            .p(px(8.))
            .child(label)
        };
        match self.popup {
            Some(Popup::Delete) => {
                use ui::forms::Action;
                let name = sidebar::sidebar_name(&task.title);
                let prefix = "Are you sure you want to delete ";
                let question =
                    gpui::StyledText::new(format!("{prefix}{name}? This action cannot be undone."))
                        .with_highlights([(
                            prefix.len()..prefix.len() + name.len(),
                            gpui::HighlightStyle {
                                font_weight: Some(FontWeight::SEMIBOLD),
                                color: Some(rgb(p.ink).into()),
                                ..Default::default()
                            },
                        )]);
                let k = key.clone();
                let cancel = Action::Cancel.render(
                    "cancel-delete",
                    "Cancel",
                    p,
                    false,
                    cx.listener(|t, _, _, cx| {
                        t.dismiss();
                        cx.notify()
                    }),
                );
                let delete = Action::Danger.render(
                    "confirm-delete",
                    "Delete",
                    p,
                    false,
                    cx.listener(move |t, _, _, cx| {
                        t.dismiss();
                        t.dispatch(Command::Change(k.clone(), Change::Delete));
                        cx.notify()
                    }),
                );
                let prompt = ui::confirmation::Confirmation::new(
                    ui::confirmation::Variant::Danger,
                    "Delete Task",
                    p,
                    narrow,
                );
                let footer = prompt.footer().child(cancel).child(delete);
                return prompt.render(
                    question,
                    footer,
                    cx.listener(|t, _, _, cx| {
                        t.dismiss();
                        cx.notify()
                    }),
                );
            }
            Some(Popup::Move) => {
                let Some(field) = self.rename.as_ref() else {
                    return menu;
                };
                let moving = &self.moving;
                let query = field.read(cx).value().trim();
                let [family, others] = destinations(&self.board, &key.space, query);
                let has_other = !others.is_empty() || !query.is_empty();
                let show = !family.is_empty() && (!has_other || moving.family);
                // The task's name stands out of the sentence, as in the web.
                let name = sidebar::sidebar_name(&task.title);
                let named = "Move ".len().."Move ".len() + name.len();
                let sentence =
                    gpui::StyledText::new(format!("Move {name} to another workspace you own."))
                        .with_highlights([(
                            named,
                            gpui::HighlightStyle {
                                font_weight: Some(FontWeight::SEMIBOLD),
                                color: Some(rgb(p.ink).into()),
                                ..Default::default()
                            },
                        )]);
                let heading = column()
                    .gap(px(8.))
                    .child(text("Move Task", 20., 28., p.ink).font_weight(FontWeight::BOLD))
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(23.))
                            .text_color(rgb(p.quiet))
                            .child(sentence),
                    );
                menu = column()
                    .relative()
                    .gap(px(16.))
                    .pl(px(if narrow { 24. } else { 88. }))
                    .pr(px(if narrow { 24. } else { 32. }))
                    .pt(px(32.))
                    .pb(px(28.))
                    .when(!narrow, |d| {
                        d.child(
                            row()
                                .absolute()
                                .left(px(32.))
                                .top(px(32.))
                                .size(px(40.))
                                .justify_center()
                                .rounded(px(8.))
                                .bg(rgb(p.hover))
                                .border_1()
                                .border_color(rgb(p.line))
                                .child(icon(r#"<path d="M4 12h16m-5-5 5 5-5 5"/>"#, 20., p.button)),
                        )
                    })
                    .child(
                        button("close-move", "Close", p, cx, |t, _, _| t.dismiss())
                            .absolute()
                            .right(px(16.))
                            .top(px(16.))
                            .p(px(8.))
                            .child(icon(r#"<path d="M6 6l12 12m0-12L6 18"/>"#, 20., p.muted)),
                    )
                    .child(heading);
                if !family.is_empty() && has_other {
                    let desktop = cx.weak_entity();
                    menu = menu.child(ui::forms::segmented(
                        "move-tabs",
                        "Destinations",
                        vec!["This workspace".into(), "Other workspaces".into()],
                        usize::from(!show),
                        ui::forms::SegmentStyle::Stretch,
                        p,
                        move |idx, w, cx| {
                            let _ = desktop.update(cx, |t, cx| {
                                t.moving.family = idx == 0;
                                if idx == 1
                                    && let Some(field) = &t.rename
                                {
                                    w.focus(&field.focus_handle(cx), cx)
                                }
                                cx.notify();
                            });
                        },
                    ));
                }
                if !show && has_other {
                    menu = menu.child(field.clone());
                }
                let rows = if show { family } else { others };
                let mut list = column()
                    .id("move-list")
                    .max_h(px(224.))
                    .overflow_y_scroll()
                    .border_1()
                    .border_color(rgb(p.line))
                    .rounded(px(4.));
                if rows.is_empty() {
                    menu = menu.child(text(
                        if query.is_empty() {
                            "No other workspaces available to move this task to.".into()
                        } else {
                            format!("No workspace matches “{query}”.")
                        },
                        12.,
                        18.,
                        p.quiet,
                    ));
                } else {
                    for row in rows {
                        let selected = moving.destination == row.id;
                        let ink = if selected { p.stage } else { p.ink };
                        if row.id == key.space {
                            list = list.child(
                                text(
                                    format!("{} (this workspace)", row.label),
                                    11.,
                                    16.5,
                                    p.muted,
                                )
                                .py(px(8.))
                                .pl(px(if row.fork { 28. } else { 12. }))
                                .bg(rgb(p.hover)),
                            );
                            continue;
                        }
                        let id = row.id;
                        list = list.child(
                            button(
                                format!("move-{id}"),
                                row.label.clone(),
                                p,
                                cx,
                                move |t, w, cx| {
                                    t.moving.destination = id.clone();
                                    if id == NEW_FORK
                                        && let Some(e) = &t.moving.fork
                                    {
                                        w.focus(&e.focus_handle(cx), cx);
                                    }
                                },
                            )
                            .aria_selected(selected)
                            .w_full()
                            .gap(px(8.))
                            .pl(px(if row.fork { 28. } else { 12. }))
                            .pr(px(12.))
                            .py(px(10.))
                            .border_b_1()
                            .border_color(rgb(p.line))
                            .when(selected, |d| d.bg(rgb(p.ink)))
                            .when(row.fork, |d| d.child(icon(ui::icons::FORK, 14., ink)))
                            .child(
                                text(row.label, 12., 20., ink)
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate(),
                            ),
                        );
                    }
                    menu = menu.child(list);
                }
                let fork = moving.destination == NEW_FORK;
                let name = moving
                    .fork
                    .as_ref()
                    .map(|e| fork_title(e.read(cx).value()))
                    .unwrap_or_default();
                if show && fork {
                    menu = menu
                        .child(text("Fork name", 12., 18., p.button))
                        .children(moving.fork.clone())
                }
                let title = if fork { "Fork and move" } else { "Move" };
                let allowed = if fork {
                    !name.is_empty()
                } else {
                    !moving.destination.is_empty()
                        && moving.destination != key.space
                        && !self.board.archived.contains(&moving.destination)
                        && self.board.space(&moving.destination).is_some()
                };
                let change = if fork {
                    Change::MoveToFork(name)
                } else {
                    Change::Move(moving.destination.clone())
                };
                let allowed = allowed && !moving.pending;
                let k = key.clone();
                menu = column().child(menu).child(
                    row()
                        .border_t_1()
                        .border_color(rgb(p.line))
                        .bg(rgb(p.hover))
                        .px(px(20.))
                        .py(px(12.))
                        .justify_end()
                        .gap(px(8.))
                        .child(ui::forms::Action::Cancel.render(
                            "cancel-move",
                            "Cancel",
                            p,
                            false,
                            cx.listener(|t, _, _, _| t.dismiss()),
                        ))
                        .child(ui::forms::Action::Primary.render(
                            "move-confirm",
                            title,
                            p,
                            !allowed,
                            cx.listener(move |t, _, _, cx| {
                                if allowed {
                                    if fork {
                                        t.moving.pending = true;
                                        cx.notify();
                                    } else {
                                        t.dismiss();
                                    }
                                    t.connection.by_hand.insert(k.clone());
                                    t.dispatch(Command::Change(k.clone(), change.clone()));
                                }
                            }),
                        )),
                );
                return menu;
            }
            Some(Popup::Rename) => {
                if let Some(e) = &self.rename {
                    return menu.child(e.clone()).child(
                        button("save-title", "Save title", p, cx, |t, _, cx| {
                            t.save_title(cx)
                        })
                        .p(px(8.))
                        .child("Save title"),
                    );
                }
            }
            _ => {}
        }
        let path = format!("/workspaces/{}/tasks/{}", key.space, key.id);
        let k = key.clone();
        menu = menu
            .child(
                button("open", "Open task", p, cx, move |t, _, _| {
                    t.visit(path.clone())
                })
                .p(px(8.))
                .child("Open task"),
            )
            .child(
                button("rename", "Rename", p, cx, move |t, w, cx| {
                    t.rename_task(k.clone(), p, w, cx)
                })
                .p(px(8.))
                .child("Rename"),
            );
        if task.proposal {
            menu = menu
                .child(item("Allow", Change::Proposal(true)))
                .child(item("Deny", Change::Proposal(false)))
        }
        if task.status == "ongoing" {
            menu = menu
                .child(item("Stop agent", Change::Stop))
                .child(item("End turn", Change::EndTurn));
        }
        if task.status == "notstarted" {
            let mut tasks = self
                .board
                .tasks
                .iter()
                .filter(|t| t.status == "notstarted" && t.key.space == key.space)
                .collect::<Vec<_>>();
            tasks.sort_by(|a, b| a.order.total_cmp(&b.order));
            for (name, dir) in [("Move up", -1), ("Move down", 1)] {
                if let Some(n) = step(&tasks, key, dir) {
                    menu = menu.child(item(name, Change::Order(n)))
                }
            }
        }
        if matches!(task.status.as_str(), "notstarted" | "cron" | "paused") {
            let path = format!("/workspaces/{}/tasks/{}/edit", key.space, key.id);
            menu = menu.child(
                button("edit", "Edit", p, cx, move |t, _, _| t.visit(path.clone()))
                    .p(px(8.))
                    .child("Edit"),
            )
        }
        if task.status == "cron" {
            let path = format!("/workspaces/{}/tasks/{}/instances", key.space, key.id);
            menu = menu.child(
                button("instances", "Runs", p, cx, move |t, _, _| {
                    t.visit(path.clone())
                })
                .p(px(8.))
                .child("Runs"),
            )
        }
        let k = key.clone();
        menu.child(
            button("terminal", "Open terminal", p, cx, move |t, _, _| {
                t.open_terminal(&k)
            })
            .p(px(8.))
            .child("Open terminal"),
        )
        .child(
            button("move", "Move to workspace", p, cx, move |t, w, cx| {
                t.move_dialog(false, p, w, cx)
            })
            .p(px(8.))
            .child("Move to workspace"),
        )
        .child(
            button("delete", "Delete…", p, cx, |t, _, _| {
                t.popup = Some(Popup::Delete)
            })
            .p(px(8.))
            .child("Delete…"),
        )
    }
    pub(super) fn rename_task(
        &mut self,
        k: Key,
        p: Palette,
        _w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self.record(&k) else {
            return;
        };
        let field = cx.new(|cx| {
            let mut e = Editor::new(Mode::Field, "Task title", p, cx);
            e.set_value(&self.title_to_edit(&k, &task.title), cx);
            e
        });
        cx.subscribe(&field, |t, _, ev, cx| {
            if matches!(ev, ui::editor::EditorEvent::Submit(_)) {
                t.save_title(cx)
            }
        })
        .detach();
        self.rename = Some(field);
        self.selected = k;
        self.popup = Some(Popup::Rename);
    }
    fn save_title(&mut self, cx: &mut Context<Self>) {
        let Some(field) = &self.rename else { return };
        let title = field.read(cx).value().trim().to_owned();
        if title.is_empty() {
            return;
        }
        self.dispatch(Command::Change(
            self.selected.clone(),
            Change::Rename(title),
        ));
        self.dismiss();
        cx.notify();
    }
}

#[tokio::test]
#[ignore = "creates disposable tasks on a pinned server with root login"]
async fn pinned_conversation() -> Result<()> {
    use crate::worker::post;
    let api = Api::new(&std::env::var("CLIENT_TEST_SERVER").unwrap())?;
    r::post_auth_root_login(&Default::default())
        .json(&json!({"rootToken":std::env::var("CLIENT_TEST_TOKEN").unwrap()}))
        .send(&api)
        .await?;
    let name = format!("chat-{}", chrono::Utc::now().timestamp_millis());
    let space = r::post_workspaces(&Default::default())
        .json(&json!({"workspace":{"name":name}}))
        .send(&api)
        .await?
        .workspace
        .unwrap()
        .id
        .unwrap();
    let task=r::post_workspaces_id_tasks(&space,&Default::default()).json(&json!({"task":{"title":"Sample","body":"Observe","createdBy":"human","assignee":"agent","status":"notstarted"}})).send(&api).await?.task.unwrap();
    let k = Key {
        space,
        id: task.id.unwrap(),
    };
    let (s, id) = (&k.space, &k.id);
    submit(&api, &k, Change::Order(10.)).await?;
    submit(&api, &k, Change::Rename("Changed".into())).await?;
    post(&api, Command::Yolo(k.clone(), true)).await?;
    let detail = r::get_workspaces_id_tasks_task_id(s, id)
        .send(&api)
        .await?
        .task
        .unwrap();
    assert_eq!(detail.allow_all_commands, Some(true));
    assert_eq!(detail.title.as_deref(), Some("Changed"));
    post(&api, Command::Yolo(k.clone(), false)).await?;
    post(&api, Command::Status(k.clone(), "ongoing".into())).await?;
    post(
        &api,
        Command::Queued(
            k.clone(),
            "Sample".into(),
            vec![Upload::File("Cargo.toml".into())],
            "test-file".into(),
        ),
    )
    .await?;
    let task = r::get_workspaces_id_tasks_task_id(s, id)
        .send(&api)
        .await?
        .task
        .unwrap();
    let messages = task.messages.unwrap();
    let sent = messages
        .iter()
        .find(|m| m.text.as_deref() == Some("Sample"))
        .unwrap();
    let file = &sent.attachments.as_ref().unwrap()[0];
    let data = r::get_workspaces_id_tasks_task_id_attachments_attachment_id(
        s,
        id,
        file.id.as_ref().unwrap(),
    )
    .send(&api)
    .await?;
    assert_eq!(data, std::fs::read("Cargo.toml")?);
    r::get_workspaces_id_tasks_task_id_tool_calls(s, id)
        .send(&api)
        .await?;
    r::get_workspaces_id_session(s).send(&api).await?;
    post(&api, Command::Status(k.clone(), "completed".into())).await?;
    submit(&api, &k, Change::Delete).await?;
    Ok(())
}

#[cfg(test)]
#[allow(dead_code)]
#[path = "../../client/src/test_server.rs"]
pub(crate) mod test_server;

#[cfg(test)]
mod task_requests {
    use super::test_server::{TestServer, reply};
    use super::*;
    use crate::worker::post;

    fn key() -> Key {
        Key {
            space: "fork".into(),
            id: "task".into(),
        }
    }

    fn check(server: &TestServer, method: &str, path: &str, body: Value) {
        let requests = std::mem::take(&mut *server.seen.lock().unwrap());
        assert_eq!(requests.len(), 1, "{method} {path}");
        let req = &requests[0];
        assert_eq!(
            req.target,
            format!("/api/v1/workspaces/fork/tasks/task{path}")
        );
        assert_eq!(req.method, method);
        if body.is_null() {
            assert!(req.body.is_empty());
        } else {
            assert_eq!(serde_json::from_slice::<Value>(&req.body).unwrap(), body);
        }
    }

    #[tokio::test]
    async fn menu_changes_send_once_and_navigate_only_after_success() {
        let key = key();
        for refused in [false, true] {
            let server = TestServer::start(move |req| {
                if refused {
                    reply("403 Forbidden", &[], r#"{"error":{"message":"Read only"}}"#)
                } else if req.target.ends_with("/fork") {
                    reply(
                        "200 OK",
                        &[],
                        r#"{"task":{"workspaceId":"new","id":"copy"}}"#,
                    )
                } else {
                    reply("200 OK", &[], "")
                }
            })
            .await;
            let api = Api::new(&server.url).unwrap();
            for (change, method, suffix, body, to) in [
                (
                    Change::Rename("New".into()),
                    "PATCH",
                    "/title",
                    json!({"title":{"value":"New"}}),
                    None,
                ),
                (
                    Change::Order(3.5),
                    "PATCH",
                    "/order",
                    json!({"order":{"value":3.5}}),
                    None,
                ),
                (
                    Change::Proposal(true),
                    "PATCH",
                    "/assignee",
                    json!({"assignee":{"value":"agent"}}),
                    None,
                ),
                (
                    Change::Proposal(false),
                    "POST",
                    "/respond",
                    json!({"response":{"action":"reject"}}),
                    None,
                ),
                (
                    Change::Move("dest".into()),
                    "PATCH",
                    "/workspace",
                    json!({"workspace":{"value":"dest"}}),
                    Some("/workspaces/dest/tasks/task"),
                ),
                (
                    Change::Delete,
                    "DELETE",
                    "",
                    Value::Null,
                    Some("/tasks/active"),
                ),
                (
                    Change::Fork("m".into()),
                    "POST",
                    "/fork",
                    json!({"messageId":"m"}),
                    Some("/workspaces/new/tasks/copy"),
                ),
                (Change::Stop, "POST", "/stop", Value::Null, None),
                (Change::EndTurn, "POST", "/end-turn", Value::Null, None),
                (
                    Change::Deliver("held".into()),
                    "POST",
                    "/messages/held/send",
                    Value::Null,
                    None,
                ),
                (
                    Change::Elicit("r".into(), "accept".into(), Some(json!({"x":false}))),
                    "POST",
                    "/elicitation",
                    json!({"requestId":"r","action":"accept","content":{"x":false}}),
                    None,
                ),
            ] {
                let result = submit(&api, &key, change).await;
                check(&server, method, suffix, body);
                if refused {
                    assert!(result.is_err(), "{suffix}");
                } else {
                    assert_eq!(result.unwrap().as_deref(), to, "{suffix}");
                }
            }
        }
    }

    #[tokio::test]
    async fn conversation_commands_bind_to_the_selected_task_and_surface_errors() {
        for refused in [false, true] {
            let server = TestServer::start(move |req| {
                if refused {
                    reply(
                        "500 Server Error",
                        &[],
                        r#"{"error":{"message":"Save failed"}}"#,
                    )
                } else if req.target.ends_with("/permission") {
                    reply("200 OK", &[], "OK")
                } else {
                    reply("200 OK", &[], "{}")
                }
            })
            .await;
            let api = Api::new(&server.url).unwrap();
            let card =
                json!({"messageId":"m","surfaceId":"s","name":"apply","context":{"index":0}});
            let pick = Pick {
                agent: "a".into(),
                model: "m".into(),
                effort: "low".into(),
                ..Default::default()
            };
            for (cmd, method, path, body) in [
                (
                    Command::Handoff(key(), pick, "Continue".into(), false),
                    "POST",
                    "/handoff",
                    json!({"agent":"a","model":"m","effort":"low","text":"Continue"}),
                ),
                (
                    Command::Queued(key(), "Reply".into(), vec![], "once".into()),
                    "POST",
                    "/respond",
                    json!({"response":{"action":"text","text":"Reply","attachments":[],"clientKey":"once"}}),
                ),
                (
                    Command::Status(key(), "rejected".into()),
                    "PATCH",
                    "/status",
                    json!({"status":{"value":"rejected"}}),
                ),
                (
                    Command::Yolo(key(), false),
                    "PATCH",
                    "/allow_all",
                    json!({"allowAll":{"value":false}}),
                ),
                (
                    Command::Permission(key(), "m".into(), "r".into(), true),
                    "POST",
                    "/permission",
                    json!({"messageId":"m","requestId":"r","behavior":"allow"}),
                ),
                (
                    Command::Permission(key(), "m".into(), "r".into(), false),
                    "POST",
                    "/permission",
                    json!({"messageId":"m","requestId":"r","behavior":"deny"}),
                ),
                (
                    Command::AlwaysAllow(key(), "m".into(), "r".into()),
                    "POST",
                    "/permission",
                    json!({"messageId":"m","requestId":"r","behavior":"allow_always"}),
                ),
                (
                    Command::Card(key(), card.clone()),
                    "POST",
                    "/a2ui/actions",
                    card,
                ),
            ] {
                let result = post(&api, cmd).await;
                check(&server, method, path, body);
                assert_eq!(result.is_err(), refused, "{path}: {result:?}");
            }
        }
    }
}
