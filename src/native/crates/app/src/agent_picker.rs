// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial
//! The same draft drives a reply, an independent task choice or a machine launch.
use crate::model::{Agent, Pick};
use client::routes as api;
use gpui::{prelude::*, *};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use ui::{
    editor::{Editor, EditorEvent, Mode},
    icons::icon,
    rows::text,
    scale::px,
    theme::{DARK, Interaction, Palette},
};

pub const TERMINAL: &str = "claude-code";
const FIRST: [&str; 5] = [
    "claude-acp",
    "codex-acp",
    "antigravity-acp",
    "kilo",
    "opencode",
];
const CHECK: &str = r#"<path stroke-width="2.5" d="m5 12 4 4L19 6"/>"#;
type Items = Vec<(String, String)>;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Purpose {
    Reply,
    Task,
    Launch,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Commit {
    Nothing,
    Form(Pick),
    Stage(Pick),
    Configure(Pick),
    Clear,
}
pub fn commit(purpose: Purpose, opened: &Pick, draft: &Pick, live: &Pick) -> Commit {
    if opened == draft {
        return Commit::Nothing;
    }
    if purpose != Purpose::Reply {
        return Commit::Form(draft.clone());
    }
    if draft.agent != live.agent {
        return Commit::Stage(draft.clone());
    }
    let mut change = draft.clone();
    if change.model == live.model {
        change.model.clear()
    }
    if change.effort == live.effort {
        change.effort.clear()
    }
    if change.effort.is_empty() && change.model.is_empty() {
        Commit::Clear
    } else {
        Commit::Configure(change)
    }
}
#[derive(Clone, Debug)]
pub struct Pending {
    pub change: Pick,
    pub sending: bool,
    pub started: std::time::Instant,
}
impl Pending {
    pub fn new(change: Pick) -> Self {
        Self {
            change,
            sending: true,
            started: std::time::Instant::now(),
        }
    }
    pub fn confirmed(&self, live: &Agent) -> bool {
        self.change.agent == live.id
            && (self.change.model.is_empty() || self.change.model == live.model)
            && (self.change.effort.is_empty() || self.change.effort == live.effort)
    }
    pub fn shown(&self, live: &Agent) -> Option<Pick> {
        if self.confirmed(live)
            || self.change.agent != live.id
            || self.started.elapsed().as_secs() >= 30
        {
            return None;
        }
        let mut choice = reported(live);
        if !self.change.model.is_empty() {
            choice.model = self.change.model.clone()
        }
        if !self.change.effort.is_empty() {
            choice.effort = self.change.effort.clone()
        }
        Some(choice)
    }
}
/// Scope the session to its own agent. Even one settable report takes
/// precedence over a terminal fallback.
pub fn resolve<'a>(
    live: Option<&'a Agent>,
    chosen: &str,
    terminal: Option<&'a Agent>,
) -> Option<&'a Agent> {
    let id = live.map_or(chosen, |a| a.id.as_str());
    if (id.is_empty() || id == TERMINAL)
        && live.is_none_or(|a| a.models.is_empty() && a.efforts.is_empty())
    {
        return terminal.or(live);
    }
    live
}

pub fn reported(a: &Agent) -> Pick {
    Pick {
        agent: a.id.clone(),
        model: a.model.clone(),
        effort: a.effort.clone(),
        mode: a.mode.clone(),
        ..Default::default()
    }
}
pub fn options(entries: &Value) -> Items {
    entries
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let id = v["id"].as_str().filter(|s| !s.is_empty())?;
            Some((
                id.into(),
                v["name"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(id)
                    .into(),
            ))
        })
        .collect()
}
pub fn properties(entries: &Value, key: &str) -> HashMap<String, String> {
    entries
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            Some((
                v["id"].as_str()?.into(),
                v[key].as_str()?.trim().to_string(),
            ))
        })
        .collect()
}
fn names(values: &[(&str, &str)]) -> Items {
    values
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}
fn effort_choices() -> Items {
    names(&[
        ("", "Default"),
        ("low", "Low"),
        ("medium", "Medium"),
        ("high", "High"),
        ("xhigh", "Extra high"),
        ("max", "Max"),
    ])
}
pub fn name_in<'a>(items: &'a [(String, String)], id: &'a str) -> &'a str {
    items
        .iter()
        .find(|(k, _)| k == id)
        .map_or(id, |v| v.1.as_str())
}
/// The launch list and the running terminal share aliases. Only /model
/// needs a literal "default", whereas a launch omits the model entirely.
pub fn terminal_models(entries: &Value, launch: bool) -> Items {
    const FAMILIES: [(&str, &str); 4] = [
        ("haiku", "Haiku"),
        ("sonnet", "Sonnet"),
        ("opus", "Opus"),
        ("fable", "Fable"),
    ];
    let mut list = options(entries);
    if list.is_empty() {
        list = names(&FAMILIES);
    } else {
        list.retain(|(id, _)| id != "default" && !id.starts_with("claude-"));
        list.sort_by_key(|(id, _)| {
            FAMILIES
                .iter()
                .position(|(k, _)| k == id)
                .unwrap_or(FAMILIES.len())
        });
    }
    list.insert(
        0,
        (
            if launch { "" } else { "default" }.into(),
            default_name(entries),
        ),
    );
    list
}

fn default_name(entries: &Value) -> String {
    entries
        .as_array()
        .and_then(|items| items.iter().find(|v| v["id"] == "default"))
        .and_then(|v| v["description"].as_str())
        .filter(|s| !s.is_empty())
        .map_or("Default".into(), |s| format!("Default ({s})"))
}

pub fn terminal_request(workspace: &str, machine: String) -> client::api::Request<api::AcpModels> {
    api::get_workspaces_id_acp_models(workspace)
        .query("machineId", machine)
        .query("agent", "claude-acp")
}

pub fn terminal_agent(session: &api::SessionView) -> Option<Agent> {
    if session.kind.as_deref() != Some(TERMINAL) || session.status.as_deref() != Some("running") {
        return None;
    }
    Some(Agent {
        id: TERMINAL.into(),
        name: "Claude Code".into(),
        model: session
            .model
            .clone()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "default".into()),
        effort: session.effort.clone().unwrap_or_default(),
        models: terminal_models(&Value::Null, false),
        efforts: effort_choices().into_iter().skip(1).collect(),
        ..Default::default()
    })
}

