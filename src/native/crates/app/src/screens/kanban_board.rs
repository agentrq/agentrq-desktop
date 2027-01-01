// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V013. The scope of a board and the workspace that owns a card can differ.
use super::*;
use crate::agent_picker::{self, Picker, Purpose};
use gpui::{AnimationExt, MouseButton, Render};
use ui::forms::{Action, Choice, Select, SelectKind};

const LANES: [(&str, &str, u32); 5] = [
    ("cron", "Scheduled", 0x53eafd),
    ("notstarted", "Not Started", 0x99a1af),
    ("ongoing", "Ongoing", 0x00c950),
    ("blocked", "Blocked", 0xfb2c36),
    ("completed", "Done", 0x00c950),
];
const BOT: &str = ui::icons::AGENT;
const PERSON: &str = ui::icons::PERSON;
#[derive(Clone, Default, PartialEq, Debug)]
struct Scope {
    workspace: String,
    team: String,
    shared: String,
    member: String,
}
impl Scope {
    fn resolve(path: &str, board: &Board) -> Self {
        let parent = |id: &str| {
            board
                .space(id)
                .map(|s| s.parent.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| id.into())
        };
        match base(path).split('/').collect::<Vec<_>>().as_slice() {
            ["", "workspaces", id, "board"] => Self {
                workspace: parent(id),
                ..Default::default()
            },
            ["", "teams", id, "kanban"] => Self {
                team: id.to_string(),
                shared: screens::account::query(path, "workspace"),
                member: screens::account::query(path, "member"),
                ..Default::default()
            },
            _ => Self::default(),
        }
    }
    fn chat(&self, key: &Key, path: &str) -> String {
        let mut link = if self.workspace.is_empty() {
            key.path(&format!("{}/chat", base(path)))
        } else {
            format!("/workspaces/{}/board/chat/{}", key.space, key.id)
        };
        link.push_str(suffix(path));
        link
    }
}
#[derive(Clone, Default)]
struct Card {
    task: Task,
    human: bool,
    agent: String,
    order: f64,
    changed: i64,
    proposed: bool,
    worked: i64,
    since: i64,
    working: i64,
}
fn stamp(raw: Option<&str>) -> i64 {
    raw.and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map_or(0, |d| d.timestamp_millis())
}
fn compact_age(created: Option<i64>, now: i64, fallback: &str) -> String {
    created
        .map(|start| crate::records::relative(now - start))
        .unwrap_or_else(|| fallback.to_owned())
}

#[test]
fn compact_card_age_preserves_undated_labels() {
    assert_eq!(compact_age(None, 9000, "Just now"), "Just now");
    assert_eq!(compact_age(Some(1800), 9000, "2 hours ago"), "2h");
}

