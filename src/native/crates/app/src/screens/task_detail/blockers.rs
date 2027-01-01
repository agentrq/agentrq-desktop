// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

pub(super) fn single(schedule: Option<&str>) -> bool {
    schedule.is_none_or(|s| s.is_empty() || scheduled_task_instances::one_time(s))
}
fn editable(status: &str, meta: &Value) -> bool {
    matches!(status, "notstarted" | "cron" | "paused") && single(meta["cronSchedule"].as_str())
}
fn dependency_label(status: &str, meta: &Value) -> String {
    let count = meta["waitingOn"].as_i64().unwrap_or_default();
    if editable(status, meta) && count > 0 {
        format!("Waiting on {count}")
    } else if status != "completed"
        && list(meta, "blockedBy")
            .iter()
            .any(|v| v["status"] != "completed")
    {
        "Needs".into()
    } else {
        "Waited on".into()
    }
}

use ui::overlay::{Kind, Options, Outcome, Overlay};
#[derive(Default)]
struct Picker {
    rows: Vec<Task>,
    selected: Vec<String>,
    shown: Vec<Task>,
    loading: bool,
    looking: String,
}
fn matches(task: &Task, q: &str) -> bool {
    q.is_empty()
        || task.key.id.eq_ignore_ascii_case(q)
        || q.len() >= 3 && task.key.id.to_lowercase().starts_with(q)
        || task.title.to_lowercase().contains(q)
}
impl Picker {
    fn draw(&mut self, menu: &Entity<Overlay>, p: Palette, cx: &mut Cx) {
        let query = menu
            .read(cx)
            .search_field()
            .unwrap()
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        self.shown = self
            .rows
            .iter()
            .filter(|t| !self.selected.contains(&t.key.id) && matches(t, &query))
            .take(8)
            .cloned()
            .collect();
        let mut labels = vec![];
        let mut dots = vec![];
        for task in &self.shown {
            let name = task.owner.as_str();
            labels.push(format!("{}  ·  {name}", task.title));
            let status = match task.status.as_str() {
                "paused" => "paused",
                "blocked" => "blocked",
                "ongoing" => "ongoing",
                "cron" => "cron",
                _ => "notstarted",
            };
            dots.push((
                if status == "cron" {
                    0x22d3ee
                } else {
                    task.tone().color(p)
                },
                status,
            ));
        }
        let text = if self.loading || !self.looking.is_empty() {
            "Searching…"
        } else {
            "No open task found"
        };
        menu.update(cx, |m, cx| {
            m.grouped_results(labels, text.into(), 0, dots, vec![], cx)
        });
    }
    fn include(&mut self, mut task: Task, board: &Board) {
        if self.rows.iter().any(|t| t.key.id == task.key.id) {
            return;
        }
        task.owner = board
            .space(&task.key.space)
            .map_or_else(|| task.key.space.clone(), |s| s.name.clone());
        self.rows.push(task);
    }
}
impl Desktop {
    pub(super) fn pick_blocker(
        &mut self,
        key: Option<Key>,
        mut exclude: Vec<String>,
        p: Palette,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        if let Some(k) = &key {
            exclude.push(k.id.clone())
        }
        let menu = cx.new(|cx| {
            Overlay::open(
                Options {
                    title: "Wait for a task".into(),
                    kind: Kind::Palette,
                    actions: vec![],
                    content: None,
                    description: "Searching…".into(),
                },
                p,
                w,
                cx,
            )
        });
        let field = menu.read(cx).search_field().unwrap().clone();
        field.update(cx, |e, cx| {
            e.placeholder = Some("Search tasks by title or ID");
            cx.notify()
        });
        let state = Rc::new(std::cell::RefCell::new(Picker {
            selected: exclude,
            loading: !self.demo,
            ..Default::default()
        }));
        // Search the open board immediately, including when the network is unavailable.
        {
            let mut initial = state.borrow_mut();
            for task in task_form::waitable(&self.board.tasks, &Value::Null) {
                initial.include(task, &self.board);
            }
            initial.draw(&menu, p, cx);
        }
        let selection = state.clone();
        cx.subscribe_in(&menu, w, move |t, menu, event, w, cx| {
            let Outcome::Chosen(index) = event else {
                t.commands = None;
                cx.notify();
                return;
            };
            let mut state = selection.borrow_mut();
            let Some(task) = state.shown.get(*index).cloned() else {
                return;
            };
            let id = task.key.id;
            if let Some(k) = &key {
                if t.threads.get(k).is_none_or(|t| t.saving_blockers) {
                    w.focus(&field.focus_handle(cx), cx);
                    return;
                }
                t.change_blocker(k.clone(), id.clone(), true, cx);
            } else {
                t.work.set(&format!("blocker-title-{id}"), task.title);
                t.work.set(
                    "blockers",
                    format!("{} {id}", t.work.get("blockers")).trim().to_owned(),
                );
            }
            state.selected.push(id);
            if state.selected.len() >= 20 + usize::from(key.is_some()) {
                t.commands = None;
            } else {
                field.update(cx, |e, cx| e.set_value("", cx));
                w.focus(&field.focus_handle(cx), cx);
                state.looking.clear();
                state.draw(&menu, p, cx);
            }
            cx.notify()
        })
        .detach();
        let weak = menu.downgrade();
        let typing = state.clone();
        cx.subscribe(
            &menu.read(cx).search_field().unwrap().clone(),
            move |t, field, event, cx| {
                if !matches!(event, EditorEvent::Changed) {
                    return;
                }
                let Some(menu) = weak.upgrade() else { return };
                let id = field.read(cx).value().trim().to_owned();
                let mut state = typing.borrow_mut();
                state.looking.clear();
                if !t.demo
                    && id.len() == 11
                    && id.bytes().all(|c| c.is_ascii_alphanumeric())
                    && !state.rows.iter().any(|v| matches(v, &id.to_lowercase()))
                {
                    state.looking = id.clone();
                    let spaces: Vec<_> = t.board.spaces.iter().map(|s| s.id.clone()).collect();
                    let picker = weak.clone();
                    let reply = typing.clone();
                    let query = id.clone();
                    boards::run(
                        t.profile.clone(),
                        cx,
                        move |api| async move {
                            let mut jobs = tokio::task::JoinSet::new();
                            for space in spaces {
                                let api = api.clone();
                                let id = query.clone();
                                jobs.spawn(async move {
                                    let mut task = r::get_workspaces_id_tasks_task_id(&space, &id)
                                        .send(&api)
                                        .await
                                        .ok()?
                                        .task?;
                                    if task.id.as_ref() != Some(&id) {
                                        return None;
                                    }
                                    task.workspace_id.get_or_insert(space);
                                    Some(task)
                                });
                            }
                            while let Some(Ok(hit)) = jobs.join_next().await {
                                if let Some(task) = hit {
                                    return Ok(json!({"open":[task]}));
                                }
                            }
                            Ok(Value::Null)
                        },
                        move |t, result, cx| {
                            let Some(menu) = picker.upgrade() else { return };
                            let mut state = reply.borrow_mut();
                            if state.looking != id {
                                return;
                            }
                            state.looking.clear();
                            for task in task_form::waitable(&[], &result.unwrap_or_default()) {
                                state.include(task, &t.board)
                            }
                            state.draw(&menu, p, cx);
                        },
                    );
                }
                state.draw(&menu, p, cx);
            },
        )
        .detach();
        let picker = menu.downgrade();
        self.commands = Some(menu);
        if self.demo {
            return;
        }
        boards::run(
            self.profile.clone(),
            cx,
            move |api| async move {
                let mut open = vec![];
                for status in ["ongoing,blocked", "notstarted,paused", "cron"] {
                    if let Ok(tasks) = r::get_tasks()
                        .query("status", status)
                        .query("limit", 50)
                        .send(&api)
                        .await
                    {
                        open.extend(tasks.tasks.unwrap_or_default())
                    }
                }
                Ok(json!({"open":open}))
            },
            move |t, result, cx| {
                let Some(menu) = picker.upgrade() else { return };
                let mut state = state.borrow_mut();
                state.loading = false;
                for task in task_form::waitable(&t.board.tasks, &result.unwrap_or_default()) {
                    state.include(task, &t.board)
                }
                state.draw(&menu, p, cx)
            },
        );
    }
    fn change_blocker(&mut self, key: Key, id: String, add: bool, cx: &mut Cx) {
        let Some(thread) = self.threads.get_mut(&key) else {
            return;
        };
        if thread.saving_blockers || key.id == id {
            return;
        }
        thread.saving_blockers = true;
        let target = key.clone();
        boards::run(
            self.profile.clone(),
            cx,
            move |api| async move {
                r::patch_workspaces_id_tasks_task_id_blockers(
                    &target.space,
                    &target.id,
                    &r::PatchWorkspacesIdTasksTaskIdBlockersBody {
                        add_task_ids: add.then(|| vec![id.clone()]),
                        remove_task_ids: (!add).then(|| vec![id]),
                        ..Default::default()
                    },
                )
                .send(&api)
                .await
            },
            move |t, result, _| {
                let Some(thread) = t.threads.get_mut(&key) else {
                    return;
                };
                thread.saving_blockers = false;
                match result {
                    Ok(reply) => {
                        if let Some(first) = thread.messages.first_mut() {
                            first.metadata["blockedBy"] = json!(reply.blocked_by);
                            first.metadata["blocks"] = json!(reply.blocks);
                            first.metadata["waitingOn"] =
                                json!(reply.task.and_then(|v| v.waiting_on));
                        }
                        if Key::from_path(&t.path).as_ref() == Some(&key) {
                            t.dispatch(Command::Open(Some(key)));
                        }
                    }
                    Err(err) => t.toast = Some(failure(err)),
                }
            },
        )
    }