pub fn display_name(a: &Agent, rail: bool) -> &str {
    if rail && a.id == TERMINAL {
        "Claude Code"
    } else if a.name == a.id && !a.alias.is_empty() {
        &a.alias
    } else {
        &a.name
    }
}

pub fn title(a: &Agent, sel: &Pick, form: bool) -> String {
    let mut labels = vec![];
    if form || !a.models.is_empty() {
        labels.push(if !sel.model.is_empty() {
            name_in(&a.models, &sel.model)
        } else if form {
            "Default"
        } else {
            "Model"
        });
    }
    if !a.efforts.is_empty() {
        labels.push(if !sel.effort.is_empty() {
            name_in(&a.efforts, &sel.effort)
        } else if !form && a.id == TERMINAL {
            "Default"
        } else {
            "Effort"
        });
    }
    if form && a.modes.len() > 1 {
        labels.push(if sel.mode.is_empty() {
            "Mode"
        } else {
            name_in(&a.modes, &sel.mode)
        })
    }
    labels.join(" · ")
}
pub fn rail(attached: &[Agent], catalogue: &[(String, String)], picked: &[String]) -> Items {
    let mut seen = HashSet::new();
    let mut rows = vec![];
    let mut add = |id: &str, label: &str| {
        if !id.is_empty() && seen.insert(id.to_string()) {
            rows.push((
                id.to_owned(),
                if id == TERMINAL {
                    "Claude Code".into()
                } else {
                    label.to_string()
                },
            ));
        }
    };
    for a in attached {
        add(&a.id, display_name(a, true))
    }
    add(TERMINAL, "Claude Code");
    for id in FIRST {
        if catalogue.iter().any(|(k, _)| k == id) {
            add(id, name_in(catalogue, id))
        }
    }
    for id in picked {
        add(id, name_in(catalogue, id))
    }
    rows
}
pub fn catalogue(rows: &[(String, String)], query: &str) -> Items {
    let q = query.trim();
    let needle = q.to_lowercase();
    let mut seen = HashSet::new();
    let mut matches = rows
        .iter()
        .filter(|(k, name)| {
            !k.is_empty()
                && seen.insert(k.as_str())
                && (k.to_lowercase().contains(&needle) || name.to_lowercase().contains(&needle))
        })
        .cloned()
        .collect::<Items>();
    if !q.is_empty()
        && q != TERMINAL
        && !seen.contains(q)
        && crate::screens::launch_value("agent", q)
    {
        matches.push((q.into(), format!("Use {q}")))
    }
    matches
}
fn incompatible(attached: &[Agent], id: &str) -> Option<&'static str> {
    if attached.is_empty() {
        return None;
    }
    if id != TERMINAL && attached.iter().all(|a| a.id == TERMINAL) {
        Some("not while an agent runs in a terminal")
    } else if id == TERMINAL && attached.iter().all(|a| a.id != TERMINAL) {
        Some("not while agents run over ACP")
    } else {
        None
    }
}
fn waits(purpose: Purpose, attached: &[Agent], live: &str, id: &str) -> bool {
    !attached.iter().any(|a| a.id == id)
        && (purpose == Purpose::Task || purpose == Purpose::Reply && id != live)
}
#[std::prelude::v1::test]
fn only_a_running_agent_offers_a_task_its_models() {
    let attached = [Agent {
        id: "codex-acp".into(),
        ..Default::default()
    }];
    for purpose in [Purpose::Task, Purpose::Reply] {
        assert!(!waits(purpose, &attached, "", "codex-acp"));
        assert!(waits(purpose, &attached, "", TERMINAL));
    }
    assert!(waits(Purpose::Task, &[], TERMINAL, TERMINAL));
    assert!(!waits(Purpose::Reply, &[], TERMINAL, TERMINAL));
    assert!(!waits(Purpose::Launch, &[], "", "codex-acp"));
}
fn groups(a: &Agent, q: &str) -> Vec<(String, Items)> {
    let mut result: Vec<(String, Items)> = vec![];
    let q = q.trim().to_lowercase();
    for pair in &a.models {
        let group = a.groups.get(&pair.0).cloned().unwrap_or_default();
        if ![&group, &pair.0, &pair.1]
            .iter()
            .any(|s| s.to_lowercase().contains(&q))
        {
            continue;
        }
        if let Some((_, items)) = result.iter_mut().find(|g| g.0 == group) {
            items.push(pair.clone())
        } else if group.is_empty() {
            result.insert(0, (group, vec![pair.clone()]))
        } else {
            result.push((group, vec![pair.clone()]))
        }
    }
    result
}
#[derive(Clone)]
pub enum Event {
    Change(Pick),
    Terminal,
}
fn without_checksums(local: &Value) -> HashSet<String> {
    local
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["unverified"] == true)
        .filter_map(|row| row["id"].as_str().map(str::to_owned))
        .collect()
}
#[std::prelude::v1::test]
fn only_the_machine_marks_an_install_unverified() {
    let rows = json!([{"id":"first"},{"id":"second","unverified":true},{"id":"first","unverified":false},{"unverified":true}]);
    assert_eq!(without_checksums(&rows), HashSet::from(["second".into()]));
    assert!(without_checksums(&Value::Null).is_empty());
}
pub fn embedded(panel: &Entity<Picker>, p: Palette, cx: &mut App) -> Div {
    if panel.read(cx).palette.stage != p.stage {
        panel.update(cx, |t, cx| {
            t.palette = p;
            t.compact = None;
            for e in [&t.search, &t.models] {
                e.update(cx, |e, cx| {
                    e.palette = p;
                    cx.notify()
                });
            }
            cx.notify()
        })
    }
    let picker = panel.downgrade();
    div()
        .w_full()
        .max_w(px(420.))
        // Like the web's container query, follow the panel even when the
        // sidebar or a split view leaves only part of the window available.
        .on_children_prepainted(move |children, _, cx| {
            if let Some(bounds) = children.first() {
                let wide = bounds.size.width >= px(448.);
                let _ = picker.update(cx, |picker, cx| {
                    if picker.wide != wide {
                        picker.wide = wide;
                        cx.notify();
                    }
                });
            }
        })
        .flex_none()
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(p.line))
        .overflow_hidden()
        .child(panel.clone())
}

