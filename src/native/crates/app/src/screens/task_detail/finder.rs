// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use client::routes as r;
use std::{cell::RefCell, rc::Rc};
use ui::overlay::Overlay;

#[derive(Default)]
struct Finder {
    loaded: bool,
    local: bool,
    tasks: Vec<r::Task>,
    query: String,
    enter: bool,
    looked_up: HashMap<String, Option<Option<r::Task>>>,
    paths: Rc<RefCell<Vec<String>>>,
}

fn full_id(q: &str) -> bool {
    q.len() == 11 && q.bytes().all(|b| b.is_ascii_alphanumeric())
}
fn rank(task: &r::Task, q: &str, local: bool) -> Option<u8> {
    let id = task.id.as_deref()?.to_lowercase();
    if id == q {
        return Some(0);
    }
    if q.len() >= 3 && id.starts_with(q) {
        return Some(1);
    }
    let title = task.title.as_deref().unwrap_or_default().to_lowercase();
    if title.contains(q) {
        return Some(2);
    }
    if local {
        let body = task.body.as_deref().unwrap_or_default().to_lowercase();
        if q.split_whitespace()
            .all(|word| title.contains(word) || body.contains(word))
        {
            return Some(3);
        }
    }
    None
}
impl Finder {
    fn empty(&self) -> String {
        let count = self.tasks.len();
        if !self.loaded {
            return "Loading recent tasks…".into();
        }
        if full_id(&self.query) {
            return if matches!(self.looked_up.get(&self.query), Some(Some(None))) {
                "No task with that ID in any of your workspaces."
            } else {
                "Looking that ID up across your workspaces…"
            }
            .into();
        }
        match(self.local,self.query.is_empty()){
            (true,true)=>"Search the titles and descriptions of every task saved on this device, offline. To reach a task that is not here, paste its ID.".into(),
            (false,true)=>format!("Search the titles of your {count} most recent tasks. To reach a task that is not here, paste its ID."),
            (true,false)=>"No match in the tasks saved on this device. A task you have never opened here was never saved — paste its ID to search every workspace.".into(),
            (false,false)=>format!("No match in your {count} most recent tasks. Title search only covers those — paste a full task ID to search every workspace."),
        }
    }

    fn refresh(
        &mut self,
        t: &mut Desktop,
        menu: &Entity<Overlay>,
        cx: &mut Context<Desktop>,
    ) -> Option<String> {
        let q = self.query.to_lowercase();
        let mut matches: Vec<_> = self
            .tasks
            .iter()
            .filter_map(|task| Some((rank(task, &q, self.local)?, task)))
            .collect();
        matches.sort_by_key(|(rank, _)| *rank);
        if matches.is_empty()
            && let Some(Some(Some(task))) = self.looked_up.get(&self.query)
        {
            matches.push((0, task));
        }
        let mut labels = vec![];
        let mut paths = self.paths.borrow_mut();
        paths.clear();
        for (_, task) in matches.into_iter().take(8) {
            let (Some(space), Some(id)) = (&task.workspace_id, &task.id) else {
                continue;
            };
            let name = t.board.space(space).map_or(space.as_str(), |w| &w.name);
            labels.push(format!(
                "{}  ·  {name}  ·  {id}",
                task.title.as_deref().unwrap_or("Untitled task")
            ));
            paths.push(format!("/workspaces/{space}/tasks/{id}"));
        }
        if self.enter
            && let Some(path) = paths.first()
        {
            t.commands = None;
            t.visit(path.clone());
            return None;
        }
        menu.update(cx, |m, cx| m.results(labels, self.empty(), cx));
        if paths.is_empty()
            && self.loaded
            && full_id(&self.query)
            && !self.looked_up.contains_key(&self.query)
        {
            self.looked_up.insert(self.query.clone(), None);
            return Some(self.query.clone());
        }
        None
    }
}

