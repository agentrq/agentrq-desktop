// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Server commands return their effects to the session that started them.
//! Reads can always start. Writes conflict within one task, or across a
//! workspace for operations such as configuring its agent or merging it.
use super::*;
use tokio::task::{Id, JoinSet};

struct Scope {
    space: String,
    task: Option<String>,
}

impl Scope {
    fn conflicts(&self, other: &Self) -> bool {
        self.space == other.space
            && (self.task.is_none() || other.task.is_none() || self.task == other.task)
    }
}

#[derive(Default)]
pub(super) struct Dispatch {
    jobs: JoinSet<Result<Effects>>,
    active: HashMap<Id, Scope>,
    pending: Vec<(Scope, Command)>,
}

#[derive(Default)]
pub(super) struct Effects {
    pub reload: bool,
    pub refresh: Option<Key>,
    pub updates: Vec<Update>,
}

impl Dispatch {
    pub fn writing(&self) -> bool {
        !self.active.is_empty()
    }

    pub fn push(&mut self, api: &Api, cmd: Command) {
        let (space, task) = match &cmd {
            Command::Workspace(
                _,
                _,
                WorkspaceRequest::Open(_) | WorkspaceRequest::Count | WorkspaceRequest::Archived,
            )
            | Command::Terminal(..)
            | Command::Machines => {
                self.jobs.spawn(execute(api.clone(), cmd));
                return;
            }
            Command::Workspace(_, space, _) => (space, None),
            Command::Configure(k, _) | Command::Handoff(k, _, _, true) => (&k.space, None),
            Command::Change(k, _)
            | Command::Queued(k, ..)
            | Command::Status(k, _)
            | Command::Yolo(k, _)
            | Command::Handoff(k, ..)
            | Command::AlwaysAllow(k, ..)
            | Command::Permission(k, ..)
            | Command::Card(k, ..) => (&k.space, Some(k.id.clone())),
            _ => unreachable!("not a server command"),
        };
        self.pending.push((
            Scope {
                space: space.clone(),
                task,
            },
            cmd,
        ));
        self.schedule(api);
    }

    fn schedule(&mut self, api: &Api) {
        // Earlier waiting writes also count, so a workspace operation
        // cannot be overtaken by a new message while it waits.
        for (scope, cmd) in std::mem::take(&mut self.pending) {
            if self
                .active
                .values()
                .chain(self.pending.iter().map(|(s, _)| s))
                .any(|s| s.conflicts(&scope))
            {
                self.pending.push((scope, cmd));
            } else {
                let id = self.jobs.spawn(execute(api.clone(), cmd)).id();
                self.active.insert(id, scope);
            }
        }
    }

    pub async fn next(&mut self, api: &Api) -> Option<Result<Effects>> {
        let (id, result) = match self.jobs.join_next_with_id().await? {
            Ok(pair) => pair,
            Err(e) => (e.id(), Err(Error::Invalid("Server request did not finish"))),
        };
        if self.active.remove(&id).is_some() && !matches!(result, Err(Error::Expired)) {
            self.schedule(api);
        }
        Some(result)
    }
}