// Stored by the profile's existing asynchronous writer. A weak sender cannot
// keep the old writer alive while disconnect waits for it to drain.
#[derive(Default)]
pub struct Launches {
    pub data: Value,
    pub writer: std::sync::Weak<std::sync::mpsc::Sender<crate::drafts::Write>>,
}
impl Global for Launches {}
impl Launches {
    fn record(&mut self, workspace: &str, machine: &str, pick: &Pick) {
        if workspace.is_empty() || machine.is_empty() || pick.agent.is_empty() {
            return;
        }
        let row = &mut self.data["workspaces"][workspace];
        row["machine"] = json!(machine);
        row["agent"] = json!(pick.agent);
        row["choices"][&pick.agent] = json!([pick.model, pick.effort, pick.compact]);
        self.data["defaults"][&pick.agent] = json!([pick.model, pick.effort, pick.compact]);
    }
    fn choices(&self, ws: &str) -> HashMap<String, Pick> {
        let mut choices = HashMap::new();
        for map in [
            &self.data["defaults"],
            &self.data["workspaces"][ws]["choices"],
        ] {
            for (id, v) in map.as_object().into_iter().flatten() {
                let field = |i: usize| v[i].as_str().unwrap_or_default().to_owned();
                choices.insert(
                    id.clone(),
                    Pick {
                        agent: id.clone(),
                        model: field(0),
                        effort: field(1),
                        compact: field(2),
                        mode: String::new(),
                    },
                );
            }
        }
        choices
    }
}
pub fn remember(ws: &str, machine: &str, pick: &Pick, cx: &mut App) {
    if cx.has_global::<Launches>() {
        let history = cx.global_mut::<Launches>();
        history.record(ws, machine, pick);
        if let Some(writer) = history.writer.upgrade() {
            let _ = writer.send(crate::drafts::Write::Draft(
                "agent-launches".into(),
                history.data.to_string(),
            ));
        }
    }
}
pub fn last_machine<'a>(ws: &str, cx: &'a App) -> &'a str {
    cx.try_global::<Launches>()
        .and_then(|h| h.data["workspaces"][ws]["machine"].as_str())
        .unwrap_or_default()
}
#[std::prelude::v1::test]
fn recall_is_scoped_and_excludes_permissions_and_mode() {
    let mut h = Launches::default();
    let mut d = Pick {
        agent: "a".into(),
        model: "old".into(),
        mode: "full".into(),
        ..Default::default()
    };
    h.record("x", "one", &d);
    d.model = "new".into();
    h.record("y", "two", &d);
    assert_eq!(h.choices("x")["a"].model, "old");
    assert_eq!(h.choices("z")["a"].model, "new");
    assert_eq!(h.choices("x")["a"].mode, "");
    assert_eq!(h.data["workspaces"]["x"]["machine"], "one");
}
impl EventEmitter<Event> for Picker {}
pub struct Picker {
    pub workspace: String,
    pub purpose: Purpose,
    pub opened: Pick,
    pub draft: Pick,
    pub live: Pick,
    pub machine: String,
    pub attached: Vec<Agent>,
    terminal: Option<Agent>,
    pub palette: Palette,
    pub unverified: HashSet<String>,
    pub checking: bool,
    pub machine_form: bool,
    wide: bool,
    registry: Items,
    picked: Vec<String>,
    machine_name: String,
    reports: HashMap<String, Value>,
    fetching: HashSet<String>,
    adding: bool,
    search: Entity<Editor>,
    models: Entity<Editor>,
    compact: Option<Entity<ui::forms::Select>>,
    remembered: HashMap<String, Pick>,
}
impl Picker {
    pub fn new(
        workspace: String,
        machine: String,
        purpose: Purpose,
        attached: Vec<Agent>,
        registry: Items,
        mut draft: Pick,
        live: Pick,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut remembered = HashMap::new();
        if purpose == Purpose::Launch
            && let Some(history) = cx.try_global::<Launches>()
        {
            remembered = history.choices(&workspace);
            if draft.agent.is_empty() {
                let id = history.data["workspaces"][&workspace]["agent"]
                    .as_str()
                    .unwrap_or(TERMINAL);
                if let Some(saved) = remembered.get(id) {
                    draft = saved.clone()
                }
            }
        }
        if draft.agent.is_empty() {
            draft.agent = attached
                .first()
                .map_or_else(|| TERMINAL.into(), |a| a.id.clone())
        }
        let mut field = |label: &'static str| {
            let e = cx.new(|cx| {
                let mut field = Editor::new(Mode::Field, label, p, cx);
                field.placeholder = Some(label);
                field.inline = Some(ui::editor::Inline {
                    size: 11.,
                    line: 16.,
                    height: 20.,
                    weight: FontWeight::SEMIBOLD,
                });
                field
            });
            cx.subscribe(&e, |t, _, event, cx| {
                if let EditorEvent::Submit(q) = event {
                    if t.adding {
                        if let Some((id, _)) = catalogue(&t.registry, q).into_iter().next() {
                            t.select(id, cx)
                        }
                    } else {
                        let a = t.agent();
                        if let Some((k, _)) = groups(&a, q).into_iter().flat_map(|r| r.1).next() {
                            t.set("model", k, cx)
                        } else if t.purpose == Purpose::Launch
                            && a.id != TERMINAL
                            && crate::screens::launch_value("model", q.trim())
                        {
                            t.set("model", q.trim().into(), cx)
                        }
                    }
                }
                cx.notify()
            })
            .detach();
            e
        };
        let mut picker = Self {
            workspace,
            machine,
            purpose,
            attached,
            terminal: None,
            registry,
            checking: false,
            machine_form: false,
            wide: false,
            unverified: HashSet::new(),
            picked: vec![live.agent.clone(), draft.agent.clone()],
            live,
            opened: draft.clone(),
            draft,
            palette: p,
            adding: false,
            search: field("Search agents"),
            models: field("Search models"),
            machine_name: String::new(),
            reports: HashMap::new(),
            fetching: HashSet::new(),
            compact: None,
            remembered,
        };
        if purpose == Purpose::Launch {
            picker.lookup(false, cx);
        }
        picker
    }
    /// The issue dialog embeds a task picker without a chip to supply
    /// its session. Launches only need the selected machine.
    pub fn lookup(&mut self, connected: bool, cx: &mut Context<Self>) {
        let Some(api) = cx
            .try_global::<terminal::SessionClient>()
            .map(|s| s.0.clone())
        else {
            return;
        };
        let machine = self.machine.clone();
        let workspace = self.workspace.clone();
        let launch = self.purpose == Purpose::Launch;
        self.checking = true;
        cx.spawn(async move |this, cx| {
            let (name, mut agents, unverified, terminal) = cx
                .background_executor()
                .spawn(async move {
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .unwrap()
                        .block_on(async {
                            let mut terminal = None;
                            let mut name = String::new();
                            let mut local = vec![];
                            if launch {
                                name = api::get_machines()
                                    .send(&api)
                                    .await
                                    .ok()
                                    .and_then(|r| {
                                        r.machines?
                                            .into_iter()
                                            .find(|m| m.id.as_ref() == Some(&machine))?
                                            .name
                                    })
                                    .unwrap_or_default();
                                if !machine.is_empty() {
                                    local = api::get_machines_id_acp_agents(&machine)
                                        .send(&api)
                                        .await
                                        .ok()
                                        .and_then(|r| r.agents)
                                        .unwrap_or_default();
                                }
                            } else if connected
                                && let Ok(response) =
                                    api::get_workspaces_id_session(&workspace).send(&api).await
                                && let Some(session) = response.session
                                && let Some(mut agent) = terminal_agent(&session)
                            {
                                if let Ok(result) = terminal_request(
                                    &workspace,
                                    session.machine_id.unwrap_or_default(),
                                )
                                .send(&api)
                                .await
                                {
                                    agent.models = terminal_models(&json!(result.models), false);
                                }
                                terminal = Some(agent);
                            }
                            let mut entries = api::get_acp_registry_agents()
                                .send(&api)
                                .await
                                .ok()
                                .map(|r| options(&json!(r.agents)))
                                .unwrap_or_default();
                            let local = json!(local);
                            entries.extend(options(&local));
                            (name, entries, without_checksums(&local), terminal)
                        })
                })
                .await;
            let _ = this.update(cx, |t, cx| {
                t.checking = false;
                t.unverified = unverified;
                t.registry.append(&mut agents);
                t.set_terminal(terminal);
                t.machine_name = name;
                t.load_models(cx);
                cx.notify()
            });
        })
        .detach()
    }
    pub fn recheck(&mut self, cx: &mut Context<Self>) {
        self.reports.remove(&self.draft.agent);
        self.load_models(cx);
        cx.notify()
    }
    pub fn compact_menu_open(&self, cx: &App) -> bool {
        self.compact
            .as_ref()
            .is_some_and(|field| field.read(cx).is_open())
    }
    pub fn checking_launch(&self) -> bool {
        self.checking || self.draft.agent != TERMINAL && self.fetching.contains(&self.draft.agent)
    }
    pub fn needs_sign_in(&self) -> bool {
        self.draft.agent != TERMINAL
            && self
                .reports
                .get(&self.draft.agent)
                .is_some_and(|v| v["signInRequired"] == true)
    }
    fn load_models(&mut self, cx: &mut Context<Self>) {
        let id = self.draft.agent.clone();
        if self.purpose != Purpose::Launch
            || self.workspace.is_empty()
            || self.machine.is_empty()
            || self.reports.contains_key(&id)
            || self.fetching.contains(&id)
            || self
                .attached
                .iter()
                .any(|a| a.id == id && !a.models.is_empty())
        {
            return;
        }
        let Some(api) = cx
            .try_global::<terminal::SessionClient>()
            .map(|s| s.0.clone())
        else {
            return;
        };
        let ws = self.workspace.clone();
        let machine = self.machine.clone();
        self.fetching.insert(id.clone());
        cx.spawn(async move |this, cx| {
            let agent = if id == TERMINAL {
                "claude-acp".to_owned()
            } else {
                id.clone()
            };
            let response = cx
                .background_executor()
                .spawn(async move {
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .unwrap()
                        .block_on(
                            api::get_workspaces_id_acp_models(&ws)
                                .query("machineId", machine)
                                .query("agent", agent)
                                .send(&api),
                        )
                        .ok()
                        .map(|v| json!(v))
                        .unwrap_or_default()
                })
                .await;
            let _ = this.update(cx, |t, cx| {
                t.fetching.remove(&id);
                t.reports.insert(id, response);
                cx.notify()
            });
        })
        .detach()
    }
    pub fn set_terminal(&mut self, agent: Option<Agent>) {
        let agent = agent.filter(|_| {
            self.attached
                .iter()
                .filter(|a| a.id == TERMINAL)
                .all(|a| a.models.is_empty() && a.efforts.is_empty())
        });
        // A session can arrive while the picker is open. Never replace a
        // saved form pick or an edit already made in this visit.
        if self.terminal.is_none()
            && let Some(a) = &agent
            && self.draft.agent == TERMINAL
            && self.draft == self.opened
            && self.draft.model.is_empty()
            && self.draft.effort.is_empty()
            && self.live.agent == TERMINAL
        {
            self.live = reported(a);
            self.opened = self.live.clone();
            self.draft = self.live.clone();
        }
        self.terminal = agent;
    }
    pub fn via_terminal(&self) -> bool {
        self.terminal.is_some() && self.live.agent == TERMINAL
    }
    pub fn agent(&self) -> Agent {
        let id = &self.draft.agent;
        let mut a = self
            .attached
            .iter()
            .find(|a| a.id == *id)
            .cloned()
            .unwrap_or_else(|| Agent {
                id: id.clone(),
                name: name_in(&self.registry, id).to_owned(),
                ..Default::default()
            });
        if id == TERMINAL {
            if let Some(terminal) = &self.terminal {
                return terminal.clone();
            }
            a.name = "Claude Code".into()
        }
        if self.purpose != Purpose::Launch {
            if waits(self.purpose, &self.attached, &self.live.agent, id)
                || a.models.is_empty() && self.purpose == Purpose::Task
            {
                a.models = names(&[("", "Default")]);
            }
            return a;
        }
        let r = self.reports.get(id).unwrap_or(&Value::Null);
        if id == TERMINAL {
            a.models = terminal_models(&r["models"], true);
        } else if a.models.is_empty() {
            let mut list = options(&r["models"]);
            list.retain(|v| v.0 != "default");
            a.groups = properties(&r["models"], "group");
            list.insert(0, (String::new(), default_name(&r["models"])));
            a.models = list;
            if a.modes.is_empty() {
                a.modes = options(&r["modes"]);
                a.mode_notes = properties(&r["modes"], "description");
                a.mode = r["currentMode"].as_str().unwrap_or_default().into()
            }
        }
        if a.efforts.is_empty() {
            a.efforts = effort_choices();
        }
        a
    }
    fn changed(&self, cx: &mut Context<Self>) {
        cx.emit(Event::Change(self.draft.clone()));
        cx.notify()
    }
    fn select(&mut self, id: String, cx: &mut Context<Self>) {
        if self.purpose == Purpose::Task && incompatible(&self.attached, &id).is_some() {
            return;
        }
        self.adding = false;
        self.models.update(cx, |e, cx| e.set_value("", cx));
        if self.draft.agent != id {
            self.remembered
                .insert(self.draft.agent.clone(), self.draft.clone());
            self.draft = self
                .remembered
                .get(&id)
                .cloned()
                .or_else(|| self.terminal.as_ref().filter(|a| a.id == id).map(reported))
                .or_else(|| self.attached.iter().find(|a| a.id == id).map(reported))
                .unwrap_or_else(|| Pick {
                    agent: id.clone(),
                    ..Default::default()
                });
            if self.purpose == Purpose::Launch {
                self.draft.mode.clear()
            }
            if !self.picked.contains(&id) {
                self.picked.push(id)
            }
            self.load_models(cx);
            self.changed(cx)
        }
        cx.notify()
    }
    fn set(&mut self, key: &str, value: String, cx: &mut Context<Self>) {
        match key {
            "model" => {
                self.draft.model = value;
                self.models.update(cx, |e, cx| e.set_value("", cx))
            }
            "effort" => self.draft.effort = value,
            "mode" => self.draft.mode = value,
            "compact" => self.draft.compact = value,
            _ => return,
        }
        self.changed(cx)
    }
}