    pub(in crate::shell) fn task_blockers(&self, key: &Key, p: Palette, cx: &Cx) -> Option<Div> {
        if !self.team().is_empty() {
            return None;
        }
        let thread = self.threads.get(key)?;
        let meta = &thread.messages.first()?.metadata;
        let status = &self.board.task(key)?.status;
        let edit = !self.connection.offline
            && editable(status, meta)
            && self.board.space(&key.space).is_some();
        let deps = list(meta, "blockedBy");
        if !edit && deps.is_empty() && list(meta, "blocks").is_empty() {
            return None;
        }
        let mut panel = column().mx(px(16.)).gap(px(6.)).mb(px(4.));
        for field in ["blockedBy", "blocks"] {
            let waiting = field == "blockedBy";
            let mut line = row().flex_wrap().gap(px(6.));
            let tasks = list(meta, field);
            if !tasks.is_empty() {
                let label = if waiting {
                    dependency_label(status, meta)
                } else {
                    "Needed by".into()
                };
                line = line.child(text(label, 10., 15., p.quiet).font_weight(FontWeight::SEMIBOLD));
            }
            for task in tasks {
                let id = string(task, "id").to_owned();
                let title = string(task, "title");
                let space = string(task, "workspaceId");
                let mut chip = row()
                    .gap(px(6.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .rounded(px(4.))
                    .px(px(6.))
                    .py(px(2.))
                    .child(
                        link(title, format!("/workspaces/{space}/tasks/{id}"), p, cx)
                            .max_w(px(256.))
                            .truncate(),
                    );
                if edit && waiting && !thread.saving_blockers {
                    let key = key.clone();
                    chip = chip.child(
                        answer(
                            format!("unwait-{id}"),
                            format!("Stop waiting on {title}"),
                            p,
                            cx,
                            move |t, _, cx| t.change_blocker(key.clone(), id.clone(), false, cx),
                        )
                        .child("×"),
                    );
                }
                line = line.child(chip);
            }
            if edit && waiting && deps.len() < 20 && !thread.saving_blockers {
                let key = key.clone();
                let label = if deps.is_empty() {
                    "Wait for a task"
                } else {
                    "Add"
                };
                let exclude: Vec<_> = deps.iter().map(|v| string(v, "id").to_owned()).collect();
                line = line.child(
                    button("wait-task", label, p, cx, move |t, w, cx| {
                        t.pick_blocker(Some(key.clone()), exclude.clone(), p, w, cx);
                    })
                    .child(text(label, 11., 16.5, p.quiet)),
                );
            }
            if !tasks.is_empty() || waiting && edit {
                panel = panel.child(line);
            }
        }
        Some(panel)
    }
}

#[test]
fn waiting_and_completed_links_are_different() {
    let mut meta = json!({"blockedBy":[{"status":"ongoing"}],"waitingOn":1});
    assert_eq!(dependency_label("notstarted", &meta), "Waiting on 1");
    assert_eq!(dependency_label("ongoing", &meta), "Needs");
    assert_eq!(dependency_label("completed", &meta), "Waited on");
    assert!(!editable("blocked", &meta));
    meta["cronSchedule"] = json!("0 8 * * *");
    assert!(!editable("paused", &meta));
    meta["cronSchedule"] = json!("0 8 2 1 *");
    assert!(editable("cron", &meta));
}

#[test]
fn blocker_match_and_duplicate() {
    let task = Task {
        title: "Review the clock".into(),
        key: Key {
            id: "abc12".into(),
            space: "s".into(),
        },
        ..Default::default()
    };
    assert!(matches(&task, "clock") && matches(&task, "abc") && !matches(&task, "ab"));
    let mut picker = Picker::default();
    for _ in 0..2 {
        picker.include(task.clone(), &Board::default());
    }
    assert_eq!(picker.rows.len(), 1);
}

#[gpui::test]
fn cached_tasks_can_be_picked_in_succession(cx: &mut gpui::TestAppContext) {
    let (app, cx) =
        cx.add_window_view(|_, _| Desktop::new("/workspaces/w0/tasks/new".into(), true, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            d.pick_blocker(None, vec![], ui::theme::palette(false), w, cx);
            cx.notify();
        });
        w.draw(cx).clear(cx);
    });
    for n in 1..=2 {
        cx.simulate_keystrokes("enter");
        cx.update(|_, cx| {
            let d = app.read(cx);
            assert!(d.commands.is_some());
            assert_eq!(
                d.work
                    .get("blockers")
                    .split_whitespace()
                    .collect::<std::collections::HashSet<_>>()
                    .len(),
                n
            );
        });
    }
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert!(app.read(cx).commands.is_none()));
}
