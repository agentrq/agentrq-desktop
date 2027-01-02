// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Background stream and immutable, structurally shared snapshots.
//! Keep one Live per signed-in account. Subscribe once per screen, call
//! open_task for detail and mark_read when the corresponding thread is seen.
//! The worker never calls a view, even when reconnecting or decoding history.
use crate::{
    api::{Api, Error, Result},
    routes::{self, Message, Task, ToolCall, Workspace},
    sse,
};
use imbl::{HashMap, HashSet, OrdMap};
use serde::Deserialize;
use serde_json::Value;
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::mpsc,
    time::{Instant, sleep, sleep_until, timeout},
};

/// One ordered server event, including its original JSON payload.
#[derive(Debug, Clone, Deserialize)]
pub struct Event {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub payload: Value,
    #[serde(rename = "teamId")]
    pub team: Option<String>,
    pub sequence: Option<u64>,
}
type Plan = routes::GetWorkspacesIdTasksTaskIdPlanReplyPlan;

/// A task with indexed history and delivery state for one account.
#[derive(Clone, Default)]
pub struct Thread {
    /// Scalars only. Relations live in separate indexes, so updating one tool
    /// call never copies the message history.
    pub task: Task,
    /// Address from the detail response itself, independent of newer list rows.
    pub detail_workspace: Option<String>,
    pub draft: Option<routes::TaskDetailEnvelopeAgentDraft>,
    pub plan: Option<Plan>,
    pub blocked_by: Vec<routes::TaskBlocker>,
    pub blocks: Vec<routes::TaskBlocker>,
    pub pano_docs: Vec<routes::TaskDetailEnvelopePanoDocsItem>,
    pub transitions: Vec<routes::TaskStateTransition>,
    draft_revision: u64,
    pub messages: HashMap<String, Arc<Message>>,
    pub calls: HashMap<String, Arc<ToolCall>>,
    /// Chronological indexes by (createdAt, id).
    pub message_order: OrdMap<(String, String), ()>,
    pub call_order: OrdMap<(String, String), ()>,
    pub unread: usize,
    /// Sent but waiting for the agent, plus this device's unsent queue.
    pub queued: usize,
    local_queue: usize,
    given: HashSet<String>,
}
/// A time to order by. The server writes UTC and trims a fraction's trailing
/// zeros, so with its `Z` a shorter time would sort after a longer one.
fn stamp(time: &Option<String>) -> &str {
    time.as_deref().unwrap_or_default().trim_end_matches('Z')
}

/// A first notification carries the entire history. Only timestamps after
/// the second newest count, including when the two newest timestamps tie.
fn previous_stamp(messages: &[Message]) -> Option<&str> {
    let mut newest = None;
    let mut previous = None;
    for message in messages {
        let time = Some(stamp(&message.created_at));
        if time >= newest {
            previous = newest;
            newest = time;
        } else {
            previous = previous.max(time);
        }
    }
    previous
}

impl Thread {
    fn draft_frame(&mut self, frame: &Value, revision: u64) {
        self.draft_revision = revision;
        if frame["done"] == true {
            self.draft = None;
            return;
        }
        let Some(turn) = frame["turn"].as_i64() else {
            return;
        };
        if frame["full"] == true {
            // An invalid full frame clears the draft. Deltas have no base until
            // another full frame arrives.
            self.draft = Deserialize::deserialize(frame).ok();
        } else if let Some(d) = &mut self.draft
            && d.turn == Some(turn)
        {
            let text = d.text.get_or_insert_default();
            if frame["offset"].as_u64().unwrap_or(0) == text.len() as u64 {
                text.push_str(frame["text"].as_str().unwrap_or_default());
            }
            d.thought = frame["thought"].as_str().map(str::to_owned);
        }
    }

