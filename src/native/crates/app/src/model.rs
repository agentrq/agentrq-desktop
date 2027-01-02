// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The identity of a conversation includes its workspace. Lists, search results
//! and sidebar links share one history and one draft per conversation.
use gpui::{FollowMode, ListAlignment, ListState, px};
use ui::theme::Tone;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Key {
    pub space: String,
    pub id: String,
}
impl Key {
    pub fn path(&self, base: &str) -> String {
        format!("{base}/{}/{}", self.space, self.id)
    }
    pub fn from_path(path: &str) -> Option<Self> {
        let path = path.split(['?', '#']).next()?.trim_end_matches('/');
        let mut parts = path.rsplit('/');
        let id = parts.next()?;
        let space = match parts.next()? {
            "tasks" => parts.next()?,
            "chat" if path.contains("/board/chat/") => {
                parts.next()?;
                parts.next()?
            }
            id => id,
        };
        Some(Self {
            space: space.into(),
            id: id.into(),
        })
    }
}

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Pick {
    pub mode: String,
    pub compact: String,
    pub agent: String,
    pub model: String,
    pub effort: String,
}
#[derive(Default, Clone)]
pub struct Agent {
    pub groups: std::collections::HashMap<String, String>,
    pub modes: Vec<(String, String)>,
    pub mode: String,
    pub mode_notes: std::collections::HashMap<String, String>,
    pub id: String,
    pub name: String,
    pub alias: String,
    pub models: Vec<(String, String)>,
    pub efforts: Vec<(String, String)>,
    pub effort_help: std::collections::HashMap<String, String>,
    pub model: String,
    pub effort: String,
}
#[derive(Clone, Default)]
pub struct Overview {
    pub current: Option<Task>,
    pub next: Option<Task>,
    pub activity: Option<Tone>,
    pub queued: usize,
}

pub(crate) fn natural_name(name: &str) -> String {
    let mut key = String::new();
    for run in name
        .as_bytes()
        .chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit())
    {
        let token = std::str::from_utf8(run).unwrap();
        if run[0].is_ascii_digit() {
            let digits = token.trim_start_matches('0');
            key.push_str(&format!("0{:03}{digits}", digits.len()));
        } else {
            key.push_str(&token.to_lowercase());
        }
    }
    key
}

impl Space {
    pub fn current(&self, chosen: &str) -> Option<&Agent> {
        if chosen.is_empty() {
            self.agents.first()
        } else {
            self.agents
                .iter()
                .find(|a| a.id == chosen || a.alias == chosen)
        }
    }
}
#[derive(Clone, PartialEq, Default)]
pub struct Silence {
    pub since: i64,
    pub session: String,
    pub tasks: Vec<String>,
}

#[derive(Clone, Default)]
pub struct Space {
    pub updated_at: String,
    pub silence: Option<Silence>,
    pub send_delay: u64,
    pub overview: Option<Overview>,
    pub supports_stop: bool,
    pub ends_turns: bool,
    /// New tasks start with "Allow all" on.
    pub allow_all: bool,
    pub id: String,
    pub name: String,
    pub parent: String,
    pub parent_name: String,
    pub unfinished: i64,
    pub directory: String,
    pub queued: usize,
    pub connected: bool,
    pub asking: bool,
    pub commands: Vec<String>,
    pub command_details: std::collections::HashMap<String, (String, String)>,
    pub agent_client: String,
    pub agents: Vec<Agent>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Permission {
    pub description: String,
    pub message: String,
    pub request: String,
    pub tool: String,
    pub input: String,
    pub whole: bool,
}
#[derive(Clone, Default)]
pub struct Task {
    pub last_word: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub asks: bool,
    pub agent: String,
    pub agent_model: String,
    pub agent_effort: String,
    pub permission: Option<Permission>,
    pub key: Key,
    pub title: String,
    pub status: String,
    pub waiting_on: i64,
    pub owner: String,
    pub owner_picture: String,
    pub owner_id: String,
    pub age: String,
    pub updated: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub schedule: String,
    pub missed_at: String,
    pub created: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub pending: bool,
    pub human: bool,
    pub order: f64,
    pub proposal: bool,
    pub yolo: bool,
    pub chosen: String,
}
impl Task {
    pub fn keep_last_word(&mut self, old: &Self) {
        if self.last_word.is_none() && !self.asks && self.key == old.key {
            self.last_word = old.last_word;
            self.asks = old.asks;
        }
    }

