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
            let dest = r::post_workspaces_id_forks(
                s,
                &r::PostWorkspacesIdForksBody {
                    name: Some(name),
                    ..Default::default()
                },
            )
            .send(api)
            .await?
            .workspace
            .and_then(|w| w.id)
            .ok_or(client::api::Error::Invalid("Missing fork id"))?;
            r::patch_workspaces_id_tasks_task_id_workspace(s, id, &Default::default())
                .json(&json!({"workspace":{"value":dest}}))
                .send(api)
                .await
                .map_err(|e| {
                    client::api::Error::Network(format!("Fork created, move failed. {e}"))
                })?;
            return Ok(Some(format!("/workspaces/{dest}/tasks/{id}")));
        }
        Change::Move(dest) => {
            r::patch_workspaces_id_tasks_task_id_workspace(s, id, &Default::default())
                .json(&json!({"workspace":{"value":dest}}))
                .send(api)
                .await?;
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
            r::post_workspaces_id_tasks_task_id_messages_message_id_send(s, id, &mid)
                .send(api)
                .await?;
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
fn fork_title(s: &str) -> String {
    let name = sidebar::sidebar_name(s);
    name[..name.len().min(128)]
        .trim_end_matches('-')
        .to_string()
}
#[test]
fn fork_titles_are_nonempty_slugs_or_disabled() {
    assert_eq!(fork_title(" Ship: now! "), "ship-now");
    assert!(fork_title("!!!").is_empty());
    assert_eq!(fork_title(&"x".repeat(140)).len(), 128);
}
fn step(tasks: &[&Task], key: &Key, direction: isize) -> Option<f64> {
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
        let field = cx.new(|cx| {
            let mut e = Editor::new(
                Mode::Field,
                if fork {
                    "Fork name"
                } else {
                    "Search workspaces"
                },
                p,
                cx,
            );
            if fork {
                e.set_value(&fork_title(&title), cx)
            } else {
                e.placeholder = Some("Search workspaces");
            }
            e
        });
        cx.subscribe(&field, |_, _, _: &ui::editor::EditorEvent, cx| cx.notify())
            .detach();
        w.focus(&field.focus_handle(cx), cx);
        self.rename = Some(field);
        self.move_fork = fork;
        self.popup = Some(Popup::Move);
    }
    pub(super) fn task_menu(&self, p: Palette, cx: &Context<Self>) -> Div {
        let key = &self.selected;
        let Some(task) = self.record(key) else {
            return div().child("Task unavailable");
        };
        let mut menu = column().gap(px(4.)).child(
            text(task.title.clone(), 14., 22., p.button)
                .truncate()
                .font_weight(FontWeight::BOLD),
        );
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
                return menu
                    .child(format!(
                        "Are you sure you want to delete {}? This action cannot be undone.",
                        sidebar::sidebar_name(&task.title)
                    ))
                    .child(
                        button("cancel-delete", "Cancel", p, cx, |t, _, _| t.dismiss())
                            .p(px(8.))
                            .child("Cancel"),
                    )
                    .child(item("Delete", Change::Delete));
            }
            Some(Popup::Move) => {
                let Some(field) = self.rename.as_ref() else {
                    return menu;
                };
                menu = menu
                    .child(text(
                        "Move this task to another workspace you own.",
                        12.,
                        18.,
                        p.quiet,
                    ))
                    .child(field.clone());
                let query = field.read(cx).value().trim();
                if self.move_fork {
                    let name = fork_title(query);
                    let k = key.clone();
                    return menu
                        .child(
                            button("fork-back", "Back", p, cx, move |t, w, cx| {
                                t.move_dialog(false, p, w, cx)
                            })
                            .child("Back"),
                        )
                        .when(!name.is_empty(), |d| {
                            d.child(
                                answer("fork-move", "Fork and move", p, cx, move |t, _, _| {
                                    t.dismiss();
                                    t.dispatch(Command::Change(
                                        k.clone(),
                                        Change::MoveToFork(name.clone()),
                                    ));
                                })
                                .p(px(8.))
                                .child("Fork and move"),
                            )
                        });
                }
                let parent = self
                    .board
                    .space(&key.space)
                    .is_some_and(|s| s.parent.is_empty());
                if parent {
                    menu = menu.child(
                        button(
                            "new-move-fork",
                            "New fork of this workspace…",
                            p,
                            cx,
                            move |t, w, cx| t.move_dialog(true, p, w, cx),
                        )
                        .p(px(8.))
                        .child("New fork of this workspace…"),
                    );
                }
                let mut count = 0;
                for w in self.board.spaces.iter().filter(|w| {
                    w.id != key.space && w.name.to_lowercase().contains(&query.to_lowercase())
                }) {
                    count += 1;
                    let (k, id) = (key.clone(), w.id.clone());
                    menu = menu.child(
                        button(
                            format!("move-{id}"),
                            w.name.clone(),
                            p,
                            cx,
                            move |t, _, _| {
                                t.dismiss();
                                t.dispatch(Command::Change(k.clone(), Change::Move(id.clone())))
                            },
                        )
                        .p(px(8.))
                        .child(w.name.clone()),
                    )
                }
                if count == 0 && (!parent || !query.is_empty()) {
                    menu = menu.child(text(
                        if query.is_empty() {
                            "No other workspaces available to move this task to.".into()
                        } else {
                            format!("No workspace matches “{query}”")
                        },
                        12.,
                        18.,
                        p.quiet,
                    ))
                }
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
            e.set_value(&task.title, cx);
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
        Command::Reply(
            k.clone(),
            "Sample".into(),
            vec![Upload::File("Cargo.toml".into())],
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