fn age(secs: i64) -> String {
    for (unit, n) in [
        ("year", 31536000),
        ("month", 2592000),
        ("day", 86400),
        ("hour", 3600),
        ("minute", 60),
    ] {
        if secs >= n {
            return format!(
                "{} {unit}{} ago",
                secs / n,
                if secs / n == 1 { "" } else { "s" }
            );
        }
    }
    "Just now".into()
}
impl Card {
    fn from_wire(mut t: r::Task, scope: &Scope) -> Option<Self> {
        if t.workspace_id.is_none() {
            t.workspace_id = Some(scope.workspace.clone())
        }
        let created = stamp(t.created_at.as_deref());
        let human = t.assignee.as_deref() != Some("agent");
        let timing = t.timing.clone().unwrap_or_default();
        let mut card = Self {
            human,
            agent: t.agent.clone().unwrap_or_default(),
            proposed: human
                && t.status.as_deref() == Some("notstarted")
                && t.created_by.as_deref() == Some("agent"),
            order: t
                .sort_order
                .filter(|v| *v != 0.)
                .unwrap_or(created as f64 / 1000.),
            changed: stamp(t.updated_at.as_deref()),
            worked: timing.worked_seconds.unwrap_or_default(),
            since: stamp(timing.status_since.as_deref()),
            working: stamp(timing.working_since.as_deref()),
            task: crate::records::summary(t)?,
        };
        card.task.age = age(if created > 0 {
            (chrono::Utc::now().timestamp_millis() - created) / 1000
        } else {
            0
        });
        Some(card)
    }
    fn lane(&self) -> usize {
        match self.task.status.as_str() {
            "paused" if !self.task.schedule.is_empty() => 0,
            "paused" => 1,
            "rejected" => 4,
            s => LANES.iter().position(|v| v.0 == s).unwrap_or(1),
        }
    }
    fn movable(&self) -> bool {
        !matches!(self.task.status.as_str(), "paused" | "cron")
    }
}
#[derive(Default)]
pub(super) struct State {
    spin: Option<Spin>,
    scope: Option<Scope>,
    cards: Vec<Card>,
    more: [bool; 5],
    limits: [usize; 5],
    revision: u64,
    pub(super) loading: bool,
    error: Option<String>,
    busy: bool,
}
impl State {
    fn sorted(&self, lane: usize) -> Vec<&Card> {
        self.indices(lane)
            .into_iter()
            .map(|i| &self.cards[i])
            .collect()
    }
    fn indices(&self, lane: usize) -> Vec<usize> {
        let mut cards: Vec<_> = self
            .cards
            .iter()
            .enumerate()
            .filter_map(|(i, c)| (c.lane() == lane).then_some(i))
            .collect();
        if lane == 4 {
            cards.sort_by_key(|&i| std::cmp::Reverse(self.cards[i].changed))
        } else {
            cards.sort_by(|&a, &b| self.cards[a].order.total_cmp(&self.cards[b].order))
        }
        cards
    }
    fn adjacent_card(
        &self,
        lane: usize,
        row: usize,
        key: &str,
        chat: bool,
    ) -> Option<(usize, usize)> {
        let len = |n| self.cards.iter().filter(|c| c.lane() == n).count();
        let target = match key {
            "left" => (usize::from(chat)..lane).rev().find(|&i| len(i) > 0)?,
            "right" => (lane + 1..LANES.len()).find(|&i| len(i) > 0)?,
            "up" => return Some((lane, row.checked_sub(1)?)),
            "down" if row + 1 < len(lane) => return Some((lane, row + 1)),
            "home" => return Some((lane, 0)),
            "end" => return Some((lane, len(lane).checked_sub(1)?)),
            _ => return None,
        };
        Some((target, row.min(len(target) - 1)))
    }
    fn step(&self, k: &Key, key: &str) -> Option<Change> {
        let lane = self.cards.iter().find(|c| &c.task.key == k)?.lane();
        match key {
            "left" if lane > 1 => self.target(k, lane - 1, None),
            "right" if lane < 4 => self.target(k, lane + 1, None),
            "up" | "down" => {
                let cards = self.sorted(lane);
                let i = cards.iter().position(|c| &c.task.key == k)?;
                let before = if key == "up" {
                    Some(&cards[i.checked_sub(1)?].task.key)
                } else {
                    cards.get(i + 1)?;
                    cards.get(i + 2).map(|c| &c.task.key)
                };
                self.target(k, lane, before)
            }
            _ => None,
        }
    }
    fn target(&self, k: &Key, lane: usize, before: Option<&Key>) -> Option<Change> {
        let card = self.cards.iter().find(|c| &c.task.key == k)?;
        if !card.movable()
            || lane == 0
            || lane >= 5
            || before == Some(k)
            || lane == 4 && card.lane() == 4
        {
            return None;
        }
        let status = (card.lane() != lane).then(|| LANES[lane].0.to_owned());
        let order = if lane == 4 {
            None
        } else {
            let mut rest = self.sorted(lane);
            let original = rest.iter().position(|c| &c.task.key == k);
            rest.retain(|c| &c.task.key != k);
            let i = match before {
                Some(key) => rest.iter().position(|c| &c.task.key == key)?,
                None => rest.len(),
            };
            if original == Some(i) {
                return None;
            }
            Some(match (rest[..i].last(), rest.get(i)) {
                (Some(a), Some(b)) => (a.order + b.order) / 2.,
                (Some(a), None) => a.order + 1.,
                (None, Some(b)) => b.order - 1.,
                _ => chrono::Utc::now().timestamp_millis() as f64 / 1000.,
            })
        };
        Some(Change::Drop(status, order))
    }
}
async fn load(api: &Api, scope: &Scope, limits: [usize; 5]) -> Result<(Vec<Card>, [bool; 5])> {
    let mut cards = Vec::new();
    let mut more = [false; 5];
    let mut keys = HashSet::new();
    for (i, (status, _, _)) in LANES.iter().enumerate() {
        let status = if i == 4 {
            "completed,rejected"
        } else {
            *status
        };
        for offset in (0..limits[i]).step_by(10) {
            let batch = if !scope.team.is_empty() {
                let mut req = r::get_teams_team_id_tasks(&scope.team);
                if !scope.shared.is_empty() {
                    req = req.query("workspace", &scope.shared)
                }
                if !scope.member.is_empty() {
                    req = req.query("member", &scope.member)
                }
                req.query("status", status)
                    .query("limit", 10)
                    .query("offset", offset)
                    .send(api)
                    .await?
                    .tasks
                    .unwrap_or_default()
                    .into_iter()
                    .map(|t| serde_json::from_value(serde_json::to_value(t)?))
                    .collect::<std::result::Result<Vec<r::Task>, _>>()?
            } else {
                let req = if scope.workspace.is_empty() {
                    r::get_tasks()
                } else {
                    r::get_workspaces_id_tasks(&scope.workspace).query("withForks", true)
                };
                req.query("status", status)
                    .query("limit", 10)
                    .query("offset", offset)
                    .send(api)
                    .await?
                    .tasks
                    .unwrap_or_default()
            };
            more[i] = batch.len() == 10;
            cards.extend(
                batch
                    .into_iter()
                    .filter_map(|t| Card::from_wire(t, scope))
                    .filter(|c| keys.insert(c.task.key.clone())),
            );
            if !more[i] {
                break;
            }
        }
    }
    Ok((cards, more))
}
#[derive(Debug, PartialEq)]
enum Change {
    Drop(Option<String>, Option<f64>),
    #[cfg(test)]
    Move(String),
    Proposal(bool),
}
async fn start_in_fork(
    api: Api,
    k: Key,
    name: String,
    launch: r::LaunchAgent,
    tx: async_channel::Sender<&'static str>,
) -> Result<(
    String,
    std::result::Result<Option<String>, (&'static str, Error)>,
)> {
    let fork = r::post_workspaces_id_forks(
        &k.space,
        &r::PostWorkspacesIdForksBody {
            name: Some(name),
            ..Default::default()
        },
    )
    .send(&api)
    .await?
    .workspace
    .and_then(|w| w.id)
    .ok_or(Error::Invalid("Missing fork id"))?;
    let _ = tx.send("Moving…").await;
    if let Err(e) = move_to(&api, &k, &fork).await {
        return Ok((fork, Err(("move the task into the fork", e))));
    }
    let _ = tx.send("Starting…").await;
    let result = r::post_workspaces_id_agent(&fork, &launch)
        .send(&api)
        .await
        .map(|r| r.session.and_then(|s| s.id))
        .map_err(|e| ("start the agent in the fork", e));
    Ok((fork, result))
}
async fn move_to(api: &Api, k: &Key, dest: &str) -> Result<()> {
    r::patch_workspaces_id_tasks_task_id_workspace(&k.space, &k.id, &Default::default())
        .json(&json!({"workspace":{"value":dest}}))
        .send(api)
        .await?;
    Ok(())
}
async fn change(api: &Api, k: &Key, action: Change) -> Result<()> {
    let (s, id) = (&k.space, &k.id);
    match action {
        Change::Drop(status, order) => {
            if let Some(status) = status {
                r::patch_workspaces_id_tasks_task_id_status(s, id, &Default::default())
                    .json(&json!({"status":{"value":status}}))
                    .send(api)
                    .await?;
            }
            if let Some(order) = order {
                r::patch_workspaces_id_tasks_task_id_order(s, id, &Default::default())
                    .json(&json!({"order":{"value":order}}))
                    .send(api)
                    .await?;
            }
        }
        #[cfg(test)]
        Change::Move(dest) => move_to(api, k, &dest).await?,
        Change::Proposal(true) => {
            r::patch_workspaces_id_tasks_task_id_assignee(s, id, &Default::default())
                .json(&json!({"assignee":{"value":"agent"}}))
                .send(api)
                .await?;
        }
        Change::Proposal(false) => {
            r::post_workspaces_id_tasks_task_id_respond(s, id, &Default::default())
                .json(&json!({"response":{"action":"reject"}}))
                .send(api)
                .await?;
        }
    }
    Ok(())
}
struct Drag(Key, String, Palette, usize);
impl Render for Drag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        text(self.1.clone(), 13., 18., self.2.ink)
            .p(px(12.))
            .w(px(180.))
            .truncate()
            .bg(rgb(self.2.hover))
            .rounded(px(12.))
            .shadow(ui::theme::shadow_md())
            .with_animation("lift", ui::motion::MENU.animation(), |d, t| {
                d.w(ui::motion::zoom(px(180.), 0.96, t))
                    .opacity(0.8 + 0.2 * t)
            })
    }
}
impl Desktop {
    fn load_cards(&mut self, scope: &Scope, cx: &mut Context<Self>) {
        let rev = self.pages.board_revision;
        let state = &mut self.pages.board;
        if state.scope.as_ref() != Some(scope) {
            *state = State {
                scope: Some(scope.clone()),
                limits: [10; 5],
                revision: rev.wrapping_sub(1),
                ..Default::default()
            };
            if self.demo {
                state.cards = self
                    .board
                    .tasks
                    .iter()
                    .enumerate()
                    .filter(|(i, t)| {
                        let id = &t.key.space;
                        (scope.team.is_empty() || *i < 2)
                            && (scope.workspace.is_empty()
                                || scope.workspace == *id
                                || self
                                    .board
                                    .space(id)
                                    .is_some_and(|s| s.parent == scope.workspace))
                    })
                    .map(|(i, t)| Card {
                        task: Task {
                            age: "1 hour ago".into(),
                            ..t.clone()
                        },
                        order: i as f64 + 1.,
                        ..Default::default()
                    })
                    .collect();
            }
        }
        if self.demo || state.loading || state.busy || state.revision == rev {
            return;
        }
        state.loading = true;
        state.revision = rev;
        let scope = scope.clone();
        let target = scope.clone();
        let limits = state.limits;
        run(
            self.profile.clone(),
            cx,
            move |api| async move { load(&api, &target, limits).await },
            move |t, result, _| {
                let state = &mut t.pages.board;
                if state.scope.as_ref() != Some(&scope) {
                    return;
                }
                state.loading = false;
                match result {
                    Ok((cards, more)) => {
                        state.cards = cards;
                        state.more = more;
                        state.error = None
                    }
                    Err(e) => state.error = Some(failure(&e)),
                }
            },
        )
    }
    fn change_card(&mut self, k: Key, action: Change, cx: &mut Context<Self>) {
        if !self.team().is_empty() || self.pages.board.busy {
            return;
        }
        if self.demo {
            if let Some(card) = self.pages.board.cards.iter_mut().find(|c| c.task.key == k) {
                match action {
                    Change::Drop(status, order) => {
                        if let Some(s) = status {
                            card.task.status = s;
                            card.changed = chrono::Utc::now().timestamp_millis()
                        }
                        if let Some(o) = order {
                            card.order = o
                        }
                    }
                    #[cfg(test)]
                    Change::Move(dest) => card.task.key.space = dest,
                    _ => card.task.pending = false,
                }
            }
        } else {
            self.pages.board.busy = true;
            run(
                self.profile.clone(),
                cx,
                move |api| async move { change(&api, &k, action).await },
                |t, result, _| {
                    t.pages.board.busy = false;
                    t.pages.refresh();
                    if let Err(e) = result {
                        t.toast = Some(format!("Move failed. {e}"))
                    }
                },
            );
        }
        cx.notify()
    }
    fn drop_card(&mut self, d: &Drag, i: usize, before: Option<&Key>, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if self
            .pages
            .board
            .cards
            .iter()
            .any(|c| c.task.key == d.0 && c.lane() == d.3)
            && let Some(action) = self.pages.board.target(&d.0, i, before)
        {
            self.change_card(d.0.clone(), action, cx)
        }
    }
    pub(super) fn kanban_page(&mut self, p: Palette, compact: bool, cx: &mut Context<Self>) -> Div {
        let scope = Scope::resolve(&self.path, &self.board);
        let chat = self.path.contains("/chat/");
        if compact && chat {
            return div();
        }
        self.load_cards(&scope, cx);
        let mut root = column().flex_1().min_w_0().h_full();
        let global = scope.workspace.is_empty();
        if !global && !self.pages.hide_workspace_header {
            root = root.child(self.board_header(&scope.workspace, p, cx));
        }
        let state = &self.pages.board;
        if let Some(error) = &state.error {
            root = root.child(
                button("retry", "Retry", p, cx, |t, _, _| t.pages.refresh())
                    .p(px(12.))
                    .child(format!("{error}   Retry")),
            )
        } else if state.loading && state.cards.is_empty() {
            return root
                .items_center()
                .justify_center()
                .child(if self.connection.offline {
                    "The server is not available right now. Trying again…"
                } else {
                    "Loading board…"
                })
                .when(!self.connection.offline, |d| {
                    d.gap(px(12.)).children(
                        (0..3).map(|_| ui::motion::placeholder(p.line).w(px(152.)).h(px(64.))),
                    )
                });
        }
        let mut lanes = row()
            .items_start()
            .min_h_0()
            .flex_1()
            .gap(px(12.))
            .px(px(8.))
            .py(px(16.));
        if !global && self.pages.hide_workspace_header {
            lanes = lanes.pt(px(24.));
        }
        let floating_menu = compact;
        for (i, (_, title, color)) in LANES.into_iter().enumerate() {
            if i == 0 && chat {
                continue;
            }
            let cards = state.indices(i);
            let size = cards.len();
            let count = cards.len().max(1) + usize::from(state.more[i]);
            let names = cards
                .iter()
                .map(|&card| RowKey::task(&state.cards[card].task.key))
                .chain(std::iter::repeat_n(RowKey::Label(""), count - size));
            let lane_id = format!("board/{}/{}/{i}", scope.team, scope.workspace);
            let handle =
                keyed_list_state(&mut self.lists, &mut self.list_rows, lane_id.clone(), names);
            let head = row()
                .id(("lane-heading", i))
                .role(Role::Heading)
                .aria_level(2)
                .aria_label(format!("{title}, {size}"))
                .gap(px(6.))
                .px(px(12.))
                .py(px(10.))
                .child(div().size(px(6.)).rounded_full().bg(rgb(if i == 1 {
                    p.muted
                } else {
                    color
                })))
                .child(
                    ui::rows::tracked(
                        title.to_uppercase().as_str(),
                        10.,
                        1.,
                        p.quiet,
                        FontWeight::SEMIBOLD,
                    )
                    .truncate(),
                )
                .child(fill())
                .child(badge(cards.len(), p));
            let motion = self.list_rows[&lane_id].motion.clone();
            let leaving = motion.frame(cx, p, 16.);
            let lane_scope = scope.clone();
            let list = gpui::list(
                handle.clone(),
                cx.processor(move |this, index: usize, w, cx| {
                    let slot = column()
                        .w_full()
                        .min_w_0()
                        .px(px(8.))
                        .when(index > 0, |d| d.pt(px(8.)))
                        .when(index + 1 == count, |d| {
                            d.pb(px(if floating_menu { 48. } else { 12. }))
                        });
                    if let Some(&card) = cards.get(index) {
                        let item = slot.child(this.card(
                            &this.pages.board.cards[card],
                            p,
                            &lane_scope,
                            (handle.clone(), index),
                            cx,
                        ));
                        motion
                            .row(index, &this.pages.board.cards[card].task.title, item, w, cx)
                            .into_any_element()
                    } else if index == 0 {
                        slot.child(
                            text("No tasks", 11., 16.5, p.muted)
                                .font_weight(FontWeight::MEDIUM)
                                .text_center()
                                .relative()
                                .child(ui::rows::dashed_outline(p.line, 12.))
                                .rounded(px(12.))
                                .py(px(25.)),
                        )
                        .into_any_element()
                    } else {
                        slot.child(
                            button(("more", i), "Load more", p, cx, move |t, _, _| {
                                t.pages.board.limits[i] += 10;
                                t.pages.refresh()
                            })
                            .p(px(8.))
                            .justify_center()
                            .child("Load more"),
                        )
                        .into_any_element()
                    }
                }),
            )
            .min_h_0()
            .flex_1()
            .w_full();
            lanes = lanes.child(
                column()
                    .id(("column", i))
                    .debug_selector(|| format!("task-lane-{i}"))
                    .role(Role::List)
                    .aria_label(format!("{title}, {size}"))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .rounded(px(12.))
                    .child(head)
                    .child(
                        column()
                            .relative()
                            .min_h_0()
                            .flex_1()
                            .child(list)
                            .children(leaving),
                    )
                    .when(i > 0 && scope.team.is_empty(), |d| {
                        d.drag_over::<Drag>(move |style, _, _, _| style.bg(rgb(p.hover)))
                            .on_drop(
                                cx.listener(move |t, d: &Drag, _, cx| t.drop_card(d, i, None, cx)),
                            )
                    }),
            )
        }
        root.child(lanes)
    }
}