    pub fn tone(&self) -> Tone {
        match self.status.as_str() {
            "ongoing" => Tone::Ongoing,
            "blocked" => Tone::Blocked,
            "completed" | "rejected" => Tone::Completed,
            _ => Tone::NotStarted,
        }
    }
}
#[derive(Clone, Default)]
pub struct Attachment {
    pub url: Option<String>,
    pub selected: Option<std::path::PathBuf>,
    pub id: String,
    pub filename: String,
    pub mime: String,
}

#[derive(Default)]
pub struct Message {
    pub client_key: String,
    pub user_id: String,
    pub agent: Option<String>,
    pub created: Option<chrono::DateTime<chrono::FixedOffset>>,
    pub id: String,
    pub request: String,
    pub metadata: serde_json::Value,
    pub waiting: bool,
    pub document: Option<content::Document>,
    pub note: Option<content::Document>,
    pub activity: Option<content::activity::Activity>,
    pub card: Option<content::card::Card>,
    pub surface: Option<content::card::Surface>,
    pub mine: bool,
    pub text: String,
    pub files: Vec<Attachment>,
}
#[derive(Clone)]
pub enum Upload {
    File(std::path::PathBuf),
    Pasted(std::sync::Arc<gpui::Image>),
    /// A file of a message queued before a restart, as it was stored.
    Stored {
        name: String,
        mime: String,
        /// Base64.
        data: std::sync::Arc<str>,
    },
}
impl Upload {
    pub fn from_clipboard(entries: &[gpui::ClipboardEntry]) -> Vec<Self> {
        let mut files = Vec::new();
        for entry in entries {
            match entry {
                gpui::ClipboardEntry::Image(image) => {
                    files.push(Upload::Pasted(std::sync::Arc::new(ui::copy::pasted(image))))
                }
                gpui::ClipboardEntry::ExternalPaths(paths) => {
                    files.extend(paths.0.iter().cloned().map(Upload::File))
                }
                _ => {}
            }
        }
        files
    }
    pub fn name(&self) -> String {
        match self {
            Self::File(p) => p.file_name().unwrap_or_default().to_string_lossy().into(),
            Self::Pasted(img) => format!("image-{}.{}", img.id, img.format.extension()),
            Self::Stored { name, .. } => name.clone(),
        }
    }
}
#[derive(Default)]
pub struct Suggestions {
    pub skills: Vec<String>,
    pub presets: Vec<(String, String)>,
    pub details: std::collections::HashMap<String, (String, String)>,
}
impl Suggestions {
    pub fn presets(&mut self, items: &serde_json::Value, scope: &str) {
        for preset in items.as_array().into_iter().flatten() {
            let (Some(name), Some(body)) = (preset["name"].as_str(), preset["body"].as_str())
            else {
                continue;
            };
            let key = format!("#{name}");
            if name.is_empty() || self.details.contains_key(&key) {
                continue;
            }
            let first = body
                .lines()
                .map(str::trim)
                .find(|s| !s.is_empty())
                .unwrap_or_default();
            self.details
                .insert(key.clone(), (first.into(), scope.into()));
            self.presets.push((key, body.into()));
        }
    }
    pub fn apply(&self, board: &Board, key: &Key, e: &mut ui::editor::Editor) {
        e.candidates = board.candidates(key, &self.skills);
        e.presets = self.presets.clone();
        e.descriptions = board.command_details(key, &self.skills);
        for (name, info) in &self.details {
            if e.descriptions
                .get(name)
                .is_none_or(|(_, hint)| hint == "skill")
            {
                e.descriptions.insert(name.clone(), info.clone());
            }
        }
    }
}
#[test]
fn nearer_preset_wins_with_its_first_nonblank_line() {
    let mut menu = Suggestions::default();
    menu.presets(
        &serde_json::json!([{"name":"run","body":"\n A \nB"},{"name":""}]),
        "Workspace preset",
    );
    menu.presets(
        &serde_json::json!([{"name":"run","body":"C"},{"name":"go","body":"D"}]),
        "Account preset",
    );
    assert_eq!(menu.presets.len(), 2);
    assert_eq!(
        menu.details["#run"],
        ("A".into(), "Workspace preset".into())
    );
    assert_eq!(menu.details["#go"], ("D".into(), "Account preset".into()));
}
pub struct Thread {
    pub revision: usize,
    pub load: Option<client::live::DetailRead>,
    pub database_away: bool,
    pub saving_blockers: bool,
    pub starting_agent: Option<(String, Option<String>)>,
    pub chat: crate::conversation::Chat,
    pub views: std::collections::HashMap<usize, content::View>,
    pub suggestions: Suggestions,
    pub body_folded: bool,
    pub ticking: bool,
    pub delivering: bool,
    pub silence: Option<Silence>,
    pub restart: Option<client::routes::TerminalSize>,
    pub session_action: Option<&'static str>,
    pub confirming: Option<gpui::WeakEntity<ui::overlay::Overlay>>,
    pub session_kind: String,
    pub raw: std::collections::HashSet<String>,
    pub trace: crate::shell::trace::Trace,
    pub activity_search: Option<gpui::Entity<ui::editor::Editor>>,
    pub sending: bool,
    pub empty: bool,
    pub messages: Vec<Message>,
    pub list: ListState,
    pub editor: Option<gpui::Entity<ui::editor::Editor>>,
    pub staged: Option<Pick>,
    pub pending_pick: Option<crate::agent_picker::Pending>,
    pub uploads: Vec<Upload>,
}
impl Default for Thread {
    fn default() -> Self {
        // Task body and agent activity are the first and last list items.
        let list = ListState::new(2, ListAlignment::Top, px(100.));
        list.set_follow_mode(FollowMode::Tail);
        Self {
            list,
            revision: 0,
            load: None,
            database_away: false,
            saving_blockers: false,
            starting_agent: None,
            chat: Default::default(),
            views: Default::default(),
            suggestions: Default::default(),
            body_folded: false,
            ticking: false,
            delivering: false,
            silence: None,
            restart: None,
            session_action: None,
            confirming: None,
            session_kind: String::new(),
            raw: Default::default(),
            trace: Default::default(),
            activity_search: None,
            sending: false,
            empty: true,
            messages: vec![Message::default()],
            editor: None,
            uploads: vec![],
            staged: None,
            pending_pick: None,
        }
    }
}
impl Thread {
    /// The description occupies the space above the replies. Make room on
    /// the first reply, then respect the reader's choice across refreshes.
    pub fn replace_tail(&mut self, start: usize, messages: impl IntoIterator<Item = Message>) {
        self.revision += 1;
        let first = self.messages.len() <= 1;
        // What is being filled in lives in the message. One that comes again
        // as it was keeps it.
        let mut forms: std::collections::HashMap<_, _> = self
            .messages
            .drain(start.min(self.messages.len())..)
            .filter(|m| m.surface.is_some())
            .map(|m| (m.id.clone(), m))
            .collect();
        self.messages.extend(messages.into_iter().map(|mut m| {
            if let Some(old) = forms.remove(&m.id).filter(|old| old.metadata == m.metadata) {
                (m.surface, m.card) = (old.surface, old.card);
            }
            m
        }));
        if first && self.messages.len() > 1 {
            self.body_folded = true;
        }
    }
    pub fn append(&mut self, message: Message) {
        let i = self.messages.len();

        self.replace_tail(i, [message]);
        self.list.splice(i..i, 1);
    }
}

type Member<'a> = (&'a Space, Option<&'a Task>, Tone);

/// Space position and fallback task position while the overview loads.
#[derive(Clone, Copy)]
pub struct MemberIndex(usize, Option<usize>);

#[derive(Default)]
pub struct Families {
    groups: Vec<Vec<MemberIndex>>,
    sizes: Option<(usize, usize)>,
}
impl Families {
    /// Live snapshots and patches invalidate the index. Demo forms can
    /// append workspaces and tasks directly.
    pub fn is_current(&self, board: &Board) -> bool {
        self.sizes == Some((board.spaces.len(), board.tasks.len()))
    }

