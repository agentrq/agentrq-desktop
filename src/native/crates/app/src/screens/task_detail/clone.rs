// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Cloning a task into a workspace.
use super::*;

#[derive(Default)]
pub(crate) struct CloneTask {
    destination: String,
    agent: bool,
    busy: bool,
    error: String,
    source: Key,
    team: String,
}
pub(super) fn preferred_space<'a>(
    spaces: &'a [Space],
    name: &str,
    shared: &str,
) -> Option<&'a Space> {
    [name, shared]
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .find_map(|s| {
            spaces
                .iter()
                .find(|w| w.name.trim().to_lowercase() == s.trim().to_lowercase())
        })
        .or_else(|| spaces.first())
}
#[test]
fn clone_prefers_the_source_then_the_shared_name() {
    let spaces = vec![
        Space {
            name: "Observatory".into(),
            ..Default::default()
        },
        Space {
            name: "Field".into(),
            ..Default::default()
        },
    ];
    assert_eq!(
        preferred_space(&spaces, " field ", "Observatory")
            .unwrap()
            .name,
        "Field"
    );
    assert_eq!(
        preferred_space(&spaces, "Missing", "FIELD").unwrap().name,
        "Field"
    );
    assert_eq!(
        preferred_space(&spaces, "", "").unwrap().name,
        "Observatory"
    );
    assert!(preferred_space(&[], "", "").is_none());
}
impl Desktop {
    pub(crate) fn open_clone(&mut self, key: Key) {
        let source = self
            .team_shares()
            .iter()
            .find(|w| w.id.as_ref() == Some(&key.space));
        let name = source.and_then(|s| s.name.as_deref()).unwrap_or_default();
        let shared = source.map(sidebar::shared_name).unwrap_or_default();
        if self.cloning.busy {
            self.toast = Some("Cloning…".into());
            return;
        }
        let destination = preferred_space(&self.board.spaces, name, shared)
            .map(|w| w.id.clone())
            .unwrap_or_default();
        self.cloning = CloneTask {
            destination,
            source: key,
            team: self.team().trim_start_matches("/teams/").into(),
            ..Default::default()
        };
        self.popup = Some(Popup::CloneTask);
    }
    pub(crate) fn clone_form(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut body = column()
            .gap(px(8.))
            .child(text("Clone to my workspace", 16., 22., p.ink).font_weight(FontWeight::BOLD));
        if self.board.spaces.is_empty() {
            body = body
                .child(text(
                    "You have no workspace to clone into.",
                    12.,
                    16.,
                    p.quiet,
                ))
                .child(
                    button("create-workspace", "Create one", p, cx, |t, _, _| {
                        t.visit("/workspaces/new".into())
                    })
                    .child("Create one"),
                );
        } else {
            body = body.child(text("Workspace", 12., 16., p.quiet));
            let mut options = column()
                .id("clone-destination")
                .max_h(px(224.))
                .overflow_y_scroll();
            for w in &self.board.spaces {
                let id = w.id.clone();
                let selected = id == self.cloning.destination;
                options = options.child(
                    button(
                        format!("clone-{id}"),
                        w.name.clone(),
                        p,
                        cx,
                        move |t, _, _| {
                            if !t.cloning.busy {
                                t.cloning.destination = id.clone()
                            }
                        },
                    )
                    .h(px(32.))
                    .px(px(8.))
                    .aria_selected(selected)
                    .when(selected, |d| d.bg(rgb(p.line)))
                    .child(text(w.name.clone(), 12., 16., p.ink).truncate()),
                );
            }
            body = body
                .child(options)
                .child(text("Assign to", 12., 16., p.quiet));
            let mut choices = row().gap(px(6.));
            for (agent, label) in [(false, "Human"), (true, "Agent")] {
                let selected = self.cloning.agent == agent;
                choices = choices.child(
                    button(label, label, p, cx, move |t, _, _| {
                        if !t.cloning.busy {
                            t.cloning.agent = agent
                        }
                    })
                    .h(px(32.))
                    .flex_1()
                    .justify_center()
                    .aria_selected(selected)
                    .when(selected, |d| d.bg(rgb(p.line)))
                    .child(label),
                );
            }
            body = body.child(choices);
        }
        if !self.cloning.error.is_empty() {
            body = body.child(text(self.cloning.error.clone(), 12., 16., 0xef4444))
        }
        body.child(
            row()
                .justify_end()
                .gap(px(8.))
                .child(
                    button("cancel-clone", "Cancel", p, cx, |t, _, _| t.dismiss())
                        .p(px(8.))
                        .child("Cancel"),
                )
                .when(!self.cloning.destination.is_empty(), |d| {
                    d.child(
                        button("submit-clone", "Clone", p, cx, |t, _, cx| {
                            t.clone_to_workspace(cx)
                        })
                        .p(px(8.))
                        .bg(rgb(p.accent))
                        .text_color(rgb(p.stage))
                        .child(if self.cloning.busy {
                            "Cloning…"
                        } else {
                            "Clone"
                        }),
                    )
                }),
        )
    }
    pub(super) fn clone_to_workspace(&mut self, cx: &mut Context<Self>) {
        if self.cloning.busy
            || self.cloning.destination.is_empty()
            || self.team() != format!("/teams/{}", self.cloning.team)
        {
            return;
        }
        if self.demo {
            self.cloning.error = "Demo mode · Changes are not sent to a server.".into();
            return;
        }
        let destination = self.cloning.destination.clone();
        let req = client::routes::post_teams_team_id_tasks_task_id_clone(
            &self.cloning.team,
            &self.cloning.source.id,
            &client::routes::PostTeamsTeamIdTasksTaskIdCloneBody {
                workspace_id: Some(destination.clone()),
                assignee: Some(if self.cloning.agent { "agent" } else { "human" }.into()),
                ..Default::default()
            },
        );
        let key = self.cloning.source.clone();
        self.cloning.busy = true;
        boards::run(
            self.profile.clone(),
            cx,
            move |api| async move { req.send(&api).await },
            move |t, result, _| {
                if t.cloning.source != key || !t.cloning.busy {
                    return;
                }
                t.cloning.busy = false;
                let active = t.popup == Some(Popup::CloneTask);
                match result {
                    Ok(reply) => {
                        if active {
                            t.dismiss();
                            if let Some(copy) = reply.task
                                && let Some(id) = copy.id
                            {
                                let workspace = copy.workspace_id.unwrap_or(destination);
                                t.visit(format!("/workspaces/{workspace}/tasks/{id}"))
                            }
                        }
                        t.toast = Some("Task cloned".into())
                    }
                    Err(e) if active => t.cloning.error = e.to_string(),
                    Err(e) => t.toast = Some(e.to_string()),
                }
            },
        )
    }
}

