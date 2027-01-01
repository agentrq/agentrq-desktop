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

#[derive(Default)]
struct Picker {
    rows: Vec<Task>,
    selected: Vec<String>,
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
    fn found(&self, query: &str) -> Vec<&Task> {
        let query = query.trim().to_lowercase();
        let open = self
            .rows
            .iter()
            .filter(|t| !self.selected.contains(&t.key.id) && matches(t, &query));
        open.collect()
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

/// The open tasks of every workspace, searched by title or ID, listed where
/// one is to be picked for another to wait on.
pub(in crate::shell) struct BlockerList {
    field: Entity<Editor>,
    picker: Picker,
    active: usize,
    scroll: ScrollHandle,
    p: Palette,
}
pub(in crate::shell) enum Picking {
    Picked(Box<Task>),
    Dismissed,
}
impl gpui::EventEmitter<Picking> for BlockerList {}
impl BlockerList {
    fn new(p: Palette, loading: bool, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            let mut e = Editor::new(ui::editor::Mode::Field, "Search tasks", p, cx);
            e.placeholder = Some("Search tasks by title or ID");
            e.inline = Some(ui::editor::Inline {
                size: 12.,
                line: 16.,
                height: 16.,
                weight: FontWeight::NORMAL,
            });
            e.unframed();
            e
        });
        cx.subscribe(&field, |this, _, event, cx| {
            if matches!(event, EditorEvent::Changed) {
                this.active = 0;
                this.scroll.scroll_to_item(0);
                cx.notify()
            }
        })
        .detach();
        w.focus(&field.focus_handle(cx), cx);
        Self {
            field,
            picker: Picker {
                loading,
                ..Default::default()
            },
            active: 0,
            scroll: Default::default(),
            p,
        }
    }
    /// The ids not to offer: the task itself and those it waits on already.
    pub(in crate::shell) fn exclude(&mut self, ids: Vec<String>) {
        self.picker.selected = ids;
    }
    fn searching(&self) -> bool {
        self.picker.loading || !self.picker.looking.is_empty()
    }
    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        let query = self.field.read(cx).value().to_owned();
        let Some(task) = self.picker.found(&query).get(index).map(|t| (*t).clone()) else {
            return;
        };
        self.picker.selected.push(task.key.id.clone());
        self.picker.looking.clear();
        self.active = 0;
        self.field.update(cx, |e, cx| e.set_value("", cx));
        cx.emit(Picking::Picked(Box::new(task)));
        cx.notify()
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let query = self.field.read(cx).value().to_owned();
        let count = self.picker.found(&query).len();
        match e.keystroke.key.as_str() {
            "up" | "down" if count > 0 => {
                let step = if e.keystroke.key == "up" {
                    count - 1
                } else {
                    1
                };
                self.active = (self.active.min(count - 1) + step) % count;
                self.scroll.scroll_to_item(self.active);
                cx.notify()
            }
            "enter" if !self.searching() => self.pick(self.active, cx),
            "escape" => cx.emit(Picking::Dismissed),
            _ => return,
        }
        w.prevent_default();
        cx.stop_propagation()
    }
}
impl Render for BlockerList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        let dark = p.stage == ui::theme::DARK.stage;
        let query = self.field.read(cx).value().to_owned();
        let found = self.picker.found(&query);
        let active = self.active.min(found.len().saturating_sub(1));
        let mut list = column()
            .id("blocker-options")
            .role(Role::ListBox)
            .aria_label("Tasks")
            .mt(px(4.))
            .max_h(px(224.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        for (i, task) in found.iter().enumerate() {
            let dot = if task.status == "cron" {
                0x22d3ee
            } else {
                task.tone().color(p)
            };
            list = list.child(
                row()
                    .id(("blocker-option", i))
                    .debug_selector(move || format!("blocker-option-{i}"))
                    .role(Role::ListBoxOption)
                    .aria_label(format!("{}, {}", task.title, task.owner))
                    .aria_selected(i == active)
                    .flex_none()
                    .gap(px(8.))
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .when(i == active, |d| d.bg(rgb(p.hover)))
                    .on_mouse_move(cx.listener(move |t, _, _, cx| {
                        if t.active != i {
                            t.active = i;
                            cx.notify()
                        }
                    }))
                    .on_click(cx.listener(move |t, _, _, cx| {
                        t.pick(i, cx);
                        cx.stop_propagation()
                    }))
                    .child(div().flex_none().size(px(6.)).rounded_full().bg(rgb(dot)))
                    .child(
                        text(task.title.clone(), 12., 16., p.ink)
                            .font_weight(FontWeight::MEDIUM)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(
                        text(task.owner.clone(), 10., 15., p.muted)
                            .max_w(gpui::relative(0.4))
                            .truncate(),
                    ),
            );
        }
        if found.is_empty() {
            let none = if self.searching() {
                "Searching…"
            } else {
                "No open task found"
            };
            list = list.child(
                text(none, 12., 16., p.muted)
                    .id("blocker-status")
                    .role(Role::Status)
                    .aria_label(none)
                    .a11y_synthetic_children(ui::rows::announce)
                    .px(px(8.))
                    .py(px(6.)),
            );
        }
        column()
            .capture_key_down(cx.listener(Self::key))
            .child(
                div()
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(if dark { p.rail } else { p.line }))
                    .bg(rgb(if dark { p.line } else { p.hover }))
                    .child(self.field.clone()),
            )
            .child(list)
    }
}