    pub fn groups(&mut self, board: &Board) -> &[Vec<MemberIndex>] {
        if !self.is_current(board) {
            self.groups = board.family_order();
            self.sizes = Some((board.spaces.len(), board.tasks.len()));
        }
        &self.groups
    }

    pub fn invalidate(&mut self) {
        self.sizes = None;
    }
}

#[derive(Default)]
#[cfg_attr(test, derive(Clone))]
pub struct Board {
    pub page_order: client::live::PageOrder,
    pub pages: std::collections::HashMap<String, Option<usize>>,
    pub archived: std::collections::HashSet<String>,
    pub has_archived: bool,
    pub spaces: Vec<Space>,
    pub tasks: Vec<Task>,
}
impl Board {
    pub fn patch(&mut self, id: &str, task: Option<Task>) {
        match (self.tasks.binary_search_by(|v| id.cmp(&v.key.id)), task) {
            (Ok(i), Some(mut task)) => {
                task.keep_last_word(&self.tasks[i]);
                self.tasks[i] = task;
            }
            (Err(i), Some(task)) => self.tasks.insert(i, task),
            (Ok(i), None) => {
                self.tasks.remove(i);
            }
            (Err(_), None) => {}
        }
    }

    pub fn demo() -> Self {
        let spaces = [
            "Observatory",
            "Observatory-north",
            "Observatory-east",
            "Observatory-west",
            "Observatory-south",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, name)| Space {
            id: format!("w{i}"),
            name: name.into(),
            parent: if i == 0 { "" } else { "w0" }.into(),
            directory: if i == 0 {
                "/observatory".into()
            } else {
                String::new()
            },
            queued: if i == 4 { 0 } else { 2 },
            connected: i != 2,
            agent_client: [
                "codex-acp",
                "claude-code",
                "gemini-cli",
                "Observatory Bot",
                "",
            ][i]
                .into(),
            agents: if i == 0 {
                vec![Agent {
                    id: "codex-acp".into(),
                    name: "Codex".into(),
                    alias: "codex".into(),
                    model: "gpt-5".into(),
                    effort: "high".into(),
                    models: [
                        ("gpt-5", "GPT-5"),
                        ("gpt-5-mini", "GPT-5 mini"),
                        ("gpt-5-nano", "GPT-5 nano"),
                    ]
                    .map(|(k, v)| (k.into(), v.into()))
                    .to_vec(),
                    efforts: [("low", "Low"), ("medium", "Medium"), ("high", "High")]
                        .map(|(k, v)| (k.into(), v.into()))
                        .to_vec(),
                    modes: vec![
                        ("read".into(), "Read".into()),
                        ("write".into(), "Write".into()),
                    ],
                    mode: "read".into(),
                    ..Default::default()
                }]
            } else {
                vec![]
            },
            asking: i == 3,
            commands: vec!["/review".into(), "/help".into()],
            ..Default::default()
        })
        .collect();
        let tasks = [
            "Compare nightly observations",
            "Check the northern field for outliers before the next calibration and publish the corrected long exposure measurements",
            "Review the catalogue",
            "Verify timestamps",
        ]
            .into_iter().enumerate().map(|(i,title)|Task{key:Key{space:format!("w{i}"),id:format!("t{i}")},title:title.into(),
            agent:["codex-acp","claude-code","gemini-cli","Observatory Bot"][i].into(),
            permission:(i==1).then(||Permission{message:"m1".into(),request:"r1".into(),tool:"Shell".into(),input:"cargo test".into(),whole:true,description:String::new()}),
            status:if i==1{"blocked"}else{"ongoing"}.into(),owner:if i%2==0{"Kai Patel"}else{"Ola Chen"}.into(),age:"1h".into(),pending:i==1,..Default::default()
        }).collect();
        Self {
            spaces,
            tasks,
            page_order: Default::default(),
            pages: Default::default(),
            archived: Default::default(),
            has_archived: true,
        }
    }
    // Let the task delivery handle /mode including invalid names and refusals.
    // The workspace endpoint cannot address a particular task's session.
    pub fn mode_agent(&self, key: &Key) -> Option<&Agent> {
        let task = self.task(key)?;
        let space = self.space(&key.space)?;
        if !space.connected || task.human || task.status != "ongoing" {
            return None;
        }
        space.current(&task.chosen).filter(|a| a.modes.len() > 1)
    }
    pub fn command_details(
        &self,
        key: &Key,
        skills: &[String],
    ) -> std::collections::HashMap<String, (String, String)> {
        let mut details = self
            .space(&key.space)
            .map(|w| w.command_details.clone())
            .unwrap_or_default();
        for skill in skills {
            details
                .entry(skill.clone())
                .or_insert_with(|| (String::new(), "skill".into()));
        }
        details
    }
    pub fn candidates(&self, key: &Key, skills: &[String]) -> Vec<String> {
        let mut names = self
            .space(&key.space)
            .map(|s| s.commands.clone())
            .unwrap_or_default();
        if let Some(agent) = self.mode_agent(key) {
            for cmd in std::iter::once("/mode".to_string())
                .chain(agent.modes.iter().map(|(id, _)| format!("/mode {id}")))
            {
                if !names.contains(&cmd) {
                    names.push(cmd)
                }
            }
        }
        for skill in skills {
            if !names.contains(skill) {
                names.push(skill.clone())
            }
        }
        names
    }
    pub fn space(&self, id: &str) -> Option<&Space> {
        self.spaces.iter().find(|w| w.id == id)
    }
    pub fn task(&self, key: &Key) -> Option<&Task> {
        self.tasks.iter().find(|t| t.key == *key)
    }
    pub fn matches(&self, task: &Task, query: &str) -> bool {
        query.is_empty()
            || [&task.title, &task.owner, &task.key.id]
                .iter()
                .any(|s| s.to_lowercase().contains(query))
            || self
                .space(&task.key.space)
                .is_some_and(|w| w.name.to_lowercase().contains(query))
    }
    /// Group each space and its fallback task once, including while the
    /// overview is loading. Preserve input order for equal sort keys.
    fn family_order(&self) -> Vec<Vec<MemberIndex>> {
        use std::collections::{HashMap, HashSet};
        let ids: HashSet<_> = self.spaces.iter().map(|w| w.id.as_str()).collect();
        let mut forks: HashMap<&str, Vec<usize>> = HashMap::new();
        let mut roots = Vec::new();
        for (i, w) in self.spaces.iter().enumerate() {
            if w.parent.is_empty() || !ids.contains(w.parent.as_str()) {
                roots.push(i);
            } else {
                forks.entry(&w.parent).or_default().push(i);
            }
        }
        let mut fallback = HashMap::new();
        if self.spaces.iter().any(|w| w.overview.is_none()) {
            for (i, task) in self.tasks.iter().enumerate() {
                let rank = match task.status.as_str() {
                    "ongoing" => 0,
                    "blocked" => 1,
                    "notstarted" => 2,
                    "completed" => 3,
                    _ => continue,
                };
                let best = fallback.entry(task.key.space.as_str()).or_insert((rank, i));
                if rank < best.0 {
                    *best = (rank, i);
                }
            }
        }
        roots.sort_by_cached_key(|&i| {
            let w = &self.spaces[i];
            let supervisor = w.name == "supervisor" && w.parent.is_empty();
            let online = w.connected
                || forks
                    .get(w.id.as_str())
                    .is_some_and(|members| members.iter().any(|&v| self.spaces[v].connected));
            (!supervisor, !online, natural_name(&w.name))
        });
        roots
            .into_iter()
            .map(|parent| {
                let mut members = forks
                    .remove(self.spaces[parent].id.as_str())
                    .unwrap_or_default();
                members.sort_by_cached_key(|&i| {
                    let w = &self.spaces[i];
                    (!w.connected, natural_name(&w.name))
                });
                std::iter::once(parent)
                    .chain(members)
                    .map(|i| {
                        let w = &self.spaces[i];
                        let task = fallback
                            .get(w.id.as_str())
                            .and_then(|&(rank, t)| (rank < 2 || !w.parent.is_empty()).then_some(t));
                        MemberIndex(i, task)
                    })
                    .collect()
            })
            .collect()
    }