async fn execute(api: Api, cmd: Command) -> Result<Effects> {
    let api = &api;
    let mut effects = Effects::default();
    let updates = &mut effects.updates;
    match cmd {
        Command::Machines => {
            let machines = r::get_machines()
                .send(api)
                .await
                .map(|m| m.machines.unwrap_or_default())
                .map_err(|e| e.to_string());
            updates.push(Update::Machines(machines));
        }
        Command::Workspace(serial, id, request) => {
            let reply = request.send(api, &id).await;
            match reply {
                Err(Error::Expired) => return Err(Error::Expired),
                Ok(
                    WorkspaceReply::Forked(_)
                    | WorkspaceReply::Merged(..)
                    | WorkspaceReply::Restored,
                ) => effects.reload = true,
                _ => {}
            }
            updates.push(Update::Workspace(serial, reply));
        }
        Command::Change(key, change) => {
            let asked = change.awaited().then(|| change.clone());
            match crate::shell::actions::submit(api, &key, change).await {
                Err(Error::Expired) => return Err(Error::Expired),
                Ok(path) => {
                    effects.reload = true;
                    use crate::shell::actions::Change;
                    if let Some(path) = path {
                        if matches!(
                            asked,
                            Some(Change::Move(_) | Change::MoveToFork(_) | Change::Deliver(_))
                        ) && let Some(dest) = Key::from_path(&path)
                        {
                            updates.push(Update::TaskMoved(
                                key.clone(),
                                dest.space,
                                matches!(asked, Some(Change::Deliver(_))),
                            ));
                        } else {
                            updates.push(Update::Changed(key.clone(), path));
                        }
                    }
                    if let Some(asked) = asked {
                        updates.push(Update::Answered(key, asked, Ok(())));
                    }
                }
                Err(e) => {
                    // A fork can be there although the move into it failed.
                    effects.reload = true;
                    let said = match asked {
                        Some(asked) => Update::Answered(key, asked, Err(e)),
                        None => Update::Notice(e.to_string()),
                    };
                    updates.push(said);
                }
            }
        }
        Command::Terminal(key, agent, request) => {
            let result = match r::get_workspaces_id_session(&key.space).send(api).await {
                Ok(reply) => {
                    let sessions = reply
                        .sessions
                        .unwrap_or_else(|| reply.session.into_iter().collect());
                    match terminal_for(sessions, &agent) {
                        Some(id) => Update::Terminal(request, id),
                        None => Update::Notice("No terminal session in this workspace".into()),
                    }
                }
                Err(Error::Expired) => return Err(Error::Expired),
                Err(e) => Update::Notice(e.to_string()),
            };
            updates.push(result);
        }
        Command::Queued(ref key, ..) => {
            let key = key.clone();
            let result = post(api, cmd).await;
            if matches!(result, Err(Error::Expired)) {
                return Err(Error::Expired);
            }
            match &result {
                Ok(Some(into)) => {
                    effects.reload = true;
                    updates.push(Update::TaskMoved(key.clone(), into.clone(), true));
                }
                Ok(None) => effects.refresh = Some(key.clone()),
                Err(_) => {}
            }
            updates.push(delivery(key, result.map(|_| ())));
        }
        Command::Status(ref key, _)
        | Command::Yolo(ref key, ..)
        | Command::Configure(ref key, ..)
        | Command::Handoff(ref key, ..)
        | Command::AlwaysAllow(ref key, ..)
        | Command::Permission(ref key, ..)
        | Command::Card(ref key, ..) => {
            let k = key.clone();
            let configure = matches!(cmd, Command::Configure(..));
            let handoff = matches!(cmd, Command::Handoff(..));
            let request = match &cmd {
                Command::Permission(_, message, request, _) => {
                    Some((message.clone(), request.clone()))
                }
                _ => None,
            };
            let verdict = matches!(cmd, Command::AlwaysAllow(..) | Command::Permission(..));
            let start = match &cmd {
                Command::Handoff(_, pick, _, true) => Some(pick.agent.clone()),
                _ => None,
            };
            let yolo = match &cmd {
                Command::Yolo(_, value) => Some(*value),
                _ => None,
            };
            match post(api, cmd).await {
                Ok(Some(into)) => {
                    effects.reload = true;
                    updates.push(Update::TaskMoved(k, into, true));
                }
                Ok(None) => {
                    if configure {
                        updates.push(Update::Configured(k.clone(), None));
                    }
                    effects.reload = true;
                    effects.refresh = Some(k.clone());
                    if handoff {
                        updates.push(Update::HandedOff(k.clone()));
                    }
                    if let Some(value) = yolo {
                        updates.push(Update::Yolo(k.clone(), value));
                    }
                    if let Some(agent) = start
                        && let Err(e) = start_agent(api, &k.space, &agent).await
                    {
                        updates.push(Update::Notice(format!(
                            "Task handed over. {}",
                            match e {
                                Error::Invalid(reason) => reason.to_owned(),
                                _ => e.to_string(),
                            }
                        )));
                    }
                }
                Err(Error::Expired) => return Err(Error::Expired),
                Err(e) if configure => {
                    updates.push(Update::Configured(k, Some(e.to_string())));
                }
                Err(e) => {
                    if let Some((message, request)) = request {
                        updates.push(Update::AnswerRefused(k.clone(), message, request));
                    }
                    updates.push(Update::Failed(
                        handoff.then_some(k),
                        if verdict && e.archived_message().is_none() {
                            "Not sent: the server could not take your answer. Please answer again."
                                .into()
                        } else {
                            e.to_string()
                        },
                    ));
                }
            }
        }
        _ => unreachable!("not a server command"),
    }
    Ok(effects)
}
