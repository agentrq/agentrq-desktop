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

impl Desktop {
    fn pick_blocker(
        &mut self,
        key: Key,
        exclude: Vec<String>,
        p: Palette,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        use ui::overlay::{Kind, Options, Outcome, Overlay};
        let menu = cx.new(|cx| {
            Overlay::open(
                Options {
                    title: "Wait for a task".into(),
                    kind: Kind::Palette,
                    actions: vec![],
                    content: None,
                    description: "Loading tasks…".into(),
                },
                p,
                w,
                cx,
            )
        });
        let picker = menu.downgrade();
        let ids = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let selection = ids.clone();
        let source = key.clone();
        cx.subscribe_in(&menu, w, move |t, _, action, _, cx| {
            t.commands = None;
            if let Outcome::Chosen(index) = action
                && let Some(id) = selection.borrow().get(*index)
            {
                t.change_blocker(source.clone(), id.clone(), true, cx)
            }
            cx.notify();
        })
        .detach();
        self.commands = Some(menu);
        boards::run(
            self.profile.clone(),
            cx,
            move |api| async move {
                let mut open = vec![];
                for status in ["ongoing,blocked", "notstarted,paused", "cron"] {
                    let tasks = r::get_tasks()
                        .query("status", status)
                        .query("limit", 50)
                        .send(&api)
                        .await?;
                    open.extend(tasks.tasks.unwrap_or_default());
                }
                Ok(json!({"open":open}))
            },
            move |t, result, cx| {
                let Some(menu) = picker.upgrade() else { return };
                let data = result.unwrap_or_else(|err| {
                    t.toast = Some(failure(err));
                    Value::Null
                });
                let mut labels = vec![];
                for task in task_form::waitable(&t.board.tasks, &data) {
                    if task.key.id == key.id || exclude.contains(&task.key.id) {
                        continue;
                    }
                    labels.push(format!("{} · {}", task.title, task.key.id));
                    ids.borrow_mut().push(task.key.id);
                }
                menu.update(cx, |m, cx| {
                    m.results(vec![], "No open tasks".into(), cx);
                    m.append(labels, cx)
                });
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
                        t.pick_blocker(key.clone(), exclude.clone(), p, w, cx);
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