    pub fn member(&self, MemberIndex(i, fallback): MemberIndex) -> Member<'_> {
        let w = &self.spaces[i];
        let task = if let Some(o) = &w.overview {
            o.current
                .as_ref()
                .or_else(|| o.next.as_ref().filter(|_| !w.parent.is_empty()))
        } else {
            fallback.map(|t| &self.tasks[t])
        };
        let tone =
            if w.asking || w.overview.as_ref().and_then(|o| o.activity) == Some(Tone::Pending) {
                Tone::Pending
            } else if !w.connected && task.is_some_and(|t| t.status == "ongoing") {
                Tone::Stalled
            } else {
                task.map_or(Tone::Idle, Task::tone)
            };
        (w, task, tone)
    }

    #[cfg(test)]
    pub fn families(&self) -> Vec<(&Space, Vec<Member<'_>>)> {
        self.family_order()
            .into_iter()
            .map(|group| {
                (
                    self.member(group[0]).0,
                    group.into_iter().map(|m| self.member(m)).collect(),
                )
            })
            .collect()
    }
}

pub fn filter(path: &str) -> &str {
    path.split("/tasks/")
        .nth(1)
        .and_then(|s| s.split(['/', '?', '#']).next())
        .unwrap_or("active")
}
pub fn groups(filter: &str) -> &'static [&'static str] {
    match filter {
        "completed" => &["completed", "rejected"],
        "pending" => &["pending"],
        "scheduled" => &["cron"],
        "ongoing" => &["ongoing", "blocked"],
        "notstarted" => &["notstarted"],
        _ => &["ongoing", "blocked", "notstarted", "cron"],
    }
}
pub fn label(status: &str) -> &'static str {
    match status {
        "notstarted" => "Not Started",
        "ongoing" => "Ongoing",
        "blocked" => "Blocked",
        "completed" => "Completed",
        "rejected" => "Rejected",
        "pending" => "Pending on Me",
        "cron" | "scheduled" => "Scheduled",
        _ => "Active",
    }
}
pub fn demo_thread(key: &Key) -> Thread {
    let mut t = Thread::default();
    if key.id == "t3" {
        t.trace.demo();
        t.chat.plan = Some(crate::conversation::plan::Plan::parse(
            "- [x] Read the export\n- [ ] Compare clock offsets\n- [ ] Publish the report",
        ));
        let messages = [
            "Compare the timestamps in [Field notes](/pano/notes) and [the catalogue](/workspaces/w2/tasks/t2).",
            "I found two clocks in the export. [Review the changes](https://github.com/observatory/readings/pull/42) and [the issue](https://github.com/observatory/readings/issues/13).",
            "Which clock is authoritative?",
            "The receiver clock. It records UTC before transmission.",
            "> Plan step: Compare clock offsets\n\nKeep the raw values too.",
            "I kept both columns in the export.",
            "Check the night run.",
            "The night run has the same offset.",
            "How many rows are affected?",
            "Three rows are more than a second apart.",
            "Use UTC for the report.",
            "I’ll include the original timestamp beside each correction.",
        ];
        for (i, text) in messages.into_iter().enumerate() {
            t.append(crate::records::message(client::routes::Message {
                id: Some(i.to_string()),
                sender: Some(if i % 2 == 0 { "human" } else { "agent" }.into()),
                text: Some(text.into()),
                created_at: Some((chrono::Utc::now() - chrono::Duration::minutes(1)).to_rfc3339()),
                ..Default::default()
            }));
        }
        let mut links = crate::conversation::links::Index::default();
        links.origins.push("https://app.agentrq.com".into());
        links.replace(0, &t.messages, &[]);
        t.chat.links = links.grouped(&key.id);
        t.chat.fold(&t.messages);
    }
    if key.id == "t2" {
        let text = "**Catalogue review** · 3 observations\n\nKeep the rows with a valid exposure.\n\n```python\nfor row in catalogue:\n    if row.exposure > 0:\n        print(row.name, row.exposure)\n```";
        t.messages[0] = Message {
            id: "catalogue".into(),
            files: [("markdown", "md"), ("csv", "csv"), ("text", "txt")]
                .into_iter()
                .map(|(id, suffix)| Attachment {
                    url: None,
                    selected: None,
                    mime: String::new(),
                    id: id.into(),
                    filename: format!("readings.{suffix}"),
                })
                .collect(),
            document: Some(content::Document::parse(text)),
            text: text.into(),
            ..Default::default()
        };
    }
    if key.id == "t0" {
        t.messages[0].text = "Compare readings.".into();
        t.messages[0].metadata = serde_json::json!({"transitions":[{"toState":"notstarted","createdAt":(chrono::Utc::now()-chrono::Duration::minutes(1)).to_rfc3339()}]});
        for (id, sender, text) in [
            ("1", "human", "Check the northern field."),
            (
                "2",
                "agent",
                "**Northern field**\n\n| Sample | Signal |\n| --- | --- |\n| A | 42 |\n| B | 43 |\n\n```rust\nlet delta = 43 - 42;\n```",
            ),
            ("3", "human", "👍"),
            ("4", "agent", "The signal rose by **one unit**."),
        ] {
            t.append(crate::records::message(client::routes::Message {
                id: Some(id.into()),
                sender: Some(sender.into()),
                text: Some(text.into()),
                created_at: Some((chrono::Utc::now() - chrono::Duration::minutes(1)).to_rfc3339()),
                ..Default::default()
            }));
        }
        t.chat.fold(&t.messages);
    }
    t
}

