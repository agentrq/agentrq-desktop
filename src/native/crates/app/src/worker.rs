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
use std::{collections::HashMap, sync::Arc};

use crate::shell::workspace_menu::{Reply as WorkspaceReply, Request as WorkspaceRequest};

mod responses;
pub(crate) use responses::destination;
pub use responses::preview;
use responses::terminal_for;
pub(crate) use responses::{encode_files, launchable, post, start_agent};
mod profile_reads;
use profile_reads::ProfileReads;
mod dispatch;
mod files;
mod online;
pub(crate) mod titles;
use online::online;
#[cfg(test)]
#[path = "worker/tests.rs"]
mod loop_tests;
mod session;
pub(crate) use session::UNREACHABLE;
#[cfg(test)]
pub(crate) use session::login_error;
use session::run;

/// Requests from the UI. Login secrets, invitation tokens and message bodies
/// must never be logged or exposed through a derived Debug implementation.
pub enum Command {
    ProbeMaintenance(String, serde_json::Value),
    People(Key),
    RefreshProfiles,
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
    /// Server URL and password or root token.
    Login(String, String),
    /// Server URL and provider or invitation.
    Browser(String, String),
    Activate(String),
    Add,
    CancelAdd,
    Remove(String),
    Logout,
    /// The account was deleted, so there is nobody left to be signed in.
    AccountGone,
    Page(String, usize),
    Open(Option<Key>),
    /// Personal conversations with replies waiting off screen.
    WatchQueues(std::collections::HashSet<Key>),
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
    ResolveWorkspace(String),
    MergedWorkspace(String, String),
    ReloadWorkspaces,
    Teams,
    Team(String),
    Status(Key, String),
    Terminal(Key, String, u64),
}
impl Command {
    /// Whether this means the same whoever is signed in. Anything else is
    /// about the account it was asked in, and must not reach another.
    pub(crate) fn names_no_account(&self) -> bool {
        matches!(
            self,
            Self::ProbeMaintenance(..)
                | Self::Picture(..)
                | Self::Login(..)
                | Self::Browser(..)
                | Self::Activate(..)
                | Self::Add
                | Self::CancelAdd
                | Self::Remove(..)
        )
    }
}
/// UI events for the active profile. The sign-in handoff contains private data.
pub enum Update {
    TitleInbox(titles::Inbox),
    /// Whether the chat shows tool calls on this device.
    ShowTools(bool),
    ResolvedWorkspace(String, Option<String>),
    RetryProbe,
    Maintenance(Option<r::MaintenanceNotice>),
    Banners(crate::shell::Banners),
    CheckMachine,
    StreamToast(ui::overlay::Toast),
    /// Workspace ID, previous connection, current connection and mute state.
    Presence(String, Option<bool>, bool, bool),
    People(Vec<r::GetWorkspacesIdTasksTaskIdPeopleReplyPeopleItem>),
    Picture((String, String), Option<Arc<gpui::RenderImage>>),
    Workspace(u64, Result<WorkspaceReply>),
    #[cfg(feature = "voice")]
    VoiceLanguages(HashMap<String, String>),
    /// Source address, destination workspace and whether a send confirmed it.
    TaskMoved(Key, String, bool),
    QueueResult(Key, Option<String>),
    /// The message cannot be delivered as it is, however often it is sent.
    QueueRefused(Key, String),
    Changed(Key, String),
    Profiles(String, Vec<client::profiles::Profile>, bool),
    CanCancel(bool),
    Identity(String, client::identity::Account),
    ProfileExpired(String),
    Removed(String),
    Browser(guest::SignIn),
    LoginEnded(Option<String>),
    /// User ID, name, scoped API, profile ID, drafts, landing page, add-ons and links.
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
    /// Follows [Self::SignedOut]. Dropped once that was handled, so the worker
    /// knows that the window writes nothing more of that person's.
    Released(Sender<()>),
    /// The server did not end the session, so the person is still signed in.
    StillSigned,
    Clock(String),
    /// Personal history at the requested address, before releasing the queue.
    RecoverDrafts(Key),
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
    AnswerRefused(Key, String, String),
    Failed(Option<Key>, String),
    Preview(
        Key,
        u64,
        std::result::Result<crate::attachment::Display, &'static str>,
    ),
    Notice(String),
    /// What became of a change its screen waits for.
    Answered(Key, crate::shell::actions::Change, Result<()>),
}
pub(crate) async fn resolve_workspace(api: &Api, id: String) -> Update {
    let into = r::get_workspaces_id(&id)
        .send(api)
        .await
        .ok()
        .and_then(|reply| reply.workspace?.id);
    Update::ResolvedWorkspace(id, into)
}