struct Spin {
    key: Key,
    name: String,
    machines: Vec<r::MachineView>,
    select: Option<Entity<Select>>,
    picker: Entity<Picker>,
    consent: String,
    step: &'static str,
    error: String,
    fork: String,
    signing: bool,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
}
fn spin_name(title: &str) -> String {
    let name = title
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if name.is_empty() {
        return "spin-up".into();
    }
    name[..name.len().min(128)]
        .trim_end_matches('-')
        .to_string()
}
#[std::prelude::v1::test]
fn spin_names_follow_the_workspace_limit() {
    assert_eq!(spin_name("?!"), "spin-up");
    assert_eq!(spin_name(" A & B – 2!"), "a-b-2");
    assert_eq!(spin_name(&format!("{} - b", "x".repeat(127))).len(), 127);
}
fn spin_picker(
    t: &Desktop,
    key: &Key,
    machine: String,
    initial: Pick,
    p: Palette,
    cx: &mut Context<Desktop>,
) -> Entity<Picker> {
    let picker = cx.new(|cx| {
        Picker::new(
            key.space.clone(),
            machine,
            Purpose::Launch,
            vec![],
            t.registry.clone(),
            initial,
            Pick::default(),
            p,
            cx,
        )
    });
    cx.observe(&picker, |t, panel, cx| {
        if let Some(spin) = t.pages.board.spin.as_mut()
            && spin.picker == panel
        {
            if spin.consent != panel.read(cx).draft.agent {
                spin.consent.clear()
            }
            cx.notify()
        }
    })
    .detach();
    picker
}
impl Spin {
    fn reasons(
        &self,
        t: &Desktop,
        cx: &gpui::App,
    ) -> Vec<(String, Option<(&'static str, String)>)> {
        let mut reasons = vec![];
        if t.pages
            .board
            .cards
            .iter()
            .find(|c| c.task.key == self.key)
            .map(|c| &c.task)
            .or_else(|| t.board.task(&self.key))
            .is_some_and(|v| v.status == "ongoing")
        {
            reasons.push((
                "An agent has already started on this task, so it stays here.".into(),
                None,
            ));
        }
        let picker = self.picker.read(cx);
        let machine = &picker.machine;
        let active = self
            .machines
            .iter()
            .filter(|m| crate::worker::launchable(m))
            .collect::<Vec<_>>();
        if active.is_empty() {
            if let Some(m) = self.machines.iter().find(|m| {
                m.enabled == Some(true)
                    && m.online == Some(true)
                    && m.needs_confirmation == Some(true)
            }) {
                reasons.push((
                    "Confirm your machine on its page before an agent can start there.".into(),
                    Some((
                        "Open its page",
                        format!("/machines/{}", m.id.as_deref().unwrap_or_default()),
                    )),
                ));
            } else {
                reasons.push((
                    "No machine is online to run an agent on.".into(),
                    Some(("Set up a machine", "/machines".into())),
                ))
            }
        } else if machine.is_empty() {
            reasons.push(("Pick a machine to run on.".into(), None));
        } else if let Some(m) = active.iter().find(|m| m.id.as_ref() == Some(machine)) {
            if let Some(reason) = fork_issue(m) {
                reasons.push((reason, Some(("Update it", format!("/machines/{machine}")))))
            }
        } else {
            reasons.push((
                "That machine is no longer online. Pick another one.".into(),
                None,
            ))
        }
        if let Some(space) = t
            .board
            .space(&self.key.space)
            .filter(|s| s.directory.is_empty())
        {
            reasons.push((
                format!(
                    "{} has no working directory, so there is no folder to make the fork's from.",
                    space.name
                ),
                Some((
                    "Set one in workspace settings",
                    format!("/workspaces/{}/settings", space.id),
                )),
            ));
        }
        let d = &picker.draft;
        if picker.unverified.contains(&d.agent) && self.consent != d.agent {
            reasons.push((
                "Confirm installing this agent without a checksum.".into(),
                None,
            ));
        }
        for (field, value) in [
            ("agent", &d.agent),
            ("model", &d.model),
            ("effort", &d.effort),
            ("mode", &d.mode),
            ("autocompact", &d.compact),
        ] {
            if !screens::launch_value(field, value) {
                reasons.push((
                    format!("Check the {field} value. The daemon cannot accept it."),
                    None,
                ));
                break;
            }
        }
        reasons
    }
}

fn fork_issue(machine: &r::MachineView) -> Option<String> {
    let version = machine
        .version
        .as_deref()
        .filter(|v| !v.is_empty())
        .unwrap_or("of no known version");
    if crate::screens::operations::version_at_least(version, [0, 9, 3]) == Some(true) {
        return None;
    }
    let name = machine.name.as_deref().unwrap_or("This machine");
    Some(format!(
        "{name} runs agentrqd {version}, and a fork needs 0.9.3 or newer."
    ))
}
#[std::prelude::v1::test]
fn forks_require_remote_control() {
    let mut m = r::MachineView::default();
    assert!(fork_issue(&m).unwrap().contains("of no known version"));
    m.version = Some("0.9.3-rc1".into());
    assert!(fork_issue(&m).is_some());
    m.version = Some("0.9.3".into());
    assert!(fork_issue(&m).is_none());
}
impl Desktop {
    pub(in crate::shell) fn spin(
        &mut self,
        k: Key,
        title: String,
        p: Palette,
        cx: &mut Context<Self>,
    ) {
        if self.demo {
            self.show_spin(
                k,
                title,
                Ok(vec![r::MachineView {
                    id: Some("m0".into()),
                    name: Some("Station".into()),
                    online: Some(true),
                    enabled: Some(true),
                    version: Some("1.0.0".into()),
                    ..Default::default()
                }]),
                p,
                cx,
            );
            return;
        }
        let path = self.path.clone();
        run(
            self.profile.clone(),
            cx,
            move |api| async move {
                Ok(r::get_machines()
                    .send(&api)
                    .await?
                    .machines
                    .unwrap_or_default())
            },
            move |t, res, cx| {
                if t.path == path {
                    t.show_spin(k, title, res, p, cx)
                }
            },
        )
    }
    fn show_spin(
        &mut self,
        key: Key,
        title: String,
        res: Result<Vec<r::MachineView>>,
        p: Palette,
        cx: &mut Context<Self>,
    ) {
        let error = res.as_ref().err().map(failure).unwrap_or_default();
        let machines = res.unwrap_or_default();
        let mut choices = machines
            .iter()
            .filter(|m| crate::worker::launchable(m))
            .map(|m| Choice {
                id: m.id.clone().unwrap_or_default(),
                name: m
                    .name
                    .clone()
                    .or_else(|| m.hostname.clone())
                    .unwrap_or_default(),
                detail: String::new(),
            })
            .collect::<Vec<_>>();
        choices.sort_by_key(|v| v.name.to_lowercase());
        let last = agent_picker::last_machine(&key.space, cx);
        let machine = choices
            .iter()
            .find(|v| choices.len() == 1 || v.id == last)
            .map(|v| v.id.clone())
            .unwrap_or_default();
        let select = (choices.len() > 1).then(|| {
            let menu = cx.new(|cx| {
                Select::new(
                    SelectKind::Model,
                    "Pick a machine",
                    choices,
                    &machine,
                    p,
                    cx,
                )
                .compact()
            });
            cx.subscribe(&menu, move |t, src, ui::forms::Picked(id), cx| {
                if let Some(spin) = &t.pages.board.spin
                    && spin.select.as_ref() == Some(&src)
                {
                    let mut draft = spin.picker.read(cx).draft.clone();
                    draft.mode.clear();
                    let panel = spin_picker(t, &spin.key, id.clone(), draft, p, cx);
                    let spin = t.pages.board.spin.as_mut().unwrap();
                    spin.picker = panel;
                    spin.consent.clear();
                    cx.notify()
                }
            })
            .detach();
            menu
        });
        let picker = spin_picker(self, &key, machine, Pick::default(), p, cx);
        self.pages.board.spin = Some(Spin {
            key,
            name: spin_name(&title),
            machines,
            select,
            picker,
            consent: String::new(),
            step: "",
            error,
            fork: String::new(),
            signing: false,
            focus: cx.focus_handle(),
            previous: None,
        });
        cx.notify()
    }
    pub(super) fn launch_picker(&mut self, _p: Palette, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(spin) = &mut self.pages.board.spin
            && spin.previous.is_none()
        {
            spin.previous = w.focused(cx);
            w.focus(&spin.focus, cx)
        }
    }
    pub(in crate::shell) fn dismiss_spin(&mut self) {
        self.pages.board.spin = None
    }
    fn close_spin(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(spin) = self.pages.board.spin.take()
            && let Some(h) = spin.previous
            && h.is_rendered(w)
        {
            w.focus(&h, cx)
        }
        cx.notify()
    }
    pub(crate) fn finish_spin_sign_in(&mut self, start: bool, cx: &mut Context<Self>) {
        if let Some(spin) = &mut self.pages.board.spin {
            spin.signing = false;
            if start {
                self.run_spin(true, cx)
            } else {
                spin.picker.update(cx, |p, cx| p.recheck(cx))
            }
            cx.notify()
        }
    }
    pub(in crate::shell) fn spin_layer(
        &self,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let spin = self.pages.board.spin.as_ref()?;
        let space = self.board.space(&spin.key.space)?;
        let picker = spin.picker.read(cx);
        let a = picker.draft.agent.clone();
        let unverified = picker.unverified.contains(&a);
        let consent = spin.consent == a;
        let sign = picker.needs_sign_in();
        let reasons = spin.reasons(self, cx);
        let disabled = picker.checking_launch()
            || !spin.step.is_empty()
            || !spin.fork.is_empty()
            || (!sign && !reasons.is_empty());
        let narrow = w.viewport_size().width < px(768.);
        let layer = column()
            .absolute()
            .inset_0()
            .occlude()
            .items_center()
            .justify_center()
            .px(px(8.))
            .py(px(16.))
            .bg(rgba(if self.dark { 0x00000066 } else { 0x00000033 }))
            .capture_key_down(cx.listener(|t, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" {
                    t.close_spin(w, cx);
                    cx.stop_propagation()
                }
            }));
        if spin.signing {
            let route = format!("/machines/{}?spin#new-session", picker.machine);
            let view = screens::operations::page(
                "V017",
                None,
                Some((spin.picker.clone(), consent)),
                &route,
                &self.profile,
                self.demo,
                p,
                narrow,
                w,
                cx,
            );
            return Some(
                layer.child(
                    column()
                        .bg(rgb(p.stage))
                        .rounded(px(12.))
                        .w(px(480.))
                        .max_w_full()
                        .h(px(520.))
                        .max_h_full()
                        .child(view),
                ),
            );
        }
        let mut card = column()
            .id("spin-up")
            .track_focus(&spin.focus)
            .role(Role::Dialog)
            .aria_label("Spin up")
            .w_full()
            .max_w(px(440.))
            .max_h_full()
            .overflow_y_scroll()
            .gap(px(12.))
            .p(px(16.))
            .rounded(px(12.))
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(p.line))
            .shadow(ui::theme::shadow_2xl())
            .on_mouse_down_out(cx.listener(|t, _, w, cx| t.close_spin(w, cx)))
            .child(
                column()
                    .gap(px(2.))
                    .child(text("Spin up", 14., 20., p.button).font_weight(FontWeight::BOLD))
                    .child({
                        let prefix = format!("Forks {} as ", space.name);
                        let message = format!(
                            "{prefix}{}, moves this task into it and starts an agent there.",
                            spin.name
                        );
                        div()
                            .text_size(px(11.))
                            .line_height(px(16.5))
                            .text_color(rgb(p.quiet))
                            .whitespace_normal()
                            .child(gpui::StyledText::new(message).with_highlights([(
                                prefix.len()..prefix.len() + spin.name.len(),
                                gpui::HighlightStyle {
                                    font_weight: Some(FontWeight::SEMIBOLD),
                                    color: Some(rgb(p.ink).into()),
                                    ..Default::default()
                                },
                            )]))
                    }),
            );
        if let Some(select) = &spin.select {
            card = card.child(
                column()
                    .gap(px(4.))
                    .child(ui::rows::tracked(
                        "MACHINE",
                        10.,
                        1.,
                        p.muted,
                        FontWeight::BLACK,
                    ))
                    .child(select.clone()),
            )
        } else if let Some(m) = spin.machines.iter().find(|m| crate::worker::launchable(m)) {
            card = card.child(text(
                format!(
                    "On {}, your only machine that is online.",
                    m.name.as_deref().unwrap_or_default()
                ),
                11.,
                16.5,
                p.quiet,
            ));
        }
        card = card.child(agent_picker::embedded(&spin.picker, p, cx).rounded(px(8.)));
        if unverified {
            card = card.child(ui::forms::Toggle::CheckBox.render(
                "spin-install",
                &screens::install_warning(&a),
                consent,
                p,
                cx.processor(move |t, on: bool, _, cx| {
                    if let Some(s) = &mut t.pages.board.spin {
                        s.consent = if on { a.clone() } else { String::new() };
                        cx.notify()
                    }
                }),
            ));
        }
        for (why, fix) in reasons {
            card = card.child(text(why, 11., 16.5, p.quiet));
            if let Some((label, path)) = fix {
                card = card.child(
                    button(label, label, p, cx, move |t, w, cx| {
                        t.close_spin(w, cx);
                        t.visit(path.clone())
                    })
                    .child(text(label, 11., 16.5, p.quiet).underline()),
                )
            }
        }
        if !spin.error.is_empty() {
            card = card.child(text(spin.error.clone(), 11., 16.5, 0xe7000b))
        }
        if !spin.fork.is_empty() {
            let path = format!("/workspaces/{}", spin.fork);
            card = card.child(
                button("open-fork", "Open fork", p, cx, move |t, w, cx| {
                    t.close_spin(w, cx);
                    t.visit(path.clone())
                })
                .child(text(format!("Open {}", spin.name), 11., 16.5, p.button).underline()),
            )
        }
        let label = if !spin.step.is_empty() {
            spin.step
        } else if sign {
            "Sign in"
        } else {
            "Spin up"
        };
        let actions = row()
            .justify_end()
            .gap(px(8.))
            .child(Action::Cancel.render(
                "spin-cancel",
                "Cancel",
                p,
                false,
                cx.listener(|t, _, w, cx| t.close_spin(w, cx)),
            ))
            .child(Action::Primary.render(
                "spin-run",
                label,
                p,
                disabled,
                cx.listener(move |t, _, _, cx| {
                    if sign {
                        if let Some(s) = &mut t.pages.board.spin {
                            s.signing = true;
                            cx.notify()
                        }
                    } else {
                        t.run_spin(false, cx)
                    }
                }),
            ));
        Some(layer.child(ui::overlay::dialog(card.child(actions))))
    }
    fn run_spin(&mut self, signed: bool, cx: &mut Context<Self>) {
        let Some(spin) = self.pages.board.spin.as_ref() else {
            return;
        };
        let picker = spin.picker.read(cx);
        if !spin.step.is_empty()
            || !spin.fork.is_empty()
            || !spin.reasons(self, cx).is_empty()
            || picker.checking_launch()
            || picker.needs_sign_in() && !signed
            || self.pages.board.busy
        {
            return;
        }
        let d = picker.draft.clone();
        let machine = picker.machine.clone();
        let gateway = d.agent != "claude-code";
        let field = |v: &String| (!v.is_empty()).then(|| v.clone());
        let launch = r::LaunchAgent {
            machine_id: Some(machine.clone()),
            kind: Some(
                if gateway {
                    "acp-gateway"
                } else {
                    "claude-code"
                }
                .into(),
            ),
            agent: gateway.then(|| d.agent.clone()),
            model: field(&d.model),
            effort: field(&d.effort),
            mode: gateway.then(|| field(&d.mode)).flatten(),
            autocompact: (!gateway).then(|| field(&d.compact)).flatten(),
            allow_unverified: (gateway
                && picker.unverified.contains(&d.agent)
                && spin.consent == d.agent)
                .then_some(true),
            cols: Some(100),
            rows: Some(30),
            ..Default::default()
        };
        let k = spin.key.clone();
        let name = spin.name.clone();
        if self.demo {
            self.pages.board.spin = None;
            self.visit("/sessions/s0".into());
            cx.notify();
            return;
        }
        let spin = self.pages.board.spin.as_mut().unwrap();
        spin.step = "Forking…";
        spin.error.clear();
        self.pages.board.busy = true;
        cx.notify();
        let (tx, rx) = async_channel::unbounded();
        let key = k.clone();
        cx.spawn(async move |weak, cx| {
            while let Ok(step) = rx.recv().await {
                let _ = weak.update(cx, |t, cx| {
                    if let Some(spin) = &mut t.pages.board.spin
                        && spin.key == key
                        && !spin.step.is_empty()
                    {
                        spin.step = step;
                        cx.notify()
                    }
                });
            }
        })
        .detach();
        let key = k.clone();
        run(
            self.profile.clone(),
            cx,
            move |api| start_in_fork(api, k, name, launch, tx),
            move |t, result, cx| {
                t.pages.board.busy = false;
                t.pages.refresh();
                let current = t
                    .pages
                    .board
                    .spin
                    .as_mut()
                    .filter(|s| s.key == key && !s.step.is_empty());
                let (fork, err) = match result {
                    Ok((fork, Ok(session))) => {
                        for ws in [&key.space, &fork] {
                            agent_picker::remember(ws, &machine, &d, cx)
                        }
                        if current.is_some() {
                            t.pages.board.spin = None;
                            if let Some(id) = session {
                                t.visit(format!("/sessions/{id}"))
                            }
                        }
                        return;
                    }
                    Ok((fork, Err((step, e)))) => {
                        (fork, format!("could not {step}: {}", failure(&e)))
                    }
                    Err(e) => (
                        String::new(),
                        format!("Could not fork the workspace: {}", failure(&e)),
                    ),
                };
                if let Some(spin) = current {
                    spin.step = "";
                    spin.error = if fork.is_empty() {
                        err
                    } else {
                        format!("Forked {}, but {err}", spin.name)
                    };
                    spin.fork = fork;
                } else {
                    t.toast = Some(err)
                }
            },
        )
    }
    fn card(
        &self,
        c: &Card,
        p: Palette,
        scope: &Scope,
        slot: (gpui::ListState, usize),
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let t = &c.task;
        let k = &t.key;
        let space = self.board.space(&k.space);
        let known = space.is_some() && scope.team.is_empty();
        let spin = known
            && matches!(t.status.as_str(), "notstarted" | "blocked")
            && space.is_some_and(|s| s.parent.is_empty());
        let path = scope.chat(k, &self.path);
        let mut top = row()
            .gap(px(8.))
            .mb(px(8.))
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .child(
                div()
                    .id("assigned")
                    .tooltip(ui::tooltip::title(if c.human { "Human" } else { "Agent" }))
                    .child(icon(if c.human { PERSON } else { BOT }, 14., p.quiet).flex_none()),
            );
        let mut identity = row().min_w(px(6.)).flex_1().overflow_hidden().gap(px(6.));
        if scope.workspace.is_empty() || k.space != scope.workspace {
            let name = space.map_or(k.space.clone(), |s| {
                if !scope.workspace.is_empty() {
                    self.board
                        .space(&scope.workspace)
                        .and_then(|p| s.name.strip_prefix(&format!("{}-", p.name)))
                        .unwrap_or(&s.name)
                        .to_string()
                } else {
                    s.name.clone()
                }
            });
            identity = identity
                .child(if !scope.team.is_empty() {
                    div()
                        .id("owner")
                        .tooltip(ui::tooltip::title(t.owner.clone()))
                        .flex_none()
                        .child(ui::rows::avatar(
                            &t.owner,
                            p,
                            14.,
                            self.connection.picture(&self.profile, &t.owner_picture),
                        ))
                } else if !scope.workspace.is_empty() {
                    div()
                        .id("fork-name")
                        .tooltip(ui::tooltip::title(format!("In the fork {name}")))
                        .flex_none()
                        .child(icon(icons::FORK, 12., p.quiet))
                } else {
                    let color = match (space.is_some_and(|s| s.connected), self.dark) {
                        (true, true) => 0x05df72,
                        (true, false) => 0x00c950,
                        (false, true) => 0x52525c,
                        (false, false) => p.rail,
                    };
                    div()
                        .id("connection")
                        .tooltip(ui::tooltip::title(if space.is_some_and(|s| s.connected) {
                            "Agent Online"
                        } else {
                            "Agent Offline"
                        }))
                        .size(px(6.))
                        .flex_none()
                        .rounded_full()
                        .bg(rgb(color))
                })
                .child(
                    text(name.clone(), 10., 15., p.quiet)
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .id("workspace")
                        .tooltip(ui::tooltip::title(name)),
                );
        }
        top = top.child(identity);
        let surface = if self.dark { p.hover } else { 0xf3f4f6 };
        let mut details = row().relative().gap(px(4.)).flex_none();
        if t.status == "cron" {
            details = details.child(icon(
                r#"<path stroke-width="2" d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z"/>"#,
                12.,
                p.quiet,
            ));
        }
        let short_age = self.pages.narrow_board
            && self.path.contains("/chat/")
            && !matches!(t.status.as_str(), "cron" | "paused");
        let age = match t.status.as_str() {
            "cron" => t.run_label(),
            "paused" => "Paused".into(),
            _ if short_age => compact_age(
                t.created.map(|created| created.timestamp()),
                chrono::Utc::now().timestamp(),
                &t.age,
            ),
            _ => t.age.clone(),
        };
        let color = if t.status == "paused" {
            if self.dark { 0xff8904 } else { 0xf54900 }
        } else {
            p.quiet
        };
        let stamp = ui::rows::tracked(&age.to_uppercase(), 10., 0.5, color, FontWeight::MEDIUM)
            .id("card-age")
            .when(short_age, |d| d.tooltip(ui::tooltip::title(t.age.clone())));
        if spin {
            let key = k.clone();
            let title = t.title.clone();
            details = details.child(
                button(
                    format!("spin-{}", k.id),
                    "Spin up in a fork",
                    p,
                    cx,
                    move |t, _, cx| {
                        cx.stop_propagation();
                        t.spin(key.clone(), title.clone(), p, cx)
                    },
                )
                .tooltip(ui::tooltip::title("Spin up in a fork"))
                // Reserve the hover target so the timestamp stays in place.
                .w(px(14.))
                .justify_center()
                .flex_none()
                .opacity(0.)
                .group_hover("card", |s| s.opacity(1.))
                .focus_visible(|s| s.opacity(1.))
                .child(icon(
                    r#"<path d="M13 10V3L4 14h7v7l9-11h-7z"/>"#,
                    14.,
                    p.quiet,
                )),
            )
        }
        top = top.child(details.child(stamp));
        let accent = match t.status.as_str() {
            "paused" => 0xff8904,
            "rejected" => 0xfb2c36,
            _ if t.pending && t.status != "blocked" => 0xfdc700,
            "notstarted" => p.rail,
            _ => LANES[c.lane()].2,
        };
        let lane = c.lane();
        let index = slot.1;
        let item_key = k.path("card");
        let scope_key = format!("board/{}/{}", scope.team, scope.workspace);
        let mut item = button(
            format!("card-{}", k.id),
            t.title.clone(),
            p.on(theme::Interaction::Card),
            cx,
            move |t, _, _| t.visit(path.clone()),
        )
        .when_some(self.navigation.target(&item_key), |d, h| d.track_focus(h))
        .aria_description(format!(
            "{} card. Arrow keys navigate. Alt and arrows move the task. Shift F10 chooses a workspace.",
            LANES[lane].1
        ))
        .on_key_down(cx.listener(move |t, e: &KeyDownEvent, w, cx| {
            if e.keystroke.modifiers == gpui::Modifiers::default()
                && let Some((next, row)) = t.pages.board.adjacent_card(
                    lane,
                    index,
                    &e.keystroke.key,
                    t.path.contains("/chat/"),
                )
            {
                let Some(card) = t.pages.board.sorted(next).get(row).map(|c| &c.task.key) else {
                    return;
                };
                let item = card.path("card");
                t.reveal(format!("{scope_key}/{next}"), row, item, w, cx);
                cx.stop_propagation();
            }
        }))
        .group("card")
        .min_w_0()
        .overflow_hidden()
        .relative()
        .flex_col()
        .items_start()
        .flex_none()
        .w_full()
        .rounded(px(12.))
        .p(px(12.))
        .pl(px(16.))
        .bg(rgb(surface))
        .font_weight(FontWeight::MEDIUM)
        .child(
            div()
                .absolute()
                .top(px(12.))
                .bottom(px(12.))
                .left_0()
                .w(px(4.))
                .rounded_full()
                .bg(rgb(accent)),
        )
        .child(top)
        .child(
            text(
                t.title.clone(),
                13.,
                17.875,
                if c.lane() == 4 {
                    p.muted
                } else if self.dark {
                    0xe4e4e7
                } else {
                    0x364153
                },
            )
            .w_full()
            .when(c.lane()!=4, |d|d.group_hover("card",move |d|d.text_color(rgb(p.accent))))
            .truncate(),
        );
        if !c.agent.is_empty() {
            item = item.child(
                text(c.agent.clone(), 10., 15., p.quiet)
                    .mt(px(6.))
                    .truncate(),
            )
        }
        if let Some(tip) = task_list::blocker_hint(t) {
            item = item.child(
                row()
                    .id("waiting-on")
                    .mt(px(6.))
                    .gap(px(4.))
                    .tooltip(ui::tooltip::title(tip))
                    .child(icon(icons::WAITING_ICON, 12., p.quiet))
                    .child(text(
                        format!("Waiting on {}", t.waiting_on),
                        10.,
                        15.,
                        p.quiet,
                    )),
            );
        }
        if c.since > 0
            && matches!(
                t.status.as_str(),
                "ongoing" | "blocked" | "completed" | "rejected"
            )
        {
            let now = chrono::Utc::now().timestamp_millis();
            let worked = c.worked
                + if c.working > 0 {
                    (now - c.working) / 1000
                } else {
                    0
                };
            let active = t.status == "ongoing";
            let blocked = t.status == "blocked";
            let tone = match (active, blocked, self.dark) {
                (true, _, false) => 0x008236,
                (true, _, true) => 0x05df72,
                (_, true, false) => 0xe7000b,
                (_, true, true) => 0xff6467,
                _ => p.muted,
            };
            item = item.child(
                row()
                    .w_full()
                    .mt(px(8.))
                    .pt(px(6.))
                    .gap(px(4.))
                    .border_t_1()
                    .border_color(if self.dark {
                        rgba(0x3f3f4699)
                    } else {
                        rgba(0xe5e7ebb3)
                    })
                    .when(active || worked > 0, |d| {
                        d.child(icon(
                            r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"#,
                            12.,
                            p.quiet,
                        ))
                        .child(
                            text(duration(worked), 10., 12., p.quiet)
                                .id("worked")
                                .tooltip(ui::tooltip::title("Time worked")),
                        )
                    })
                    .child(fill())
                    .when(active, |d| {
                        d.child(
                            div()
                                .size(px(6.))
                                .mx(px(3.))
                                .bg(rgb(0x00c950))
                                .rounded_full(),
                        )
                    })
                    .when(blocked, |d| {
                        d.child(icon(
                            r#"<circle cx="12" cy="12" r="9"/><path d="M10 9v6m4-6v6"/>"#,
                            12.,
                            tone,
                        ))
                    })
                    .child(
                        text(
                            state_label(&t.status, (now - c.since) / 1000),
                            10.,
                            if !active && !blocked && worked == 0 {
                                7.
                            } else {
                                12.
                            },
                            tone,
                        )
                        .min_w_0()
                        .whitespace_normal(),
                    ),
            )
        }
        if known && space.is_some_and(|s| s.connected) && (c.proposed || t.permission.is_some()) {
            let mut controls = row().gap(px(8.)).mt(px(12.)).flex_wrap();
            let mut can_allow = true;
            if let Some(prompt) = &t.permission {
                let (preview, whole) = task_list::permission_preview(prompt, p);
                item = item.child(preview);
                can_allow = whole;
                if !whole {
                    controls = controls.child(task_list::review_permission(
                        t,
                        scope.chat(k, &self.path),
                        p,
                        cx,
                    ));
                }
            }
            for allow in [true, false] {
                if allow && !can_allow {
                    continue;
                }
                let label = if !allow {
                    "Deny"
                } else if c.proposed {
                    "Assign to agent"
                } else {
                    "Allow"
                };
                let key = k.clone();
                let perm = t
                    .permission
                    .as_ref()
                    .map(|v| (v.message.clone(), v.request.clone()));
                controls = controls.child(
                    answer(
                        format!("{label}-{}", k.id),
                        label,
                        p,
                        cx,
                        move |t, _, cx| {
                            cx.stop_propagation();
                            if let Some((m, r)) = &perm {
                                t.dispatch(Command::Permission(
                                    key.clone(),
                                    m.clone(),
                                    r.clone(),
                                    allow,
                                ))
                            } else {
                                t.change_card(key.clone(), Change::Proposal(allow), cx)
                            }
                        },
                    )
                    .px(px(8.))
                    .py(px(4.))
                    .bg(rgb(if allow { p.ink } else { 0xc10007 }))
                    .child(text(label, 11., 16., p.stage)),
                )
            }
            item = item.child(controls)
        }
        if known {
            let key = k.clone();
            let moving = t.clone();
            let choose_workspace =
                move |t: &mut Desktop, w: &mut Window, cx: &mut Context<Desktop>| {
                    cx.stop_propagation();
                    t.selected = key.clone();
                    t.picked = Some(moving.clone());
                    t.move_dialog(false, p, w, cx);
                };
            let keyboard = choose_workspace;
            let picked = t.clone();
            item = item
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |t, e: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        t.selected = picked.key.clone();
                        t.picked = Some(picked.clone());
                        t.popup = Some(Popup::TaskContext(e.position));
                        cx.notify();
                    }),
                )
                .on_key_down(cx.listener(move |t, e: &KeyDownEvent, w, cx| {
                    let k = &e.keystroke;
                    if k.key == "f10"
                        && k.modifiers.shift
                        && !k.modifiers.alt
                        && !k.modifiers.platform
                        && !k.modifiers.control
                    {
                        keyboard(t, w, cx);
                    }
                }));
            if c.movable() {
                let key = k.clone();
                item = item
                    .on_key_down(cx.listener(move |t, e: &gpui::KeyDownEvent, w, cx| {
                        if e.keystroke.modifiers.alt
                            && let Some(action) = t.pages.board.step(&key, &e.keystroke.key)
                        {
                            cx.stop_propagation();
                            // Focus goes with the card into its new lane.
                            if let Some(focus) = w.focused(cx) {
                                t.navigation.keep(key.path("card"), focus);
                            }
                            t.change_card(key.clone(), action, cx);
                        }
                    }))
                    .cursor_grab()
                    .on_drag(
                        Drag(k.clone(), t.title.clone(), p, c.lane()),
                        |d, _, _, cx| cx.new(|_| Drag(d.0.clone(), d.1.clone(), d.2, d.3)),
                    )
            }
            let lane = c.lane();
            if lane != 0 && lane != 4 {
                let key = k.clone();
                let below = move |w: &Window| {
                    slot.0.bounds_for_item(slot.1).is_some_and(|b| {
                        w.mouse_position().y > b.center().y + px(if slot.1 == 0 { 0. } else { 4. })
                    })
                };
                let indicator = below.clone();
                item = item
                    .drag_over::<Drag>(move |s, _, w, _| {
                        if indicator(w) {
                            s.border_b_2()
                        } else {
                            s.border_t_2()
                        }
                        .border_color(rgb(p.ink))
                    })
                    .on_drop(cx.listener(move |t, d: &Drag, w, cx| {
                        let next = if below(w) {
                            let cards = t.pages.board.sorted(lane);
                            let Some(index) = cards.iter().position(|c| c.task.key == key) else {
                                cx.stop_propagation();
                                return;
                            };
                            cards.get(index + 1).map(|c| c.task.key.clone())
                        } else {
                            Some(key.clone())
                        };
                        t.drop_card(d, lane, next.as_ref(), cx)
                    }))
            }
        }
        item
    }
}
fn workspace_color(board: &Board, id: &str, p: Palette) -> u32 {
    let space = board.space(id);
    let connected = space.is_some_and(|s| s.connected);
    let mut active = false;
    let mut blocked = false;
    if space.is_some_and(|s| s.asking) {
        return p.pending;
    }
    for task in board.tasks.iter().filter(|t| t.key.space == id) {
        if task.pending {
            return p.pending;
        }
        active |= task.status == "ongoing";
        blocked |= task.status == "blocked";
    }
    if blocked || active && !connected {
        0xfb2c36
    } else if connected {
        0x00c950
    } else {
        p.rail
    }
}
#[test]
fn workspace_dot_prioritizes_requests_then_blockers() {
    let mut b = Board::demo();
    let p = theme::LIGHT;
    let id = b.tasks[0].key.space.clone();
    b.tasks.truncate(1);
    let i = b.spaces.iter().position(|s| s.id == id).unwrap();
    b.spaces[i].asking = false;
    b.spaces[i].connected = false;
    b.tasks[0].pending = false;
    b.tasks[0].status = "ongoing".into();
    assert_eq!(workspace_color(&b, &id, p), 0xfb2c36);
    b.spaces[i].connected = true;
    assert_eq!(workspace_color(&b, &id, p), 0x00c950);
    b.tasks[0].status = "blocked".into();
    assert_eq!(workspace_color(&b, &id, p), 0xfb2c36);
    b.tasks[0].pending = true;
    assert_eq!(workspace_color(&b, &id, p), p.pending);
    b.spaces[i].asking = true;
    assert_eq!(workspace_color(&b, &id, p), p.pending);
    assert_eq!(workspace_color(&b, "other", p), p.rail);
}
fn duration(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let minutes = seconds / 60;
    let hours = minutes / 60;
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3600 => format!("{minutes}m"),
        3600..86400 if minutes % 60 != 0 => format!("{hours}h {}m", minutes % 60),
        3600..86400 => format!("{hours}h"),
        _ if hours % 24 != 0 => format!("{}d {}h", hours / 24, hours % 24),
        _ => format!("{}d", hours / 24),
    }
}
fn state_label(status: &str, seconds: i64) -> String {
    let mark = match status {
        "completed" => "✓",
        "rejected" => "✗",
        _ => return duration(seconds),
    };
    match seconds {
        ..60 => format!("{mark} now"),
        60..3600 => format!("{mark} {}m ago", seconds / 60),
        3600..86400 => format!("{mark} {}h ago", seconds / 3600),
        _ => format!("{mark} {}d ago", seconds / 86400),
    }
}
#[test]
fn card_times() {
    assert_eq!(
        [-1, 59, 60, 3600, 3660, 86400, 90000].map(duration),
        ["0s", "59s", "1m", "1h", "1h 1m", "1d", "1d 1h"]
    );
    assert_eq!(state_label("ongoing", 45), "45s");
    assert_eq!(state_label("rejected", 0), "✗ now");
    assert_eq!(
        [60, 3600, 86400].map(|n| state_label("completed", n)),
        ["✓ 1m ago", "✓ 1h ago", "✓ 1d ago"]
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routing_and_ownership() {
        let b = Board::demo();
        let k = &b.tasks[1].key;
        let scope = Scope::resolve("/workspaces/w1/board/chat/t1?q=x", &b);
        assert_eq!(scope.workspace, "w0");
        assert_eq!(
            scope.chat(k, "/workspaces/w0/board?q=x"),
            "/workspaces/w1/board/chat/t1?q=x"
        );
        assert_eq!(Scope::default().chat(k, "/kanban"), "/kanban/chat/w1/t1");
    }
    #[test]
    fn order_and_constraints() {
        let mut state = State::default();
        for (i, s) in [
            "ongoing", "ongoing", "rejected", "cron", "paused", "blocked",
        ]
        .iter()
        .enumerate()
        {
            state.cards.push(
                Card::from_wire(
                    serde_json::from_value(json!({"id":i.to_string(),"status":s,"sortOrder":i+1}))
                        .unwrap(),
                    &Scope::default(),
                )
                .unwrap(),
            )
        }
        assert_eq!(state.adjacent_card(2, 0, "down", false), Some((2, 1)));
        assert_eq!(state.adjacent_card(2, 1, "right", false), Some((3, 0)));
        assert_eq!(state.adjacent_card(1, 0, "left", true), None);
        assert_eq!(state.adjacent_card(1, 0, "left", false), Some((0, 0)));
        assert_eq!(state.adjacent_card(2, 1, "up", false), Some((2, 0)));
        assert_eq!(state.adjacent_card(2, 1, "home", false), Some((2, 0)));
        assert_eq!(state.adjacent_card(2, 0, "end", false), Some((2, 1)));
        let key = |i: usize| &state.cards[i].task.key;
        assert_eq!(
            state.target(key(5), 2, Some(key(1))),
            Some(Change::Drop(Some("ongoing".into()), Some(1.5)))
        );
        assert_eq!(
            state.target(key(5), 2, Some(key(0))),
            Some(Change::Drop(Some("ongoing".into()), Some(0.)))
        );
        assert_eq!(
            state.target(key(0), 2, None),
            Some(Change::Drop(None, Some(3.)))
        );
        assert_eq!(state.target(key(2), 4, None), None);
        assert_eq!(state.target(key(3), 2, None), None);
        assert_eq!(state.target(key(4), 2, None), None);
        assert_eq!(state.target(key(0), 0, None), None);
        assert_eq!(
            state.target(key(0), 4, None),
            Some(Change::Drop(Some("completed".into()), None))
        );
        assert_eq!(state.step(key(1), "up"), Some(Change::Drop(None, Some(0.))));
        assert_eq!(
            state.step(key(0), "down"),
            Some(Change::Drop(None, Some(3.)))
        );
        assert_eq!(state.step(key(0), "up"), None);
        assert_eq!(state.step(key(1), "down"), None);
        assert_eq!(
            state.step(key(1), "right"),
            Some(Change::Drop(Some("blocked".into()), Some(7.)))
        );
        assert_eq!(state.step(key(5), "left"), state.target(key(5), 2, None));
        assert_eq!(state.step(key(2), "right"), None);
        assert_eq!(state.target(key(0), 2, Some(key(1))), None);
        assert_eq!(state.target(key(0), 2, Some(key(5))), None);
        assert_eq!(age(60), "1 minute ago");
        assert_eq!(age(7200), "2 hours ago");
        assert_eq!(age(0), "Just now")
    }
}

// Uses a disposable root account on the pinned container only.
#[cfg(test)]
pub(super) async fn test_api() -> Api {
    let api = Api::new("http://localhost:3000").unwrap();
    r::post_auth_root_login(&r::PostAuthRootLoginBody {
        root_token: Some(std::env::var("BOARDS_TEST_TOKEN").unwrap()),
        ..Default::default()
    })
    .send(&api)
    .await
    .unwrap();
    api
}
#[tokio::test]
#[ignore = "requires the isolated pinned server"]
async fn live_board() {
    let api = test_api().await;
    let name = format!("boards-{}", chrono::Utc::now().timestamp_millis());
    let parent = r::post_workspaces(&Default::default())
        .json(&json!({"workspace":{"name":name}}))
        .send(&api)
        .await
        .unwrap()
        .workspace
        .unwrap()
        .id
        .unwrap();
    // Workspace creation and forking share a rate bucket.
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    let fork = r::post_workspaces_id_forks(
        &parent,
        &r::PostWorkspacesIdForksBody {
            name: Some("child".into()),
            ..Default::default()
        },
    )
    .send(&api)
    .await
    .unwrap()
    .workspace
    .unwrap()
    .id
    .unwrap();
    let task = r::post_workspaces_id_tasks(&fork, &Default::default())
        .json(&json!({"task":{"title":"Board check","body":"Check board ownership","assignee":"agent","createdBy":"human","status":"notstarted"}}))
        .send(&api)
        .await
        .unwrap()
        .task
        .unwrap();
    let key = Key {
        space: fork,
        id: task.id.unwrap(),
    };
    let scope = Scope {
        workspace: parent.clone(),
        ..Default::default()
    };
    let (cards, _) = load(&api, &scope, [10; 5]).await.unwrap();
    assert!(cards.iter().any(|c| c.task.key == key));
    change(&api, &key, Change::Drop(Some("ongoing".into()), Some(42.)))
        .await
        .unwrap();
    let (cards, _) = load(&api, &Scope::default(), [10; 5]).await.unwrap();
    assert!(
        cards
            .iter()
            .any(|c| c.task.key == key && c.lane() == 2 && c.order == 42.)
    );
    change(&api, &key, Change::Drop(Some("completed".into()), None))
        .await
        .unwrap();
    change(&api, &key, Change::Move(parent)).await.unwrap();
}

impl Desktop {
    pub(super) fn board_header(&self, id: &str, p: Palette, cx: &Context<Self>) -> Div {
        let global = id.is_empty();
        let ws = format!("/workspaces/{id}");
        let mut head = row()
            .w_full()
            .flex_none()
            .items_start()
            .px(px(16.))
            .pt(px(16.))
            .gap(px(8.))
            .h(px(if global { 72. } else { 80. }));
        let narrow = self.pages.narrow_board && !global;
        let mut menu = vec![];
        let mut group = bar(p)
            .id("board-tabs")
            .role(Role::TabList)
            .aria_label("Task views");
        let team = !self.team().is_empty();
        for (index, (key, svg)) in task_list::VIEWS
            .into_iter()
            .filter(|(key, _)| !team || *key != "pending")
            .enumerate()
        {
            let path = if global {
                if key == "kanban" {
                    format!("{}/kanban{}", self.team(), suffix(&self.path))
                } else {
                    format!("{}/tasks/{key}{}", self.team(), suffix(&self.path))
                }
            } else if key == "kanban" {
                format!("{ws}/board")
            } else {
                format!("{ws}?filter={key}")
            };
            if narrow {
                if key != "kanban" {
                    menu.push((label(key).to_string(), path));
                }
                continue;
            }
            group = group.child(
                button(
                    key,
                    if key == "kanban" {
                        "Kanban board"
                    } else {
                        label(key)
                    },
                    p,
                    cx,
                    move |t, _, _| t.pick_task_view(key, path.clone()),
                )
                .role(Role::Tab)
                .aria_selected(key == "kanban")
                .on_key_down(ui::rows::tab_arrows(
                    index,
                    task_list::VIEWS.len() - usize::from(team),
                ))
                .w(px(30.))
                .h(px(28.))
                .justify_center()
                .when(key == "kanban", |d| {
                    d.bg(rgb(if self.dark { p.rail } else { p.stage }))
                        .shadow(ui::theme::shadow_sm())
                })
                .child(icon(
                    svg,
                    14.,
                    if key == "kanban" { p.accent } else { p.quiet },
                )),
            )
        }
        if narrow {
            group = row().id("board-tabs-compact").child(
                button("board-switch", "Task views", p, cx, move |t, w, cx| {
                    let paths = menu.iter().map(|v| v.1.clone()).collect::<Vec<_>>();
                    t.choose(
                        "Task views",
                        menu.iter().map(|v| v.0.clone()).collect(),
                        None,
                        p,
                        w,
                        cx,
                        move |t, i, _, _| t.pick_task_view("list", paths[i].clone()),
                    )
                })
                .size(px(32.))
                .justify_center()
                .border_1()
                .border_color(rgb(p.line))
                .child(icon(ui::icons::FILTERS, 14., p.quiet)),
            );
        }
        if global {
            head = head
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(text("Kanban", 24., 30., p.button).font_weight(FontWeight::BLACK))
                        .child(
                            text(
                                if team {
                                    "Every shared workspace's tasks on one board."
                                } else {
                                    "Every workspace's tasks on one board."
                                },
                                12.,
                                16.,
                                p.quiet,
                            )
                            .truncate(),
                        ),
                )
                .child(group)
        } else {
            let space = self.board.space(id);
            let path = ws.clone();
            let name = space
                .map_or(id, |s| s.name.as_str())
                .to_lowercase()
                .replace(' ', "-");
            head = head
                .child(
                    button("to-list", "Back to the task list", p, cx, move |t, _, _| {
                        t.visit(path.clone())
                    })
                    .flex_1()
                    .gap(px(12.))
                    .min_w_0()
                    .child(
                        div()
                            .flex_none()
                            .size(px(if narrow { 8. } else { 10. }))
                            .rounded_full()
                            .bg(rgb(workspace_color(&self.board, id, p)))
                            .id("board-workspace-status")
                            .role(Role::Status)
                            .aria_label(if space.is_some_and(|s| s.asking) {
                                "Waiting for you in its terminal"
                            } else if space.is_some_and(|s| s.connected) {
                                "Agent Online"
                            } else {
                                "Agent Offline"
                            }),
                    )
                    .child(
                        text(
                            format!("{name} / Board"),
                            if narrow { 18. } else { 24. },
                            if narrow { 22.5 } else { 30. },
                            p.muted,
                        )
                        .font_weight(FontWeight::BLACK)
                        .truncate(),
                    ),
                )
                .when(narrow || self.pages.board_hint, |d| {
                    d.child(
                        button("board-search", "Search tasks", p, cx, |t, _, _| {
                            t.popup = Some(Popup::Find)
                        })
                        .h(px(32.))
                        .when(narrow, |s| {
                            s.w(px(32.))
                                .justify_center()
                                .border_1()
                                .border_color(rgb(p.line))
                                .child(icon(SEARCH, 14., p.quiet))
                        })
                        .when(!narrow, |s| {
                            s.gap(px(6.))
                                .child(
                                    text(shortcut_hint!("", "K", ""), 10., 16., p.quiet)
                                        .border_1()
                                        .border_color(rgb(p.rail))
                                        .rounded(px(4.))
                                        .px(px(6.)),
                                )
                                .child(text("Search tasks", 10., 15., p.quiet))
                        }),
                    )
                })
                .child(group.mr(px(8.)));
            for (label, part, svg) in [
                ("Analytics", "analytics", ui::icons::ANALYTICS),
                ("Skills", "settings?tab=skills", ui::icons::SKILLS),
                ("Settings", "settings", ui::icons::SETTINGS),
            ] {
                let path = format!("{ws}/{part}");
                head = head.child(
                    button(label, label, p, cx, move |t, _, _| t.visit(path.clone()))
                        .size(px(32.))
                        .border_1()
                        .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                        .bg(rgb(p.stage))
                        .rounded(px(8.))
                        .shadow(theme::shadow_sm())
                        .tooltip(ui::tooltip::title(label))
                        .justify_center()
                        .child(icon(svg, 14., p.quiet)),
                )
            }
        }
        if global && !self.team().is_empty() {
            use task_list::Dimension::*;
            let shared = screens::account::query(&self.path, "workspace");
            let member = screens::account::query(&self.path, "member");
            for by in [Member, Workspace] {
                let value = if by == Workspace {
                    shared.as_str()
                } else {
                    member.as_str()
                };
                let name = self.team_label(by, value).to_owned();
                head = head.child(
                    self.team_filter_button(by, name.clone(), p, cx)
                        .h(px(32.))
                        .max_w(px(144.))
                        .px(px(8.))
                        .border_1()
                        .border_color(rgb(p.line))
                        .rounded(px(8.))
                        .gap(px(6.))
                        .children(self.filter_avatar(by, value, p))
                        .child(text(name, 12., 16., p.button).truncate())
                        .child(icon(
                            r#"<path stroke-width="2" d="M19 9l-7 7-7-7"/>"#,
                            12.,
                            p.muted,
                        )),
                );
            }
            return head;
        }
        let ink = if self.dark { 0x09090b } else { 0xffffff };
        head.child(div().mt(px(8.)).w(px(1.)).h(px(16.)).bg(rgb(p.line)))
            .child(
                button("new", "New task", p, cx, move |t, _, _| {
                    if global {
                        t.popup = Some(Popup::New)
                    } else {
                        t.visit(format!("{ws}/tasks/new"))
                    }
                })
                .w(px(if self.pages.narrow_board { 38. } else { 107. }))
                .shadow(theme::shadow_sm())
                .h(px(32.))
                .gap(px(8.))
                .justify_center()
                .bg(rgb(p.ink))
                .rounded(px(4.))
                .child(icon(ui::icons::ADD, 14., ink))
                .when(!self.pages.narrow_board, |d| {
                    d.child(ui::rows::tracked(
                        "NEW TASK",
                        10.,
                        1.,
                        ink,
                        FontWeight::BOLD,
                    ))
                }),
            )
    }
}