    fn message(&mut self, mut m: Message, notify: bool) {
        let Some(id) = m.id.clone() else { return };
        if self.given.contains(&id) {
            m.waits_for_agent = Some(false);
            m.not_delivered = Some(false);
        }
        if let Some(old) = self.messages.get(&id) {
            m.agent = m.agent.or_else(|| old.agent.clone());
            m.agent_model = m.agent_model.or_else(|| old.agent_model.clone());
            m.agent_effort = m.agent_effort.or_else(|| old.agent_effort.clone());
            // Consumers reuse the unchanged prefix by Arc identity.
            if old.as_ref() == &m {
                return;
            }
            self.queued -= usize::from(old.waits_for_agent == Some(true));
            self.message_order
                .remove(&(stamp(&old.created_at).to_owned(), id.clone()));
        } else if notify && m.sender.as_deref() == Some("agent") {
            self.unread += 1;
        }
        self.queued += usize::from(m.waits_for_agent == Some(true));
        self.message_order
            .insert((stamp(&m.created_at).to_owned(), id.clone()), ());
        self.messages.insert(id, Arc::new(m));
    }
    fn call(&mut self, c: ToolCall) {
        if let Some(id) = c.id.clone() {
            if let Some(old) = self.calls.get(&id) {
                if old.as_ref() == &c {
                    return;
                }
                self.call_order
                    .remove(&(stamp(&old.created_at).to_owned(), id.clone()));
            }
            self.call_order
                .insert((stamp(&c.created_at).to_owned(), id.clone()), ());
            self.calls.insert(id, Arc::new(c));
        }
    }
    fn merge(&mut self, mut t: Task, notify: bool) {
        let late = t.updated_at.is_some() && stamp(&t.updated_at) < stamp(&self.task.updated_at);
        let messages = t.messages.take().unwrap_or_default();
        // Unread is what is later than the newest held: a task list carries one
        // message, and the first event after it carries the whole history. A
        // task not held yet has one new message, the latest.
        let after = if !notify {
            None
        } else if let Some((at, _)) = self.message_order.keys().next_back() {
            Some(at.clone())
        } else if self.task.id.is_none() {
            previous_stamp(&messages).map(str::to_owned)
        } else {
            None
        };
        for m in messages {
            if !late
                || !m
                    .id
                    .as_ref()
                    .is_some_and(|id| self.messages.contains_key(id))
            {
                let new = after.as_deref().is_none_or(|at| stamp(&m.created_at) > at);
                self.message(m, notify && new)
            }
        }
        for c in t.tool_calls.take().unwrap_or_default() {
            if !late || !c.id.as_ref().is_some_and(|id| self.calls.contains_key(id)) {
                self.call(c)
            }
        }
        if !late {
            t.waiting_on = t.waiting_on.or(self.task.waiting_on);
            t.agent_note = t.agent_note.or_else(|| self.task.agent_note.take());
            t.tool_call_count = t
                .tool_call_count
                .max(self.task.tool_call_count)
                .max(Some(self.calls.len() as i64));
            self.task = t;
        }
    }
}
/// Connection state of the live event stream.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Connecting,
    Online,
    Offline,
    Maintenance,
    Expired,
}
/// Outcome of the most recent task detail read in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DetailRead {
    /// A link from before a task move. Read the history at this address.
    Moved(String),
    DatabaseAway,
    Loaded,
    Gone,
    Failed(String),
}
impl DetailRead {
    /// Distinguish a missing task from a failed read.
    pub fn failure(error: &Error) -> Self {
        match error {
            Error::DatabaseAway => Self::DatabaseAway,
            Error::Http(404, _) => Self::Gone,
            _ => Self::Failed(error.to_string()),
        }
    }
}
/// Per-filter rank for equal timestamps. Outside the current window a live
/// task still sorts by its own timestamps.
pub type PageOrder = HashMap<String, Arc<std::collections::HashMap<String, usize>>>;
/// Immutable account state shared across readers and frames.
#[derive(Clone, Default)]
pub struct Snapshot {
    pub page_order: PageOrder,
    /// Only the current frame's completed reads, keyed by task, excluding superseded requests.
    pub detail_reads: HashMap<String, DetailRead>,
    /// Next server offset by filter. None means the last page was short.
    pub pages: HashMap<String, Option<usize>>,
    /// Candidate task changes since the preceding published frame.
    pub changed: HashSet<String>,
    pub has_archived: bool,
    pub workspaces: HashMap<String, Arc<Workspace>>,
    pub tasks: HashMap<String, Arc<Thread>>,
    pub status: Status,
}
/// A snapshot and the events and errors accumulated since the preceding frame.
pub struct Frame {
    pub state: Snapshot,
    /// Includes transient output and add-on events in arrival order.
    pub events: Vec<Event>,
    pub errors: Vec<Error>,
}
type Sender = mpsc::UnboundedSender<Command>;
/// Ordered frames delivered until the worker exits or this receiver is dropped.
pub type Subscription = mpsc::UnboundedReceiver<Arc<Frame>>;
enum Command {
    Subscribe(mpsc::UnboundedSender<Arc<Frame>>),
    Open(String, String),
    Read(String),
    Closed(String),
    Queue(String, usize),
    Page(String, usize),
    Loaded(String, usize, u64, Result<Vec<Task>>),
    Resync,
    Sync(u64, Result<(bool, Vec<Workspace>, Vec<Window>)>),
    Plan(String, u64, Option<Plan>),
    Located(String, u64, Result<Option<String>>),
    Detail(String, u64, Result<Box<routes::TaskDetailEnvelope>>),
    Connected,
    Down(Error),
    Data(Event),
    Malformed(Error),
    Stop,
}
/// Handle to one account worker. Dropping it stops the stream.
pub struct Live(Sender);
impl Live {
    fn command(&self, command: Command) {
        // A closed receiver means the worker has already stopped.
        let _ = self.0.send(command);
    }