fn col() -> Div {
    div().flex().flex_col().min_w_0()
}
fn row() -> Div {
    div().flex().items_center().min_w_0()
}
fn button(id: String, label: String, p: Palette) -> Stateful<Div> {
    picker_button(id, label, p, p.focus_edge())
}
fn rail_button(id: String, label: String, p: Palette) -> Stateful<Div> {
    picker_button(id, label, p, ui::theme::LIGHT.focus_edge())
}
fn picker_button(id: String, label: String, p: Palette, edge: u32) -> Stateful<Div> {
    ui::rows::pressable(id, label, p)
        .flex_none()
        .focus_visible(move |d| d.shadow(ui::theme::ring((edge << 8) | 255, 1.)))
}
fn header(p: Palette) -> Div {
    row()
        .h(px(40.))
        .px(px(14.))
        .gap(px(8.))
        .border_b_1()
        .border_color(rgb(p.line))
        .flex_none()
}
fn small(s: impl Into<SharedString>, c: u32) -> Div {
    text(s, 10., 15., c).font_weight(FontWeight::BOLD)
}
fn line(s: impl Into<SharedString>, c: u32) -> Div {
    text(s, 11., 16., c).font_weight(FontWeight::SEMIBOLD)
}
fn scroll(id: &'static str) -> Stateful<Div> {
    col()
        .id(id)
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(6.))
        .gap(px(1.))
}
impl Picker {
    pub fn modes(&self) -> bool {
        self.purpose != Purpose::Reply && self.agent().modes.len() > 1
    }
    fn disabled(&self, id: &str) -> Option<&'static str> {
        if self.purpose != Purpose::Task {
            None
        } else {
            incompatible(&self.attached, id)
        }
    }
    fn rail(&self, agents: &Items, cx: &Context<Self>) -> Stateful<Div> {
        let p = self.palette;
        let dark = p.stage == DARK.stage;
        let bg = if dark { 0x101012 } else { 0xf9fafb };
        let mut rail = scroll("agent-rail")
            .role(Role::RadioGroup)
            .aria_label("Agent")
            .flex_none()
            .w(px(44.))
            .gap(px(4.))
            .p(px(4.))
            .border_r_1()
            .border_color(rgb(p.line))
            .bg(rgb(bg));
        for (id, name) in agents {
            let disabled = self.disabled(id);
            let active = !self.adding && *id == self.draft.agent;
            let running = self.attached.iter().any(|a| a.id == *id);
            let terminal = id == TERMINAL;
            let tip = [
                Some(name.as_str()),
                Some(if terminal {
                    "in a terminal"
                } else {
                    "over ACP"
                }),
                running.then_some("running"),
                disabled,
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
            let key = id.clone();
            let tile = if dark { 0x27272a } else { 0xffffff };
            let palette = p.selectable(active || disabled.is_some(), Interaction::AgentRail);
            rail = rail.child(
                rail_button(format!("agent-{id}"), tip.clone(), palette)
                    .role(Role::RadioButton)
                    .aria_selected(active)
                    .tooltip(ui::tooltip::title(tip.clone()))
                    .relative()
                    .size(px(35.))
                    .justify_center()
                    .when(active, |d| {
                        d.bg(rgb(tile)).border_1().border_color(rgb(p.rail)).child(
                            div()
                                .absolute()
                                .left(px(-5.))
                                .top(px(7.))
                                .w(px(3.))
                                .h(px(20.))
                                .rounded_r(px(4.))
                                .bg(rgb(p.ink)),
                        )
                    })
                    .when(disabled.is_some(), |d| d.opacity(0.4).cursor_not_allowed())
                    .child(ui::agent_logo(
                        &format!("{id} {name}"),
                        20.,
                        p,
                        terminal,
                        false,
                        if active { tile } else { bg },
                    ))
                    .when(running, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(2.))
                                .right(px(2.))
                                .rounded_full()
                                .size(px(10.))
                                .border_2()
                                .border_color(rgb(bg))
                                .bg(rgb(0x00c950)),
                        )
                    })
                    .on_click(cx.listener(move |t, _, w, cx| {
                        if disabled.is_some() {
                            return;
                        }
                        t.select(key.clone(), cx);
                        if t.searchable(&t.agent()) {
                            let handle = t.models.read(cx).focus_handle(cx);
                            w.on_next_frame(move |w, cx| w.focus(&handle, cx))
                        }
                    })),
            );
        }
        if self.disabled("acp").is_none() {
            let palette = p.selectable(self.adding, Interaction::AgentRail);
            rail = rail.child(
                rail_button("add-agent".into(), "Add an agent".into(), palette)
                    .aria_expanded(self.adding)
                    .size(px(35.))
                    .justify_center()
                    .when(self.adding, |d| d.bg(rgb(p.stage)))
                    .tooltip(ui::tooltip::title("Add an agent"))
                    .child(icon(
                        r#"<path stroke-width="2" d="M5 12h14M12 5v14"/>"#,
                        16.,
                        p.muted,
                    ))
                    .on_click(cx.listener(|t, _, w, cx| {
                        t.adding = !t.adding;
                        t.search.update(cx, |e, cx| e.set_value("", cx));
                        if t.adding {
                            let h = t.search.read(cx).focus_handle(cx);
                            w.on_next_frame(move |w, cx| w.focus(&h, cx))
                        }
                        cx.notify()
                    })),
            )
        }
        rail
    }
    fn choice(
        &self,
        key: &'static str,
        id: &str,
        label: &str,
        active: bool,
        tip: Option<String>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let p = self.palette;
        let value = id.to_owned();
        let palette = p.selectable(active, Interaction::Row);
        button(format!("{key}-{id}"), label.to_owned(), palette)
            .role(Role::RadioButton)
            .aria_selected(active)
            .h(px(28.))
            .px(px(8.))
            .gap(px(8.))
            .when(active, |d| {
                d.bg(rgb(if p.stage == DARK.stage {
                    0x27272a
                } else {
                    0xf3f4f6
                }))
            })
            .when_some(tip, |d, msg| d.tooltip(ui::tooltip::title(msg.clone())))
            .child(
                line(label.to_owned(), if active { p.ink } else { p.quiet })
                    .min_w_0()
                    .flex_1()
                    .truncate(),
            )
            .when(active, |d| d.child(icon(CHECK, 14., p.ink)))
            .on_click(cx.listener(move |t, _, _, cx| t.set(key, value.clone(), cx)))
    }
    fn search_box(&self, field: &Entity<Editor>) -> Div {
        header(self.palette)
            .child(icon(ui::icons::SEARCH, 14., self.palette.muted))
            .child(div().min_w_0().flex_1().child(field.clone()))
    }
    fn add(&self, agents: &Items, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let options = catalogue(&self.registry, self.search.read(cx).value());
        let mut list = scroll("agents-list");
        if options.is_empty() {
            list = list.child(line("No match", p.muted).p(px(8.)))
        }
        for (id, name) in options {
            let key = id.clone();
            let palette = p.on(Interaction::Row);
            list = list.child(
                button(format!("catalogue-{id}"), name.clone(), palette)
                    .h(px(28.))
                    .px(px(8.))
                    .gap(px(10.))
                    .child(ui::agent_logo(
                        &format!("{id} {name}"),
                        16.,
                        p,
                        false,
                        false,
                        p.stage,
                    ))
                    .child(line(name, p.button).truncate())
                    .when(agents.iter().any(|a| a.0 == id), |d| {
                        d.child(small("✓ Added", p.muted))
                    })
                    .child(div().flex_1())
                    .child(
                        text(id, 10., 14., p.muted)
                            .font_family(ui::fonts::system_mono())
                            .truncate(),
                    )
                    .on_click(cx.listener(move |t, _, _, cx| t.select(key.clone(), cx))),
            )
        }
        col()
            .flex_1()
            .child(self.search_box(&self.search))
            .child(list)
    }
    fn searchable(&self, a: &Agent) -> bool {
        a.models.len() > 8 || self.purpose == Purpose::Launch && a.id != TERMINAL
    }
    fn model_column(&self, a: &Agent, wide: bool, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let terminal = a.id == TERMINAL;
        let search = self.searchable(a);
        let head = if search {
            self.search_box(&self.models)
        } else {
            header(p).child(small(a.name.to_uppercase(), p.ink).flex_1().truncate())
        };
        let mut list = scroll("models-list")
            .role(Role::RadioGroup)
            .aria_label("Model");
        let q = if search {
            self.models.read(cx).value().trim()
        } else {
            ""
        };
        let state = self.reports.get(&a.id).unwrap_or(&Value::Null);
        let machine = if self.machine_name.is_empty() {
            String::new()
        } else {
            format!(" on {}", self.machine_name)
        };
        let standing = if terminal {
            None
        } else if state["signInRequired"] == true {
            Some((
                format!("Not signed in{machine}"),
                "Sign in to list its models and start it.",
            ))
        } else if state["notInstalled"] == true {
            Some((
                format!("Not installed{machine} yet"),
                "Starting it installs it first; the terminal shows the download.",
            ))
        } else {
            None
        };
        if let Some((title, body)) = standing {
            list = list.child(
                col()
                    .gap(px(4.))
                    .p(px(8.))
                    .child(line(title, p.ink))
                    .child(text(body, 11., 16., p.quiet).whitespace_normal()),
            )
        } else {
            let shown = groups(a, q);
            let typed = self.purpose == Purpose::Launch
                && !terminal
                && !q.is_empty()
                && crate::screens::launch_value("model", q)
                && !a.models.iter().any(|m| m.0 == q);
            if shown.is_empty() && !typed {
                list = list.child(line("No match", p.muted).p(px(8.)))
            }
            for (name, models) in shown {
                if !name.is_empty() {
                    list = list.child(
                        text(name.to_uppercase(), 9., 14., p.muted)
                            .font_weight(FontWeight::BOLD)
                            .mt(px(10.))
                            .mb(px(4.))
                            .px(px(8.)),
                    )
                }
                for (id, label) in models {
                    list = list.child(self.choice(
                        "model",
                        &id,
                        &label,
                        id == self.draft.model,
                        Some(label.clone()),
                        cx,
                    ))
                }
            }
            if typed {
                list = list.child(self.choice("model", q, &format!("Use {q}"), false, None, cx))
            }
        }
        let active = self.attached.iter().any(|v| v.id == a.id);
        let note = if self.fetching.contains(&a.id) {
            format!("Loading {}'s models…", a.name)
        } else if self.purpose == Purpose::Reply && a.id != self.live.agent {
            if active {
                format!(
                    "Send hands this task to {}, which starts it over and reads the thread.",
                    a.name
                )
            } else {
                format!(
                    "{} isn't running here: Send starts it and hands it this task, on its default model.",
                    a.name
                )
            }
        } else if !active && self.purpose == Purpose::Task {
            format!(
                "{} isn't running here. The task waits for it, and starts on its default model.",
                a.name
            )
        } else if self.purpose == Purpose::Launch
            && !terminal
            && a.models.len() == 1
            && state["signInRequired"] != true
            && state["notInstalled"] != true
        {
            if self.workspace.is_empty() {
                format!("Pick a workspace to list {}'s models.", a.name)
            } else {
                "This machine listed no models for it yet. Type one, or start on its default."
                    .into()
            }
        } else {
            String::new()
        };
        if !note.is_empty() && q.is_empty() {
            list = list.child(
                text(note, 11., 16., p.muted)
                    .p(px(8.))
                    .whitespace_normal()
                    .flex_none(),
            )
        }
        col()
            .flex_1()
            .child(head.when(a.efforts.is_empty() || wide, |head| {
                head.child(small(if terminal { "TERMINAL" } else { "ACP" }, p.muted))
            }))
            .child(list)
    }
}
impl Render for Picker {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let a = self.agent();
        let agents = rail(&self.attached, &self.registry, &self.picked);
        let n = a.models.len() + groups(&a, "").iter().filter(|g| !g.0.is_empty()).count();
        let compact = self.purpose == Purpose::Launch && a.id == TERMINAL;
        let height = (52 + 29 * n)
            .max(52 + 29 * a.efforts.len() + if compact { 56 } else { 0 })
            .max(44 + 40 * agents.len())
            .min(296);
        let height = if self.machine_form {
            (52. + 29. * n as f32)
                .min(ui::scale::units(w.viewport_size().height) - 480.)
                .clamp(296., 640.) as usize
                - 2
        } else if self.purpose == Purpose::Launch {
            296
        } else {
            height
        };
        let mut main = div()
            .flex()
            .items_stretch()
            .h(px(height as f32))
            .min_h_0()
            .flex_none()
            .child(self.rail(&agents, cx));
        if self.adding {
            main = main.child(self.add(&agents, cx))
        } else {
            let wide = self.wide;
            main = main.child(self.model_column(&a, wide, cx));
            if !a.efforts.is_empty() {
                let mut items = scroll("efforts-list")
                    .when(compact, |items| {
                        items.max_h(px(11. + 29. * a.efforts.len() as f32))
                    })
                    .role(Role::RadioGroup)
                    .aria_label("Effort");
                for (k, name) in &a.efforts {
                    items = items.child(self.choice(
                        "effort",
                        k,
                        name,
                        k == &self.draft.effort,
                        a.effort_help.get(k).cloned(),
                        cx,
                    ))
                }
                let mut side = col()
                    .w(px(if wide {
                        148.
                    } else if w.viewport_size().width < px(420.) {
                        108.
                    } else {
                        128.
                    }))
                    .max_w(relative(if self.purpose == Purpose::Launch {
                        0.45
                    } else {
                        0.37
                    }))
                    .flex_none()
                    .bg(rgb(if p.stage == DARK.stage {
                        0x131316
                    } else {
                        0xfbfcfd
                    }))
                    .border_l_1()
                    .border_color(rgb(p.line))
                    .child(
                        header(p)
                            .id("effort-title")
                            .tooltip(ui::tooltip::title("Reasoning effort"))
                            .child(small("EFFORT", p.ink)),
                    )
                    .child(items);
                if compact {
                    use ui::forms::{Choice, Select, SelectKind};
                    let selector = self.compact.get_or_insert_with(|| {
                        let choices = (1..=9)
                            .map(|i| {
                                let value = format!("{i}00k");
                                let (id, name) = if i == 4 {
                                    (String::new(), "400k (default)".to_owned())
                                } else {
                                    (value.clone(), value)
                                };
                                Choice {
                                    id,
                                    name,
                                    detail: String::new(),
                                }
                            })
                            .collect();
                        let menu = cx.new(|cx| {
                            Select::new(
                                SelectKind::Select,
                                "Auto-compact",
                                choices,
                                &self.draft.compact,
                                p,
                                cx,
                            )
                            .compact()
                            .paired_arrows()
                        });
                        cx.subscribe(&menu, |t, _, event: &ui::forms::Picked, cx| {
                            t.set("compact", event.0.clone(), cx)
                        })
                        .detach();
                        menu
                    });
                    side = side.child(
                        col()
                            .border_t_1()
                            .border_color(rgb(p.line))
                            .p(px(6.))
                            .flex_none()
                            .child(
                                ui::rows::tracked(
                                    "AUTO-COMPACT",
                                    9.,
                                    0.45,
                                    p.muted,
                                    FontWeight::BOLD,
                                )
                                .px(px(8.))
                                .py(px(4.)),
                            )
                            .child(selector.clone()),
                    );
                }
                main = main.child(side)
            }
        }
        let mut panel = col().w_full().bg(rgb(p.stage)).child(main);
        if self.modes() {
            let mode = if self.draft.mode.is_empty() {
                &a.mode
            } else {
                &self.draft.mode
            };
            let mut modes = row()
                .flex_wrap()
                .gap(px(3.))
                .child(small("MODE", p.ink).mr(px(9.)));
            for (id, name) in &a.modes {
                modes = modes.child(self.choice(
                    "mode",
                    id,
                    name,
                    mode == id,
                    a.mode_notes.get(id).cloned(),
                    cx,
                ))
            }
            panel = panel.child(
                col()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .px(px(14.))
                    .py(px(10.))
                    .gap(px(6.))
                    .child(modes)
                    .when_some(a.mode_notes.get(mode).cloned(), |d, n| {
                        d.child(text(n, 10., 16., p.quiet).whitespace_normal())
                    }),
            )
        }
        if self.purpose == Purpose::Reply
            && self.live.agent == TERMINAL
            && a.id == TERMINAL
            && self.terminal.is_some()
        {
            panel=panel.child(col().border_t_1().border_color(rgb(p.line)).px(px(14.)).py(px(10.))
                .child(text("Typed into Claude Code's terminal as /model or /effort, which it also saves as its default. Mid-turn it may ask you to confirm there:",10.,16.,p.quiet).whitespace_normal())
                .child(button("agent-terminal".into(),"open its terminal".into(),p).child(small("open its terminal",p.button).underline()).on_click(cx.listener(|_,_,_,cx|cx.emit(Event::Terminal)))))
        }
        panel
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[std::prelude::v1::test]
    fn terminal_labels_use_session_defaults_and_keep_the_form_distinct() {
        for (model, effort, reply, form) in [
            ("opus", "high", "Opus · High", "Opus · High"),
            ("sonnet", "", "Sonnet · Default", "Sonnet · Effort"),
            ("", "xhigh", "Default · Extra high", "Default · Extra high"),
            ("", "", "Default · Default", "Default · Effort"),
            ("other", "future", "other · future", "other · future"),
        ] {
            let session = serde_json::from_value(
                json!({"kind":TERMINAL,"status":"running","model":model,"effort":effort}),
            )
            .unwrap();
            let a = terminal_agent(&session).unwrap();
            assert_eq!(title(&a, &reported(&a), false), reply);
            assert_eq!(title(&a, &reported(&a), true), form);
            assert!(!a.efforts.iter().any(|e| e.0.is_empty()));
        }
    }
    #[std::prelude::v1::test]
    fn launch_and_terminal_offer_only_aliases_in_family_order() {
        let models = json!([{"id":"other"},{"id":"opus","name":"Opus 4"},{"id":"claude-opus-4"},{"id":"default","description":"Sonnet"},{"id":"haiku"},{"id":"second"}]);
        let mut expected = names(&[
            ("default", "Default (Sonnet)"),
            ("haiku", "haiku"),
            ("opus", "Opus 4"),
            ("other", "other"),
            ("second", "second"),
        ]);
        assert_eq!(terminal_models(&models, false), expected);
        expected[0].0.clear();
        assert_eq!(terminal_models(&models, true), expected);
        assert_eq!(
            terminal_models(&json!([{"id":"claude-versioned"}]), false),
            names(&[("default", "Default")])
        );
        assert_eq!(terminal_models(&json!([]), true)[3].1, "Opus");
    }
    #[std::prelude::v1::test]
    fn only_the_tasks_agent_supplies_its_choices() {
        let agent = crate::records::agent(&json!({"agent":TERMINAL,"name":TERMINAL})).unwrap();
        assert_eq!(display_name(&agent, false), TERMINAL);
        assert_eq!(display_name(&agent, true), "Claude Code");
        let session =
            serde_json::from_value(json!({"kind":TERMINAL,"status":"running","model":"opus"}))
                .unwrap();
        let terminal = terminal_agent(&session);
        let other =
            crate::records::agent(&json!({"agent":"review","name":"alias","title":"Reviewer"}))
                .unwrap();
        let space = crate::model::Space {
            agents: vec![other, agent],
            ..Default::default()
        };
        for (id, name) in [
            ("alias", "Reviewer"),
            ("review", "Reviewer"),
            (TERMINAL, "Claude Code"),
        ] {
            assert_eq!(
                resolve(space.current(id), id, terminal.as_ref())
                    .unwrap()
                    .name,
                name
            );
        }
        assert!(resolve(None, "stopped", terminal.as_ref()).is_none());
        for field in ["models", "effort"] {
            let live = crate::records::agent(&json!({"agent":TERMINAL,"models":{"canSet":field=="models","models":[{"id":"a","name":"A"}],"currentModel":"a"},"effort":{"canSet":field=="effort","efforts":[{"id":"b","name":"B"}],"currentEffort":"b"}})).unwrap();
            let selected = resolve(Some(&live), TERMINAL, terminal.as_ref()).unwrap();
            assert_eq!(
                title(selected, &reported(selected), false),
                if field == "models" { "A" } else { "B" }
            );
        }
    }
    #[std::prelude::v1::test]
    fn picks_have_separate_commit_paths() {
        let live = Pick {
            agent: "first".into(),
            model: "a".into(),
            ..Default::default()
        };
        let mut draft = live.clone();
        draft.model = "new".into();
        assert_eq!(
            commit(Purpose::Task, &live, &draft, &live),
            Commit::Form(draft.clone())
        );
        assert_eq!(
            commit(Purpose::Reply, &live, &draft, &live),
            Commit::Configure(draft.clone())
        );
        draft.agent = "second".into();
        assert_eq!(
            commit(Purpose::Reply, &live, &draft, &live),
            Commit::Stage(draft.clone())
        );
        assert_eq!(commit(Purpose::Reply, &draft, &live, &live), Commit::Clear);
        assert_eq!(
            commit(Purpose::Reply, &draft, &draft, &live),
            Commit::Nothing
        );
    }
    #[std::prelude::v1::test]
    fn a_report_or_timeout_restores_the_truth() {
        let mut a = Agent {
            id: "a".into(),
            model: "actual".into(),
            effort: "high".into(),
            ..Default::default()
        };
        let mut pending = Pending::new(Pick {
            agent: a.id.clone(),
            model: "requested".into(),
            ..Default::default()
        });
        let view = pending.shown(&a).unwrap();
        assert_eq!(view.effort, "high");
        assert_eq!(view.model, "requested");
        pending.started -= std::time::Duration::from_secs(31);
        assert!(pending.shown(&a).is_none());
        assert_eq!(reported(&a).model, "actual");
        a.model = "requested".into();
        assert!(pending.confirmed(&a));
    }
    #[std::prelude::v1::test]
    fn running_first_then_registry_and_typed_names() {
        let rows = names(&[
            ("kilo", "Kilo"),
            ("codex-acp", "Codex"),
            ("other", "Remote"),
        ]);
        let mut a = Agent {
            id: "kilo".into(),
            name: "Kilo".into(),
            ..Default::default()
        };
        assert_eq!(
            rail(&[a.clone()], &rows, &["my-agent".into()])
                .iter()
                .map(|e| e.0.as_str())
                .collect::<Vec<_>>(),
            ["kilo", "claude-code", "codex-acp", "my-agent"]
        );
        assert!(incompatible(&[a.clone()], TERMINAL).is_some());
        assert!(incompatible(&[a.clone()], "other").is_none());
        a.id = TERMINAL.into();
        assert!(incompatible(&[a.clone()], "other").is_some());
        assert_eq!(catalogue(&rows, " Remote ")[0].0, "other");
        assert!(catalogue(&rows, "../bad").is_empty());
        a.models = names(&[("x", "X"), ("", "Default"), ("z", "Z")]);
        a.groups.insert("x".into(), "A".into());
        a.groups.insert("z".into(), "A".into());
        assert_eq!(groups(&a, "")[0].0, "");
        assert_eq!(groups(&a, "A")[1].1.len(), 2);
    }
}