impl Desktop {
    /// Opens the list under a task's chips, or in the new task form when
    /// there is no task yet.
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
        let demo = self.demo;
        let opener = w.focused(cx);
        let list = cx.new(|cx| BlockerList::new(p, !demo, w, cx));
        // Search the open board immediately, including when the network is unavailable.
        let open = task_form::waitable(&self.board.tasks, &Value::Null);
        list.update(cx, |list, _| {
            list.exclude(exclude);
            for task in open {
                list.picker.include(task, &self.board);
            }
        });
        let owner = key.clone();
        cx.subscribe_in(&list, w, move |t, _, event, w, cx| {
            if matches!(event, Picking::Dismissed)
                && let Some(handle) = &opener
            {
                w.focus(handle, cx);
            }
            match (event, &owner) {
                (Picking::Picked(task), Some(k)) => {
                    t.change_blocker(k.clone(), task.key.id.clone(), true, cx)
                }
                (Picking::Picked(task), None) => {
                    let id = &task.key.id;
                    t.work
                        .set(&format!("blocker-title-{id}"), task.title.clone());
                    t.work.set(
                        "blockers",
                        format!("{} {id}", t.work.get("blockers")).trim().to_owned(),
                    );
                }
                (Picking::Dismissed, Some(_)) => t.blockers = None,
                (Picking::Dismissed, None) => {
                    t.blockers = None;
                    t.work.set("option", "");
                }
            }
            cx.notify()
        })
        .detach();
        let weak = list.downgrade();
        let field = list.read(cx).field.clone();
        cx.subscribe(&field, move |t, field, event, cx| {
            if !matches!(event, EditorEvent::Changed) {
                return;
            }
            let Some(list) = weak.upgrade() else { return };
            let id = field.read(cx).value().trim().to_owned();
            let missing = !t.demo
                && id.len() == 11
                && id.bytes().all(|c| c.is_ascii_alphanumeric())
                && !list
                    .read(cx)
                    .picker
                    .rows
                    .iter()
                    .any(|v| matches(v, &id.to_lowercase()));
            list.update(cx, |list, cx| {
                list.picker.looking = if missing { id.clone() } else { String::new() };
                cx.notify()
            });
            if !missing {
                return;
            }
            let spaces: Vec<_> = t.board.spaces.iter().map(|s| s.id.clone()).collect();
            let picker = weak.clone();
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
                    let Some(list) = picker.upgrade() else { return };
                    list.update(cx, |list, cx| {
                        if list.picker.looking != id {
                            return;
                        }
                        list.picker.looking.clear();
                        for task in task_form::waitable(&[], &result.unwrap_or_default()) {
                            list.picker.include(task, &t.board)
                        }
                        cx.notify()
                    });
                },
            );
        })
        .detach();
        let picker = list.downgrade();
        self.blockers = Some((key, list));
        cx.notify();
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
                let Some(list) = picker.upgrade() else { return };
                list.update(cx, |list, cx| {
                    list.picker.loading = false;
                    for task in task_form::waitable(&t.board.tasks, &result.unwrap_or_default()) {
                        list.picker.include(task, &t.board)
                    }
                    cx.notify()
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
                let state = string(task, "status");
                let dot = match state {
                    "completed" | "ongoing" => 0x00c950,
                    "rejected" | "blocked" => 0xfb2c36,
                    "cron" => 0x53eafd,
                    "paused" if self.dark => 0xff8904,
                    "paused" => 0xffb86a,
                    _ => p.muted,
                };
                let path = format!("/workspaces/{space}/tasks/{id}");
                let mut chip = row()
                    .min_w_0()
                    .max_w(px(256.))
                    .gap(px(6.))
                    .border_1()
                    .border_color(rgb(if self.dark { p.rail } else { p.line }))
                    .rounded(px(4.))
                    .px(px(6.))
                    .py(px(2.))
                    .child(
                        button(path.clone(), title.to_owned(), p, cx, move |t, _, _| {
                            t.visit(path.clone())
                        })
                        .gap(px(6.))
                        .min_w_0()
                        .child(div().size(px(6.)).flex_none().rounded_full().bg(rgb(dot)))
                        .child(
                            text(
                                title.to_owned(),
                                11.,
                                16.5,
                                if self.dark { 0xd4d4d8 } else { 0x364153 },
                            )
                            .min_w_0()
                            .truncate()
                            .when(waiting && state == "completed", |d| {
                                d.line_through().text_color(rgb(p.muted))
                            }),
                        ),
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
                let open = self
                    .blockers
                    .as_ref()
                    .filter(|(owner, _)| owner.as_ref() == Some(&key))
                    .map(|(_, list)| list.clone());
                let expanded = open.is_some();
                let menu = open.map(|list| {
                    let popup = column()
                        .id("blocker-menu")
                        .occlude()
                        .w(px(288.))
                        .p(px(6.))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(rgb(p.line))
                        .bg(rgb(p.stage))
                        .shadow(ui::theme::shadow_2xl())
                        .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                            t.blockers = None;
                            cx.notify()
                        }))
                        .child(list);
                    ui::Layer::offset(gpui::Anchor::TopLeft, gpui::point(px(0.), px(22.)), popup)
                });
                let toggle = button("wait-task", label, p, cx, move |t, w, cx| {
                    if t.blockers.take().is_none() {
                        t.pick_blocker(Some(key.clone()), exclude.clone(), p, w, cx);
                    }
                    cx.notify()
                })
                .opener(expanded, cx.listener(|t, _, _, cx| { t.blockers = None; cx.notify() }))
                .gap(px(4.)).px(px(6.)).py(px(2.)).when(deps.is_empty(), |d|d.ml(px(-6.)))
                .child(icon(if deps.is_empty() {r#"<path stroke-width="2" d="M5 5l14 14M22 12a10 10 0 11-20 0 10 10 0 0120 0z"/>"#}else{ui::icons::ADD},12.,p.quiet))
                .child(text(label, 11., 16.5, p.quiet).font_weight(FontWeight::MEDIUM));
                line = line.child(div().relative().children(menu).child(toggle));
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
    assert_eq!(picker.found(" CLOCK ").len(), 1);
    picker.selected.push(task.key.id);
    assert!(picker.found("").is_empty());
}

#[gpui::test]
fn cached_tasks_can_be_picked_in_succession(cx: &mut gpui::TestAppContext) {
    let (app, cx) =
        cx.add_window_view(|_, _| Desktop::new("/workspaces/w0/tasks/new".into(), true, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            d.work.set("option", "Wait for");
            d.pick_blocker(None, vec![], ui::theme::palette(false), w, cx);
            cx.notify();
        });
        w.draw(cx).clear(cx);
    });
    for n in 1..=2 {
        cx.simulate_keystrokes("enter");
        cx.update(|_, cx| {
            let d = app.read(cx);
            assert!(d.blockers.is_some());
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
    cx.update(|_, cx| {
        let d = app.read(cx);
        assert!(d.blockers.is_none());
        assert_eq!(d.work.get("option"), "");
    });
}

#[gpui::test]
fn blocker_loading_and_empty_states_are_distinct(cx: &mut gpui::TestAppContext) {
    let (list, win) = cx.add_window_view(|w, cx| BlockerList::new(ui::theme::LIGHT, true, w, cx));
    win.simulate_accessibility_activation();
    for (loading, status) in [(true, "Searching…"), (false, "No open task found")] {
        win.update(|w, cx| {
            list.update(cx, |l, cx| {
                l.picker.loading = loading;
                cx.notify()
            });
            w.draw(cx).clear(cx);
            assert!(w.debug_a11y_tree_json().unwrap().contains(status));
        });
        win.simulate_keystrokes("enter");
        win.update(|_, cx| assert!(list.read(cx).picker.selected.is_empty()));
    }
}