pub(super) fn held_machine(
    machines: &[client::routes::MachineView],
    sessions: &[client::routes::SessionView],
) -> Option<(String, String)> {
    let ready =
        |m: &&client::routes::MachineView| m.enabled == Some(true) && m.online == Some(true);
    let mut held = machines
        .iter()
        .filter(ready)
        .filter(|m| m.needs_confirmation == Some(true) && m.id.is_some());
    let current = held.clone().find(|m| {
        sessions.iter().any(|s| {
            s.machine_id == m.id && matches!(s.status.as_deref(), Some("starting" | "running"))
        })
    });
    let m = current.or_else(|| {
        if machines
            .iter()
            .filter(ready)
            .any(|m| m.needs_confirmation != Some(true))
        {
            None
        } else {
            held.next()
        }
    })?;
    Some((
        m.id.clone()?,
        m.name
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| m.hostname.clone())
            .unwrap_or_default(),
    ))
}
#[test]
fn prefer_held_session_to_other_available_machines() {
    use client::routes::{MachineView, SessionView};
    let a = MachineView {
        id: Some("a".into()),
        hostname: Some("desk".into()),
        online: Some(true),
        enabled: Some(true),
        needs_confirmation: Some(true),
        ..Default::default()
    };
    let machines = [
        a.clone(),
        MachineView {
            id: Some("b".into()),
            needs_confirmation: Some(false),
            ..a
        },
    ];
    let s = SessionView {
        status: Some("running".into()),
        machine_id: Some("a".into()),
        ..Default::default()
    };
    assert!(held_machine(&machines, &[]).is_none());
    assert_eq!(held_machine(&machines[..1], &[]).unwrap().1, "desk");
    assert_eq!(held_machine(&machines, &[s]).unwrap().0, "a");
}