    /// Start a worker that reconciles the entire task list.
    ///
    /// # Errors
    /// Returns the runtime or worker thread creation error.
    pub fn start(api: Api) -> std::io::Result<Self> {
        Self::launch(api, false)
    }
    /// The desktop requests further pages only as the user needs them.
    pub fn paged(api: Api) -> std::io::Result<Self> {
        Self::launch(api, true)
    }
    /// Request another page for a filter, starting at its current offset.
    pub fn page(&self, filter: String, offset: usize) {
        self.command(Command::Page(filter, offset));
    }
    fn launch(api: Api, paged: bool) -> std::io::Result<Self> {
        let (tx, rx) = mpsc::unbounded_channel();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let sender = tx.clone();
        std::thread::Builder::new()
            .name("client-events".into())
            .spawn(move || runtime.block_on(worker(api, sender, rx, paged)))?;
        Ok(Self(tx))
    }
    /// Receive the next snapshot and each subsequent frame.
    pub fn subscribe(&self) -> Subscription {
        let (tx, rx) = mpsc::unbounded_channel();
        self.command(Command::Subscribe(tx));
        rx
    }
    /// Fetch task history and its plan and keep them current until [Self::close_task].
    pub fn open_task(&self, workspace: &str, id: &str) {
        self.command(Command::Open(workspace.into(), id.into()));
    }
    /// Stop refetching a closed thread on each reconciliation.
    pub fn close_task(&self, id: &str) {
        self.command(Command::Closed(id.into()));
    }
    /// Publish Settings::queued after loading, editing or delivering a queue.
    pub fn set_queued(&self, id: &str, n: usize) {
        self.command(Command::Queue(id.into(), n));
    }
    /// Request reconciliation, coalescing requests while a read is in flight.
    pub fn reload(&self) {
        self.command(Command::Resync);
    }
    /// Clear the unread count for a task already in the snapshot.
    pub fn mark_read(&self, id: &str) {
        self.command(Command::Read(id.into()));
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        self.command(Command::Stop);
    }
}

#[derive(Default)]
struct Store {
    state: Snapshot,
    seq: Option<u64>,
    revision: u64,
    touched: HashMap<String, u64>,
    opened: HashMap<String, String>,
    workspace_changes: HashMap<String, u64>,
    reads: HashMap<String, u64>,
    // Only completed, unsuccessful searches in this account.
    missing: HashSet<String>,
    plan_reads: HashMap<String, u64>,
    // The rows loaded for each filter, which a paged client reads again.
    windows: HashMap<String, usize>,
}
impl Store {
    fn frame(&mut self, events: Vec<Event>, errors: Vec<Error>) -> Arc<Frame> {
        let state = self.state.clone();
        self.state.changed.clear();
        self.state.detail_reads.clear();
        Arc::new(Frame {
            state,
            events,
            errors,
        })
    }