#[derive(Default)]
pub struct History {
    past: Vec<String>,
    future: Vec<String>,
}
impl History {
    pub(crate) fn merge_workspace(&mut self, old: &str, into: &str) {
        for path in self.past.iter_mut().chain(&mut self.future) {
            crate::router::replace_workspace(path, old, into);
        }
    }
    pub(crate) fn forget_team(&mut self, id: &str) {
        let keep = |route: &String| {
            let mut path = route
                .split(['?', '#'])
                .next()
                .unwrap_or_default()
                .split('/');
            !matches!((path.next(),path.next(),path.next()),(Some(""),Some("teams"),Some(team)) if team==id)
        };
        self.past.retain(keep);
        self.future.retain(keep);
    }
    pub(crate) fn previous(&self) -> Option<&str> {
        self.past.last().map(String::as_str)
    }
    pub fn visit(&mut self, path: &mut String, next: String) {
        if *path != next {
            self.past.push(std::mem::replace(path, next));
            self.future.clear();
        }
    }
    pub fn travel(&mut self, path: &mut String, forward: bool) -> bool {
        let (src, dst) = if forward {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        let Some(next) = src.pop() else { return false };
        dst.push(std::mem::replace(path, next));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_and_history() {
        let mut history = History::default();
        let mut path = "/tasks/active".to_owned();
        let key = Key {
            space: "w0".into(),
            id: "t0".into(),
        };
        for url in [
            key.path(&path),
            "/teams/t/workspaces/w0/tasks/t0/?a".into(),
            "/workspaces/w0/board/chat/t0".into(),
        ] {
            assert_eq!(Key::from_path(&url), Some(key.clone()));
        }
        let next = key.path(&path);
        history.visit(&mut path, next.clone());
        history.visit(&mut path, next.clone());
        assert!(history.travel(&mut path, false));
        assert_eq!(filter(&path), "active");
        assert!(!history.travel(&mut path, false));
        assert!(history.travel(&mut path, true));
        assert_eq!(path, next);
        history.travel(&mut path, false);
        history.visit(&mut path, "/teams/t/tasks/pending".into());
        assert_eq!(filter(&path), "pending");
        assert!(!history.travel(&mut path, true));
    }
    #[test]
    fn sidebar_orders_online_families_numerically_and_retains_orphans() {
        let mut b = Board::default();
        for (id, parent, connected) in [
            ("z10", "", true),
            ("z2", "", false),
            ("z2-10", "z2", true),
            ("z2-2", "z2", true),
            ("z2-1", "z2", false),
            ("supervisor", "", false),
            ("a", "gone", false),
        ] {
            b.spaces.push(Space {
                name: id.into(),
                id: id.into(),
                parent: parent.into(),
                connected,
                ..Default::default()
            });
        }
        assert_eq!(
            b.families()
                .iter()
                .map(|(s, _)| s.id.as_str())
                .collect::<Vec<_>>(),
            ["supervisor", "z2", "z10", "a"]
        );
        assert_eq!(
            b.families()[1]
                .1
                .iter()
                .map(|r| r.0.id.as_str())
                .collect::<Vec<_>>(),
            ["z2", "z2-2", "z2-10", "z2-1"]
        );
    }
    #[test]
    fn sidebar_uses_the_first_highest_priority_task_until_overview_arrives() {
        let mut b = Board::demo();
        let mut task = b.tasks[0].clone();
        b.tasks.clear();
        for status in [
            "completed",
            "rejected",
            "notstarted",
            "blocked",
            "ongoing",
            "ongoing",
        ] {
            task.key.id = b.tasks.len().to_string();
            task.status = status.into();
            b.tasks.push(task.clone());
        }
        assert_eq!(b.families()[0].1[0].1.unwrap().key.id, "4");
        b.tasks.truncate(3);
        assert!(b.families()[0].1[0].1.is_none());
        for t in &mut b.tasks {
            t.key.space = "w1".into();
        }
        assert_eq!(b.families()[0].1[1].1.unwrap().key.id, "2");
    }

    #[test]
    fn fork_order_and_filters() {
        let b = Board::demo();
        let rows = &b.families()[0].1;
        assert_eq!(
            rows.iter()
                .map(|(s, _, _)| s.id.as_str())
                .collect::<Vec<_>>(),
            ["w0", "w1", "w4", "w3", "w2"]
        );
        assert_eq!(rows[2].2, Tone::Idle);
        assert_eq!(rows[3].2, Tone::Pending);
        assert_eq!(rows[4].2, Tone::Stalled);
        assert!(b.matches(&b.tasks[1], "north"));
        assert!(b.matches(&b.tasks[0], "kai"));
        assert!(!b.matches(&b.tasks[0], "missing"));
        assert_eq!(groups("completed"), ["completed", "rejected"]);
        assert_eq!(groups("ongoing"), ["ongoing", "blocked"]);
        assert_eq!(groups("scheduled"), ["cron"]);
        assert_eq!(groups("notstarted"), ["notstarted"]);
        for id in groups("active") {
            assert_ne!(label(id), "Active");
        }
    }
    #[test]
    fn append_respects_reader() {
        let mut t = demo_thread(&Board::demo().tasks[0].key);
        assert_eq!(t.chat.badges[&2][0].emoji, "👍");
        t.append(Message::default());
        assert!(t.list.is_following_tail());
        t.list.pause_following_tail();
        t.append(Message::default());
        assert!(!t.list.is_following_tail());
        assert_eq!(t.list.item_count(), 8);
    }
}

#[std::prelude::v1::test]
fn patches_preserve_descending_task_ids() {
    let mut b = Board::default();
    for id in ["b", "d", "a", "b", "c"] {
        let mut task = Task::default();
        task.key.id = id.into();
        b.patch(id, Some(task));
    }
    b.patch("c", None);
    b.patch("e", None);
    assert_eq!(
        b.tasks
            .iter()
            .map(|v| v.key.id.as_str())
            .collect::<Vec<_>>(),
        ["d", "b", "a"]
    );
}

#[test]
fn mode_suggestions_follow_the_running_tasks_agent() {
    let mut b = Board::demo();
    let k = b.tasks[0].key.clone();
    b.spaces[0].commands = vec!["/mode".into()];
    assert_eq!(
        b.candidates(&k, &[]),
        ["/mode", "/mode read", "/mode write"]
    );
    b.tasks[0].chosen = "other".into();
    assert!(b.mode_agent(&k).is_none());
    b.tasks[0].chosen = "codex".into();
    assert!(b.mode_agent(&k).is_some());
    b.tasks[0].human = true;
    assert!(b.mode_agent(&k).is_none());
    b.tasks[0].human = false;
    b.tasks[0].status = "completed".into();
    assert!(b.mode_agent(&k).is_none());
    b.tasks[0].status = "ongoing".into();
    b.spaces[0].connected = false;
    assert!(b.mode_agent(&k).is_none());
    b.spaces[0].connected = true;
    b.spaces[0].agents[0].modes.pop();
    assert!(b.mode_agent(&k).is_none());
}

#[test]
fn a_form_being_filled_in_survives_a_refresh_of_its_task() {
    use serde_json::json;
    let card = |title: &str, model: serde_json::Value| Message {
        id: "form".into(),
        metadata: json!({"title":title}),
        surface: Some(content::card::Surface {
            id: "s".into(),
            components: vec![],
            model,
            status: Default::default(),
        }),
        ..Default::default()
    };
    let other = |id: &str| Message {
        id: id.into(),
        ..Default::default()
    };
    let mut t = Thread::default();
    t.replace_tail(0, [other("task"), card("Ask", json!({"name":"typed"}))]);
    let name = |t: &Thread, i: usize| t.messages[i].surface.as_ref().unwrap().model["name"].clone();
    t.replace_tail(
        0,
        [other("task"), other("new"), card("Ask", json!({"name":""}))],
    );
    assert_eq!(name(&t, 2), "typed");
    // Asked again with other questions it is another form.
    t.replace_tail(2, [card("Again", json!({"name":""}))]);
    assert_eq!(name(&t, 2), "");
    assert_eq!(t.messages.len(), 3);
}