/// Start the profile worker on its own thread. UI commands never wait for
/// capacity. Updates apply backpressure until the window drains them.
/// A failed update send means the window has gone away.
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
/// Keep a definite refusal for manual recovery. A transient failure or
/// missing answer can still be retried under the original message key.
fn delivery(key: Key, result: Result<()>) -> Update {
    match result {
        Ok(()) => Update::QueueResult(key, None),
        Err(e) if e.archived_message().is_some() => Update::QueueRefused(key, e.to_string()),
        Err(
            e @ (Error::Http(400 | 413 | 422, _)
            | Error::TooLarge
            | Error::Invalid(_)
            | Error::Io(_)),
        ) => Update::QueueRefused(key, e.to_string()),
        Err(e) => Update::QueueResult(key, Some(e.to_string())),
    }
}
#[test]
fn only_a_final_refusal_gives_a_message_up() {
    let key = || Key::from_path("/tasks/active/w/t").unwrap();
    let null = || serde_json::Value::Null;
    for e in [
        Error::Http(400, null()),
        Error::Http(413, null()),
        Error::Http(422, null()),
        Error::TooLarge,
        std::io::Error::from(std::io::ErrorKind::NotFound).into(),
    ] {
        assert!(matches!(delivery(key(), Err(e)), Update::QueueRefused(..)));
    }
    for e in [
        Error::Http(403, null()),
        Error::Http(409, null()),
        Error::Http(429, null()),
        Error::Http(500, null()),
        Error::Timeout,
    ] {
        assert!(matches!(
            delivery(key(), Err(e)),
            Update::QueueResult(_, Some(_))
        ));
    }
    assert!(matches!(
        delivery(key(), Ok(())),
        Update::QueueResult(_, None)
    ));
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
    records::list_messages(
        &mut t,
        thread
            .message_order
            .iter()
            .rev()
            .filter_map(|((_, id), _)| thread.messages.get(id).map(|m| m.as_ref())),
    );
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
            && [draft.text.as_ref(), draft.thought.as_ref()]
                .into_iter()
                .flatten()
                .any(|s| !s.is_empty())
        {
            next.push(Arc::new(r::Message {
                id: Some(format!("draft-{}", draft.turn.unwrap_or_default())),
                sender: Some("agent".into()),
                metadata: Some(serde_json::json!({"type":"draft","thought":draft.thought})),
                text: draft.text.clone(),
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

/// The team skills a workspace's agents load, as in the web: those on, and not
/// losing to a skill of the same name.
fn add_team_skills(menu: &mut Suggestions, skills: Vec<r::TeamWorkspaceSkill>) {
    for skill in skills {
        if skill.on == Some(true)
            && skill.clash != Some(true)
            && let Some(name) = skill.name.filter(|name| !name.is_empty())
        {
            let command = records::slash(&name);
            if !menu.skills.contains(&command) {
                let description = skill.description.unwrap_or_default();
                let hint = ui::editor::TEAM_SKILL;
                menu.details
                    .insert(command.clone(), (description, hint.into()));
                menu.skills.push(command)
            }
        }
    }
}

#[test]
fn only_enabled_non_conflicting_team_commands() {
    let mut menu = Suggestions::default();
    menu.skills.push("/clean".into());
    let skills=serde_json::from_str(r#"[{"name":"clean","on":true},{"name":"run","on":true,"description":"Runs it"},{"name":"stop","on":false},{"name":"other","on":true,"clash":true},{"name":"","on":true}]"#).unwrap();
    add_team_skills(&mut menu, skills);
    assert_eq!(menu.skills, ["/clean", "/run"]);
    assert_eq!(
        menu.details["/run"],
        ("Runs it".into(), ui::editor::TEAM_SKILL.into())
    );
    assert!(!menu.details.contains_key("/clean"));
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
        (from..from+50).map(|index|serde_json::from_value(serde_json::json!({"id":index.to_string(),"workspaceId":"w","owner":{"name":"Ola"},"agentModel":"Opus","agentEffort":"High"})).unwrap()).collect()
    };
    assert!(append_team_page(&mut tasks, &mut seen, batch(0)).unwrap());
    assert!(append_team_page(&mut tasks, &mut seen, batch(49)).unwrap());
    assert!(!append_team_page(&mut tasks, &mut seen, batch(49)).unwrap());
    assert_eq!(tasks.len(), 99);
    assert_eq!(tasks[98].owner, "Ola");
    assert_eq!(tasks[98].agent_model, "Opus");
    assert_eq!(tasks[98].agent_effort, "High");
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
    profiles: &mut Profiles,
    reads: &mut ProfileReads,
    session: &Session,
    rx: &Receiver<Command>,
    out: &Sender<Update>,
    mut local: Option<client::local::Local>,
) -> Option<Command> {
    let mut notices = session.api.page_notices();
    loop {
        let cmd = tokio::select! {
            Ok(()) = notices.changed() => {
                let notice = notices.borrow_and_update().clone();
                if let Some(client::api::PageNotice::Maintenance(value)) = notice {
                    wait_for_service(&session.api, serde_json::json!({"maintenance":value}), out).await;
                }
                continue;
            }
            Some(result) = reads.jobs.join_next() => {
                reads.publish(result, profiles, out).await;
                continue;
            }
            cmd = rx.recv() => cmd.ok()?,
        };
        match cmd {
            Command::RefreshProfiles => reads.refresh(profiles, true),
            Command::Picture(key) => reads.picture(key),
            Command::Logout | Command::AccountGone => {
                if session::sign_out(session, &cmd, out).await {
                    return Some(cmd);
                }
            }
            Command::Activate(_) | Command::Add => return Some(cmd),
            Command::Open(_) => match r::get_auth_user().send(&session.api).await {
                Ok(user) => {
                    let banners = crate::shell::Banners::from_user(&user);
                    if banners.pages.is_empty() {
                        return Some(Command::Activate(session.id.clone()));
                    }
                    let _ = out.send(Update::Banners(banners)).await;
                }
                Err(Error::Expired) => return None,
                Err(_) => eprintln!("Could not refresh account access"),
            },
            Command::Device(values) => {
                if let Some(local) = &mut local
                    && device::update(local, values).is_err()
                {
                    eprintln!("Could not save local device settings");
                }
            }
            // Board commands are unavailable while the account is restricted.
            _ => {}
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
pub(crate) async fn ensure_joined_account(api: Api, moved: Option<&str>) -> Result<bool> {
    // An archived workspace is a deliberate choice. A failed or incomplete
    // listing is not evidence that this account is empty.
    let found = r::get_workspaces()
        .query("archived", true)
        .send(&api)
        .await?;
    if found.workspaces.is_some_and(|spaces| {
        spaces.iter().all(|w| {
            moved.is_some_and(|id| {
                w.id.as_deref() == Some(id) || w.fork_of_id.as_deref() == Some(id)
            })
        })
    }) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use client::live;
    use serde_json::json;
    use std::path::PathBuf;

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
        let mut state = Stream {
            overview: Some(HashMap::from([item(
                json!([{"status":"blocked","id":"b"},{"status":"ongoing","id":"a"},{"status":"ongoing","id":"z"}]),
                json!({"blocked":1,"ongoing":2,"queued":3}),
            )])),
            ..Default::default()
        };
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
        Arc::make_mut(f.state.tasks.get_mut("t").unwrap()).draft =
            Some(r::TaskDetailEnvelopeAgentDraft {
                turn: Some(1),
                thought: Some("Checking.".into()),
                ..Default::default()
            });
        let Some(Update::Feed(_, 2, rows, _)) = s.feed(&f) else {
            panic!()
        };
        assert!(rows[0].text.is_empty());
        assert_eq!(rows[0].metadata["thought"], "Checking.");
        s.team = "team".into();
        assert!(s.feed(&f).is_none());
    }

    #[test]
    fn stored_upload_keeps_its_bytes_and_position_after_a_local_file() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let files = encode_files(vec![
            Upload::File(path),
            Upload::Stored {
                name: "note.txt".into(),
                mime: "text/plain".into(),
                data: "SGk=".into(),
            },
        ])
        .unwrap();
        assert_eq!(files[1].id.as_deref(), Some("file1"));
        assert_eq!(files[1].filename.as_deref(), Some("note.txt"));
        assert_eq!(files[1].mime_type.as_deref(), Some("text/plain"));
        assert_eq!(files[1].data.as_deref(), Some("SGk="));
    }

    #[test]
    fn upload_reads_selected_file_and_rejects_directories() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        assert!(encode_files(vec![Upload::File(root.clone())]).is_err());
        let path = root.join("Cargo.toml");
        let files = encode_files(vec![Upload::File(path.clone())]).unwrap();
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
        session.sign_out(false).await?;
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