#[tokio::test]
async fn board_drop_keeps_fork_ownership_and_stops_after_a_refusal() {
    use crate::shell::actions::test_server::{TestServer, reply};
    let server = TestServer::start(|req| {
        if req.method=="GET" {
            reply("200 OK",&[],r#"{"tasks":[{"workspaceId":"fork","id":"t","status":"notstarted","title":"Move"}]}"#)
        } else if req.body.windows(7).any(|v|v==b"blocked") {
            reply("403 Forbidden",&[],r#"{"error":{"message":"Denied"}}"#)
        } else {
            reply("200 OK",&[],"{}")
        }
    }).await;
    let api = Api::new(&server.url).unwrap();
    let scope = Scope {
        workspace: "parent".into(),
        ..Default::default()
    };
    let (cards, more) = load(&api, &scope, [0, 10, 0, 0, 0]).await.unwrap();
    assert_eq!(more, [false; 5]);
    let key = &cards[0].task.key;
    assert_eq!(key.space, "fork");
    change(&api, key, Change::Drop(Some("ongoing".into()), Some(42.5)))
        .await
        .unwrap();
    assert!(
        change(&api, key, Change::Drop(Some("blocked".into()), Some(123.)))
            .await
            .is_err()
    );
    let req = server.requests();
    assert_eq!(req.len(), 4);
    assert_eq!(
        req[0].target,
        "/api/v1/workspaces/parent/tasks?withForks=true&status=notstarted&limit=10&offset=0"
    );
    for (idx, route, body) in [
        (1, "status", json!({"status":{"value":"ongoing"}})),
        (2, "order", json!({"order":{"value":42.5}})),
        (3, "status", json!({"status":{"value":"blocked"}})),
    ] {
        assert_eq!(req[idx].method, "PATCH");
        assert_eq!(
            req[idx].target,
            format!("/api/v1/workspaces/fork/tasks/t/{route}")
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&req[idx].body).unwrap(),
            body
        );
    }
}

#[tokio::test]
async fn partial_fork_returns_the_recovery_link_and_stops_at_the_failed_step() {
    use crate::shell::actions::test_server::{TestServer, reply};
    for refuse_move in [true, false] {
        let server = TestServer::start(move |req| {
            if req.target.ends_with("/forks") {
                reply("200 OK", &[], r#"{"workspace":{"id":"new"}}"#)
            } else if !refuse_move && req.method == "PATCH" {
                reply("200 OK", &[], "{}")
            } else {
                reply("403 Forbidden", &[], r#"{"error":{"message":"Denied"}}"#)
            }
        })
        .await;
        let key = Key {
            space: "old".into(),
            id: "task".into(),
        };
        let (tx, rx) = async_channel::unbounded();
        let (fork, result) = start_in_fork(
            Api::new(&server.url).unwrap(),
            key,
            "Branch".into(),
            Default::default(),
            tx,
        )
        .await
        .unwrap();
        assert_eq!(fork, "new");
        assert_eq!(
            result.unwrap_err().0,
            if refuse_move {
                "move the task into the fork"
            } else {
                "start the agent in the fork"
            }
        );
        assert_eq!(rx.recv().await.unwrap(), "Moving…");
        let calls = server.requests();
        assert_eq!(calls.len(), if refuse_move { 2 } else { 3 });
        assert!(calls[0].target.ends_with("/old/forks"));
        assert!(calls[1].target.ends_with("/old/tasks/task/workspace"));
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&calls[1].body).unwrap()["workspace"]["value"],
            "new"
        );
        if !refuse_move {
            assert_eq!(rx.recv().await.unwrap(), "Starting…");
            assert!(calls[2].target.ends_with("/new/agent"));
        }
        assert!(rx.try_recv().is_err());
    }
}
