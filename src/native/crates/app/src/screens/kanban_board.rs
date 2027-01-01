// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V013. The scope of a board and the workspace that owns a card can differ.
use super::*;
#[path = "kanban_board/cards.rs"]
mod cards;
#[path = "kanban_board/header.rs"]
mod header;
use crate::agent_picker::{self, Picker, Purpose};
use gpui::{MouseButton, Render};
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
struct Rows {
    cards: Vec<Card>,
    more: [bool; 5],
    limits: [usize; 5],
}

#[derive(Default)]
pub(super) struct State {
    recent: std::collections::VecDeque<(Scope, Rows)>,
    loaded: bool,
    spin: Option<Spin>,
    scope: Option<Scope>,
    cards: Vec<Card>,
    more: [bool; 5],
    limits: [usize; 5],
    revision: u64,
    pub(super) loading: bool,
    error: Option<String>,
    /// A start in a new fork, which takes several requests.
    busy: bool,
    /// Cards whose change is on its way.
    saving: Vec<Key>,
}
impl State {
    pub(super) fn forget_team(&mut self, id: &str) {
        self.recent.retain(|(scope, _)| scope.team != id);
        if self.scope.as_ref().is_some_and(|scope| scope.team == id) {
            self.scope = None;
            self.cards.clear();
            self.loaded = false;
        }
    }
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
    let fork = actions::create_fork(&api, &k.space, name).await?;
    // Only progress is optional. Closing the popup drops the receiver, but
    // the move and launch still need to finish and report their result.
    let _ = tx.send("Moving…").await;
    if let Err(e) = actions::move_to(&api, &k, &fork).await {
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
                actions::submit(api, k, actions::Change::Order(order)).await?;
            }
        }
        #[cfg(test)]
        Change::Move(dest) => actions::move_to(api, k, &dest).await?,
        Change::Proposal(accept) => {
            actions::submit(api, k, actions::Change::Proposal(accept)).await?;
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
    }
}
impl Desktop {
    fn load_cards(&mut self, scope: &Scope, cx: &mut Context<Self>) {
        let rev = self.pages.board_revision;
        let state = &mut self.pages.board;
        if state.scope.as_ref() != Some(scope) {
            let mut recent = std::mem::take(&mut state.recent);
            if state.loaded
                && state.error.is_none()
                && let Some(old) = state.scope.take()
            {
                recent.push_front((
                    old,
                    Rows {
                        cards: std::mem::take(&mut state.cards),
                        more: state.more,
                        limits: state.limits,
                    },
                ));
                recent.truncate(8);
            }
            let found = recent
                .iter()
                .position(|(key, _)| key == scope)
                .and_then(|i| recent.remove(i));
            let loaded = found.is_some();
            let rows = found.map(|(_, rows)| rows).unwrap_or_else(|| Rows {
                limits: [10; 5],
                ..Default::default()
            });
            *state = State {
                recent,
                loaded,
                cards: rows.cards,
                more: rows.more,
                scope: Some(scope.clone()),
                limits: rows.limits,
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
        if self.demo
            || state.loading
            || state.busy
            || !state.saving.is_empty()
            || state.revision == rev
        {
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
                        state.loaded = true;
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
        if !self.team().is_empty() {
            return;
        }
        if self.pages.board.saving.contains(&k) {
            self.toast = Some("The last change to this card is still being saved.".into());
            cx.notify();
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
            self.pages.board.saving.push(k.clone());
            let key = k.clone();
            run(
                self.profile.clone(),
                cx,
                move |api| async move { change(&api, &k, action).await },
                move |t, result, _| {
                    t.pages.board.saving.retain(|k| *k != key);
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
        } else if state.loading && !state.loaded && state.cards.is_empty() {
            return if self.connection.offline {
                root.child("The server is not available right now. Trying again…")
            } else {
                root.child(ui::loading::pending(&self.path, p).px(px(16.)))
            };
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

            let lane_scope = scope.clone();
            let list = gpui::list(
                handle.clone(),
                cx.processor(move |this, index: usize, _, cx| {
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
                        item.into_any_element()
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
                    .child(column().relative().min_h_0().flex_1().child(list))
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
#[gpui::test]
fn two_cards_are_moved_at_once_and_one_card_once(cx: &mut gpui::TestAppContext) {
    let app = cx.new(|_| Desktop::new("/kanban".into(), true, false));
    app.update(cx, |d, cx| {
        d.demo = false;
        let card = |id: &str| Key {
            space: "w0".into(),
            id: id.into(),
        };
        let order = |n| Change::Drop(None, Some(n));
        d.change_card(card("a"), order(1.), cx);
        d.change_card(card("b"), order(2.), cx);
        assert_eq!(d.pages.board.saving, [card("a"), card("b")]);
        assert!(d.toast.is_none());
        d.change_card(card("a"), order(3.), cx);
        assert_eq!(d.pages.board.saving.len(), 2);
        assert!(d.toast.is_some(), "a dropped move is said");
    });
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
    fn menu_open(&self, cx: &gpui::App) -> bool {
        self.select.as_ref().is_some_and(|v| v.read(cx).is_open())
            || self.picker.read(cx).compact_menu_open(cx)
    }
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
                    let Some(spin) = &mut t.pages.board.spin else {
                        return;
                    };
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
                if e.keystroke.key == "escape"
                    && !t.pages.board.spin.as_ref().is_some_and(|s| s.menu_open(cx))
                {
                    t.close_spin(w, cx);
                    cx.stop_propagation()
                }
            }));
        if spin.signing {
            let route = format!("/machines/{}?spin#new-session", picker.machine);
            let view = screens::operations::page(
                &self.reads,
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
            .on_mouse_down_out(cx.listener(|t, _, w, cx| {
                if !t.pages.board.spin.as_ref().is_some_and(|s| s.menu_open(cx)) {
                    t.close_spin(w, cx)
                }
            }))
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
            card = card.child(
                text(spin.error.clone(), 11., 16.5, 0xe7000b)
                    .id("spin-error")
                    .role(Role::Alert)
                    .aria_label(spin.error.clone()),
            )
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
        Some(layer.child(card.child(actions)))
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
            || self.pages.board.saving.contains(&spin.key)
        {
            return;
        }
        let d = picker.draft.clone();
        let machine = picker.machine.clone();
        let gateway = d.agent != "claude-code";
        let field = |v: &str| (!v.is_empty()).then(|| v.to_owned());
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
        let Some(spin) = &mut self.pages.board.spin else {
            return;
        };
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
}
#[cfg(test)]
#[path = "kanban_board/tests.rs"]
mod tests;
#[cfg(test)]
pub(super) use tests::test_api;
