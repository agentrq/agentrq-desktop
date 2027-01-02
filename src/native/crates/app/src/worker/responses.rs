// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Attachment encoding, agent handoff and task responses.
use super::*;

/// Parse a preview using the file extension, preserving the original code language tag.
pub fn preview(name: &str, bytes: &[u8]) -> Preview {
    let extension = name.rsplit('.').next().unwrap_or_default();
    let kind = match extension.to_ascii_lowercase().as_str() {
        "md" | "markdown" => FileKind::Markdown,
        "csv" => FileKind::Csv,
        "json" => FileKind::Json,
        "rs" | "js" | "py" | "go" => FileKind::Code(extension.into()),
        _ => FileKind::Text,
    };
    Preview::parse(kind, bytes)
}

/// Read and encode a batch on a worker thread, sharing the upload limit across files.
pub(crate) fn encode_files(paths: Vec<Upload>) -> Result<Vec<r::Attachment>> {
    let mut remaining = 32 * 1024 * 1024_u64;
    paths
        .into_iter()
        .enumerate()
        .map(|(i, path)| {
            let filename = path.name();
            let (bytes, mime, size) = match path {
                Upload::Stored { mime, data, .. } => {
                    // Four characters of base64 hold three bytes.
                    let size = data.len() / 4 * 3;
                    if size as u64 > remaining {
                        return Err(Error::TooLarge);
                    }
                    (data.to_string(), mime, size)
                }
                Upload::Pasted(image) => {
                    if image.bytes.len() as u64 > remaining {
                        return Err(Error::TooLarge);
                    }
                    (
                        STANDARD.encode(&image.bytes),
                        image.format.mime_type().into(),
                        image.bytes.len(),
                    )
                }
                Upload::File(path) => {
                    let info = path.metadata()?;
                    if !info.is_file() || info.len() > remaining {
                        return Err(Error::TooLarge);
                    }
                    let data = std::fs::read(path)?;
                    if data.len() as u64 > remaining {
                        return Err(Error::TooLarge);
                    }
                    let mime = match filename
                        .rsplit('.')
                        .next()
                        .unwrap_or_default()
                        .to_ascii_lowercase()
                        .as_str()
                    {
                        "png" => "image/png",
                        "jpg" | "jpeg" => "image/jpeg",
                        "gif" => "image/gif",
                        "webp" => "image/webp",
                        "pdf" => "application/pdf",
                        "txt" => "text/plain",
                        "csv" => "text/csv",
                        "md" => "text/markdown",
                        _ => "application/octet-stream",
                    };
                    (STANDARD.encode(&data), mime.into(), data.len())
                }
            };
            remaining -= size as u64;
            Ok(r::Attachment {
                id: Some(format!("file{i}")),
                filename: Some(filename),
                mime_type: Some(mime),
                data: Some(bytes),
                ..Default::default()
            })
        })
        .collect()
}
fn running(s: &r::SessionView) -> bool {
    matches!(s.status.as_deref(), Some("starting" | "running"))
}
pub(super) fn terminal_for(sessions: Vec<r::SessionView>, agent: &str) -> Option<String> {
    sessions
        .into_iter()
        .filter(running)
        .filter(|s| s.id.as_ref().is_some_and(|id| !id.is_empty()))
        .min_by_key(|s| s.agent.as_deref().unwrap_or_default() != agent)
        .and_then(|s| s.id)
}
#[test]
fn terminal_follows_the_selected_task_agent() {
    let a = r::SessionView {
        id: Some("A".into()),
        agent: Some("first".into()),
        status: Some("running".into()),
        ..Default::default()
    };
    let mut b = r::SessionView {
        id: Some("B".into()),
        agent: Some("second".into()),
        ..a.clone()
    };
    assert_eq!(
        terminal_for(vec![a.clone(), b.clone()], "second").as_deref(),
        Some("B")
    );
    b.status = Some("stopped".into());
    let mut m = r::MachineView {
        enabled: Some(true),
        online: Some(true),
        ..Default::default()
    };
    assert!(launchable(&m));
    m.needs_confirmation = Some(true);
    assert!(!launchable(&m));
    assert_eq!(terminal_for(vec![a.clone(), b.clone()], "second"), a.id);
    assert!(terminal_for(vec![b], "second").is_none());
}
/// Whether an agent can be started on this machine, as the web's picker asks.
pub(crate) fn launchable(m: &r::MachineView) -> bool {
    m.enabled == Some(true) && m.online == Some(true) && m.needs_confirmation != Some(true)
}
pub(crate) fn machine(sessions: &[r::SessionView], machines: &[r::MachineView]) -> Option<String> {
    let available: Vec<_> = machines
        .iter()
        .filter(|m| launchable(m))
        .filter_map(|m| m.id.as_ref())
        .collect();
    sessions
        .iter()
        .filter(|s| running(s))
        .filter_map(|s| s.machine_id.as_ref())
        .find(|id| available.contains(id))
        .cloned()
        .or_else(|| match available.as_slice() {
            [id] => Some((*id).clone()),
            _ => None,
        })
}
#[test]
fn handoff_uses_a_live_neighbour_or_the_only_online_machine() {
    let mut a = r::MachineView {
        id: Some("a".into()),
        enabled: Some(true),
        online: Some(true),
        ..Default::default()
    };
    let b = r::MachineView {
        id: Some("b".into()),
        ..a.clone()
    };
    let both = [a.clone(), b.clone()];
    assert_eq!(machine(&[], &both), None);
    let session = r::SessionView {
        machine_id: a.id.clone(),
        status: Some("running".into()),
        ..Default::default()
    };
    assert_eq!(machine(&[session], &both), a.id);
    a.needs_confirmation = Some(true);
    assert_eq!(machine(&[], &[a, b.clone()]), b.id);
}
pub(crate) async fn start_agent(api: &Api, space: &str, agent: &str) -> Result<()> {
    let report = r::get_workspaces_id_session(space).send(api).await?;
    let sessions = report
        .sessions
        .unwrap_or_else(|| report.session.into_iter().collect());
    if sessions
        .iter()
        .any(|s| running(s) && s.agent.as_deref() == Some(agent))
    {
        return Ok(());
    }
    let machines = r::get_machines()
        .send(api)
        .await?
        .machines
        .unwrap_or_default();
    let machine_id = machine(&sessions, &machines).ok_or(Error::Invalid(
        "Choose a machine in the workspace to start the agent.",
    ))?;
    let terminal = agent == "claude-code";
    r::post_workspaces_id_agent(
        space,
        &r::LaunchAgent {
            machine_id: Some(machine_id),
            kind: Some(
                if terminal {
                    "claude-code"
                } else {
                    "acp-gateway"
                }
                .into(),
            ),
            agent: (!terminal).then(|| agent.into()),
            cols: Some(100),
            rows: Some(30),
            ..Default::default()
        },
    )
    .send(api)
    .await?;
    Ok(())
}
async fn reply(
    api: &Api,
    k: &Key,
    text: String,
    paths: Vec<Upload>,
    client_key: String,
) -> Result<Option<String>> {
    let response = r::post_workspaces_id_tasks_task_id_respond(
        &k.space,
        &k.id,
        &r::PostWorkspacesIdTasksTaskIdRespondBody {
            response: Some(r::PostWorkspacesIdTasksTaskIdRespondBodyResponse {
                action: Some("text".into()),
                text: Some(text),
                attachments: Some(encode_files(paths)?),
                client_key: Some(client_key),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .send(api)
    .await?;
    Ok(destination(k, response.task))
}

pub(crate) fn destination(key: &Key, task: Option<r::Task>) -> Option<String> {
    let task = task?;
    if task.id.as_ref().is_some_and(|id| id != &key.id) {
        return None;
    }
    task.workspace_id
        .filter(|s| !s.is_empty() && s != &key.space)
}
#[tokio::test]
async fn retry_after_the_server_took_the_reply_but_the_connection_broke() {
    use crate::conversation::{Pending, Queue};
    use crate::shell::actions::test_server::{TestServer, reply as response, send};
    let received = Arc::new(std::sync::Mutex::new(std::collections::HashSet::new()));
    let recorded = received.clone();
    let server = TestServer::start(move |r| {
        assert_eq!(r.target, "/api/v1/workspaces/w/tasks/t/respond");
        let payload: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
        let key = payload["response"]["clientKey"].as_str().unwrap();
        assert!(!key.is_empty());
        if recorded.lock().unwrap().insert(key.to_owned()) {
            return vec![send(
                "HTTP/1.1 200 OK\r\nContent-Length: 128\r\nConnection: close\r\n\r\n{",
            )];
        }
        response("200 OK", &[], "{}")
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let key = Key {
        space: "w".into(),
        id: "t".into(),
    };
    let mut q = Queue::default();
    q.items.push(Pending::new(
        "Keep me".into(),
        vec![Upload::Stored {
            name: "note.txt".into(),
            mime: "text/plain".into(),
            data: "YWJj".into(),
        }],
        true,
    ));
    for success in [false, true] {
        let (text, files, id) = q.next().unwrap();
        assert_eq!(text, "Keep me");
        assert_eq!(files.len(), 1);
        assert!(q.next().is_none());
        let result = reply(&api, &key, text, files, id).await;
        assert_eq!(result.is_ok(), success);
        assert!(!q.finish(success));
    }
    assert!(q.items.is_empty());
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].body, requests[1].body);
    assert_eq!(received.lock().unwrap().len(), 1);
}

pub(crate) async fn post(api: &Api, cmd: Command) -> Result<Option<String>> {
    let behavior = match &cmd {
        Command::Permission(_, _, _, true) => "allow",
        Command::AlwaysAllow(..) => "allow_always",
        _ => "deny",
    };
    match cmd {
        Command::Configure(k, pick) => {
            let agent = (!pick.agent.is_empty()).then_some(pick.agent);
            if !pick.model.is_empty() {
                r::post_workspaces_id_agent_model(
                    &k.space,
                    &r::PostWorkspacesIdAgentModelBody {
                        agent: agent.clone(),
                        model_id: Some(pick.model),
                        ..Default::default()
                    },
                )
                .send(api)
                .await?;
            }
            if !pick.effort.is_empty() {
                r::post_workspaces_id_agent_effort(
                    &k.space,
                    &r::PostWorkspacesIdAgentEffortBody {
                        agent,
                        effort: Some(pick.effort),
                        ..Default::default()
                    },
                )
                .send(api)
                .await?;
            }
        }
        Command::Handoff(k, pick, text, _) => {
            r::post_workspaces_id_tasks_task_id_handoff(
                &k.space,
                &k.id,
                &r::PostWorkspacesIdTasksTaskIdHandoffBody {
                    agent: Some(pick.agent),
                    model: Some(pick.model),
                    effort: Some(pick.effort),
                    text: Some(text),
                    ..Default::default()
                },
            )
            .send(api)
            .await?;
        }
        Command::Yolo(k, value) => {
            r::patch_workspaces_id_tasks_task_id_allow_all(
                &k.space,
                &k.id,
                &r::PatchWorkspacesIdTasksTaskIdAllowAllBody {
                    allow_all: Some(r::PatchWorkspacesIdTasksTaskIdAllowAllBodyAllowAll {
                        value: Some(value),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .send(api)
            .await?;
        }
        Command::Queued(k, text, paths, id) => return reply(api, &k, text, paths, id).await,
        Command::Status(k, status) => {
            r::patch_workspaces_id_tasks_task_id_status(
                &k.space,
                &k.id,
                &r::PatchWorkspacesIdTasksTaskIdStatusBody {
                    status: Some(r::PatchWorkspacesIdTasksTaskIdStatusBodyStatus {
                        value: Some(status),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .send(api)
            .await?;
        }
        Command::Permission(k, msg, req, _) | Command::AlwaysAllow(k, msg, req) => {
            r::post_workspaces_id_tasks_task_id_permission(
                &k.space,
                &k.id,
                &r::PostWorkspacesIdTasksTaskIdPermissionBody {
                    message_id: Some(msg),
                    request_id: Some(req),
                    behavior: Some(behavior.into()),
                    ..Default::default()
                },
            )
            .acknowledgement()
            .send(api)
            .await?;
        }
        Command::Card(k, body) => {
            let response = r::post_workspaces_id_tasks_task_id_a2ui_actions(
                &k.space,
                &k.id,
                &serde_json::from_value(body)?,
            )
            .send(api)
            .await?;
            return Ok(destination(&k, response.task));
        }
        _ => return Err(Error::Invalid("Expected task response")),
    }
    Ok(None)
}
