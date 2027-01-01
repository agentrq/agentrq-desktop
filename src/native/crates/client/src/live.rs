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

#[derive(Clone, Default)]
pub struct Thread {
    /// Scalars only. Relations live in separate indexes, so updating one tool
    /// call never copies the message history.
    pub task: Task,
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
fn stamp(time: &Option<String>) -> String {
    time.as_deref()
        .unwrap_or_default()
        .trim_end_matches('Z')
        .into()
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
            self.draft = serde_json::from_value(frame.clone()).ok();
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
                .remove(&(stamp(&old.created_at), id.clone()));
        } else if notify && m.sender.as_deref() == Some("agent") {
            self.unread += 1;
        }
        self.queued += usize::from(m.waits_for_agent == Some(true));
        self.message_order
            .insert((stamp(&m.created_at), id.clone()), ());
        self.messages.insert(id, Arc::new(m));
    }
    fn call(&mut self, c: ToolCall) {
        if let Some(id) = c.id.clone() {
            if let Some(old) = self.calls.get(&id) {
                if old.as_ref() == &c {
                    return;
                }
                self.call_order
                    .remove(&(stamp(&old.created_at), id.clone()));
            }
            self.call_order
                .insert((stamp(&c.created_at), id.clone()), ());
            self.calls.insert(id, Arc::new(c));
        }
    }
    fn merge(&mut self, mut t: Task, notify: bool) {
        let late = t.updated_at.is_some() && stamp(&t.updated_at) < stamp(&self.task.updated_at);
        let messages = t.messages.take().unwrap_or_default();
        // Unread is what is later than the newest held: a task list carries one
        // message, and the first event after it carries the whole history. A
        // task not held yet has one new message, the latest.
        let after = self
            .message_order
            .keys()
            .next_back()
            .map(|key| key.0.clone())
            .or_else(|| {
                if self.task.id.is_some() {
                    return None;
                }
                let mut times: Vec<_> = messages.iter().map(|m| stamp(&m.created_at)).collect();
                times.sort();
                times.pop();
                times.pop()
            });
        for m in messages {
            if !late
                || !m
                    .id
                    .as_ref()
                    .is_some_and(|id| self.messages.contains_key(id))
            {
                let new = after.as_ref().is_none_or(|at| stamp(&m.created_at) > *at);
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
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Connecting,
    Online,
    Offline,
    Maintenance,
    Expired,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DetailRead {
    Loaded,
    Gone,
    Failed(String),
}
impl DetailRead {
    pub fn failure(error: &Error) -> Self {
        match error {
            Error::Http(404, _) => Self::Gone,
            _ => Self::Failed(error.to_string()),
        }
    }
}
/// Per-filter rank for equal timestamps. Outside the current window a live
/// task still sorts by its own timestamps.
pub type PageOrder = HashMap<String, Arc<std::collections::HashMap<String, usize>>>;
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
pub struct Frame {
    pub state: Snapshot,
    /// Includes transient output and add-on events in arrival order.
    pub events: Vec<Event>,
    pub errors: Vec<Error>,
}
type Sender = mpsc::UnboundedSender<Command>;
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
    Detail(String, u64, Result<Box<routes::TaskDetailEnvelope>>),
    Connected,
    Down(Error),
    Data(Event),
    Malformed(Error),
    Stop,
}
pub struct Live(Sender);
impl Live {
    pub fn start(api: Api) -> std::io::Result<Self> {
        Self::launch(api, false)
    }
    /// The desktop requests further pages only as the user needs them.
    pub fn paged(api: Api) -> std::io::Result<Self> {
        Self::launch(api, true)
    }
    pub fn page(&self, filter: String, offset: usize) {
        let _ = self.0.send(Command::Page(filter, offset));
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
    pub fn subscribe(&self) -> Subscription {
        let (tx, rx) = mpsc::unbounded_channel();
        let _ = self.0.send(Command::Subscribe(tx));
        rx
    }
    pub fn open_task(&self, workspace: &str, id: &str) {
        let _ = self.0.send(Command::Open(workspace.into(), id.into()));
    }
    /// Stop refetching a closed thread on each reconciliation.
    pub fn close_task(&self, id: &str) {
        let _ = self.0.send(Command::Closed(id.into()));
    }
    /// Publish Settings::queued after loading, editing or delivering a queue.
    pub fn set_queued(&self, id: &str, n: usize) {
        let _ = self.0.send(Command::Queue(id.into(), n));
    }
    pub fn reload(&self) {
        let _ = self.0.send(Command::Resync);
    }
    pub fn mark_read(&self, id: &str) {
        let _ = self.0.send(Command::Read(id.into()));
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.0.send(Command::Stop);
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
    plan_reads: HashMap<String, u64>,
    // The rows loaded for each filter, which a paged client reads again.
    windows: HashMap<String, usize>,
}
impl Store {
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
                let Some(id) = p["workspaceId"].as_str() else {
                    return Ok(gap);
                };
                let Some(workspace) = self.state.workspaces.get_mut(id) else {
                    return Ok(true);
                };
                let w = Arc::make_mut(workspace);
                match e.kind.as_str() {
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
                    "agent.models" => w.agent_models = Some(serde_json::from_value(p.clone())?),
                    "agent.effort" => w.agent_effort = Some(serde_json::from_value(p.clone())?),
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
                        w.no_answer_task_ids =
                            serde_json::from_value(p["noAnswerTaskIds"].clone())?;
                    }
                    _ => {}
                }
                if p["agents"].is_array() {
                    w.additional.insert("agents".into(), p["agents"].clone());
                }
                self.workspace_changes.insert(id.into(), self.revision);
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
                        if let Some(m) = t.messages.get(key) {
                            t.message((**m).clone(), false);
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(gap)
    }
    fn reconcile(&mut self, rev: u64, workspaces: Vec<Workspace>, tasks: Vec<Task>) {
        self.keep(rev, &tasks, |_| false);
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
        let open: HashSet<String> = self.opened.keys().cloned().collect();
        self.keep(rev, &tasks, |id| open.contains(id));
        self.merge_page(rev, tasks);
    }
    // Forget what a complete answer no longer has, unless it changed since the
    // question or holds messages still queued on this device.
    fn keep(&mut self, rev: u64, tasks: &[Task], also: impl Fn(&str) -> bool) {
        let ids: HashSet<&str> = tasks.iter().filter_map(|t| t.id.as_deref()).collect();
        let gone: Vec<String> = self
            .state
            .tasks
            .iter()
            .filter(|(id, t)| {
                !ids.contains(id.as_str())
                    && !also(id)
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
    let (key, value) = page_filter(&filter);
    let mut tasks = Vec::new();
    while tasks.len() < rows {
        let limit = (rows - tasks.len()).min(50);
        let part = routes::get_tasks()
            .query(key, value)
            .query("offset", tasks.len())
            .query("limit", limit)
            .send(api)
            .await?
            .tasks
            .ok_or(Error::Invalid("no task list"))?;
        let short = part.len() < limit;
        tasks.extend(part);
        if short {
            break;
        }
    }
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

#[test]
fn filtered_pages_are_partial_and_keep_concurrent_changes() {
    for (filter, value) in [
        ("completed", "completed,rejected"),
        ("ongoing", "ongoing,blocked"),
        ("pending", "pending_approval"),
        ("scheduled", "cron"),
        ("notstarted", "notstarted"),
        ("active", "ongoing,blocked,notstarted,cron"),
    ] {
        assert_eq!(page_filter(filter).1, value);
    }
    let mut store = Store::default();
    store.revision = 2;
    store.thread("a").task.title = Some("live".into());
    store.thread("b");
    store.merge_page(
        1,
        vec![
            Task {
                id: Some("a".into()),
                ..Default::default()
            },
            Task {
                id: Some("c".into()),
                ..Default::default()
            },
        ],
    );
    assert_eq!(store.state.tasks.len(), 3);
    assert_eq!(store.state.tasks["a"].task.title.as_deref(), Some("live"));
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
        let mut windows = Vec::new();
        for (filter, rows) in loaded {
            windows.push(window(api, filter, rows).await?);
        }
        return Ok((has_archived, ws, windows));
    }
    let mut tasks = Vec::new();
    loop {
        let page = routes::get_tasks()
            .query("offset", tasks.len())
            .query("limit", 50)
            .send(api)
            .await?
            .tasks
            .ok_or(Error::Invalid("no task list"))?;
        let n = page.len();
        tasks.extend(page);
        if n < 50 {
            break;
        }
    }
    let all = Window {
        filter: String::new(),
        rows: 0,
        tasks,
    };
    Ok((has_archived, ws, vec![all]))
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
            _=tick.tick(),if dirty=>{
                let frame=Arc::new(Frame{
                    state:store.state.clone(),
                    events:std::mem::take(&mut events),
                    errors:std::mem::take(&mut errors),
                });
                subscriptions.retain(|s:&mpsc::UnboundedSender<_>|s.send(frame.clone()).is_ok());
                store.state.changed=HashSet::new();
                store.state.detail_reads=HashMap::new();
                tick.reset();
                dirty=false;
                continue;
            }
            _=reconcile.tick(),if !paged && store.state.status==Status::Online=>Some(Command::Resync),
            _=sleep_until(retry.unwrap_or_else(Instant::now)),if retry.is_some()=>{
                retry=None;
                Some(Command::Resync)
            }
            cmd=rx.recv()=>cmd,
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
            Some(Command::Detail(id, rev, result)) => match result {
                Ok(mut detail) if store.reads.get(&id) == Some(&rev) => {
                    if let Some(task) = detail.task.take() {
                        store.answer(&id, rev, task);
                        store
                            .state
                            .detail_reads
                            .insert(id.clone(), DetailRead::Loaded);
                        if let Some(t) = store.state.tasks.get_mut(&id) {
                            let t = Arc::make_mut(t);
                            if t.draft_revision <= rev {
                                t.draft = detail.agent_draft;
                            }
                            t.blocked_by = detail.blocked_by.unwrap_or_default();
                            t.blocks = detail.blocks.unwrap_or_default();
                            t.pano_docs = detail.pano_docs.unwrap_or_default();
                            t.transitions = detail.state_transitions.unwrap_or_default();
                        }
                    } else {
                        store.reads.remove(&id);
                        store.state.detail_reads.insert(id, DetailRead::Gone);
                        errors.push(Error::Invalid("missing task"));
                    }
                }
                Err(e) if store.reads.get(&id) == Some(&rev) => {
                    store.reads.remove(&id);
                    store
                        .state
                        .detail_reads
                        .insert(id.clone(), DetailRead::failure(&e));
                    if matches!(e, Error::Http(404, _)) {
                        store.opened.remove(&id);
                        store.remove(&id);
                    }
                    errors.push(e);
                }
                _ => {}
            },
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
        let err = connect(&api, &tx, &mut delay).await.unwrap_err();
        let stop = matches!(err, Error::Expired);
        if tx.send(Command::Down(err)).is_err() || stop {
            return;
        }
        sleep(Duration::from_millis(delay)).await;
        delay = sse::next_reconnect_delay(delay);
    }
}
async fn connect(api: &Api, tx: &Sender, delay: &mut u64) -> Result<()> {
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
mod tests {
    #[test]
    fn draft_offsets_count_utf8_bytes_and_turns_are_isolated() {
        let mut t = Thread::default();
        t.draft_frame(&json!({"turn":4,"full":true,"text":"🟢"}), 1);
        for (turn, offset) in [(4, 1), (3, 4), (4, 4), (4, 4)] {
            t.draft_frame(&json!({"turn":turn,"offset":offset,"text":"!"}), 2);
        }
        t.draft_frame(&json!({"turn":3,"offset":5,"text":"late"}), 3);
        assert_eq!(t.draft.as_ref().unwrap().text.as_deref(), Some("🟢!"));
        t.draft_frame(&json!({"turn":5,"full":true,"text":"ok"}), 4);
        t.draft_frame(&json!({"done":true}), 5);
        assert!(t.draft.is_none());
    }
    #[test]
    fn ignore_stream_ping_only() {
        assert!(super::decode_event(" {} ").unwrap().is_none());
        assert!(super::decode_event(r#"{"other":1}"#).is_err());
        assert_eq!(
            super::decode_event(r#"{"type":"message.created"}"#)
                .unwrap()
                .unwrap()
                .kind,
            "message.created"
        );
    }

    use super::*;
    use serde_json::json;
    fn event(kind: &str, payload: Value) -> Event {
        Event {
            kind: kind.into(),
            payload,
            team: None,
            sequence: None,
        }
    }
    #[test]
    fn presence_and_agent_choices_survive_inflight_snapshot_only() {
        let mut s = Store::default();
        let w = Workspace {
            id: Some("w".into()),
            ..Default::default()
        };
        s.reconcile(0, vec![w.clone()], vec![]);
        for (kind, p) in [
            (
                "agent.connected",
                json!({"workspaceId":"w","connected":true,"agentClient":{"name":"codex"}}),
            ),
            ("agent.asking", json!({"workspaceId":"w","asking":true})),
            (
                "agent.models",
                json!({"workspaceId":"w","currentModel":"m","agents":[{"agent":"new"}]}),
            ),
            (
                "agent.mode",
                json!({"workspaceId":"w","currentMode":"ask","modes":[{"id":"ask"},{"id":"plan"}]}),
            ),
            (
                "agent.effort",
                json!({"workspaceId":"w","currentEffort":"high"}),
            ),
            (
                "agent.commands",
                json!({"workspaceId":"w","commands":["help"]}),
            ),
        ] {
            assert!(!s.event(&event(kind, p)).unwrap());
        }
        s.reconcile(0, vec![w.clone()], vec![]);
        let row = &s.state.workspaces["w"];
        assert_eq!(row.agent_connected, Some(true));
        assert_eq!(row.agent_asking, Some(true));
        assert_eq!(
            row.agent_models.as_ref().unwrap().current_model.as_deref(),
            Some("m")
        );
        assert_eq!(
            row.agent_effort.as_ref().unwrap().current_effort.as_deref(),
            Some("high")
        );
        assert_eq!(row.additional["agents"][0]["agent"], "new");
        assert_eq!(row.additional["agentMode"]["currentMode"], "ask");
        assert_eq!(row.additional["agentMode"]["modes"][1]["id"], "plan");
        s.event(&event(
            "agent.connected",
            json!({"workspaceId":"w","connected":false}),
        ))
        .unwrap();
        assert_eq!(s.state.workspaces["w"].agent_asking, Some(false));
        assert!(!s.state.workspaces["w"].additional.contains_key("agentMode"));
        assert_eq!(
            s.state.workspaces["w"].additional["agentClient"]["name"],
            "codex"
        );
        assert!(
            !s.state.workspaces["w"]
                .additional
                .contains_key("agentCommands")
        );
        s.reconcile(s.revision, vec![w], vec![]);
        assert_eq!(s.state.workspaces["w"].agent_connected, None);
    }
    #[test]
    fn burst_preserves_history_and_old_snapshots() {
        let mut store = Store::default();
        let messages: Vec<_> = (0..5000)
            .map(|n| json!({"id":n.to_string(),"sender":"agent","text":"history"}))
            .collect();
        store
            .event(&event(
                "task.created",
                json!({"id":"t","messages":messages}),
            ))
            .unwrap();
        let before = store.state.clone();
        store
            .event(&event(
                "task.updated",
                json!({"id":"t","messages":messages}),
            ))
            .unwrap();
        for n in 0..1000 {
            store
                .event(&event(
                    "toolCall.updated",
                    json!({"toolCall":{"taskId":"t","id":n.to_string()}}),
                ))
                .unwrap();
        }
        let t = &store.state.tasks["t"];
        assert_eq!(t.calls.len(), 1000);
        assert_eq!(t.message_order.len(), 5000);
        assert_eq!(before.tasks["t"].calls.len(), 0);
        assert!(Arc::ptr_eq(
            &before.tasks["t"].messages["2"],
            &t.messages["2"]
        ));
    }
    #[test]
    fn duplicates_gaps_delivery_and_late_answers() {
        let mut s = Store::default();
        let mut e = event(
            "task.created",
            json!({"id":"t","updatedAt":"2","title":"new"}),
        );
        e.sequence = Some(1);
        assert!(!s.event(&e).unwrap());
        s.event(&event(
            "messages.given",
            json!({"taskId":"t","messageIds":["m"]}),
        ))
        .unwrap();
        let mut reply = event(
            "reply.received",
            json!({"id":"t","updatedAt":"3","messages":[{"id":"m","waitsForAgent":true,"sender":"agent"},{"id":"b","waitsForAgent":true}]}),
        );
        reply.sequence = Some(3);
        assert!(s.event(&reply).unwrap());
        assert!(!s.event(&reply).unwrap());
        reply.sequence = None;
        s.event(&reply).unwrap();
        let t = &s.state.tasks["t"];
        assert_eq!((t.unread, t.queued), (1, 1));
        assert_eq!(t.messages["m"].waits_for_agent, Some(false));
        let rev = s.revision;
        s.event(&event("task.deleted", json!({"id":"t"}))).unwrap();
        s.reconcile(rev, vec![], vec![Task::deserialize(&e.payload).unwrap()]);
        assert!(s.state.tasks.is_empty());
    }
    #[test]
    fn history_read_after_the_list_is_not_unread() {
        let message = |id: &str, at: &str| json!({"id":id,"sender":"agent","createdAt":at});
        let old = message("a", "2026-01-01T00:00:00.5Z");
        let last = message("b", "2026-01-01T00:00:00.50001Z");
        let next = message("c", "2026-01-01T00:00:01Z");
        let mut s = Store::default();
        let listed = Task::deserialize(json!({"id":"t","messages":[last]})).unwrap();
        s.reconcile(0, vec![], vec![listed]);
        s.event(&event(
            "task.updated",
            json!({"id":"t","messages":[old,last]}),
        ))
        .unwrap();
        assert_eq!(s.state.tasks["t"].unread, 0);
        s.event(&event(
            "reply.received",
            json!({"id":"t","messages":[old,last,next]}),
        ))
        .unwrap();
        assert_eq!(s.state.tasks["t"].unread, 1);
        // Oldest first, though the server trims trailing zeros off a time.
        let order: Vec<_> = s.state.tasks["t"]
            .message_order
            .keys()
            .map(|k| &*k.1)
            .collect();
        assert_eq!(order, ["a", "b", "c"]);
        // A message or a tool call sent again replaces itself in the order.
        let call = json!({"id":"k","createdAt":"2026-01-01T00:00:00Z"});
        for _ in 0..2 {
            s.event(&event(
                "task.updated",
                json!({"id":"t","messages":[next],"toolCalls":[call]}),
            ))
            .unwrap();
        }
        assert_eq!(s.state.tasks["t"].message_order.len(), 3);
        assert_eq!(s.state.tasks["t"].call_order.len(), 1);
        // One reply to a task not held is one unread, not its whole history.
        s.event(&event(
            "reply.received",
            json!({"id":"u","messages":[old,last]}),
        ))
        .unwrap();
        assert_eq!(s.state.tasks["u"].unread, 1);
    }
    #[tokio::test]
    async fn five_thousand_tasks_then_an_empty_list_and_a_refusal() {
        use crate::test_server::{TestServer, reply};
        let server=TestServer::start(|r|{
            if r.target.contains("status=cron") {return reply("403 Forbidden",&[],r#"{"error":{"message":"Read only"}}"#)}
            let offset:usize=r.target.split("offset=").nth(1).unwrap().split('&').next().unwrap().parse().unwrap();
            let mut rows=Vec::new();
            if r.target.contains("status=notstarted") {
                for i in offset..(offset+50).min(5000) {
                    rows.push(json!({"id":format!("r{i}"),"workspaceId":"w","status":"notstarted","title":format!("Row {i}")}));
                }
            }
            reply("200 OK",&[],&json!({"tasks":rows}).to_string())
        }).await;
        let api = Api::new(&server.url).unwrap();
        let all = window(&api, "notstarted".into(), 5050).await.unwrap();
        assert_eq!(all.tasks.len(), 5000);
        assert!(
            all.tasks
                .iter()
                .enumerate()
                .all(|(i, t)| t.id.as_ref() == Some(&format!("r{i}")))
        );
        assert_eq!(server.requests().len(), 101);
        let mut store = Store::default();
        store.refresh(0, vec![all]);
        assert_eq!(store.state.tasks.len(), 5000);
        assert_eq!(store.state.pages["notstarted"], None);
        assert_eq!(store.state.page_order["notstarted"]["r4999"], 4999);
        assert_eq!(store.state.page_order["notstarted"]["r0"], 0);
        assert!(matches!(
            window(&api, "scheduled".into(), 50).await,
            Err(Error::Http(403, _))
        ));
        let empty = window(&api, "completed".into(), 50).await.unwrap();
        assert!(empty.tasks.is_empty());
        store.refresh(0, vec![empty]);
        assert!(store.state.tasks.is_empty());
    }

    #[tokio::test]
    async fn a_failed_sync_is_retried_soon() {
        use crate::test_server::{TestServer, reply};
        let failed = std::sync::atomic::AtomicBool::new(false);
        let server = TestServer::start(move |r| match r.target.as_str() {
            "/api/v1/events/stream" => vec![
                crate::test_server::send(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n",
                ),
                crate::test_server::Step::Wait(30_000),
            ],
            "/api/v1/workspaces" if !failed.swap(true, std::sync::atomic::Ordering::SeqCst) => {
                reply("500 Internal Server Error", &[], "")
            }
            "/api/v1/workspaces" => reply(
                "200 OK",
                &[],
                r#"{"hasArchived":true,"workspaces":[{"id":"w"}]}"#,
            ),
            _ => reply("200 OK", &[], r#"{"tasks":[]}"#),
        })
        .await;
        let live = Live::start(Api::new(&server.url).unwrap()).unwrap();
        let mut frames = live.subscribe();
        timeout(Duration::from_secs(8), async {
            loop {
                let frame = frames.recv().await.unwrap();
                if frame.state.workspaces.contains_key("w") {
                    assert!(frame.state.has_archived);
                    break;
                }
            }
        })
        .await
        .unwrap();
    }
    #[tokio::test]
    async fn a_reconnect_drops_what_left_the_loaded_pages() {
        use crate::test_server::{Step, TestServer, reply, send};
        use std::sync::atomic::{AtomicBool, Ordering};
        let changed = std::sync::Arc::new(AtomicBool::new(false));
        let (server_changed, dropped) = (changed.clone(), AtomicBool::new(false));
        let server = TestServer::start(move |r| {
            let (path, query) = r.target.split_once('?').unwrap_or((&r.target, ""));
            let number = |name: &str| {
                query
                    .split('&')
                    .find_map(|v| {
                        v.strip_prefix(name)?
                            .strip_prefix('=')?
                            .parse::<usize>()
                            .ok()
                    })
                    .unwrap_or_default()
            };
            match path {
                // The first stream ends once the server's list has changed.
                "/api/v1/events/stream" => {
                    let mut steps = vec![send(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n",
                    )];
                    if dropped.swap(true, Ordering::SeqCst) {
                        steps.push(Step::Wait(30_000));
                    } else {
                        steps.push(Step::Wait(1_500));
                    }
                    steps
                }
                "/api/v1/workspaces" => reply("200 OK", &[], r#"{"workspaces":[{"id":"w"}]}"#),
                "/api/v1/tasks" => {
                    // Three of the first twenty were finished elsewhere.
                    let gone = if server_changed.load(Ordering::SeqCst) {
                        &[0, 1, 12][..]
                    } else {
                        &[]
                    };
                    let tasks: Vec<Value> = (0..30)
                        .filter(|i| !gone.contains(i))
                        .skip(number("offset"))
                        .take(number("limit"))
                        .map(|i| json!({"id":format!("t{i}"),"workspaceId":"w"}))
                        .collect();
                    reply("200 OK", &[], &json!({"tasks":tasks}).to_string())
                }
                _ => reply("404 Not Found", &[], ""),
            }
        })
        .await;
        let live = Live::paged(Api::new(&server.url).unwrap()).unwrap();
        let mut frames = live.subscribe();
        let ids = |range: &mut dyn Iterator<Item = usize>| -> HashSet<String> {
            range.map(|i| format!("t{i}")).collect()
        };
        timeout(Duration::from_secs(12), async {
            let (mut asked, mut opened) = (false, false);
            loop {
                let frame = frames.recv().await.unwrap();
                let have: HashSet<String> = frame.state.tasks.keys().cloned().collect();
                if !asked && have == ids(&mut (0..10)) {
                    asked = true;
                    // The server loses three tasks before the next page is read.
                    changed.store(true, Ordering::SeqCst);
                    live.page("active".into(), 10);
                } else if !opened && have == ids(&mut (0..23).filter(|i| ![0, 1, 12].contains(i))) {
                    assert_eq!(frame.state.pages["active"], Some(20));
                    // Its own read answers 404: it was deleted.
                    opened = true;
                    live.open_task("w", "t5");
                } else if opened && !have.contains("t5") {
                    assert!(frame.state.changed.contains("t5"));
                    break;
                }
            }
        })
        .await
        .unwrap();
    }
    #[test]
    fn plan_stream_wins_over_history_and_out_of_order_reads() {
        let mut s = Store::default();
        s.opened.insert("t".into(), "w".into());
        s.plan_reads.insert("t".into(), 1);
        let change = |id: &str, day: u8| {
            event(
                "taskPlan.updated",
                json!({"taskId":id,"plan":{"content":"one","updatedAt":format!("2026-01-{day:02}T00:00:00Z")}}),
            )
        };
        s.event(&change("other", 3)).unwrap();
        assert!(s.state.tasks.is_empty());
        s.event(&change("t", 2)).unwrap();
        let current = s.state.tasks["t"].plan.clone();
        assert_eq!(current.as_ref().unwrap().content.as_deref(), Some("one"));
        s.plan("t", Some(1), None);
        s.event(&change("t", 1)).unwrap();
        assert_eq!(s.state.tasks["t"].plan, current);
        s.plan_reads.insert("t".into(), 3);
        s.event(&event(
            "taskPlan.updated",
            json!({"taskId":"t","plan":null}),
        ))
        .unwrap();
        s.plan("t", Some(3), current.clone());
        assert!(s.state.tasks["t"].plan.is_none());
        s.plan_reads.insert("t".into(), 4);
        s.plan("t", Some(4), current.clone());
        assert_eq!(s.state.tasks["t"].plan, current);
        assert!(!s.touched.contains_key("t"));
        s.plan_reads.insert("t".into(), 5);
        s.remove("t");
        s.plan("t", Some(5), current);
        s.plan("t", None, None);
        assert!(s.state.tasks.is_empty());
    }
    #[test]
    fn late_history_keeps_live_tool_output_and_cannot_resurrect_a_deleted_task() {
        let mut s = Store {
            revision: 1,
            ..Default::default()
        };
        s.reads.insert("t".into(), 1);
        s.event(&event(
            "toolCall.updated",
            json!({"toolCall":{"id":"c","taskId":"t","output":"done"}}),
        ))
        .unwrap();
        let response=Task::deserialize(json!({"id":"t","title":"original","messages":[{"id":"a"}],"toolCalls":[{"id":"c","output":"pending"}]})).unwrap();
        s.answer("t", 1, response.clone());
        assert_eq!(
            s.state.tasks["t"].calls["c"].output.as_deref(),
            Some("done")
        );
        assert_eq!(s.state.tasks["t"].messages.len(), 1);
        s.reads.insert("t".into(), 3);
        s.event(&event("task.deleted", json!({"id":"t"}))).unwrap();
        s.answer("t", 3, response);
        assert!(s.state.tasks.is_empty());
    }
    #[tokio::test]
    async fn stream_reconnects_without_losing_a_burst() {
        use crate::test_server::{TestServer, reply};
        let server = TestServer::start(|r| match r.target.as_str() {
            "/api/v1/events/stream" => reply(
                "200 OK",
                &["Content-Type: text/event-stream"],
                &"data: {\"type\":\"tick\",\"payload\":\"é\"}\r\n\r\n".repeat(200),
            ),
            "/api/v1/workspaces" => reply("200 OK", &[], r#"{"workspaces":[]}"#),
            _ => reply("200 OK", &[], r#"{"tasks":[]}"#),
        })
        .await;
        let live = Live::start(Api::new(&server.url).unwrap()).unwrap();
        let mut frames = live.subscribe();
        timeout(Duration::from_secs(6), async {
            let mut seen = 0;
            while seen < 400 {
                let f = frames.recv().await.unwrap();
                assert!(f.errors.iter().all(|e| matches!(e, Error::Network(_))));
                seen += f.events.len();
            }
            assert_eq!(seen, 400);
        })
        .await
        .unwrap();
    }
}