fn update(
    t: &mut Desktop,
    menu: &Entity<Overlay>,
    state: Rc<RefCell<Finder>>,
    cx: &mut Context<Desktop>,
) {
    let Some(id) = state.borrow_mut().refresh(t, menu, cx) else {
        return;
    };
    let menu = menu.downgrade();
    let spaces: Vec<_> = t.board.spaces.iter().map(|s| s.id.clone()).collect();
    let query = id.clone();
    boards::run(
        t.profile.clone(),
        cx,
        move |api| async move {
            let mut jobs = tokio::task::JoinSet::new();
            for space in spaces {
                let api = api.clone();
                let id = id.clone();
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
            while let Some(reply) = jobs.join_next().await {
                if let Ok(Some(task)) = reply {
                    return Ok(Some(task));
                }
            }
            Ok(None)
        },
        move |t, result, cx| {
            let Some(menu) = menu.upgrade() else { return };
            let mut state = state.borrow_mut();
            state
                .looked_up
                .insert(query.clone(), Some(result.ok().flatten()));
            if state.query == query {
                state.refresh(t, &menu, cx);
            }
        },
    );
}

impl Desktop {
    pub(super) fn find_tasks(
        &self,
        overlay: &Entity<Overlay>,
        paths: Rc<RefCell<Vec<String>>>,
        cx: &mut Context<Self>,
    ) {
        let Some(field) = overlay.read(cx).search_field().cloned() else {
            return;
        };
        let state = Rc::new(RefCell::new(Finder {
            paths,
            ..Default::default()
        }));
        overlay.update(cx, |m, cx| m.results(vec![], state.borrow().empty(), cx));
        let picker = overlay.downgrade();
        let typing = state.clone();
        cx.subscribe(
            &field,
            move |t, field, event: &ui::editor::EditorEvent, cx| {
                let Some(menu) = picker.upgrade() else { return };
                match event {
                    ui::editor::EditorEvent::Changed => {
                        let mut state = typing.borrow_mut();
                        state.query = field.read(cx).value().trim().to_string();
                        state.enter = false;
                    }
                    ui::editor::EditorEvent::Submit(_)
                        if typing.borrow().paths.borrow().is_empty() =>
                    {
                        typing.borrow_mut().enter = true;
                        return;
                    }
                    _ => return,
                }
                update(t, &menu, typing.clone(), cx);
            },
        )
        .detach();
        let (tx, rx) = async_channel::bounded(1);
        self.dispatch(Command::FindCached(tx));
        let picker = overlay.downgrade();
        cx.spawn(async move |this, cx| {
            let cached = rx.recv().await.ok().flatten();
            let _ = this.update(cx, |t, cx| {
                let Some(menu) = picker.upgrade() else { return };
                if let Some(rows) = cached {
                    field.update(cx, |e, cx| {
                        e.placeholder = Some("Task ID, or any word in a title or description");
                        cx.notify()
                    });
                    {
                        let mut s = state.borrow_mut();
                        s.loaded = true;
                        s.local = true;
                        s.tasks = rows
                            .into_iter()
                            .filter(|task| {
                                task.workspace_id.as_deref().is_some_and(|id| {
                                    t.board.spaces.is_empty() || t.board.space(id).is_some()
                                })
                            })
                            .collect();
                    }
                    update(t, &menu, state, cx);
                } else {
                    boards::run(
                        t.profile.clone(),
                        cx,
                        |api| async move {
                            Ok(r::get_tasks()
                                .query("limit", 50)
                                .send(&api)
                                .await?
                                .tasks
                                .unwrap_or_default())
                        },
                        move |t, result, cx| {
                            let Some(menu) = picker.upgrade() else { return };
                            state.borrow_mut().tasks = result.unwrap_or_default();
                            state.borrow_mut().loaded = true;
                            update(t, &menu, state, cx);
                        },
                    );
                }
            });
        })
        .detach();
    }
}

#[test]
fn search_limits_and_id_gate() {
    let task = r::Task {
        id: Some("0oXoxiHerTZ".into()),
        title: Some("Night sky".into()),
        body: Some("Look for stars".into()),
        ..Default::default()
    };
    assert!(full_id("0oXoxiHerTZ"));
    assert!(!full_id("0oXoxiHerT-"));
    assert!(!full_id("short"));
    assert_eq!(rank(&task, "0oxoxihertz", false), Some(0));
    assert_eq!(rank(&task, "0ox", false), Some(1));
    assert_eq!(rank(&task, "0o", false), None);
    assert_eq!(rank(&task, "sky", false), Some(2));
    assert_eq!(rank(&task, "night stars", true), Some(3));
    assert_eq!(rank(&task, "stars", false), None);
    let mut state = Finder::default();
    assert!(state.empty().contains("Loading"));
    state.loaded = true;
    state.query = "0oXoxiHerTZ".into();
    assert!(state.empty().contains("Looking"));
    state.looked_up.insert(state.query.clone(), Some(None));
    assert!(state.empty().contains("No task"));
}
