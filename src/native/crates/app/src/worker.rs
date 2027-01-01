// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A single non-UI owner for profile state, requests, and document preparation.
//! The live client batches stream events on its own runtime. Only changed
//! message ranges cross the channel to the GPUI list.
use crate::conversation::links::{Directory, Index, Link};
use crate::screens::workspace_device as device;
use crate::{model::*, records};
use async_channel::{Receiver, Sender};
use base64::{Engine, engine::general_purpose::STANDARD};
use client::{
    api::{Api, Error, Result},
    live::{Frame, Live, Status},
    routes as r,
    session::{Profiles, Session},
};
use content::preview::{FileKind, Preview};
use std::{collections::HashMap, path::PathBuf, sync::Arc};

use crate::shell::workspace_menu::{Reply as WorkspaceReply, Request as WorkspaceRequest};

pub enum Command {
    ProbeMaintenance(String, serde_json::Value),
    People(Key),
    Picture((String, String)),
    Workspace(u64, String, WorkspaceRequest),
    Change(Key, crate::shell::actions::Change),
    Device(serde_json::Value),
    SaveDevice(
        serde_json::Value,
        Sender<std::result::Result<usize, String>>,
    ),
    /// Keep the chat's tool calls choice on this device, without a notice.
    ShowTools(bool),
    FindCached(Sender<Option<Vec<r::Task>>>),
    Login(String, String),
    Browser(String, String),
    Activate(String),
    Add,
    CancelAdd,
    Remove(String),
    Logout,
    Page(String, usize),
    Open(Option<Key>),
    /// With the client key the server takes once.
    Queued(Key, String, Vec<Upload>, String),
    Machines,
    Yolo(Key, bool),
    Configure(Key, Pick),
    Handoff(Key, Pick, String, bool),
    Permission(Key, String, String, bool),
    AlwaysAllow(Key, String, String),
    Card(Key, serde_json::Value),
    File(Key, u64, Attachment),
    CardMedia(Key, String, Sender<Vec<u8>>),
    ReloadWorkspaces,
    Teams,
    Team(String),
    Status(Key, String),
    Terminal(Key, String, u64),
}
pub enum Update {
    /// Whether the chat shows tool calls on this device.
    ShowTools(bool),
    RetryProbe,
    Maintenance(Option<r::MaintenanceNotice>),
    Banners(crate::shell::Banners),
    CheckMachine,
    StreamToast(ui::overlay::Toast),
    Presence(String, Option<bool>, bool, bool),
    People(Vec<r::GetWorkspacesIdTasksTaskIdPeopleReplyPeopleItem>),
    Picture((String, String), Option<Arc<gpui::RenderImage>>),
    Workspace(u64, Result<WorkspaceReply>),
    #[cfg(feature = "voice")]
    VoiceLanguages(HashMap<String, String>),
    QueueResult(Key, Option<String>),
    Changed(Key, String),
    Profiles(String, Vec<client::profiles::Profile>, bool),
    CanCancel(bool),
    Identity(String, client::identity::Account),
    Removed(String),
    Browser(guest::SignIn),
    LoginEnded(Option<String>),
    Signed(
        String,
        String,
        Api,
        String,
        crate::drafts::Drafts,
        Option<&'static str>,
        Vec<String>,
        Option<Vec<String>>,
    ),
    SignedOut(bool),
    Clock(String),
    TaskRead(Key, Option<client::live::DetailRead>),
    AgentSession(String, bool),
    Disconnected,
    Reconnected,
    TeamChanged(String),
    Board(Board),
    Patch(Vec<(String, Option<Task>)>),
    Overview(Option<HashMap<String, Overview>>),
    Refresh,
    Team(String, Vec<Task>),
    TeamError(String, String),
    TeamLost(String),
    TeamSpaces(String, Vec<Space>, Vec<r::TeamWorkspace>),
    Teams(Vec<r::Team>),
    Links(Key, Vec<Link>),
    Plan(Key, Option<crate::conversation::plan::Plan>),
    Feed(Key, usize, Vec<Message>, Vec<Arc<r::ToolCall>>),
    ToolActivity(Key, serde_json::Value),
    Suggestions(Key, Suggestions),
    HandedOff(Key),
    Registry(Vec<(String, String)>),
    Configured(Key, Option<String>),
    Machines(std::result::Result<Vec<r::MachineView>, String>),
    MachineChanged(serde_json::Value),
    SessionChanged(serde_json::Value),
    Yolo(Key, bool),
    Terminal(u64, String),
    Failed(Option<Key>, String),
    Preview(Key, u64, crate::attachment::Display),
    Notice(String),
}
pub fn start(notifications: Option<system::Events>) -> (Sender<Command>, Receiver<Update>) {
    let (tx, rx) = async_channel::unbounded();
    let (out, events) = async_channel::bounded(16);
    std::thread::spawn(move || {
        let run = || -> Result<()> {
            let root = system::directory()?;
            // Never let an unreadable older install prevent a fresh sign-in.
            if let Some(source) = system::installed_profiles()
                && source.is_file()
                && client::local::import_profiles(&root, &source).is_err()
            {
                let _ = out.send_blocking(Update::Notice(
                    "Could not copy existing profiles. Sign in to continue.".into(),
                ));
            }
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
    let mut list = p.list();
    if let Some(server) = p.locked_server() {
        for row in &mut list.profiles {
            row.server_url = server.into();
        }
    }
    Update::Profiles(
        list.active().server_url.clone(),
        list.profiles,
        p.locked_server().is_some(),
    )
}

struct Adding {
    previous: String,
    id: String,
}
impl Adding {
    fn start(p: &mut Profiles) -> Result<Self> {
        let previous = p.list().active_profile_id;
        let id = p.add("")?.active_profile_id;
        Ok(Self { previous, id })
    }
    fn cancel(&self, p: &mut Profiles) -> Result<bool> {
        let list = p.list();
        if list.active_profile_id != self.id || list.active().account.is_some() {
            return Ok(false);
        }
        let after = p.remove(&self.id, &self.previous)?;
        Ok(after.active_profile_id != self.id)
    }
}

fn account_label(user: &r::AuthenticatedUser, server: &str) -> String {
    let name = [user.name.as_deref(), user.email.as_deref()]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|s| !s.is_empty())
        .unwrap_or("Profile");
    let host = server
        .split_once("://")
        .map_or(server, |(_, s)| s)
        .trim_end_matches('/');
    format!("{name} · {host}")
}

#[test]
fn added_profile_returns_to_the_selected_account() {
    let root = std::env::temp_dir().join(format!("profiles-{}", getrandom::u64().unwrap()));
    let mut p = Profiles::open(root.clone()).unwrap();
    let first = p.list().active_profile_id;
    let second = p.add("Work").unwrap().active_profile_id;
    let adding = Adding::start(&mut p).unwrap();
    assert_ne!(p.list().active().label, "New profile");
    p.activate(&first).unwrap();
    assert!(!adding.cancel(&mut p).unwrap());
    p.activate(&adding.id).unwrap();
    assert!(adding.cancel(&mut p).unwrap());
    assert_eq!(p.list().active_profile_id, second);
    assert_eq!(p.list().profiles.len(), 2);
    assert!(!adding.cancel(&mut p).unwrap());
    std::fs::remove_dir_all(root).unwrap();
    let mut user = r::AuthenticatedUser::default();
    assert_eq!(account_label(&user, "local"), "Profile · local");
    user.email = Some("bob@example.org".into());
    user.name = Some(" ".into());
    assert_eq!(
        account_label(&user, "https://a.test/"),
        "bob@example.org · a.test"
    );
    user.name = Some("Bob".into());
    assert_eq!(account_label(&user, "https://a.test/b"), "Bob · a.test/b");
}

async fn run(
    mut profiles_store: Profiles,
    rx: Receiver<Command>,
    out: Sender<Update>,
    notifications: Option<system::Events>,
) -> Result<()> {
    let mut restore = true;
    let list = profiles_store.list();
    let mut adding = (client::profiles::can_discard_active_profile(Some(&list.state()))
        && list.active().account.is_none())
    .then(|| Adding {
        id: list.active_profile_id.clone(),
        previous: list
            .profiles
            .iter()
            .rev()
            .find(|p| p.id != list.active_profile_id)
            .map(|p| p.id.clone())
            .unwrap_or_default(),
    });
    loop {
        let _ = out.send(profiles(&profiles_store)).await;
        let _ = out.send(Update::CanCancel(adding.is_some())).await;
        let login = if restore {
            restore = false;
            match profiles_store.identify().await {
                Err(Error::Maintenance(body)) if body["error"]["reason"] == "maintenance" => {
                    let session = profiles_store.active()?;
                    wait_for_service(&session.api, body, &out).await;
                    restore = true;
                    continue;
                }
                result => result.ok(),
            }
        } else {
            None
        };
        let user = if let Some(user) = login {
            user
        } else {
            let Ok(cmd) = rx.recv().await else { break };
            match cmd {
                Command::ProbeMaintenance(url, body) => {
                    if let Ok(api) = Api::new(&url) {
                        wait_for_service(&api, body, &out).await;
                        let _ = out.send(Update::RetryProbe).await;
                    }
                    continue;
                }
                Command::Add => {
                    adding = Some(Adding::start(&mut profiles_store)?);
                    continue;
                }
                Command::CancelAdd => {
                    if let Some(pending) = &adding {
                        match pending.cancel(&mut profiles_store) {
                            Ok(true) => {
                                let _ = out.send(Update::Removed(pending.id.clone())).await;
                                restore = true;
                                adding = None;
                            }
                            Ok(false) => adding = None,
                            Err(e) => {
                                let _ = out.send(Update::LoginEnded(Some(e.to_string()))).await;
                            }
                        }
                    }
                    continue;
                }
                Command::Activate(id) => {
                    adding = None;
                    profiles_store.activate(&id)?;
                    restore = true;
                    continue;
                }
                Command::Login(..) | Command::Browser(..) => {
                    match login_user(&mut profiles_store, cmd, &out).await {
                        Ok(u) => u,
                        Err(Error::Maintenance(body))
                            if body["error"]["reason"] == "maintenance" =>
                        {
                            let _ = out.send(Update::LoginEnded(None)).await;
                            let session = profiles_store.active()?;
                            wait_for_service(&session.api, body, &out).await;
                            restore = true;
                            continue;
                        }
                        Err(e) => {
                            let message = login_error(e);
                            let _ = out.send(Update::LoginEnded(message)).await;
                            continue;
                        }
                    }
                }
                _ => continue,
            }
        };
        let mut session = profiles_store.active()?;
        if adding.take().is_some_and(|new| new.id == session.id)
            && let Err(error) =
                profiles_store.rename(&session.id, &account_label(&user, session.api.server()))
        {
            let _ = out.send(Update::Notice(error.to_string())).await;
        }
        let _ = out.send(Update::CanCancel(false)).await;
        session.api = session.api.for_account(
            user.additional
                .get("accountId")
                .and_then(serde_json::Value::as_str),
        );
        let _ = out.send(profiles(&profiles_store)).await;
        let drafts = match crate::drafts::Drafts::open(&session, &user, out.clone()) {
            Ok(drafts) => drafts,
            Err(e) => {
                let _ = out
                    .send(Update::Notice(format!("Local drafts unavailable. {e}")))
                    .await;
                Default::default()
            }
        };
        let local = device::open(&session.id, &session.api, &user).ok();
        crate::screens::account_notifications::restore(&session.id, local.as_ref());
        let landing = crate::screens::account::landing(&user);
        let organization = joined(&user);
        let banners = crate::shell::Banners::from_user(&user);
        let closed = !banners.pages.is_empty();
        let _ = out.send(Update::Banners(banners)).await;
        let mut links = Index::default();
        links
            .origins
            .push(session.api.server().trim_end_matches('/').into());
        links.origins.extend(user.app_origins.unwrap_or_default());
        links.projects = user
            .addons
            .as_ref()
            .is_some_and(|a| a.iter().any(|s| s == "projects"));
        let teams = user
            .addons
            .as_ref()
            .is_some_and(|a| a.iter().any(|s| s == "teams"));
        let _ = out
            .send(Update::Signed(
                user.id.unwrap_or_default(),
                user.name.or(user.email).unwrap_or_else(|| "Account".into()),
                session.api.clone(),
                session.id.clone(),
                drafts,
                landing,
                user.addons.unwrap_or_default(),
                user.linked_addons,
            ))
            .await;
        let next = if closed {
            // Settings, billing and switching profiles remain available, but
            // a closed account cannot read a board or open a workspace stream.
            restricted(&session, &rx, &out, local).await
        } else {
            online(
                &mut profiles_store,
                &session,
                &rx,
                &out,
                notifications.as_ref(),
                local,
                links,
                teams,
                organization,
            )
            .await?
        };
        let _ = out.send(Update::SignedOut(next.is_none())).await;
        match next {
            Some(Command::Activate(id)) => {
                profiles_store.activate(&id)?;
                restore = true
            }
            Some(Command::Add) => {
                adding = Some(Adding::start(&mut profiles_store)?);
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
fn provider_request(
    mut request: client::sign_in::Start,
    token: &str,
) -> Result<client::sign_in::Start> {
    // The consent cookie must be set in the same temporary browser store
    // as the provider redirect. Never put the private token in a query.
    if let Some(fragment) = token.strip_prefix("invitation#").filter(|f| !f.is_empty()) {
        request
            .url
            .path_segments_mut()
            .map_err(|_| Error::Invalid("Invalid login URL"))?
            .pop()
            .push("organization-invitation");
        request.url.set_fragment(Some(fragment));
        return Ok(request);
    }
    // Only paths on the selected server are valid provider destinations.
    let (provider, region) = token.split_once('?').unwrap_or((token, ""));
    if !provider.is_empty() {
        let mut path = request
            .url
            .path_segments_mut()
            .map_err(|_| Error::Invalid("Invalid login URL"))?;
        path.pop().extend(["api", "v1", "auth"]);
        if client::auth::OAUTH_PROVIDERS.contains(&provider) {
            path.push(provider);
        } else if let Some(id) = provider.strip_prefix("oauth2/").filter(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        }) {
            path.extend(["oauth2", id]);
        } else {
            return Err(Error::Invalid("Unknown sign-in provider"));
        }
        path.push("login");
    }
    if !region.is_empty() {
        request.url.query_pairs_mut().append_pair("region", region);
    }
    Ok(request)
}

#[test]
fn provider_routes_are_bound_to_the_server() {
    let request = client::sign_in::start("https://server.test").unwrap();
    assert_eq!(
        provider_request(request.clone(), "").unwrap().url,
        request.url
    );
    let invite = provider_request(request.clone(), "invitation#private").unwrap();
    assert_eq!(
        invite.url.as_str(),
        "https://server.test/organization-invitation#private"
    );
    for provider in client::auth::OAUTH_PROVIDERS {
        let route = provider_request(request.clone(), provider).unwrap();
        assert_eq!(
            route.url.as_str(),
            format!("https://server.test/api/v1/auth/{provider}/login")
        );
        assert_eq!(route.allowed_host, request.allowed_host);
        assert_eq!(route.deadline, request.deadline);
    }
    assert!(provider_request(request.clone(), "oauth2/../login").is_err());
    assert_eq!(
        provider_request(request.clone(), "oauth2/company?eu")
            .unwrap()
            .url
            .as_str(),
        "https://server.test/api/v1/auth/oauth2/company/login?region=eu"
    );
    assert!(provider_request(request, "https://elsewhere.test/").is_err());
}
pub(crate) fn login_error(error: Error) -> Option<String> {
    match error {
        Error::Invalid(guest::CANCELLED) => None,
        Error::Invalid(reason) => Some(reason.into()),
        Error::Network(_) | Error::Timeout => Some("Connection Error".into()),
        Error::Http(429, _) => Some("Too many attempts. Try again later.".into()),
        Error::Http(status, body) => Some(
            body["error"]["message"]
                .as_str()
                .or_else(|| body["error"].as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(if status == 401 {
                    "Invalid Token"
                } else {
                    "Sign-in failed."
                })
                .to_owned(),
        ),
        _ => Some(error.to_string()),
    }
}

#[test]
fn login_errors_keep_the_reason_without_the_response_envelope() {
    use serde_json::json;
    for (error, message) in [
        (Error::Invalid(guest::CANCELLED), None),
        (
            Error::Invalid("Cancelled by server"),
            Some("Cancelled by server"),
        ),
        (
            Error::Network("request URL".into()),
            Some("Connection Error"),
        ),
        (Error::Timeout, Some("Connection Error")),
        (
            Error::Http(401, json!({"error":"invalid root token"})),
            Some("invalid root token"),
        ),
        (
            Error::Http(403, json!({"error":{"message":"Access denied"}})),
            Some("Access denied"),
        ),
        (Error::Http(401, json!({})), Some("Invalid Token")),
        (
            Error::Http(500, json!({"error":" "})),
            Some("Sign-in failed."),
        ),
        (
            Error::Http(429, json!({})),
            Some("Too many attempts. Try again later."),
        ),
        (Error::Expired, Some("session expired")),
    ] {
        assert_eq!(login_error(error).as_deref(), message);
    }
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
        let attempt = session.start_sign_in()?;
        let request = provider_request(attempt.request.clone(), &token)?;
        let deadline = request.deadline;
        let (reply, result) = async_channel::bounded(1);
        let login = guest::SignIn::new(request, move |outcome| {
            let _ = reply.try_send(outcome);
        });
        out.send(Update::Browser(login))
            .await
            .map_err(|_| Error::Invalid("Sign-in closed"))?;
        let cookies = tokio::time::timeout(
            deadline.saturating_duration_since(std::time::Instant::now()),
            result.recv(),
        )
        .await
        .map_err(|_| Error::Timeout)?
        .map_err(|_| Error::Invalid("Sign-in closed"))?
        .map_err(Error::Invalid)?;
        attempt.finish(cookies).await?;
    } else {
        session.password(&token).await?;
    }
    p.identify().await
}
#[derive(Default)]
pub(crate) struct Stream {
    overview: Option<HashMap<String, Overview>>,
    current: Option<Key>,
    previous: Vec<Arc<r::Message>>,

    first: bool,
    team: String,
}
fn learning_note<'a>(task: &'a r::Task, workspace: Option<&'a r::Workspace>) -> Option<&'a str> {
    if task.assignee.as_deref() != Some("agent") {
        return None;
    }
    let text = match task.agent_note.as_deref() {
        Some(sent) => sent,
        None if task.status.as_deref() == Some("notstarted") => {
            workspace?.self_learning_loop_note.as_deref()?
        }
        None => return None,
    };
    (!text.is_empty() && !task.body.as_deref().unwrap_or_default().contains(text)).then_some(text)
}

#[test]
fn learning_note_prefers_the_snapshot_even_when_blank() {
    let w = r::Workspace {
        self_learning_loop_note: Some("Future".into()),
        ..Default::default()
    };
    let mut t = r::Task {
        assignee: Some("agent".into()),
        status: Some("notstarted".into()),
        ..Default::default()
    };
    assert_eq!(learning_note(&t, Some(&w)), Some("Future"));
    assert_eq!(learning_note(&t, None), None);
    t.status = Some("ongoing".into());
    assert_eq!(learning_note(&t, Some(&w)), None);
    t.agent_note = Some("Original".into());
    assert_eq!(learning_note(&t, Some(&w)), Some("Original"));
    t.body = Some("Text with Original".into());
    assert_eq!(learning_note(&t, Some(&w)), None);
    t.status = Some("notstarted".into());
    t.agent_note = Some(String::new());
    assert_eq!(learning_note(&t, Some(&w)), None);
    t.assignee = Some("human".into());
    t.agent_note = Some("Private".into());
    assert_eq!(learning_note(&t, Some(&w)), None);
}

fn summary(thread: &client::live::Thread) -> Option<Task> {
    let mut t = records::summary(thread.task.clone())?;
    if !matches!(t.status.as_str(), "completed" | "rejected") {
        t.permission = thread
            .message_order
            .iter()
            .rev()
            .filter_map(|((_, id), _)| thread.messages.get(id))
            .find_map(|m| records::pending_permission(m));
        t.pending |= thread
            .messages
            .values()
            .filter_map(|m| m.metadata.as_ref())
            .any(|v| v["status"] == "pending");
    }
    Some(t)
}

// Draft text, read markers and tool output are not task-list fields.
fn patch(old: &Frame, new: &Frame) -> Vec<(String, Option<Task>)> {
    new.state
        .changed
        .iter()
        .filter_map(|id| {
            let current = new.state.tasks.get(id);
            if let (Some(before), Some(after)) = (old.state.tasks.get(id), current)
                && before.task == after.task
                && before.messages.ptr_eq(&after.messages)
            {
                return None;
            }
            Some((id.clone(), current.and_then(|t| summary(t))))
        })
        .collect()
}

fn feed_changed(old: &Frame, new: &Frame, key: &Key) -> bool {
    let same = |a: Option<&Arc<client::live::Thread>>, b: Option<&Arc<client::live::Thread>>| matches!((a,b),(Some(a),Some(b)) if Arc::ptr_eq(a,b));
    !same(old.state.tasks.get(&key.id), new.state.tasks.get(&key.id))
        || !old.state.workspaces.ptr_eq(&new.state.workspaces)
}

impl Stream {
    pub(crate) fn connection_update(&mut self, last: &mut Status, next: &Status) -> Option<Update> {
        if last == next {
            return None;
        }
        let previous = std::mem::replace(last, next.clone());
        match next {
            Status::Online if previous != Status::Connecting => {
                self.first = false;
                Some(Update::Reconnected)
            }
            Status::Offline | Status::Maintenance => Some(Update::Disconnected),
            _ => None,
        }
    }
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
            by_user_id: thread.task.created_by_user_id.clone(),
            text: thread.task.body.clone(),
            attachments: thread.task.attachments.clone(),
            metadata: Some(serde_json::json!({
                "toolCallCount":thread.task.tool_call_count,"transitions":thread.transitions,
                "blockedBy":thread.blocked_by, "blocks":thread.blocks, "waitingOn":thread.task.waiting_on, "cronSchedule":thread.task.cron_schedule,
                "agentNote":learning_note(&thread.task, frame.state.workspaces.get(&key.space).map(Arc::as_ref)),
                "sent":thread.task.agent_note.is_some()
            })),
            ..Default::default()
        })];
        if let Some(first) = self.previous.first()
            && first.text == next[0].text
            && first.by_user_id == next[0].by_user_id
            && first.attachments == next[0].attachments
            && first.metadata == next[0].metadata
        {
            next[0] = first.clone();
        }
        next.extend(
            thread
                .message_order
                .iter()
                .filter_map(|((_, id), _)| thread.messages.get(id).cloned()),
        );
        if let Some(draft) = &thread.draft
            && let Some(text) = draft.text.as_ref().filter(|s| !s.is_empty())
        {
            next.push(Arc::new(r::Message {
                id: Some(format!("draft-{}", draft.turn.unwrap_or_default())),
                sender: Some("agent".into()),
                metadata: Some(serde_json::json!({"type":"draft"})),
                text: Some(text.clone()),
                ..Default::default()
            }));
        }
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
            .cloned()
            .collect();
        Some(Update::Feed(key.clone(), start, messages, calls))
    }
    pub(crate) fn board(&mut self, f: &Frame) -> Board {
        // Workspace badges count tasks waiting for the agent, independently
        // of the per-thread messages waiting for delivery.
        let mut queued = HashMap::new();
        for thread in f.state.tasks.values() {
            let task = &thread.task;
            if task.status.as_deref() == Some("notstarted")
                && task.assignee.as_deref() == Some("agent")
                && let Some(id) = task.workspace_id.as_deref()
            {
                *queued.entry(id).or_insert(0) += 1;
            }
        }

        let mut spaces: Vec<_> = f
            .state
            .workspaces
            .values()
            .filter_map(|w| records::workspace((**w).clone()))
            .collect();
        for w in &mut spaces {
            w.overview = self
                .overview
                .as_ref()
                .map(|map| map.get(&w.id).cloned().unwrap_or_default());
            w.queued = w.overview.as_ref().map_or_else(
                || queued.get(w.id.as_str()).copied().unwrap_or_default(),
                |o| o.queued,
            );
        }
        spaces.sort_by_cached_key(|s| s.name.to_lowercase());
        let mut tasks: Vec<_> = f
            .state
            .tasks
            .values()
            .filter_map(|thread| summary(thread))
            .collect();
        tasks.sort_by(|a, b| b.key.id.cmp(&a.key.id));
        Board {
            page_order: f.state.page_order.clone(),
            pages: f.state.pages.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            spaces,
            tasks,
            archived: f
                .state
                .workspaces
                .iter()
                .filter(|(_, w)| w.archived_at.is_some())
                .map(|(id, _)| id.clone())
                .collect(),
            has_archived: f.state.has_archived,
        }
    }
}
#[cfg(feature = "voice")]
fn voice_languages(local: &client::local::Local) -> Update {
    Update::VoiceLanguages(
        local
            .settings
            .preferences
            .iter()
            .filter_map(|(k, v)| Some((k.strip_prefix("stt_lang_")?.to_owned(), v.clone())))
            .collect(),
    )
}

const TOOLS_SHOWN: &str = "toolsShown";
/// Shown until this device chose otherwise.
fn tools_shown(local: &client::local::Local) -> bool {
    local
        .settings
        .preferences
        .get(TOOLS_SHOWN)
        .is_none_or(|v| v != "off")
}

fn add_team_skills(commands: &mut Vec<String>, skills: Vec<r::TeamWorkspaceSkill>) {
    for skill in skills {
        if skill.on == Some(true)
            && skill.clash != Some(true)
            && let Some(name) = skill.name.filter(|name| !name.is_empty())
        {
            let command = records::slash(&name);
            if !commands.contains(&command) {
                commands.push(command)
            }
        }
    }
}

#[test]
fn only_enabled_non_conflicting_team_commands() {
    let mut commands = vec!["/clean".into()];
    let skills=serde_json::from_str(r#"[{"name":"clean","on":true},{"name":"run","on":true},{"name":"stop","on":false},{"name":"other","on":true,"clash":true},{"name":"","on":true}]"#).unwrap();
    add_team_skills(&mut commands, skills);
    assert_eq!(commands, ["/clean", "/run"]);
}

// A refresh builds a complete replacement off the event loop. The same task
// may cross a page boundary when a teammate changes its status during a read.
fn append_team_page(
    tasks: &mut Vec<Task>,
    seen: &mut std::collections::HashSet<String>,
    page: Vec<r::TeamTask>,
) -> Result<bool> {
    let before = tasks.len();
    for row in page {
        if let Some(task) = records::summary(serde_json::from_value(serde_json::to_value(row)?)?)
            && seen.insert(task.key.id.clone())
        {
            tasks.push(task);
        }
    }
    Ok(tasks.len() > before)
}
#[test]
fn team_pages_keep_owners_and_stop_on_a_repeated_page() {
    let mut tasks = vec![];
    let mut seen = Default::default();
    let batch = |from: usize| {
        (from..from+50).map(|index|serde_json::from_value(serde_json::json!({"id":index.to_string(),"workspaceId":"w","owner":{"name":"Ola"}})).unwrap()).collect()
    };
    assert!(append_team_page(&mut tasks, &mut seen, batch(0)).unwrap());
    assert!(append_team_page(&mut tasks, &mut seen, batch(49)).unwrap());
    assert!(!append_team_page(&mut tasks, &mut seen, batch(49)).unwrap());
    assert_eq!(tasks.len(), 99);
    assert_eq!(tasks[98].owner, "Ola");
}
pub(crate) fn team_error(id: String, error: Error) -> Update {
    match error {
        Error::Http(403 | 404, _) => Update::TeamLost(id),
        e => Update::TeamError(id, e.to_string()),
    }
}
#[test]
fn only_revoked_team_reads_leave_the_team() {
    for code in [403, 404] {
        assert!(
            matches!(team_error("a".into(),Error::Http(code,serde_json::Value::Null)),Update::TeamLost(id) if id=="a")
        );
    }
    assert!(matches!(team_error("b".into(),Error::Timeout),Update::TeamError(id,_) if id=="b"));
}

pub(crate) async fn team_tasks(api: Api, team: String) -> (String, Result<Vec<Task>>) {
    let result = async {
        let mut tasks = vec![];
        let mut seen = Default::default();
        let mut offset = 0;
        loop {
            let page = r::get_teams_team_id_tasks(&team)
                .query("limit", 50)
                .query("offset", offset)
                .send(&api)
                .await?
                .tasks
                .unwrap_or_default();
            let len = page.len();
            offset += len;
            if !append_team_page(&mut tasks, &mut seen, page)? || len < 50 {
                break;
            }
        }
        Ok(tasks)
    }
    .await;
    (team, result)
}

fn maintenance_notice(value: serde_json::Value) -> r::MaintenanceNotice {
    r::MaintenanceNotice {
        active: Some(true),
        message: value["message"].as_str().map(str::to_owned),
        ends_at: value["endsAt"].as_str().map(str::to_owned),
        ..Default::default()
    }
}
fn poll_delay() -> std::time::Duration {
    std::time::Duration::from_millis(10000 + getrandom::u64().unwrap_or_default() % 10000)
}
fn schedule_check(
    checks: &mut tokio::task::JoinSet<Result<r::MaintenanceNotice>>,
    api: &Api,
    delay: std::time::Duration,
) {
    if !checks.is_empty() {
        return;
    }
    let api = api.clone();
    checks.spawn(async move {
        tokio::time::sleep(delay).await;
        r::get_maintenance().send(&api).await
    });
}
async fn wait_for_service(api: &Api, body: serde_json::Value, out: &Sender<Update>) {
    let mut notice = maintenance_notice(body["maintenance"].clone());
    loop {
        if out
            .send(Update::Maintenance(Some(notice.clone())))
            .await
            .is_err()
        {
            return;
        }
        tokio::time::sleep(poll_delay()).await;
        if let Ok(next) = r::get_maintenance().send(api).await {
            if next.active == Some(false) {
                break;
            }
            if next.active == Some(true) {
                notice = next;
            }
        }
    }
    let _ = out.send(Update::Maintenance(None)).await;
}
async fn restricted(
    session: &Session,
    rx: &Receiver<Command>,
    out: &Sender<Update>,
    mut local: Option<client::local::Local>,
) -> Option<Command> {
    let mut notices = session.api.page_notices();
    loop {
        tokio::select! {
            Ok(())=notices.changed()=>{
                let notice=notices.borrow_and_update().clone();
                if let Some(client::api::PageNotice::Maintenance(value))=notice{
                    wait_for_service(&session.api,serde_json::json!({"maintenance":value}),out).await;
                }
            }
            cmd=rx.recv()=>match cmd.ok()?{
                cmd @ (Command::Activate(_)|Command::Logout|Command::Add)=>return Some(cmd),
                Command::Open(_)=>match r::get_auth_user().send(&session.api).await{
                    Ok(user)=>{
                        let banners=crate::shell::Banners::from_user(&user);
                        if banners.pages.is_empty(){return Some(Command::Activate(session.id.clone()));}
                        let _=out.send(Update::Banners(banners)).await;
                    }
                    Err(Error::Expired)=>return None,
                    Err(_)=>{}
                },
                Command::Device(values)=>if let Some(local)=&mut local{let _=device::update(local,values);},
                _=>{}
            }
        }
    }
}
#[test]
fn maintenance_read_tolerates_partial_bodies() {
    let mut active = maintenance_notice(serde_json::Value::Null);
    assert_eq!(active.active, Some(true));
    assert!(active.message.take().is_none());
    let notice =
        maintenance_notice(serde_json::json!({"message":"Moving","endsAt":"2027-01-05T00:00:00Z"}));
    assert_eq!(notice.message.as_deref(), Some("Moving"));
    assert!(notice.ends_at.is_some());
    assert!((10000..20000).contains(&poll_delay().as_millis()));
}
fn joined(user: &r::AuthenticatedUser) -> bool {
    user.addons.iter().flatten().any(|a| a == "authn")
        && user
            .additional
            .get("accountId")
            .and_then(|v| v.as_str())
            .is_some_and(|id| !id.is_empty() && Some(id) != user.id.as_deref())
}
#[test]
fn only_joined_accounts_need_initial_workspaces() {
    for (id, authn, want) in [
        ("me", true, false),
        ("", true, false),
        ("org", false, false),
        ("org", true, true),
    ] {
        let u=serde_json::from_value(serde_json::json!({"id":"me","accountId":id,"addons":if authn{vec!["authn"]}else{vec![]}})).unwrap();
        assert_eq!(joined(&u), want)
    }
}
async fn ensure_joined_account(api: Api) -> Result<bool> {
    // An archived workspace is a deliberate choice. A failed or incomplete
    // listing is not evidence that this account is empty.
    let found = r::get_workspaces()
        .query("archived", true)
        .send(&api)
        .await?;
    if found.workspaces.is_some_and(|spaces| spaces.is_empty()) {
        r::post_workspaces_supervisor().send(&api).await?;
        return Ok(true);
    }
    Ok(false)
}
async fn attachment_bytes(api: &Api, team: &str, key: &Key, id: &str) -> Result<Vec<u8>> {
    if team.is_empty() {
        r::get_workspaces_id_tasks_task_id_attachments_attachment_id(&key.space, &key.id, id)
            .send(api)
            .await
    } else {
        r::get_teams_team_id_tasks_task_id_attachments_attachment_id(team, &key.id, id)
            .send(api)
            .await
    }
}

async fn online(
    profiles_store: &mut Profiles,
    session: &Session,
    rx: &Receiver<Command>,
    out: &Sender<Update>,
    notifications: Option<&system::Events>,
    mut local: Option<client::local::Local>,
    mut links: Index,
    teams: bool,
    organization: bool,
) -> Result<Option<Command>> {
    let api = &session.api;
    let mut notices = api.page_notices();
    let mut checks = tokio::task::JoinSet::new();
    let mut maintenance = false;
    let mut setup = tokio::task::JoinSet::new();
    if organization {
        setup.spawn(ensure_joined_account(api.clone()));
    }
    let live = Live::paged(api.clone())?;
    let mut events = live.subscribe();
    let mut state = Stream::default();
    enum Input {
        Live(Arc<Frame>),
        Request(Command),
    }
    // One request in flight, plus one refresh if another event arrived.
    let mut team_reads = tokio::task::JoinSet::new();
    let mut directory = tokio::task::JoinSet::<Directory>::new();
    let mut names = tokio::task::JoinSet::new();
    let mut requested = HashMap::new();
    let mut previews = tokio::task::JoinSet::new();
    let mut refresh = false;
    let mut next_overview = tokio::time::Instant::now();
    let mut latest: Option<Arc<Frame>> = None;
    let mut last_status = Status::Connecting;
    // The initial read belongs to this session. Drop it on a profile switch.
    let clock = async { r::get_account_settings().send(api).await };
    tokio::pin!(clock);
    let mut reading_clock = true;
    let registry = async { r::get_acp_registry_agents().send(api).await };
    tokio::pin!(registry);
    let mut reading_registry = true;
    let mut agent_names = Vec::new();
    let mut identities = tokio::task::JoinSet::new();
    let mut photos = HashMap::from([(session.id.clone(), api.clone())]);
    for other in profiles_store.other_sessions() {
        photos.insert(other.id.clone(), other.api.clone());
        identities.spawn(async move {
            let user = r::get_auth_user()
                .timeout(std::time::Duration::from_millis(
                    client::identity::IDENTITY_TIMEOUT_MS,
                ))
                .send(&other.api)
                .await
                .ok()?;
            let account = client::identity::describe_identity(&serde_json::to_value(user).ok()?)?;
            Some(Update::Identity(other.id, account))
        });
    }
    #[cfg(feature = "voice")]
    if let Some(store) = &local {
        let _ = out.send(voice_languages(store)).await;
    }
    let shown = local.as_ref().is_none_or(tools_shown);
    let _ = out.send(Update::ShowTools(shown)).await;
    let mut muted = local
        .as_mut()
        .and_then(|l| device::update(l, serde_json::Value::Null).ok())
        .unwrap_or_default();
    loop {
        let cmd = tokio::select! {
            Some(answer)=setup.join_next(),if !setup.is_empty()=>{
                if matches!(answer,Ok(Ok(true))){live.reload()}
                continue
            }
            Ok(())=notices.changed()=>{
                let notice=notices.borrow_and_update().clone();
                match notice{
                    Some(client::api::PageNotice::Maintenance(value))=>{
                        let _=out.send(Update::Maintenance(Some(maintenance_notice(value)))).await;
                        maintenance=true;
                        schedule_check(&mut checks,api,poll_delay());
                    }
                    Some(client::api::PageNotice::Closed{..})=>{
                        // Read the complete list of allowed pages for this account.
                        return Ok(Some(Command::Activate(session.id.clone())));
                    }
                    None=>{}
                }
                continue;
            }
            Some(result)=checks.join_next(),if !checks.is_empty()=>{
                if let Ok(Ok(notice))=result {
                    if notice.active==Some(true){
                        maintenance=true;
                        let _=out.send(Update::Maintenance(Some(notice))).await;
                    }else if maintenance && notice.active==Some(false){
                        maintenance=false;
                        let _=out.send(Update::Maintenance(None)).await;
                        live.reload();
                        refresh=true;
                    }
                }
                if maintenance{schedule_check(&mut checks,api,poll_delay());}
                continue;
            }
            Some(result)=team_reads.join_next(),if !team_reads.is_empty()=>{
                if let Ok((id,result))=result && id==state.team{
                    let update=match result{Ok(tasks)=>Update::Team(id,tasks),Err(e)=>team_error(id,e)};
                    let _=out.send(update).await;
                }
                continue;
            }
            Some(result) = identities.join_next(), if !identities.is_empty() => {
                if let Ok(Some(identity))=result {let _=out.send(identity).await;}
                continue;
            }
            result=&mut registry,if reading_registry=>{
                reading_registry=false;
                if let Ok(reply)=result{
                    agent_names=reply.agents.unwrap_or_default().into_iter().filter_map(|a|{let id=a.id?;Some((id.clone(),a.name.unwrap_or(id)))}).collect::<Vec<_>>();
                    let _=out.send(Update::Registry(agent_names.clone())).await;
                }
                continue;
            }
            result = &mut clock, if reading_clock => {
                reading_clock = false;
                if let Some(format) = result.ok().and_then(|r| r.settings?.display?.time_format) {
                    let _ = out.send(Update::Clock(format)).await;
                }
                continue;
            }
            _ = tokio::time::sleep_until(next_overview), if refresh && previews.is_empty() => {
                refresh=false;
                next_overview = tokio::time::Instant::now()+std::time::Duration::from_secs(1);
                let api=api.clone();
                previews.spawn(async move { r::get_tasks_overview().send(&api).await });
                continue;
            }
            result = previews.join_next(), if !previews.is_empty() => {
                if let Some(Ok(Ok(reply))) = result {
                    state.overview = reply.workspaces.map(|v| v.into_iter().filter_map(records::overview).collect());
                    let _ = out.send(Update::Overview(state.overview.clone())).await;
                }
                continue;
            }
            result=directory.join_next(),if !directory.is_empty()=>{
                if let Some(Ok(data))=result {
                    // Titles already fetched stay: a directory has none.
                    links.directory.teams=data.teams;
                    links.directory.projects=data.projects;
                    if let Some(key)=&state.current {
                        let rows=links.resolve(&key.id,api,&mut names,&mut requested);
                        let _=out.send(Update::Links(key.clone(),rows)).await;
                    }
                }
                continue;
            }
            result=names.join_next(),if !names.is_empty()=>{
                if let Some(Ok((page,title)))=result{
                    if let Some(title)=title{links.directory.titles.insert(page,title);}
                    else {links.directory.titles.remove(&page);}
                    if let Some(key)=&state.current {
                        let _=out.send(Update::Links(key.clone(),links.grouped(&key.id))).await;
                    }
                }
                continue;
            }
            frame = events.recv() => match frame { Some(frame) => Input::Live(frame), None => break },
            cmd = rx.recv() => match cmd { Ok(cmd) => Input::Request(cmd), Err(_) => break },
        };
        match cmd {
            Input::Live(frame) => {
                if frame
                    .events
                    .iter()
                    .any(|event| event.kind == "server.maintenance")
                    || (frame.state.status == Status::Maintenance
                        && last_status != Status::Maintenance
                        && !maintenance)
                {
                    checks = tokio::task::JoinSet::new();
                    let jitter = if maintenance {
                        getrandom::u64().unwrap_or_default() % 5000
                    } else {
                        0
                    };
                    schedule_check(&mut checks, api, std::time::Duration::from_millis(jitter));
                }
                refresh |= frame.state.status == Status::Online
                    && (last_status != Status::Online
                        || frame.events.iter().any(|e| {
                            e.kind.starts_with("task.")
                                || matches!(
                                    e.kind.as_str(),
                                    "status.updated"
                                        | "reply.received"
                                        | "respond.ack"
                                        | "workspaces.changed"
                                        | "messages.given"
                                )
                        }));
                // Status events carry a summary. The transition list and the
                // note sent with the task are only in the detail response.
                if state.team.is_empty()
                    && let Some(k) = &state.current
                    && frame
                        .events
                        .iter()
                        .any(|e| e.kind == "status.updated" && e.payload["id"] == k.id)
                {
                    live.open_task(&k.space, &k.id);
                }
                // Read presence before applying this batch, including rapid
                // disconnect/reconnect pairs delivered in the same frame.
                let mut changes = HashMap::new();
                for event in &frame.events {
                    let space = event.payload["workspaceId"].as_str().unwrap_or_default();
                    if event.kind == "session.updated" {
                        let _ = out
                            .send(Update::SessionChanged(event.payload.clone()))
                            .await;
                    }
                    if event.kind == "machine.updated" {
                        let _ = out
                            .send(Update::MachineChanged(event.payload.clone()))
                            .await;
                    }
                    if event.kind == "agent.connected"
                        && let Some(on) = event.payload["connected"].as_bool()
                    {
                        let before = changes.insert(space, on).or_else(|| {
                            latest
                                .as_ref()?
                                .state
                                .workspaces
                                .get(space)?
                                .agent_connected
                        });
                        let _ = out
                            .send(Update::Presence(
                                space.into(),
                                before,
                                on,
                                muted.iter().any(|m| m == space),
                            ))
                            .await;
                    } else if let Some(mut toast) =
                        crate::shell::stream_toast(&event.kind, &event.payload)
                    {
                        let rule = match toast.kind {
                            "permission" => "agent.needsInput",
                            "failed" => "agent.connection",
                            _ => &event.kind,
                        };
                        if !crate::screens::account_notifications::muted(&session.id, space, rule)
                            && (toast.kind == "failed" || !muted.iter().any(|m| m == space))
                        {
                            if toast.kind != "failed" {
                                toast.workspace = frame
                                    .state
                                    .workspaces
                                    .get(space)
                                    .and_then(|w| w.name.clone())
                                    .unwrap_or_default();
                            }
                            let _ = out.send(Update::StreamToast(toast)).await;
                        }
                    }
                    if event.kind == "machine.updated" && state.current.is_some() {
                        let _ = out.send(Update::CheckMachine).await;
                    }
                    if event.kind == "toolCall.activity"
                        && state.team.is_empty()
                        && let Some(k) = &state.current
                        && event.payload["taskId"] == k.id
                    {
                        let _ = out
                            .send(Update::ToolActivity(k.clone(), event.payload.clone()))
                            .await;
                    }
                    if event.kind == "agent.session"
                        && let Some(id) = event.payload["taskId"].as_str()
                    {
                        let _ = out
                            .send(Update::AgentSession(
                                id.into(),
                                event.payload["state"] == "resuming",
                            ))
                            .await;
                    }
                }
                let previous = latest.replace(frame.clone());
                if frame.events.iter().any(|e| e.kind.starts_with("pano.")) {
                    let _ = out.send(Update::Refresh).await;
                }
                if !state.team.is_empty()
                    && frame
                        .events
                        .iter()
                        .any(|e| e.team.as_ref() == Some(&state.team))
                {
                    let _ = out.send(Update::TeamChanged(state.team.clone())).await;
                }
                if let Some(sender) = notifications {
                    for event in &frame.events {
                        let space = event.payload["workspaceId"].as_str().unwrap_or_default();
                        if crate::screens::account_notifications::muted(
                            &session.id,
                            space,
                            &event.kind,
                        ) {
                            continue;
                        }
                        sender.task_event(
                            &event.kind,
                            &event.payload,
                            &|id| {
                                let ws = frame.state.workspaces.get(id);
                                let name = ws.and_then(|w| w.name.clone()).unwrap_or_default();
                                if event.kind == "reply.received"
                                    && let Some(agent) = event.payload["messages"]
                                        .as_array()
                                        .and_then(|ms| ms.last())
                                        .and_then(|m| m["agent"].as_str())
                                        .filter(|s| !s.is_empty())
                                {
                                    let space = ws.and_then(|w| records::workspace((**w).clone()));
                                    return format!(
                                        "{} · {name}",
                                        crate::conversation::agent_name(
                                            space.as_ref(),
                                            &agent_names,
                                            agent
                                        )
                                    );
                                }
                                name
                            },
                            &muted,
                        );
                    }
                }
                if frame.state.status == Status::Expired
                    || frame.errors.iter().any(|e| matches!(e, Error::Expired))
                {
                    break;
                }
                if let Some(update) = state.connection_update(&mut last_status, &frame.state.status)
                {
                    let _ = out.send(update).await;
                }
                if !state.first && frame.state.status == Status::Online {
                    state.first = true;
                    if let Ok(team) = r::get_teams().send(api).await {
                        if links.projects {
                            directory.spawn(Directory::load(
                                api.clone(),
                                team.teams.clone().unwrap_or_default(),
                            ));
                        }
                        let _ = out
                            .send(Update::Teams(team.teams.unwrap_or_default()))
                            .await;
                    }
                }
                if let Some(old) = &previous
                    && old.state.workspaces.ptr_eq(&frame.state.workspaces)
                    && old.state.pages.ptr_eq(&frame.state.pages)
                    && old.state.page_order.ptr_eq(&frame.state.page_order)
                    && old.state.has_archived == frame.state.has_archived
                {
                    let changes = patch(old, &frame);
                    if !changes.is_empty() {
                        let _ = out.send(Update::Patch(changes)).await;
                    }
                } else {
                    let _ = out.send(Update::Board(state.board(&frame))).await;
                }
                if let Some(key) = &state.current
                    && (state.previous.is_empty()
                        || previous
                            .as_ref()
                            .is_none_or(|old| feed_changed(old, &frame, key)))
                    && let Some(feed) = state.feed(&frame)
                {
                    if let (Some(store), Some(key)) = (&mut local, &state.current)
                        && let Some(thread) = frame.state.tasks.get(&key.id)
                        && let Err(e) = device::remember(store, &thread.task)
                    {
                        let _ = out.send(Update::Notice(e.to_string())).await;
                    }
                    if let Some(key) = &state.current
                        && let Some(thread) = frame.state.tasks.get(&key.id)
                        && (matches!(&feed, Update::Feed(_, 0, _, _))
                            || previous
                                .as_ref()
                                .and_then(|f| f.state.tasks.get(&key.id))
                                .is_none_or(|old| old.plan != thread.plan))
                    {
                        let plan = thread.plan.as_ref().map(|v| {
                            crate::conversation::plan::Plan::parse(
                                v.content.as_deref().unwrap_or_default(),
                            )
                        });
                        let _ = out.send(Update::Plan(key.clone(), plan)).await;
                    }
                    if let Update::Feed(key, start, rows, _) = &feed
                        && let Some(thread) = frame.state.tasks.get(&key.id)
                        && links.replace(*start, rows, &thread.pano_docs)
                    {
                        let groups = links.resolve(&key.id, api, &mut names, &mut requested);
                        let _ = out.send(Update::Links(key.clone(), groups)).await;
                    }
                    let _ = out.send(feed).await;
                }
                if state.team.is_empty()
                    && let Some(key) = &state.current
                    && let Some(read) = frame.state.detail_reads.get(&key.id)
                {
                    let _ = out
                        .send(Update::TaskRead(key.clone(), Some(read.clone())))
                        .await;
                }
                if frame.state.status == Status::Online
                    && let Some(error) = frame.errors.first()
                {
                    let _ = out.send(Update::Notice(error.to_string())).await;
                }
            }
            Input::Request(cmd) => match cmd {
                Command::People(key) => {
                    if state.team.is_empty() {
                        let api = api.clone();
                        identities.spawn(async move {
                            let reply =
                                r::get_workspaces_id_tasks_task_id_people(&key.space, &key.id)
                                    .send(&api)
                                    .await
                                    .ok()?;
                            Some(Update::People(reply.people?))
                        });
                    }
                }
                Command::Picture(key) => {
                    let source = photos.get(&key.0).cloned();
                    identities.spawn(async move {
                        let image = async {
                            let bytes = source?.picture(&key.1).await?;
                            tokio::task::spawn_blocking(move || ui::rows::picture(&bytes))
                                .await
                                .ok()?
                        }
                        .await;
                        Some(Update::Picture(key, image))
                    });
                }
                Command::FindCached(reply) => {
                    let tasks = local
                        .as_ref()
                        .filter(|store| device::cache_enabled(store))
                        .map(|store| {
                            let mut rows: Vec<_> = store
                                .settings
                                .preferences
                                .iter()
                                .filter(|(k, _)| k.starts_with("task:"))
                                .filter_map(|(_, v)| {
                                    serde_json::from_str::<serde_json::Value>(v).ok()
                                })
                                .collect();
                            rows.sort_by_key(|r| std::cmp::Reverse(r["time"].as_i64()));
                            rows.into_iter()
                                .filter_map(|r| serde_json::from_value(r).ok())
                                .collect()
                        });
                    let _ = reply.try_send(tasks);
                }
                Command::ShowTools(shown) => {
                    if let Some(local) = &mut local {
                        let choice = if shown { "on" } else { "off" };
                        local
                            .settings
                            .preferences
                            .insert(TOOLS_SHOWN.into(), choice.into());
                        if let Err(e) = local.save() {
                            let _ = out.send(Update::Notice(e.to_string())).await;
                        }
                    }
                }
                Command::SaveDevice(prefs, reply) => {
                    let result = if let Some(local) = &mut local {
                        match device::write(local, prefs) {
                            Ok((ids, freed)) => {
                                muted = ids;
                                #[cfg(feature = "voice")]
                                let _ = out.send(voice_languages(local)).await;
                                Ok(freed)
                            }
                            Err(e) => Err(e.to_string()),
                        }
                    } else {
                        Err("Device storage unavailable".into())
                    };
                    let _ = reply.try_send(result);
                }
                Command::Device(prefs) => {
                    let quiet = prefs.get("clearWorkspace").is_some();
                    if let Some(local) = &mut local {
                        match device::update(local, prefs) {
                            Ok(ids) => {
                                muted = ids;
                                #[cfg(feature = "voice")]
                                let _ = out.send(voice_languages(local)).await;
                                if !quiet {
                                    let _ = out
                                        .send(Update::Notice("Device settings saved".into()))
                                        .await;
                                }
                            }
                            Err(e) => {
                                let _ = out.send(Update::Notice(e.to_string())).await;
                            }
                        }
                    }
                }
                Command::ProbeMaintenance(..) | Command::CancelAdd => {}
                Command::Remove(id) => {
                    if id != session.id && profiles_store.list().profiles.iter().any(|p| p.id == id)
                    {
                        let result = profiles_store.remove(&id, &session.id);
                        if !profiles_store.list().profiles.iter().any(|p| p.id == id) {
                            let _ = out.send(Update::Removed(id)).await;
                        }
                        if let Err(error) = result {
                            let _ = out
                                .send(Update::Notice(format!(
                                    "Could not remove that profile: {error}"
                                )))
                                .await;
                        }
                    }
                }
                Command::Activate(_) | Command::Add | Command::Logout => return Ok(Some(cmd)),
                Command::Machines => {
                    let machines = r::get_machines()
                        .send(api)
                        .await
                        .map(|m| m.machines.unwrap_or_default())
                        .map_err(|e| e.to_string());
                    let _ = out.send(Update::Machines(machines)).await;
                }
                Command::ReloadWorkspaces => live.reload(),
                Command::Teams => {
                    if let Ok(reply) = r::get_teams().send(api).await {
                        let _ = out
                            .send(Update::Teams(reply.teams.unwrap_or_default()))
                            .await;
                    }
                }
                Command::Team(id) => {
                    team_reads.abort_all();
                    state.team = id.clone();
                    if !id.is_empty() {
                        match r::get_teams_team_id_workspaces(&id).send(api).await {
                            Err(error) => {
                                let _ = out.send(team_error(id, error)).await;
                            }
                            Ok(reply) => {
                                let shares = reply.workspaces.unwrap_or_default();
                                let spaces = shares
                                    .iter()
                                    .cloned()
                                    .filter_map(|w| {
                                        Some(Space {
                                            id: w.id?,
                                            name: w.name?,
                                            parent: w.fork_of_id.unwrap_or_default(),
                                            connected: w
                                                .additional
                                                .get("agentConnected")
                                                .and_then(|v| v.as_bool())
                                                .unwrap_or(false),
                                            asking: w
                                                .additional
                                                .get("agentAsking")
                                                .and_then(|v| v.as_bool())
                                                .unwrap_or(false),
                                            ..Default::default()
                                        })
                                    })
                                    .collect();
                                let _ = out
                                    .send(Update::TeamSpaces(id.clone(), spaces, shares))
                                    .await;
                                team_reads.spawn(team_tasks(api.clone(), id));
                            }
                        }
                    }
                }
                Command::Page(filter, offset) => live.page(filter, offset),
                Command::Open(key) => {
                    if let Some(previous) = state.current.take() {
                        live.close_task(&previous.id);
                    }
                    state.current = key.clone();
                    state.previous.clear();
                    links.replace(0, &[], &[]);
                    if let Some(k) = key {
                        let _ = out.send(Update::TaskRead(k.clone(), None)).await;
                        if state.team.is_empty() {
                            live.open_task(&k.space, &k.id);
                            live.mark_read(&k.id);
                            let api = api.clone();
                            identities.spawn(async move {
                                let (skills, workspace, account) = tokio::join!(
                                    r::get_workspaces_id_skills(&k.space).send(&api),
                                    r::get_workspaces_id_presets(&k.space).send(&api),
                                    r::get_account_presets().send(&api)
                                );
                                let mut menu = Suggestions::default();
                                for entry in skills.ok().and_then(|r| r.skills).unwrap_or_default()
                                {
                                    if entry.enabled == Some(false) {
                                        continue;
                                    }
                                    let Some(name) = entry.name.as_ref().filter(|n| !n.is_empty())
                                    else {
                                        continue;
                                    };
                                    let cmd = records::slash(name);
                                    let description = serde_json::json!(entry)["description"]
                                        .as_str()
                                        .unwrap_or_default()
                                        .to_owned();
                                    menu.details
                                        .insert(cmd.clone(), (description, "skill".into()));
                                    menu.skills.push(cmd);
                                }
                                if teams
                                    && let Ok(group) =
                                        r::get_workspaces_id_team_skills(&k.space).send(&api).await
                                {
                                    add_team_skills(
                                        &mut menu.skills,
                                        group.skills.unwrap_or_default(),
                                    );
                                }
                                menu.presets(
                                    &serde_json::json!(workspace.ok().and_then(|v| v.presets)),
                                    "Workspace preset",
                                );
                                menu.presets(
                                    &serde_json::json!(account.ok().and_then(|v| v.presets)),
                                    "Account preset",
                                );
                                Some(Update::Suggestions(k, menu))
                            });
                        } else {
                            use client::live::DetailRead;
                            let detail =
                                match r::get_teams_team_id_tasks_task_id(&state.team, &k.id)
                                    .send(api)
                                    .await
                                {
                                    Ok(detail) => detail,
                                    Err(e) => {
                                        let _ = out
                                            .send(Update::TaskRead(
                                                k,
                                                Some(DetailRead::failure(&e)),
                                            ))
                                            .await;
                                        continue;
                                    }
                                };
                            let Some(t) = detail.task else {
                                let _ = out.send(Update::TaskRead(k, Some(DetailRead::Gone))).await;
                                continue;
                            };
                            let plan = detail.plan.map(|v| {
                                crate::conversation::plan::Plan::parse(
                                    v.content.as_deref().unwrap_or_default(),
                                )
                            });
                            let _ = out.send(Update::Plan(k.clone(), plan)).await;
                            let mut messages = vec![records::message(r::Message {
                                by_user_id: t.created_by_user_id,
                                text: t.body,
                                attachments: t.attachments,
                                ..Default::default()
                            })];
                            messages.extend(
                                t.messages
                                    .unwrap_or_default()
                                    .into_iter()
                                    .map(records::message),
                            );
                            links.replace(0, &messages, &[]);
                            let groups = links.resolve(&k.id, api, &mut names, &mut requested);
                            let _ = out.send(Update::Links(k.clone(), groups)).await;
                            let _ = out
                                .send(Update::Feed(
                                    k.clone(),
                                    0,
                                    messages,
                                    t.tool_calls
                                        .unwrap_or_default()
                                        .into_iter()
                                        .map(Arc::new)
                                        .collect(),
                                ))
                                .await;
                            let _ = out
                                .send(Update::TaskRead(k, Some(DetailRead::Loaded)))
                                .await;
                        }
                    }
                }
                Command::Workspace(serial, id, request) => {
                    if matches!(request, WorkspaceRequest::Open(_)) {
                        live.reload();
                    }
                    let reply = request.send(api, &id).await;
                    match reply {
                        Err(Error::Expired) => break,
                        Ok(
                            WorkspaceReply::Forked(_)
                            | WorkspaceReply::Merged(..)
                            | WorkspaceReply::Restored,
                        ) => live.reload(),
                        _ => {}
                    }
                    let _ = out.send(Update::Workspace(serial, reply)).await;
                }
                Command::Change(key, change) => {
                    match crate::shell::actions::submit(api, &key, change).await {
                        Err(Error::Expired) => break,
                        Ok(path) => {
                            live.reload();
                            if let Some(path) = path {
                                let _ = out.send(Update::Changed(key, path)).await;
                            }
                        }
                        Err(e) => {
                            let _ = out.send(Update::Notice(e.to_string())).await;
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
                                None => {
                                    Update::Notice("No terminal session in this workspace".into())
                                }
                            }
                        }
                        Err(Error::Expired) => break,
                        Err(e) => Update::Notice(e.to_string()),
                    };
                    let _ = out.send(result).await;
                }
                Command::CardMedia(key, id, sender) => {
                    let api = api.clone();
                    let team = state.team.clone();
                    identities.spawn(async move {
                        if !sender.is_closed()
                            && let Ok(bytes) = attachment_bytes(&api, &team, &key, &id).await
                        {
                            let _ = sender.try_send(bytes);
                        }
                        None
                    });
                }
                Command::File(key, request, file) => {
                    let bytes = attachment_bytes(api, &state.team, &key, &file.id).await;
                    let result = match bytes {
                        Ok(bytes) => Update::Preview(
                            key,
                            request,
                            crate::attachment::open(file.filename, &file.mime, bytes).with_link(
                                if state.team.is_empty() {
                                    file.url
                                } else {
                                    None
                                },
                            ),
                        ),
                        Err(Error::Http(404, _)) => {
                            Update::Preview(key, request, crate::attachment::Display::Unavailable)
                        }
                        Err(e) => Update::Notice(e.to_string()),
                    };
                    let _ = out.send(result).await;
                }
                Command::Queued(ref key, ..) => {
                    let k = key.clone();
                    let result = post(api, cmd).await;
                    if matches!(result, Err(Error::Expired)) {
                        break;
                    }
                    if result.is_ok() && state.current.as_ref() == Some(&k) {
                        live.open_task(&k.space, &k.id);
                    }
                    let _ = out
                        .send(Update::QueueResult(k, result.err().map(|e| e.to_string())))
                        .await;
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
                        Ok(()) => {
                            if configure {
                                let _ = out.send(Update::Configured(k.clone(), None)).await;
                            }
                            live.reload();
                            if state.current.as_ref() == Some(&k) {
                                live.open_task(&k.space, &k.id);
                            }
                            if handoff {
                                let _ = out.send(Update::HandedOff(k.clone())).await;
                            }
                            if let Some(value) = yolo {
                                let _ = out.send(Update::Yolo(k.clone(), value)).await;
                            }
                            if let Some(agent) = start
                                && let Err(e) = start_agent(api, &k.space, &agent).await
                            {
                                let _ = out
                                    .send(Update::Notice(format!(
                                        "Task handed over. {}",
                                        match e {
                                            Error::Invalid(reason) => reason.to_owned(),
                                            _ => e.to_string(),
                                        }
                                    )))
                                    .await;
                            }
                        }
                        Err(Error::Expired) => break,
                        Err(e) if configure => {
                            let _ = out.send(Update::Configured(k, Some(e.to_string()))).await;
                        }
                        Err(e) => {
                            let _ = out
                                .send(Update::Failed(handoff.then_some(k), if verdict {"Not sent: the server could not take your answer. Please answer again.".into()}else{e.to_string()}))
                                .await;
                        }
                    }
                }
                _ => {}
            },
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
pub(crate) fn uploads(paths: Vec<PathBuf>) -> Result<Vec<r::Attachment>> {
    encode_files(paths.into_iter().map(Upload::File).collect())
}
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
                    return Ok(r::Attachment {
                        id: Some(format!("file{i}")),
                        filename: Some(filename),
                        mime_type: Some(mime),
                        data: Some(data.to_string()),
                        ..Default::default()
                    })
                    .inspect(|_| remaining -= size as u64);
                }
                Upload::Pasted(image) => {
                    if image.bytes.len() as u64 > remaining {
                        return Err(Error::TooLarge);
                    }
                    (
                        STANDARD.encode(&image.bytes),
                        image.format.mime_type(),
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
                    (STANDARD.encode(&data), mime, data.len())
                }
            };
            remaining -= size as u64;
            Ok(r::Attachment {
                id: Some(format!("file{i}")),
                filename: Some(filename),
                mime_type: Some(mime.into()),
                data: Some(bytes),
                ..Default::default()
            })
        })
        .collect()
}
fn running(s: &r::SessionView) -> bool {
    matches!(s.status.as_deref(), Some("starting" | "running"))
}
fn terminal_for(sessions: Vec<r::SessionView>, agent: &str) -> Option<String> {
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
) -> Result<()> {
    r::post_workspaces_id_tasks_task_id_respond(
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
    Ok(())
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

pub(crate) async fn post(api: &Api, cmd: Command) -> Result<()> {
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
        Command::Queued(k, text, paths, id) => reply(api, &k, text, paths, id).await?,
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

#[cfg(test)]
mod tests {
    use super::*;
    use client::live;
    use serde_json::json;

    fn frame() -> Frame {
        let mut frame = Frame {
            state: Default::default(),
            events: vec![],
            errors: vec![],
        };
        let workspace = r::Workspace {
            id: Some("w".into()),
            name: Some("North".into()),
            ..Default::default()
        };
        frame
            .state
            .workspaces
            .insert("w".into(), Arc::new(workspace));
        let mut thread = live::Thread::default();
        thread.task = r::Task {
            id: Some("t".into()),
            workspace_id: Some("w".into()),
            status: Some("notstarted".into()),
            body: Some("Observe".into()),
            assignee: Some("agent".into()),
            ..Default::default()
        };
        frame.state.tasks.insert("t".into(), Arc::new(thread));
        frame
    }

    #[test]
    fn patch_ignores_unrelated_and_transient_changes() {
        let old = frame();
        let mut new = frame();
        new.state = old.state.clone();
        let key = Key::from_path("/tasks/active/w/t").unwrap();
        assert!(!feed_changed(&old, &new, &key));
        new.state.changed.insert("t".into());
        Arc::make_mut(new.state.tasks.get_mut("t").unwrap()).unread += 1;
        assert!(patch(&old, &new).is_empty());
        Arc::make_mut(new.state.tasks.get_mut("t").unwrap())
            .task
            .title = Some("new".into());
        assert!(feed_changed(&old, &new, &key));
        assert_eq!(patch(&old, &new)[0].1.as_ref().unwrap().title, "new");
        new.state.tasks.remove("t");
        assert!(patch(&old, &new)[0].1.is_none());
    }

    #[test]
    fn overview_prefers_running_task_but_reports_urgent_activity() {
        let item = |tasks: serde_json::Value, counts: serde_json::Value| {
            records::overview(
                serde_json::from_value(json!({"workspaceId":"w","tasks":tasks,"counts":counts}))
                    .unwrap(),
            )
            .unwrap()
        };
        let mut state = Stream::default();
        state.overview = Some(HashMap::from([item(
            json!([{"status":"blocked","id":"b"},{"status":"ongoing","id":"a"},{"status":"ongoing","id":"z"}]),
            json!({"blocked":1,"ongoing":2,"queued":3}),
        )]));
        let mut board = state.board(&frame());
        assert_eq!(board.spaces[0].queued, 3);
        assert_eq!(
            board.spaces[0].overview.as_ref().unwrap().activity,
            Some(ui::theme::Tone::Blocked)
        );
        let row = board.families()[0].1[0];
        assert_eq!(row.1.unwrap().key.id, "a");
        assert_eq!(row.2, ui::theme::Tone::Stalled);
        for (status, expected) in [
            ("notstarted", Some("first")),
            ("completed", Some("first")),
            ("rejected", None),
        ] {
            board.spaces[0].overview = Some(
                item(
                    json!([{"status":status,"id":"first"},{"status":status,"id":"last"}]),
                    json!({"pending":1}),
                )
                .1,
            );
            board.spaces[0].parent.clear();
            assert!(board.families()[0].1[0].1.is_none());
            board.spaces[0].parent = "p".into();
            let row = board.families()[0].1[0];
            assert_eq!(row.1.map(|t| t.key.id.as_str()), expected);
            assert_eq!(row.2, ui::theme::Tone::Pending);
        }
    }
    #[test]
    fn live_counts_and_slash_commands() {
        let mut f = frame();
        let mut s = Stream::default();
        Arc::make_mut(f.state.workspaces.get_mut("w").unwrap())
            .additional
            .insert(
                "agentCommands".into(),
                json!({"commands":[{"name":"review"},"/reset"]}),
            );
        let board = s.board(&f);
        assert_eq!(board.spaces[0].queued, 1);
        let k = &board.tasks[0].key;
        assert_eq!(
            board.candidates(k, &["/review".into(), "/test".into()]),
            ["/review", "/reset", "/test"]
        );
        f.events.clear();
        Arc::make_mut(f.state.tasks.get_mut("t").unwrap())
            .task
            .assignee = Some("human".into());
        let board = s.board(&f);
        assert_eq!(board.spaces[0].queued, 0);
        assert!(board.tasks[0].pending);
        assert_eq!(board.spaces[0].commands, ["/review", "/reset"]);
    }

    #[test]
    fn feed_only_replaces_changed_suffix() {
        let mut f = frame();
        let mut s = Stream::default();
        assert!(s.feed(&f).is_none());
        s.current = Key::from_path("/tasks/active/w/t");
        let Some(Update::Feed(_, 0, m, _)) = s.feed(&f) else {
            panic!()
        };
        assert_eq!(m[0].text, "Observe");
        let t = Arc::make_mut(f.state.tasks.get_mut("t").unwrap());
        t.messages.insert(
            "1".into(),
            Arc::new(r::Message {
                id: Some("1".into()),
                text: Some("Clear".into()),
                ..Default::default()
            }),
        );
        t.message_order.insert(("now".into(), "1".into()), ());
        let Some(Update::Feed(_, 1, m, _)) = s.feed(&f) else {
            panic!()
        };
        assert_eq!(m[0].text, "Clear");
        assert!(matches!(s.feed(&f),Some(Update::Feed(_,2,m,_)) if m.is_empty()));
        Arc::make_mut(f.state.tasks.get_mut("t").unwrap()).task.body = Some("Edited".into());
        assert!(matches!(s.feed(&f),Some(Update::Feed(_,0,m,_)) if m.len()==2));
        s.team = "team".into();
        assert!(s.feed(&f).is_none());
    }

    #[test]
    fn upload_reads_selected_file_and_rejects_directories() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        assert!(uploads(vec![root.clone()]).is_err());
        let path = root.join("Cargo.toml");
        let files = uploads(vec![path.clone()]).unwrap();
        assert_eq!(files[0].filename.as_deref(), Some("Cargo.toml"));
        assert_eq!(
            STANDARD.decode(files[0].data.as_ref().unwrap()).unwrap(),
            std::fs::read(path).unwrap()
        );
    }
}

#[tokio::test]
#[ignore = "requires a disposable pinned server with password login"]
async fn pinned_reauthentication() -> Result<()> {
    let root = std::env::temp_dir().join(format!("login-{}", getrandom::u64().unwrap()));
    let mut profiles = Profiles::open(root.clone())?;
    let url = std::env::var("CLIENT_TEST_SERVER").unwrap();
    let password = std::env::var("CLIENT_TEST_TOKEN").unwrap();
    let mut first = None;
    for index in 0..2 {
        if index > 0 {
            profiles.add("Other")?;
        }
        profiles.choose(&url).await?;
        let session = profiles.active()?;
        assert_ne!(first.as_ref(), Some(&session.id));
        first = Some(session.id.clone());
        let user = session.password(&password).await?;
        r::post_auth_logout().send(&session.api).await?;
        assert!(matches!(profiles.identify().await, Err(Error::Expired)));
        assert_eq!(session.password(&password).await?.id, user.id);
        session.sign_out().await?;
    }
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires a disposable pinned server and an echo agent that holds a tool call until Stop"]
async fn pinned_turn() -> Result<()> {
    use crate::shell::actions::{Change, submit};
    let api = Api::new(&std::env::var("CLIENT_TEST_SERVER").unwrap())?;
    r::post_auth_root_login(&Default::default())
        .json(&serde_json::json!({"rootToken":std::env::var("CLIENT_TEST_TOKEN").unwrap()}))
        .send(&api)
        .await?;
    let k = Key {
        space: std::env::var("CLIENT_TEST_SPACE").unwrap(),
        id: std::env::var("CLIENT_TEST_TASK").unwrap(),
    };
    let live = Live::start(api.clone())?;
    let mut events = live.subscribe();
    live.open_task(&k.space, &k.id);
    let mut stream = Stream {
        current: Some(k.clone()),
        ..Default::default()
    };
    post(
        &api,
        Command::Queued(
            k.clone(),
            "Read samples".into(),
            vec![],
            "read-samples".into(),
        ),
    )
    .await?;
    let mut draft = false;
    let mut tool = false;
    tokio::time::timeout(std::time::Duration::from_secs(12), async {
        while let Some(frame) = events.recv().await {
            if let Some(Update::Feed(_, _, messages, calls)) = stream.feed(&frame) {
                draft |= messages
                    .iter()
                    .any(|m| m.metadata["type"] == "draft" && !m.text.is_empty());
                tool |= calls.iter().any(|c| c.status.as_deref() == Some("running"));
                if draft && tool {
                    break;
                }
            }
        }
    })
    .await
    .ok();
    submit(&api, &k, Change::Stop).await?;
    assert!(draft && tool, "draft {draft}, tool {tool}");
    post(
        &api,
        Command::Configure(
            k.clone(),
            Pick {
                agent: "observatory".into(),
                model: "small".into(),
                effort: "low".into(),
                ..Default::default()
            },
        ),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
pub(crate) async fn offline_board() -> Result<(Key, Board, Update)> {
    let api = Api::new(&std::env::var("CLIENT_TEST_SERVER").unwrap())?;
    r::post_auth_root_login(&Default::default())
        .json(&serde_json::json!({"rootToken":std::env::var("CLIENT_TEST_TOKEN").unwrap()}))
        .send(&api)
        .await?;
    let key = Key {
        space: std::env::var("CLIENT_TEST_SPACE").unwrap(),
        id: std::env::var("CLIENT_TEST_TASK").unwrap(),
    };
    let live = Live::start(api)?;
    let mut events = live.subscribe();
    live.open_task(&key.space, &key.id);
    let mut stream = Stream {
        current: Some(key.clone()),
        ..Default::default()
    };
    tokio::time::timeout(std::time::Duration::from_secs(12), async {
        while let Some(frame) = events.recv().await {
            if frame.state.workspaces.contains_key(&key.space)
                && frame
                    .state
                    .tasks
                    .get(&key.id)
                    .is_some_and(|t| !t.transitions.is_empty())
                && let Some(feed) = stream.feed(&frame)
            {
                return Ok((key, stream.board(&frame), feed));
            }
        }
        panic!("Live stream ended before task detail")
    })
    .await
    .expect("Missing workspace or state transitions")
}
