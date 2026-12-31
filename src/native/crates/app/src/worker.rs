// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A single non-UI owner for profile state, requests, and document preparation.
//! The live client batches stream events on its own runtime. Only changed
//! message ranges cross the channel to the GPUI list.
use crate::{model::*, records};
use async_channel::{Receiver, Sender};
use base64::{Engine, engine::general_purpose::STANDARD};
use client::{
    api::{Api, Error, Result},
    live::{Frame, Live, Status},
    routes as r,
    session::{Profiles, Session},
};
use content::{
    activity::{Activity, Tool, ToolState},
    preview::{FileKind, Preview},
};
use std::{collections::HashMap, path::PathBuf, sync::Arc};

pub enum Command {
    Login(String, String),
    Browser(String, String),
    Activate(String),
    Add,
    Logout,
    Open(Option<Key>),
    Reply(Key, String, Vec<PathBuf>),
    Permission(Key, String, String, bool),
    Card(Key, serde_json::Value),
    File(Key, Attachment),
    Team(String),
}
pub enum Update {
    Profiles(String, Vec<(String, String)>, bool),
    Browser(String),
    Signed(String, Api, String),
    SignedOut,
    Board(Board),
    Team(String, Vec<Task>),
    Teams(Vec<(String, String)>),
    Feed(Key, usize, Vec<Message>, Activity),
    Suggestions(Key, Vec<String>),
    Sent(Key),
    Failed(Option<Key>, String),
    Preview(Key, String, Preview),
    Notice(String),
}
pub fn start(notifications: Option<system::Events>) -> (Sender<Command>, Receiver<Update>) {
    let (tx, rx) = async_channel::unbounded();
    let (out, events) = async_channel::bounded(16);
    std::thread::spawn(move || {
        let run = || -> Result<()> {
            let root = system::directory()?;
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            rt.block_on(run(Profiles::open(root)?, rx, out.clone(), notifications))
        };
        if let Err(e) = run() {
            let _ = out.send_blocking(Update::Failed(None, e.to_string()));
        }
    });
    (tx, events)
}
fn profiles(p: &Profiles) -> Update {
    let list = p.list();
    let server = p
        .locked_server()
        .or_else(|| {
            list.profiles
                .iter()
                .find(|s| s.id == list.active_profile_id)
                .map(|s| s.server_url.as_str())
        })
        .unwrap_or_default();
    Update::Profiles(
        server.into(),
        list.profiles.into_iter().map(|p| (p.id, p.label)).collect(),
        p.locked_server().is_some(),
    )
}
async fn run(
    mut profiles_store: Profiles,
    rx: Receiver<Command>,
    out: Sender<Update>,
    notifications: Option<system::Events>,
) -> Result<()> {
    let mut restore = true;
    loop {
        let _ = out.send(profiles(&profiles_store)).await;
        let login = if restore {
            restore = false;
            profiles_store.identify().await.ok()
        } else {
            None
        };
        let user = if let Some(user) = login {
            user
        } else {
            let Ok(cmd) = rx.recv().await else { break };
            match cmd {
                Command::Add => {
                    profiles_store.add("New profile")?;
                    continue;
                }
                Command::Activate(id) => {
                    profiles_store.activate(&id)?;
                    restore = true;
                    continue;
                }
                Command::Login(..) | Command::Browser(..) => {
                    match login_user(&mut profiles_store, cmd, &out).await {
                        Ok(u) => u,
                        Err(e) => {
                            let _ = out.send(Update::Failed(None, e.to_string())).await;
                            continue;
                        }
                    }
                }
                _ => continue,
            }
        };
        let session = profiles_store.active()?;
        let _ = out.send(profiles(&profiles_store)).await;
        let _ = out
            .send(Update::Signed(
                user.name.or(user.email).unwrap_or_else(|| "Account".into()),
                session.api.clone(),
                session.id.clone(),
            ))
            .await;
        let next = online(&session, &rx, &out, notifications.as_ref()).await?;
        let _ = out.send(Update::SignedOut).await;
        match next {
            Some(Command::Activate(id)) => {
                profiles_store.activate(&id)?;
                restore = true
            }
            Some(Command::Add) => {
                profiles_store.add("New profile")?;
            }
            Some(Command::Logout) => {
                let _ = session.sign_out().await;
            }
            None if rx.is_closed() => break,
            _ => {}
        }
    }
    Ok(())
}
async fn login_user(
    p: &mut Profiles,
    cmd: Command,
    out: &Sender<Update>,
) -> Result<r::AuthenticatedUser> {
    let (url, token, browser) = match cmd {
        Command::Login(s, t) => (s, t, false),
        Command::Browser(s, t) => (s, t, true),
        _ => return Err(Error::Invalid("Expected sign in")),
    };
    if p.locked_server().is_none() {
        p.choose(url.trim()).await?;
    }
    let session = p.active()?;
    if browser {
        session
            .browser(&token, None, 39263, |url| {
                out.try_send(Update::Browser(url.to_string()))
                    .map_err(std::io::Error::other)
            })
            .await?;
    } else {
        session.password(&token).await?;
    }
    p.identify().await
}
#[derive(Default)]
struct Stream {
    current: Option<Key>,
    previous: Vec<Arc<r::Message>>,
    counts: HashMap<String, usize>,
    first: bool,
    team: String,
}
impl Stream {
    fn feed(&mut self, frame: &Frame) -> Option<Update> {
        if !self.team.is_empty() {
            return None;
        }
        let key = self.current.as_ref()?;
        let thread = frame.state.tasks.get(&key.id)?;
        if thread.task.workspace_id.as_deref() != Some(&key.space) {
            return None;
        }
        let mut next = vec![Arc::new(r::Message {
            text: thread.task.body.clone(),
            attachments: thread.task.attachments.clone(),
            ..Default::default()
        })];
        if let Some(first) = self.previous.first()
            && first.text == next[0].text
            && first.attachments == next[0].attachments
        {
            next[0] = first.clone();
        }
        next.extend(
            thread
                .message_order
                .iter()
                .filter_map(|((_, id), _)| thread.messages.get(id).cloned()),
        );
        let start = next
            .iter()
            .zip(&self.previous)
            .take_while(|(new, old)| Arc::ptr_eq(new, old) || new == old)
            .count();
        let messages = next[start..]
            .iter()
            .map(|m| records::message((**m).clone()))
            .collect();
        self.previous = next;
        let calls = thread
            .call_order
            .iter()
            .filter_map(|((_, id), _)| thread.calls.get(id))
            .map(|c| Tool {
                id: c.id.clone().unwrap_or_default(),
                name: c.tool_name.clone().unwrap_or_default(),
                input: c.input_preview.clone().unwrap_or_default(),
                result: c.output.clone(),
                elapsed_ms: None,
                state: match c.status.as_deref() {
                    Some("running") => ToolState::Running,
                    Some("failed") => ToolState::Failed,
                    _ => ToolState::Complete,
                },
            })
            .collect();
        Some(Update::Feed(
            key.clone(),
            start,
            messages,
            Activity::Trajectory(calls),
        ))
    }
    fn board(&self, f: &Frame) -> Board {
        let mut spaces: Vec<_> = f
            .state
            .workspaces
            .values()
            .filter_map(|w| records::workspace((**w).clone()))
            .collect();
        for w in &mut spaces {
            w.queued = self.counts.get(&w.id).copied().unwrap_or_default()
        }
        spaces.sort_by_cached_key(|s| s.name.to_lowercase());
        let mut tasks: Vec<_> = f
            .state
            .tasks
            .values()
            .filter_map(|thread| {
                let mut t = records::summary(thread.task.clone())?;
                if !matches!(t.status.as_str(), "completed" | "rejected") {
                    t.pending |= thread
                        .messages
                        .values()
                        .filter_map(|m| m.metadata.as_ref())
                        .any(|v| v["status"] == "pending");
                }
                Some(t)
            })
            .collect();
        tasks.sort_by(|a, b| b.key.id.cmp(&a.key.id));
        Board { spaces, tasks }
    }
}
async fn online(
    session: &Session,
    rx: &Receiver<Command>,
    out: &Sender<Update>,
    notifications: Option<&system::Events>,
) -> Result<Option<Command>> {
    let api = &session.api;
    let live = Live::start(api.clone())?;
    let mut events = live.subscribe();
    let mut state = Stream::default();
    let mut last_status = Status::Connecting;
    loop {
        tokio::select! {
            value=events.recv()=>{
                let Some(frame)=value else{break};
                if let Some(sender)=notifications{
                    for event in &frame.events{
                        sender.task_event(&event.kind,&event.payload,&|id|frame.state.workspaces.get(id).and_then(|w|w.name.clone()).unwrap_or_default(),&[]);
                    }
                }
                if frame.state.status==Status::Expired{break}
                if frame.state.status!=last_status{
                    last_status=frame.state.status.clone();
                    if matches!(last_status,Status::Offline|Status::Maintenance){let _=out.send(Update::Notice("Disconnected. Reconnecting…".into())).await;}
                }
                if !state.first && !frame.state.workspaces.is_empty(){
                    state.first=true;
                    if let Ok(response)=r::get_tasks_overview().send(api).await{
                        for w in response.workspaces.unwrap_or_default(){
                            if let Some(id)=w.workspace_id{state.counts.insert(id,w.counts.unwrap_or_default()["queued"].as_u64().unwrap_or(0) as usize);}
                        }
                    }
                    if let Ok(team)=r::get_teams().send(api).await{
                        let _=out.send(Update::Teams(team.teams.unwrap_or_default().into_iter().filter_map(|t|Some((t.id?,t.name?))).collect())).await;
                    }
                }
                let _=out.send(Update::Board(state.board(&frame))).await;
                if let Some(feed)=state.feed(&frame){let _=out.send(feed).await;}
                if let Some(error)=frame.errors.first(){let _=out.send(Update::Notice(error.to_string())).await;}
            }
            cmd=rx.recv()=>{
                let Ok(cmd)=cmd else{break};
                match cmd{
                    Command::Activate(_)|Command::Add|Command::Logout=>return Ok(Some(cmd)),
                    Command::Team(id)=>{
                        state.team=id.clone();
                        if !id.is_empty(){
                            match r::get_teams_team_id_tasks(&id).send(api).await{
                                Ok(resp)=>{
                                    let tasks=resp.tasks.unwrap_or_default().into_iter().filter_map(|t|records::summary(serde_json::from_value(serde_json::to_value(t).ok()?).ok()?)).collect();
                                    let _=out.send(Update::Team(id,tasks)).await;
                                }
                                Err(e)=>{let _=out.send(Update::Notice(e.to_string())).await;}
                            }
                        }
                    }
                    Command::Open(key)=>{
                        state.current=key.clone();state.previous.clear();
                        if let Some(k)=key{
                            if state.team.is_empty(){
                                live.open_task(&k.space,&k.id);live.mark_read(&k.id);
                                if let Ok(reply)=r::get_workspaces_id_skills(&k.space).send(api).await{
                                    let suggestions=reply.skills.unwrap_or_default().into_iter().filter(|s|s.enabled!=Some(false)).filter_map(|s|s.name.map(|v|records::slash(&v))).collect();
                                    let _=out.send(Update::Suggestions(k,suggestions)).await;
                                }
                            }else if let Ok(detail)=r::get_teams_team_id_tasks_task_id(&state.team,&k.id).send(api).await && let Some(t)=detail.task{
                                let mut messages=vec![records::message(r::Message{text:t.body,attachments:t.attachments,..Default::default()})];
                                messages.extend(t.messages.unwrap_or_default().into_iter().map(records::message));
                                let _=out.send(Update::Feed(k,0,messages,Activity::Trajectory(vec![]))).await;
                            }
                        }
                    }
                    Command::File(key,file)=>{
                        let bytes=if state.team.is_empty(){r::get_workspaces_id_tasks_task_id_attachments_attachment_id(&key.space,&key.id,&file.id).send(api).await}
                        else{r::get_teams_team_id_tasks_task_id_attachments_attachment_id(&state.team,&key.id,&file.id).send(api).await};
                        let result=match bytes{Ok(bytes)=>Update::Preview(key,file.filename.clone(),preview(&file.filename,&bytes)),Err(e)=>Update::Notice(e.to_string())};
                        let _=out.send(result).await;
                    }
                    Command::Reply(ref key,..)|Command::Permission(ref key,..)|Command::Card(ref key,..)=>{
                        let k=key.clone();
                        let sent=matches!(cmd,Command::Reply(..));
                        match post(api,cmd).await{
                            Ok(())=>{live.open_task(&k.space,&k.id);if sent{let _=out.send(Update::Sent(k)).await;}},
                            Err(e)=>{let _=out.send(Update::Failed(Some(k),e.to_string())).await;}
                        }
                    }
                    _=>{}
                }
            }
        }
    }
    Ok(None)
}
pub fn preview(name: &str, bytes: &[u8]) -> Preview {
    let kind = match name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "md" | "markdown" => FileKind::Markdown,
        "csv" => FileKind::Csv,
        "json" => FileKind::Json,
        "rs" | "js" | "py" | "go" => FileKind::Code(name.rsplit('.').next().unwrap().into()),
        _ => FileKind::Text,
    };
    Preview::parse(kind, bytes)
}
fn uploads(paths: Vec<PathBuf>) -> Result<Vec<r::Attachment>> {
    let mut remaining = 32 * 1024 * 1024_u64;
    paths
        .into_iter()
        .enumerate()
        .map(|(i, path)| {
            let info = path.metadata()?;
            if !info.is_file() || info.len() > remaining {
                return Err(Error::TooLarge);
            }
            remaining -= info.len();
            Ok(r::Attachment {
                id: Some(format!("file{i}")),
                filename: Some(
                    path.file_name()
                        .ok_or(Error::Invalid("Invalid filename"))?
                        .to_string_lossy()
                        .into(),
                ),
                mime_type: Some("application/octet-stream".into()),
                data: Some(STANDARD.encode(std::fs::read(path)?)),
                ..Default::default()
            })
        })
        .collect()
}
async fn post(api: &Api, cmd: Command) -> Result<()> {
    match cmd {
        Command::Reply(k, text, paths) => {
            r::post_workspaces_id_tasks_task_id_respond(
                &k.space,
                &k.id,
                &r::PostWorkspacesIdTasksTaskIdRespondBody {
                    response: Some(r::PostWorkspacesIdTasksTaskIdRespondBodyResponse {
                        action: Some("text".into()),
                        text: Some(text),
                        attachments: Some(uploads(paths)?),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .send(api)
            .await?;
        }
        Command::Permission(k, msg, req, allow) => {
            r::post_workspaces_id_tasks_task_id_permission(
                &k.space,
                &k.id,
                &r::PostWorkspacesIdTasksTaskIdPermissionBody {
                    message_id: Some(msg),
                    request_id: Some(req),
                    behavior: Some(if allow { "allow" } else { "deny" }.into()),
                    ..Default::default()
                },
            )
            .send(api)
            .await?;
        }
        Command::Card(k, body) => {
            r::post_workspaces_id_tasks_task_id_a2ui_actions(
                &k.space,
                &k.id,
                &serde_json::from_value(body)?,
            )
            .send(api)
            .await?;
        }
        _ => return Err(Error::Invalid("Expected task response")),
    }
    Ok(())
}