    fn thread(&mut self, id: &str) -> &mut Thread {
        self.state.changed.insert(id.into());
        self.touched.insert(id.into(), self.revision);
        Arc::make_mut(self.state.tasks.entry(id.into()).or_default())
    }
    fn event(&mut self, e: &Event) -> serde_json::Result<bool> {
        let mut gap = false;
        if let Some(n) = e.sequence {
            if self.seq.is_some_and(|s| s >= n) {
                return Ok(false);
            }
            gap = self.seq.is_some_and(|s| n > s + 1);
            self.seq = Some(n);
        }
        if e.team.is_some() {
            return Ok(gap);
        }
        let p = &e.payload;
        let id = p["id"].as_str();
        self.revision += 1;
        match e.kind.as_str() {
            "workspaces.changed" => gap = true,
            "agent.connected" | "agent.asking" | "agent.agents" | "agent.models"
            | "agent.effort" | "agent.mode" | "agent.commands" | "agent.noAnswer" => {
                gap |= self.agent_event(&e.kind, p)?;
            }
            "workspace.updated" => {
                if let Some(id) = id {
                    self.workspace_changes.insert(id.into(), self.revision);
                    let mut value = match self.state.workspaces.get(id) {
                        Some(w) => serde_json::to_value(&**w)?,
                        None => serde_json::json!({}),
                    };
                    if let (Some(v), Some(fields)) = (value.as_object_mut(), p.as_object()) {
                        v.extend(fields.clone());
                    }
                    self.state
                        .workspaces
                        .insert(id.into(), Arc::new(serde_json::from_value(value)?));
                }
            }
            "task.deleted" => {
                if let Some(id) = id
                    && self
                        .opened
                        .get(id)
                        .is_none_or(|w| p["workspaceId"].as_str().is_none_or(|old| w == old))
                    && self
                        .state
                        .tasks
                        .get(id)
                        .and_then(|t| t.task.workspace_id.as_ref())
                        .is_none_or(|w| p["workspaceId"].as_str().is_none_or(|old| w == old))
                {
                    self.state.changed.insert(id.into());
                    self.touched.insert(id.into(), self.revision);
                    self.state.tasks.remove(id);
                    self.opened.remove(id);
                    self.reads.remove(id);
                    self.plan_reads.remove(id);
                }
            }
            "task.created" | "task.updated" | "reply.received" | "respond.ack"
            | "status.updated" => {
                if let Some(id) = id {
                    let task = Task::deserialize(p)?;
                    if e.kind == "task.created" {
                        self.missing.remove(id);
                        if !self.opened.contains_key(id) {
                            self.reads.remove(id);
                        }
                    }
                    if e.kind == "task.created"
                        && let Some(into) = task.workspace_id.as_ref().filter(|w| !w.is_empty())
                        && self.opened.get(id).is_some_and(|old| old != into)
                    {
                        // An old GET or resync must not replace the new row.
                        self.opened.remove(id);
                        self.reads.remove(id);
                        self.plan_reads.remove(id);
                    }
                    let notify = self.state.tasks.contains_key(id) || e.kind == "reply.received";
                    self.thread(id).merge(task, notify);
                }
            }
            "taskPlan.updated" => {
                if let Some(id) = p["taskId"].as_str()
                    && self.opened.contains_key(id)
                {
                    self.plan(id, None, Option::<Plan>::deserialize(&p["plan"])?);
                }
            }
            "agent.draft" => {
                if let Some(id) = p["taskId"].as_str()
                    && self.opened.contains_key(id)
                {
                    let rev = self.revision;
                    self.thread(id).draft_frame(p, rev);
                }
            }
            "toolCall.updated" => {
                let c = ToolCall::deserialize(&p["toolCall"])?;
                if let Some(id) = c.task_id.clone() {
                    self.thread(&id).call(c)
                }
            }
            "messages.given" => {
                if let Some(id) = p["taskId"].as_str() {
                    let t = self.thread(id);
                    for key in p["messageIds"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                    {
                        t.given.insert(key.into());
                        if let Some(m) = t.messages.get_mut(key)
                            && (m.waits_for_agent != Some(false) || m.not_delivered != Some(false))
                        {
                            t.queued -= usize::from(m.waits_for_agent == Some(true));
                            let m = Arc::make_mut(m);
                            m.waits_for_agent = Some(false);
                            m.not_delivered = Some(false);
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(gap)
    }
    // Return true when this event needs a fresh workspace list.
    fn agent_event(&mut self, kind: &str, p: &Value) -> serde_json::Result<bool> {
        let Some(id) = p["workspaceId"].as_str() else {
            return Ok(false);
        };
        let Some(workspace) = self.state.workspaces.get_mut(id) else {
            return Ok(true);
        };
        let w = Arc::make_mut(workspace);
        match kind {
            "agent.connected" => {
                w.agent_connected = p["connected"].as_bool();
                if p["agentClient"].is_object() {
                    w.additional
                        .insert("agentClient".into(), p["agentClient"].clone());
                }
                if w.agent_connected == Some(false) {
                    w.agent_asking = Some(false);
                    w.agent_models = None;
                    w.agent_effort = None;
                    // The sidebar keeps the last client's logo. A disconnected
                    // workspace has no attached agents or available commands.
                    for key in ["agents", "agentCommands", "agentMode"] {
                        w.additional.remove(key);
                    }
                }
            }
            "agent.asking" => w.agent_asking = p["asking"].as_bool(),
            "agent.models" => w.agent_models = Some(Deserialize::deserialize(p)?),
            "agent.effort" => w.agent_effort = Some(Deserialize::deserialize(p)?),
            "agent.mode" => {
                w.additional.insert(
                    "agentMode".into(),
                    serde_json::json!({"modes":p["modes"],"currentMode":p["currentMode"]}),
                );
            }
            "agent.commands" => {
                w.additional.insert(
                    "agentCommands".into(),
                    serde_json::json!({"commands":p["commands"]}),
                );
            }
            "agent.agents" => {
                w.agent_supports_stop = p["supportsStop"].as_bool();
                w.agent_ends_turns = p["endsTurns"].as_bool();
            }
            "agent.noAnswer" => {
                w.no_answer_since = p["noAnswerSince"].as_str().map(str::to_owned);
                w.no_answer_task_ids = Deserialize::deserialize(&p["noAnswerTaskIds"])?;
            }
            _ => {}
        }
        if p["agents"].is_array() {
            w.additional.insert("agents".into(), p["agents"].clone());
        }
        self.workspace_changes.insert(id.into(), self.revision);
        Ok(false)
    }

    fn reconcile(&mut self, rev: u64, workspaces: Vec<Workspace>, tasks: Vec<Task>) {
        self.keep(rev, &tasks, false);
        self.merge_page(rev, tasks);
        self.replace_spaces(rev, workspaces);
    }
    // The loaded pages, read again. A task open on screen may be on none of
    // them: its own read says whether it is still there.
    fn refresh(&mut self, rev: u64, windows: Vec<Window>) {
        let mut tasks = Vec::new();
        for w in windows {
            // A window grown since this was asked has its own answer coming.
            if self
                .windows
                .get(&w.filter)
                .is_none_or(|rows| *rows == w.rows)
            {
                self.loaded(w.filter, w.rows, &w.tasks);
            }
            tasks.extend(w.tasks);
        }
        self.keep(rev, &tasks, true);
        self.merge_page(rev, tasks);
    }
    // Forget what a complete answer no longer has, unless it changed since the
    // question or holds messages still queued on this device.
    fn keep(&mut self, rev: u64, tasks: &[Task], keep_open: bool) {
        let ids: HashSet<&str> = tasks.iter().filter_map(|t| t.id.as_deref()).collect();
        let gone: Vec<String> = self
            .state
            .tasks
            .iter()
            .filter(|(id, t)| {
                !ids.contains(id.as_str())
                    && !(keep_open && self.opened.contains_key(*id))
                    && t.local_queue == 0
                    && self.touched.get(*id).is_none_or(|n| *n <= rev)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in gone {
            self.remove(&id);
        }
    }
    fn remove(&mut self, id: &str) {
        self.plan_reads.remove(id);
        self.state.tasks.remove(id);
        self.state.changed.insert(id.into());
    }
    fn loaded(&mut self, filter: String, rows: usize, tasks: &[Task]) {
        let found = tasks.len();
        let order = tasks
            .iter()
            .enumerate()
            .filter_map(|(pos, task)| Some((task.id.clone()?, pos)))
            .collect();
        self.state
            .page_order
            .insert(filter.clone(), Arc::new(order));
        self.state
            .pages
            .insert(filter.clone(), (found == rows).then_some(rows));
        self.windows.insert(filter, rows);
    }
    fn merge_page(&mut self, rev: u64, tasks: Vec<Task>) {
        for task in tasks {
            if let Some(id) = task.id.clone()
                && self.touched.get(&id).is_none_or(|n| *n <= rev)
            {
                self.thread(&id).merge(task, false);
            }
        }
    }
    fn replace_spaces(&mut self, rev: u64, workspaces: Vec<Workspace>) {
        self.state
            .workspaces
            .retain(|id, _| self.workspace_changes.get(id).is_some_and(|n| *n > rev));
        for w in workspaces {
            if let Some(id) = w.id.clone() {
                self.state.workspaces.entry(id).or_insert(Arc::new(w));
            }
        }
    }
    fn fetch(&mut self, api: &Api, tx: &Sender, w: String, id: String) {
        self.revision += 1;
        self.reads.insert(id.clone(), self.revision);
        detail(
            api.clone(),
            tx.clone(),
            w.clone(),
            id.clone(),
            self.revision,
        );
        let rev = self.revision;
        self.plan_reads.insert(id.clone(), rev);
        let (api, tx) = (api.clone(), tx.clone());
        tokio::spawn(async move {
            // An absent or unavailable plan must not fail the history read.
            let plan = routes::get_workspaces_id_tasks_task_id_plan(&w, &id)
                .send(&api)
                .await
                .ok()
                .and_then(|r| r.plan);
            let _ = tx.send(Command::Plan(id, rev, plan));
        });
    }
    // Plan reads run independently of the history. An event (even a removal)
    // invalidates an in-flight plan read without marking the history stale.
    fn plan(&mut self, id: &str, read: Option<u64>, plan: Option<Plan>) {
        if let Some(rev) = read
            && self.plan_reads.get(id) != Some(&rev)
        {
            return;
        }
        if plan.is_none() && !self.state.tasks.contains_key(id) {
            self.plan_reads.remove(id);
            return;
        }
        let t = Arc::make_mut(self.state.tasks.entry(id.into()).or_default());
        if let (Some(old), Some(next)) = (&t.plan, &plan)
            && stamp(&next.updated_at) < stamp(&old.updated_at)
        {
            return;
        }
        self.plan_reads.remove(id);
        t.plan = plan;
        self.state.changed.insert(id.into());
    }
    /// Return the old workspace only when a 404 still needs a list search.
    fn apply_detail(
        &mut self,
        id: &str,
        rev: u64,
        result: Result<Box<routes::TaskDetailEnvelope>>,
    ) -> Result<Option<String>> {
        if self.reads.get(id) != Some(&rev) {
            return Ok(None);
        }
        let mut detail = match result {
            Ok(detail) => detail,
            Err(Error::Http(404, _)) => {
                self.plan_reads.remove(id);
                let old = self.opened.remove(id);
                let known = self
                    .state
                    .tasks
                    .get(id)
                    .and_then(|t| t.task.workspace_id.clone())
                    .filter(|space| !space.is_empty() && Some(space) != old.as_ref());
                if let Some(into) = known {
                    self.state
                        .detail_reads
                        .insert(id.into(), DetailRead::Moved(into));
                } else {
                    self.remove(id);
                    self.state.detail_reads.insert(id.into(), DetailRead::Gone);
                    if old.is_some() && !self.missing.contains(id) {
                        // Keep the revision until the lookup finishes or is superseded.
                        return Ok(old);
                    }
                }
                self.reads.remove(id);
                return Ok(None);
            }
            Err(error) => {
                self.reads.remove(id);
                self.state
                    .detail_reads
                    .insert(id.into(), DetailRead::failure(&error));
                return Err(error);
            }
        };
        let Some(task) = detail.task.take() else {
            self.reads.remove(id);
            self.state.detail_reads.insert(id.into(), DetailRead::Gone);
            return Err(Error::Invalid("missing task"));
        };
        self.missing.remove(id);
        let address = self
            .opened
            .get(id)
            .filter(|space| {
                task.id.as_deref() == Some(id) && task.workspace_id.as_ref() == Some(space)
            })
            .cloned();
        self.answer(id, rev, task);
        if let Some(t) = self.state.tasks.get_mut(id) {
            let t = Arc::make_mut(t);
            t.detail_workspace = address;
            if t.draft_revision <= rev {
                t.draft = detail.agent_draft;
            }
            t.blocked_by = detail.blocked_by.unwrap_or_default();
            t.blocks = detail.blocks.unwrap_or_default();
            t.pano_docs = detail.pano_docs.unwrap_or_default();
            t.transitions = detail.state_transitions.unwrap_or_default();
        }
        self.state
            .detail_reads
            .insert(id.into(), DetailRead::Loaded);
        Ok(None)
    }

    fn answer(&mut self, id: &str, rev: u64, mut task: Task) {
        if self.reads.get(id) != Some(&rev) {
            return;
        }
        self.reads.remove(id);
        if self.touched.get(id).is_none_or(|n| *n <= rev) {
            self.thread(id).merge(task, false);
        } else if let Some(t) = self.state.tasks.get_mut(id) {
            // A tool event may have won the race against the initial read.
            // Keep its live values and backfill history absent from the event.
            let t = Arc::make_mut(t);
            for m in task.messages.take().unwrap_or_default() {
                if m.id.as_ref().is_some_and(|k| !t.messages.contains_key(k)) {
                    t.message(m, false);
                }
            }
            for c in task.tool_calls.take().unwrap_or_default() {
                if c.id.as_ref().is_some_and(|k| !t.calls.contains_key(k)) {
                    t.call(c);
                }
            }
            if t.task.id.is_none() {
                t.task = task;
            }
        }
    }
}

const PAGE: usize = 10;
fn page_filter(filter: &str) -> (&'static str, &'static str) {
    match filter {
        "completed" => ("status", "completed,rejected"),
        "ongoing" => ("status", "ongoing,blocked"),
        "pending" => ("filter", "pending_approval"),
        "scheduled" => ("status", "cron"),
        "notstarted" => ("status", "notstarted"),
        _ => ("status", "ongoing,blocked,notstarted,cron"),
    }
}
// The first `rows` tasks of a filter. Read from the top each time: a task
// finished since the last page moves those below it up, past an offset.
async fn window(api: &Api, filter: String, rows: usize) -> Result<Window> {
    let tasks = task_pages(api, Some((&filter, rows))).await?;
    Ok(Window {
        filter,
        rows,
        tasks,
    })
}
struct Window {
    filter: String,
    rows: usize,
    tasks: Vec<Task>,
}

// A full reconciliation has neither a filter nor a row limit.
async fn task_pages(api: &Api, window: Option<(&str, usize)>) -> Result<Vec<Task>> {
    let mut tasks = Vec::new();
    let rows = window.map_or(usize::MAX, |(_, rows)| rows);
    while tasks.len() < rows {
        let limit = (rows - tasks.len()).min(50);
        let mut request = routes::get_tasks();
        if let Some((filter, _)) = window {
            let (key, value) = page_filter(filter);
            request = request.query(key, value);
        }
        let page = request
            .query("offset", tasks.len())
            .query("limit", limit)
            .send(api)
            .await?
            .tasks
            .ok_or(Error::Invalid("no task list"))?;
        let short = page.len() < limit;
        tasks.extend(page);
        if short {
            break;
        }
    }
    Ok(tasks)
}

async fn sync(
    api: &Api,
    paged: bool,
    mut loaded: HashMap<String, usize>,
) -> Result<(bool, Vec<Workspace>, Vec<Window>)> {
    let reply = routes::get_workspaces().send(api).await?;
    let has_archived = reply
        .additional
        .get("hasArchived")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let ws = reply.workspaces.ok_or(Error::Invalid("no workspaces"))?;
    if paged {
        loaded.entry("active".into()).or_insert(PAGE);
        let mut windows = Vec::with_capacity(loaded.len());
        for (filter, rows) in loaded {
            windows.push(window(api, filter, rows).await?);
        }
        return Ok((has_archived, ws, windows));
    }
    let tasks = task_pages(api, None).await?;
    let all = Window {
        filter: String::new(),
        rows: 0,
        tasks,
    };
    Ok((has_archived, ws, vec![all]))
}
// Unfiltered tasks are ordered by creation, so an old conversation can
// be far down the list even just after moving. Mixed statuses use activity
// within priority groups. Keep the restarted (notstarted) group separate
// so busy agents cannot crowd it out. Never walk the whole account.
async fn locate(api: &Api, old: &str, id: &str) -> Result<Option<String>> {
    for statuses in [
        "ongoing,blocked,cron",
        "notstarted,completed,rejected,paused",
    ] {
        let page = routes::get_tasks()
            .query("status", statuses)
            .query("limit", 50)
            .send(api)
            .await?
            .tasks
            .ok_or(Error::Invalid("no task list"))?;
        if let Some(task) = page.into_iter().find(|t| t.id.as_deref() == Some(id)) {
            return Ok(task.workspace_id.filter(|s| !s.is_empty() && s != old));
        }
    }
    Ok(None)
}

fn detail(api: Api, tx: Sender, w: String, id: String, rev: u64) {
    tokio::spawn(async move {
        let result = routes::get_workspaces_id_tasks_task_id(&w, &id)
            .send(&api)
            .await
            .map(Box::new);
        let _ = tx.send(Command::Detail(id, rev, result));
    });
}
async fn worker(api: Api, tx: Sender, mut rx: mpsc::UnboundedReceiver<Command>, paged: bool) {
    tokio::spawn(stream(api.clone(), tx.clone()));
    let mut store = Store::default();
    let mut subscriptions = vec![];
    let mut events = vec![];
    let mut errors = vec![];
    let mut dirty = false;
    let mut syncing = false;
    let mut loading = HashSet::new();
    let mut pending = false;
    // A failed sync is asked again, or the board stays empty until the next
    // reconciliation.
    let mut retry = None;
    let mut retry_delay = sse::INITIAL_RECONNECT_DELAY;
    // Unnumbered events cannot reveal a server-side drop. Periodically
    // reconcile full snapshots even on an uninterrupted connection.
    // A partial first page cannot reconcile the account. Paged windows
    // refresh on connection, sequence gaps and explicit reloads instead.
    let mut reconcile = tokio::time::interval(Duration::from_secs(120));
    reconcile.tick().await;
    let frame_interval = Duration::from_millis(17);
    let mut tick = tokio::time::interval(frame_interval);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let cmd = tokio::select! {
            _ = tick.tick(), if dirty => {
                let frame = store.frame(std::mem::take(&mut events), std::mem::take(&mut errors));
                subscriptions.retain(|s: &mpsc::UnboundedSender<_>| s.send(Arc::clone(&frame)).is_ok());
                tick.reset();
                dirty = false;
                continue;
            }
            _ = reconcile.tick(), if !paged && store.state.status == Status::Online => Some(Command::Resync),
            _ = sleep_until(retry.unwrap_or_else(Instant::now)), if retry.is_some() => {
                retry = None;
                Some(Command::Resync)
            }
            cmd = rx.recv() => cmd,
        };
        dirty = true;
        match cmd {
            None | Some(Command::Stop) => break,
            Some(Command::Subscribe(s)) => subscriptions.push(s),
            Some(Command::Connected) => {
                store.state.status = Status::Online;
                store.seq = None;
                pending = true;
            }
            Some(Command::Page(filter, offset)) => {
                if loading.insert(filter.clone()).is_none() {
                    let api = api.clone();
                    let tx = tx.clone();
                    let rev = store.revision;
                    tokio::spawn(async move {
                        let result = window(&api, filter.clone(), offset + PAGE)
                            .await
                            .map(|w| w.tasks);
                        let _ = tx.send(Command::Loaded(filter, offset, rev, result));
                    });
                }
            }
            Some(Command::Loaded(filter, offset, rev, result)) => {
                loading.remove(&filter);
                match result {
                    Ok(tasks) => {
                        store.loaded(filter, offset + PAGE, &tasks);
                        // Newer than any whole read still on its way, which
                        // must not drop the rows only this one asked for.
                        store.revision += 1;
                        store.merge_page(rev, tasks);
                    }
                    Err(err) => errors.push(err),
                }
            }
            Some(Command::Resync) => pending = true,
            Some(Command::Down(err)) => {
                store.state.status = match err {
                    Error::Maintenance(_) => Status::Maintenance,
                    Error::Expired => Status::Expired,
                    _ => Status::Offline,
                };
                errors.push(err);
            }
            Some(Command::Malformed(err)) => {
                errors.push(err);
                pending = true;
            }
            Some(Command::Data(e)) => {
                if e.sequence
                    .zip(store.seq)
                    .is_some_and(|(new, last)| new <= last)
                {
                    continue;
                }
                if e.kind == "server.databaseAway" {
                    for (id, w) in store.opened.clone() {
                        store.fetch(&api, &tx, w, id);
                    }
                }
                match store.event(&e) {
                    Ok(gap) => pending |= gap,
                    Err(err) => {
                        errors.push(err.into());
                        pending = true;
                    }
                }
                events.push(e);
            }
            Some(Command::Open(w, id)) => {
                store.opened.insert(id.clone(), w.clone());
                store.fetch(&api, &tx, w, id);
            }
            Some(Command::Closed(id)) => {
                store.opened.remove(&id);
                store.reads.remove(&id);
                store.plan_reads.remove(&id);
            }
            Some(Command::Plan(id, rev, plan)) => store.plan(&id, Some(rev), plan),
            Some(Command::Read(id)) => {
                if let Some(t) = store.state.tasks.get_mut(&id) {
                    Arc::make_mut(t).unread = 0;
                }
            }
            Some(Command::Queue(id, n)) => {
                let thread = Arc::make_mut(store.state.tasks.entry(id).or_default());
                thread.queued = thread.queued - thread.local_queue + n;
                thread.local_queue = n;
            }
            Some(Command::Located(id, rev, result)) => {
                if store.reads.get(&id) == Some(&rev) {
                    store.reads.remove(&id);
                    match result {
                        Ok(Some(into)) => {
                            store.state.detail_reads.insert(id, DetailRead::Moved(into));
                        }
                        Ok(None) => {
                            store.missing.insert(id);
                        }
                        Err(_) => {} // A transient failure is not a negative result.
                    }
                }
            }
            Some(Command::Detail(id, rev, result)) => {
                match store.apply_detail(&id, rev, result) {
                    Ok(Some(old)) => {
                        let (api, tx) = (api.clone(), tx.clone());
                        tokio::spawn(async move {
                            let result = locate(&api, &old, &id).await;
                            let _ = tx.send(Command::Located(id, rev, result));
                        });
                    }
                    Ok(None) => {}
                    Err(Error::DatabaseAway) => {
                        // Keep the last good thread and use the existing resync
                        // timer to re-read open tasks after recovery.
                        retry.get_or_insert_with(|| {
                            Instant::now() + Duration::from_millis(retry_delay)
                        });
                        retry_delay = sse::next_reconnect_delay(retry_delay);
                    }
                    Err(error) => errors.push(error),
                }
            }
            Some(Command::Sync(rev, result)) => {
                syncing = false;
                match result {
                    Ok((has_archived, ws, windows)) => {
                        retry = None;
                        retry_delay = sse::INITIAL_RECONNECT_DELAY;
                        store.state.has_archived = has_archived;
                        if paged {
                            store.replace_spaces(rev, ws);
                            store.refresh(rev, windows);
                        } else {
                            let all = windows.into_iter().flat_map(|w| w.tasks).collect();
                            store.reconcile(rev, ws, all);
                        }
                        for (id, w) in store.opened.clone() {
                            store.fetch(&api, &tx, w, id);
                        }
                    }
                    Err(e) => {
                        if !matches!(e, Error::Expired) {
                            retry = Some(Instant::now() + Duration::from_millis(retry_delay));
                            retry_delay = sse::next_reconnect_delay(retry_delay);
                        }
                        errors.push(e)
                    }
                }
            }
        }
        if pending && !syncing {
            pending = false;
            syncing = true;
            let api = api.clone();
            let tx = tx.clone();
            let rev = store.revision;
            let loaded = store.windows.clone();
            tokio::spawn(async move {
                let _ = tx.send(Command::Sync(rev, sync(&api, paged, loaded).await));
            });
        }
    }
}
async fn stream(api: Api, tx: Sender) {
    let mut delay = sse::INITIAL_RECONNECT_DELAY;
    loop {
        let Err(err) = connect(&api, &tx, &mut delay).await;
        let stop = matches!(err, Error::Expired);
        if tx.send(Command::Down(err)).is_err() || stop {
            return;
        }
        sleep(Duration::from_millis(delay)).await;
        delay = sse::next_reconnect_delay(delay);
    }
}
async fn connect(api: &Api, tx: &Sender, delay: &mut u64) -> Result<std::convert::Infallible> {
    let mut retried = false;
    let network = |e: reqwest::Error| Error::Network(e.without_url().to_string());
    let mut response = loop {
        let generation = api.generation().await;
        let mut stream = api
            .http
            .get(format!("{}/api/v1/events/stream", api.server()))
            .header("accept", sse::ACCEPT);
        if let Some(id) = &api.page_account {
            stream = stream.header("x-agentrq-page-account", id);
        }
        api.wait_for_limit().await;
        let r = timeout(Duration::from_secs(30), stream.send())
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(network)?;
        api.note_refusal(
            r.status().as_u16(),
            r.headers()
                .get("x-agentrq-refusal")
                .and_then(|v| v.to_str().ok()),
        );
        match r.status().as_u16() {
            200 => break r,
            429 => {
                return Err(api
                    .limited(r.headers().get("retry-after").and_then(|v| v.to_str().ok()))
                    .await);
            }
            401 if !retried => {
                api.renew(generation).await?;
                retried = true;
            }
            401 => return Err(Error::Expired),
            503 => return Err(Error::Maintenance(Value::Null)),
            code => return Err(Error::Http(code, Value::Null)),
        }
    };
    let _ = tx.send(Command::Connected);
    let mut parser = sse::SseParser::new();
    let mut utf = sse::Utf8Decoder::new();
    loop {
        let chunk = timeout(Duration::from_millis(sse::IDLE_TIMEOUT), response.chunk())
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(network)?
            .ok_or_else(|| Error::Network("stream ended".into()))?;
        *delay = sse::INITIAL_RECONNECT_DELAY;
        for line in parser.feed(&utf.decode(&chunk).replace('\r', "")) {
            let _ = tx.send(match decode_event(&line) {
                Ok(None) => continue,
                Ok(Some(e)) => Command::Data(e),
                Err(err) => Command::Malformed(err.into()),
            });
        }
    }
}

// The multiplexed stream sends an empty JSON object for its named ping.
// The shared SSE parser has already removed the event name.
fn decode_event(line: &str) -> serde_json::Result<Option<Event>> {
    if line.trim() == "{}" {
        return Ok(None);
    }
    serde_json::from_str(line).map(Some)
}

#[cfg(test)]
mod tests;
