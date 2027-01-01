// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Native frame and shared interaction state.
use crate::{
    model::{Key, *},
    router,
    screens::{self, Outlet, Screen},
};
use gpui::{
    AnimationExt, ClipboardItem, Context, Div, ElementId, Entity, FocusHandle, Focusable,
    FontWeight, KeyDownEvent, PathPromptOptions, Role, ScrollHandle, SharedString, Stateful,
    Window, div, list, prelude::*, rgb, rgba,
};
use std::collections::{HashMap, HashSet};
use ui::scale::px;
use ui::{
    icons::{self, icon},
    theme::{self, Palette, Tone},
};

#[path = "actions.rs"]
pub(crate) mod actions;
#[path = "composer.rs"]
mod composer;
#[cfg(feature = "voice")]
#[path = "dictation.rs"]
mod dictation;
#[path = "keyboard.rs"]
pub(crate) mod keyboard;
#[path = "preferences.rs"]
mod preferences;
#[path = "report_issue.rs"]
mod report_issue;
#[path = "titlebar.rs"]
mod titlebar;
use actions::Change;
pub(crate) use preferences::AccountClock;
#[path = "connection.rs"]
mod connection;
use crate::worker::Command;
#[path = "screens/boards.rs"]
mod boards;
#[path = "screens/task_detail/finder.rs"]
mod finder;
#[path = "page_url.rs"]
mod page_url;
#[path = "sidebar.rs"]
mod sidebar;
#[path = "screens/task_detail.rs"]
mod task_detail;
#[path = "screens/task_list.rs"]
mod task_list;
#[path = "screens/work.rs"]
mod work;
#[path = "workspace_menu.rs"]
pub(crate) mod workspace_menu;

const BACK: &str = r#"<path stroke-width="2" d="M15 19l-7-7 7-7"/>"#;
const PLUS: &str = r#"<path stroke-width="2" d="M5 12h14m-7-7v14"/>"#;
use ui::icons::SEARCH;
#[derive(Clone, Copy, PartialEq)]
enum Popup {
    Workspace,
    Fork,
    Merge,
    Task,
    Move,
    Delete,
    Rename,
    Agent,
    Emoji,
    React,
    Profile,
    ProfileCard,
    WindowMenu,
    Application(usize),
    More,
    RemoveProfile,
    Find,
    Workspaces,
    Machines,
    Filters,
    TeamFilter(task_list::Dimension),
    Status,
    Help,
    Report,
    Projects,
    New,
}
#[cfg(feature = "preview")]
pub use connection::smoke;
pub struct Desktop {
    #[cfg(feature = "voice")]
    voice: Option<dictation::State>,
    #[cfg(feature = "voice")]
    voice_languages: HashMap<String, String>,
    path: String,
    history: History,
    client: client::Client,
    demo: bool,
    pages: boards::Pages,
    board: Board,
    threads: HashMap<Key, Thread>,
    scrolls: HashMap<String, ScrollHandle>,
    lists: HashMap<String, gpui::ListState>,
    list_rows: HashMap<String, ListRows>,
    /// Fork and merge requests not yet answered, with the name to tell of.
    workspace_writes: HashMap<u64, String>,
    sections: ui::virtual_list::Sections,
    dark: bool,
    theme_mode: preferences::ThemeMode,
    contrast: bool,
    text_scale: f32,
    zoom: system::Zoom,
    menu: bool,
    collapsed: bool,
    titlebar: titlebar::TitleBar,
    folded: HashSet<String>,
    folding: HashMap<String, ui::motion::Tween>,
    panel_width: f32,
    last_toast: Option<String>,
    focus: Option<FocusHandle>,
    navigation: keyboard::Navigation,
    popup: Option<Popup>,
    workspace_menu: workspace_menu::State,
    team_filter: task_list::Selection,
    selected: Key,
    // The record a menu was opened on. A task list reads its own tasks, and
    // some of them are on none of the board's loaded pages.
    picked: Option<Task>,
    report: Option<report_issue::Report>,
    rename: Option<Entity<ui::editor::Editor>>,
    move_fork: bool,
    pick: Pick,
    agent_search: Option<Entity<ui::editor::Editor>>,
    registry: Vec<(String, String)>,
    commands: Option<Entity<ui::overlay::Overlay>>,
    machines: Option<Vec<client::routes::MachineView>>,
    pub(crate) toast: Option<String>,
    announcements: Vec<(String, String, bool)>,
    pub(crate) new_hook_url: Option<(String, String)>,
    account: String,
    trajectory: bool,
    panel: bool,
    preview: Option<crate::attachment::Document>,
    connection: connection::Connection,
    work: work::Pages,
    profile: String,
    pending_file: Option<guest::Attachment>,
    panel_url: Option<String>,
    request: u64,
    guest: Option<Entity<guest::Panel>>,
}
#[derive(Default)]
struct ListRows {
    keys: Vec<String>,
    motion: ui::motion::Rows,
}
/// [`list_state`] for rows with names: rows arriving or leaving above the
/// scrolled place leave what is on screen where it was. At the very top, new
/// rows show.
fn keyed_list_state(
    lists: &mut HashMap<String, gpui::ListState>,
    shown: &mut HashMap<String, ListRows>,
    key: String,
    rows: Vec<String>,
) -> gpui::ListState {
    let records = shown.entry(key.clone()).or_default();
    let old = std::mem::replace(&mut records.keys, rows);
    let rows = &records.keys;
    let Some(state) = lists.get(&key).cloned() else {
        return list_state(lists, key, rows.len());
    };
    if old.len() != state.item_count() {
        return list_state(lists, key, rows.len());
    }
    if old == *rows {
        return state;
    }
    let top = state.logical_scroll_top();
    let head = old.iter().zip(rows).take_while(|(a, b)| a == b).count();
    let tail = old[head..]
        .iter()
        .rev()
        .zip(rows[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    records.motion.change(
        &state,
        head,
        old[head..].iter().map(String::as_str),
        rows[head..].iter().map(String::as_str),
    );
    state.splice(head..old.len() - tail, rows.len() - head - tail);
    if top.item_ix > 0 || top.offset_in_item > px(0.) {
        let places: HashMap<&String, usize> = rows.iter().zip(0..).collect();
        // A row that moved by itself has neither neighbour it had, and is
        // not followed.
        let stayed = (top.item_ix..old.len()).find_map(|i| {
            let j = *places.get(&old[i])?;
            let before = i.checked_sub(1).map(|i| &old[i]) == j.checked_sub(1).map(|j| &rows[j]);
            (before || old.get(i + 1) == rows.get(j + 1)).then_some((i, j))
        });
        if let Some((i, j)) = stayed {
            state.scroll_to(gpui::ListOffset {
                item_ix: j,
                offset_in_item: if i == top.item_ix {
                    top.offset_in_item
                } else {
                    px(0.)
                },
            });
        }
    }
    state
}

// Preserve measured heights and the visible position across navigation.
fn list_state(
    lists: &mut HashMap<String, gpui::ListState>,
    key: String,
    count: usize,
) -> gpui::ListState {
    let state = lists
        .entry(key)
        .or_insert_with(|| gpui::ListState::new(count, gpui::ListAlignment::Top, px(96.)));
    let old = state.item_count();
    if old != count {
        let common = count.min(old);
        state.splice(common..old, count - common);
    }
    state.clone()
}

#[std::prelude::v1::test]
fn list_growth_preserves_position_and_shrink_clamps_it() {
    let mut lists = HashMap::new();
    let state = list_state(&mut lists, "tasks".into(), 5000);
    state.scroll_to(gpui::ListOffset {
        item_ix: 50,
        offset_in_item: px(5.),
    });
    assert_eq!(
        list_state(&mut lists, "tasks".into(), 5010)
            .logical_scroll_top()
            .item_ix,
        50
    );
    assert_eq!(list_state(&mut lists, "tasks".into(), 2).item_count(), 2);
    assert_eq!(list_state(&mut lists, "tasks".into(), 0).item_count(), 0);
}

#[std::prelude::v1::test]
fn rows_arriving_above_a_scrolled_list_do_not_move_it() {
    let (mut lists, mut shown) = (HashMap::new(), HashMap::new());
    let mut show = |rows: &str| {
        let rows = rows.split(' ').map(String::from).collect();
        keyed_list_state(&mut lists, &mut shown, "tasks".into(), rows)
    };
    let place = |state: &gpui::ListState| {
        let top = state.logical_scroll_top();
        (top.item_ix, top.offset_in_item)
    };
    let state = show("h a b c d");
    // At the very top, a new row shows.
    assert_eq!(place(&show("n h a b c d")), (0, px(0.)));
    state.scroll_to(gpui::ListOffset {
        item_ix: 3,
        offset_in_item: px(5.),
    });
    // "b" is on top and stays there through arrivals and departures.
    assert_eq!(place(&show("n m h a b c d")), (4, px(5.)));
    assert_eq!(place(&show("h b c d e")), (1, px(5.)));
    assert_eq!(place(&show("h b c d e")), (1, px(5.)));
    // It moves away by itself: the list holds at the row after it.
    assert_eq!(place(&show("h c d b e")), (1, px(0.)));
    assert_eq!(state.item_count(), 5);
    // Nothing of it is left.
    assert_eq!(show("x y").item_count(), 2);
}

fn machine_links(machines: &[client::routes::MachineView], query: &str) -> Vec<(String, String)> {
    if machines.is_empty() {
        return vec![(
            "No machines yet. Set one up from the machines page.".into(),
            "/machines".into(),
        )];
    }
    let q = query.trim().to_lowercase();
    let mut rows = machines
        .iter()
        .filter_map(|m| {
            let host = m.hostname.as_deref().unwrap_or_default();
            let name = m.name.as_deref().filter(|v| !v.is_empty()).unwrap_or(host);
            let label = name.to_lowercase();
            let rank = if q.is_empty() || label == q {
                0
            } else if label.starts_with(&q) {
                1
            } else if label.contains(&q) {
                2
            } else if host.to_lowercase().contains(&q) {
                3
            } else {
                return None;
            };
            let online = m.online == Some(true);
            let status = if online { "Online" } else { "Offline" };
            Some((
                (rank, !online),
                (
                    format!("{name} · {status}"),
                    format!("/machines/{}", m.id.as_ref()?),
                ),
            ))
        })
        .collect::<Vec<_>>();
    rows.sort_by_key(|v| v.0);
    rows.into_iter().take(10).map(|v| v.1).collect()
}
#[std::prelude::v1::test]
fn switch_machine_ranking() {
    let machines: Vec<client::routes::MachineView> = serde_json::from_value(serde_json::json!([
    {"id":"a","name":"Other","hostname":"BOX","online":true},
    {"id":"b","name":"Box","online":false},
    {"id":"c","hostname":"Box 1","online":true},
    {"id":"d","name":"The Box","online":true}
    ]))
    .unwrap();
    let paths = |q| {
        machine_links(&machines, q)
            .into_iter()
            .map(|v| v.1)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        paths(" BOX "),
        ["/machines/b", "/machines/c", "/machines/d", "/machines/a"]
    );
    assert_eq!(paths("")[0], "/machines/a");
    assert!(paths("unknown").is_empty());
    assert_eq!(machine_links(&[], "")[0].1, "/machines");
    assert_eq!(machine_links(&vec![machines[0].clone(); 12], "").len(), 10);
}
fn personal_page(path: &str, board: &Board) -> String {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    match path.split('/').nth(1) {
        Some("kanban") => "/kanban".into(),
        Some("pano") => "/pano".into(),
        Some("tasks") => path.into(),
        Some("workspaces")
            if let Some(id) = path.split('/').nth(2)
                && board.space(id).is_some() =>
        {
            format!("/workspaces/{id}")
        }
        _ => "/tasks/active".into(),
    }
}

#[test]
fn leaving_a_team_keeps_only_personal_destinations() {
    let board = Board::demo();
    for (from, to) in [
        ("/kanban/chat/w1/t1", "/kanban"),
        ("/pano/doc", "/pano"),
        ("/tasks/completed?member=u1", "/tasks/completed"),
        ("/workspaces/w0/tasks/t0", "/workspaces/w0"),
        ("/workspaces/another", "/tasks/active"),
        ("/projects/p1", "/tasks/active"),
    ] {
        assert_eq!(personal_page(from, &board), to);
    }
}

fn row() -> Div {
    div().flex().items_center()
}
fn column() -> Div {
    div().flex().flex_col()
}
fn fill() -> Div {
    div().flex_1().min_w_0()
}
fn text(s: impl Into<SharedString>, size: f32, line: f32, color: u32) -> Div {
    ui::rows::text(s, size, line, color)
}
struct Tooltip(String, Palette);
impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        text(self.0.clone(), 12., 16., self.1.stage)
            .bg(rgb(self.1.ink))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(4.))
            .with_animation("tooltip-show", ui::motion::MENU.animation(), |d, t| {
                d.opacity(t)
            })
    }
}
fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    p: Palette,
    cx: &Context<Desktop>,
    act: impl Fn(&mut Desktop, &mut Window, &mut Context<Desktop>) + 'static,
) -> Stateful<Div> {
    pressable(id, label, p).on_click(cx.listener(move |this, _, window, cx| {
        act(this, window, cx);
        cx.notify()
    }))
}
/// A button that answers a card, which a double click must not do twice.
fn answer(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    p: Palette,
    cx: &Context<Desktop>,
    act: impl Fn(&mut Desktop, &mut Window, &mut Context<Desktop>) + 'static,
) -> Stateful<Div> {
    pressable(id, label, p).on_click(ui::rows::once(cx.listener(move |this, _, window, cx| {
        act(this, window, cx);
        cx.notify()
    })))
}
fn pressable(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    p: Palette,
) -> Stateful<Div> {
    ui::scale::target(row(), id)
        .role(Role::Button)
        .aria_label(label)
        .cursor_pointer()
        .rounded(px(6.))
        .focusable()
        .tab_stop(true)
        .hover(move |s| s.bg(rgb(p.hover)))
        .focus_visible(ui::rows::focus_ring)
}
// Text tracking for the short, uppercase control labels.
fn caps(label: &str, color: u32) -> Div {
    ui::rows::tracked(&label.to_uppercase(), 10., 0.7, color, FontWeight::SEMIBOLD)
}
fn badge(count: usize, p: Palette) -> Div {
    text(
        count.to_string(),
        9.,
        15.,
        if p.stage == theme::LIGHT.stage {
            0x4a5565
        } else {
            0xd4d4d8
        },
    )
    .min_w(px(16.))
    .text_center()
    .rounded_full()
    .bg(p.wash_on(rgb(p.stage)))
    .font_weight(FontWeight::BOLD)
}
fn bar(p: Palette) -> Div {
    row()
        .h(px(32.))
        .bg(rgb(if p.stage == theme::LIGHT.stage {
            0xf3f4f6
        } else {
            p.line
        }))
        .border_1()
        .border_color(rgb(p.line))
        .rounded(px(6.))
        .p(px(2.))
}
// Resolve the team landing route before choosing the sidebar and read-only controls.
fn landing(mut path: String) -> String {
    let end = path.find(['?', '#']).unwrap_or(path.len());
    let base = path[..end].trim_end_matches('/');
    if let Some(id) = base.strip_prefix("/teams/")
        && !id.is_empty()
        && !id.contains('/')
    {
        path.replace_range(base.len()..end, "/tasks/active");
    }
    path
}
#[test]
fn team_landing_preserves_query_and_fragment() {
    for (from, to) in [
        ("/teams/sky", "/teams/sky/tasks/active"),
        ("/teams/sky/?q=x#top", "/teams/sky/tasks/active?q=x#top"),
        ("/teams/sky/pano", "/teams/sky/pano"),
        ("/teams/", "/teams/"),
        ("/", "/"),
    ] {
        assert_eq!(landing(from.into()), to);
    }
}
impl Desktop {
    pub fn new(path: String, demo: bool, dark: bool) -> Self {
        Self {
            path: landing(path),
            #[cfg(feature = "voice")]
            voice: None,
            #[cfg(feature = "voice")]
            voice_languages: Default::default(),
            history: History::default(),
            client: if demo {
                client::Client::demo()
            } else {
                client::Client::default()
            },
            demo,
            pages: Default::default(),
            board: if demo {
                Board::demo()
            } else {
                Board::default()
            },
            threads: HashMap::new(),
            scrolls: HashMap::new(),
            lists: HashMap::new(),
            list_rows: HashMap::new(),
            workspace_writes: HashMap::new(),
            sections: Default::default(),
            dark,
            theme_mode: Default::default(),
            contrast: false,
            text_scale: 1.,
            zoom: Default::default(),
            menu: false,
            collapsed: false,
            titlebar: titlebar::TitleBar {
                mac: cfg!(all(target_os = "macos", not(test))),
                ..Default::default()
            },
            folded: HashSet::new(),
            folding: HashMap::new(),
            panel_width: 0.,
            last_toast: None,
            focus: None,
            navigation: Default::default(),
            popup: None,
            workspace_menu: Default::default(),
            team_filter: Default::default(),
            selected: Default::default(),
            picked: None,
            report: None,
            rename: None,
            move_fork: false,
            pick: Default::default(),
            agent_search: None,
            registry: vec![],
            commands: None,
            machines: None,
            toast: None,
            announcements: Vec::new(),
            new_hook_url: None,
            trajectory: false,
            panel: false,
            guest: None,
            pending_file: None,
            panel_url: None,
            request: 0,
            preview: None,
            connection: if demo {
                connection::Connection::demo()
            } else {
                Default::default()
            },
            work: Default::default(),
            profile: "demo".into(),
            account: if demo { "Kai Patel" } else { "Sign in" }.into(),
        }
    }
    pub(crate) fn cancel_voice(&mut self) {
        #[cfg(feature = "voice")]
        {
            self.voice = None;
        }
    }
    pub(crate) fn visit(&mut self, path: String) {
        self.history.visit(&mut self.path, landing(path));
        self.route_changed();
        self.dismiss();
    }
    fn dismiss(&mut self) {
        self.agent_search = None;
        self.new_hook_url = None;
        self.menu = false;
        self.preview = None;
        self.popup = None;
        self.rename = None;
        self.report = None;
        self.machines = None;
        self.toast = None;
    }
    fn back(&mut self, forward: bool) {
        if !self.history.travel(&mut self.path, forward) && !forward {
            self.visit("/tasks/active".into())
        }
        self.route_changed();
        self.dismiss()
    }
    fn search_tasks(&self) -> &[Task] {
        if self.demo || self.team().is_empty() {
            &self.board.tasks
        } else {
            &self.connection.team_tasks
        }
    }
    fn team_bar(&self, p: Palette, top: bool, cx: &Context<Self>) -> Div {
        let team = self.team();
        let id = team.trim_start_matches("/teams/");
        let name = self
            .connection
            .teams
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, name)| name.as_str())
            .or(self.client.team.as_deref())
            .unwrap_or(id);
        let settings = format!("{team}/settings");
        let path = &self.path[team.len()..];
        let back = personal_page(path, &self.board);
        let editable = path.starts_with("/projects") || path.starts_with("/issues/");
        row()
            .w_full()
            .flex_none()
            .h(px(29.5))
            .px(px(16.))
            .gap(px(8.))
            .when(top, |d| d.border_b_1())
            .when(!top, |d| d.border_t_1())
            .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
            .text_size(px(11.))
            .line_height(px(16.5))
            .text_color(rgb(if self.dark { 0xd4d4d8 } else { 0x4a5565 }))
            .child(
                row()
                    .min_w_0()
                    .flex_1()
                    .gap(px(4.))
                    .child(div().flex_none().child("Viewing"))
                    .child(
                        text(
                            name.to_owned(),
                            11.,
                            16.5,
                            if self.dark { p.accent } else { p.ink },
                        )
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD),
                    )
                    .when(!editable, |d| {
                        d.child(div().flex_none().child("(read-only)"))
                    }),
            )
            .child(
                button("manage-team", "Manage", p, cx, move |t, _, _| {
                    t.visit(settings.clone())
                })
                .flex_none()
                .text_color(rgb(p.quiet))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Manage"),
            )
            .child(
                button("back-me", "Back to Me", p, cx, move |t, _, _| {
                    t.visit(back.clone())
                })
                .flex_none()
                .text_color(rgb(p.quiet))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Back to Me"),
            )
    }
    fn team(&self) -> &str {
        screens::account::team_path(&self.path)
    }
    fn key(&mut self, event: &KeyDownEvent, _w: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "tab"
            && self
                .guest
                .as_ref()
                .is_some_and(|g| g.read(cx).contains_focus(_w, cx))
        {
            return;
        }
        let k = &event.keystroke;
        if self.commands.is_some() {
            return;
        }
        let cmd = k.modifiers.control || k.modifiers.platform;
        let primary = if cfg!(target_os = "macos") {
            k.modifiers.platform && !k.modifiers.control
        } else {
            k.modifiers.control && !k.modifiers.platform
        };
        if self.menu_key(k, _w, cx) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let finder = primary && !k.modifiers.alt && !k.modifiers.shift && k.key == "k";
        if (cmd || k.modifiers.alt) && matches!(k.key.as_str(), "escape" | "tab" | "f10") {
            return;
        }
        if k.key == "escape"
            && self.popup == Some(Popup::Agent)
            && self.agent_search.take().is_some()
        {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if k.key == "escape" && self.cancel_add() {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.popup.is_some() || self.preview.is_some() {
            match k.key.as_str() {
                "escape" => {
                    if self.popup.take().is_some() {
                        self.rename = None;
                        self.report = None;
                        self.machines = None;
                    } else {
                        self.preview = None;
                    }
                }
                "tab" => self.navigation.step(k.modifiers.shift, _w, cx),
                "up" | "down" if !cmd && !k.modifiers.alt && self.popup.is_some() => {
                    self.navigation.step(k.key == "up", _w, cx)
                }
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if !cmd
            && !k.modifiers.alt
            && !matches!(k.key.as_str(), "escape" | "tab")
            && _w
                .context_stack()
                .iter()
                .any(|ctx| ctx.contains("NativeEditor"))
        {
            return;
        }
        if self.note_shortcut(&k.key, cmd, cx) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if !finder
            && !k.modifiers.alt
            && !matches!(k.key.as_str(), "escape" | "tab")
            && (self.work.editing(_w, cx) || self.pages.editing(_w, cx))
        {
            return;
        }
        if self.path == "/pano"
            && k.key == "n"
            && !cmd
            && !k.modifiers.alt
            && self.popup.is_none()
            && self.commands.is_none()
        {
            self.visit("/pano/new".into());
            cx.notify();
            return;
        }
        if !self.demo && !self.connection.signed && k.key != "tab" {
            return;
        }
        match k.key.as_str() {
            "escape" if self.menu => self.menu = false,
            "escape" if self.toast.is_some() => self.toast = None,
            "escape" if self.panel => self.close_guest(cx),
            "escape" => _w.focus(&self.focus.clone().unwrap(), cx),
            "f10" if self.commands.is_none() => {
                use ui::overlay::{Kind, Options, Outcome, Overlay};
                let entries = system::commands(
                    cx.try_global::<system::updates::Settings>()
                        .is_some_and(|s| s.enabled),
                    self.connection.signed,
                );
                let options = Options {
                    kind: Kind::Palette,
                    title: "Application menu".into(),
                    description: String::new(),
                    content: None,
                    actions: entries.iter().map(|(label, _)| label.clone()).collect(),
                };
                let p = theme::palette(self.dark);
                let overlay = cx.new(|cx| {
                    Overlay::open(options, p, _w, cx)
                        .with_icons(entries.iter().map(|(_, cmd)| page_url::icon_for(*cmd)))
                });
                cx.subscribe_in(&overlay, _w, move |this, _, event, _, cx| {
                    this.commands = None;
                    if let Outcome::Chosen(index) = event
                        && let Some(events) = cx.try_global::<system::Events>()
                    {
                        events.send(system::Event::Menu(entries[*index].1));
                    }
                    cx.notify();
                })
                .detach();
                self.commands = Some(overlay);
            }
            "k" if finder => self.popup = Some(Popup::Find),
            "left" if k.modifiers.alt && !cmd && !k.modifiers.shift => self.back(false),
            "right" if k.modifiers.alt && !cmd && !k.modifiers.shift => self.back(true),
            "tab" => {
                self.navigation.step(k.modifiers.shift, _w, cx);
            }
            _ if self.popup.is_some() || cmd || k.modifiers.alt => return,
            "c" | "t" if router::resolve(&self.path).main == "V026" => {
                self.trajectory = k.key == "t"
            }
            "/" => self.popup = Some(Popup::Find),
            "w" => self.popup = Some(Popup::Workspaces),
            "?" | "f1" => self.popup = Some(Popup::Help),
            "p" => self.visit("/pano".into()),
            "m" if self.demo => self.visit("/machines".into()),
            "m" => {
                self.machines = None;
                self.popup = Some(Popup::Machines);
                self.dispatch(Command::Machines)
            }
            "n" if self.path.starts_with("/workspaces/")
                && self
                    .path
                    .split('/')
                    .nth(2)
                    .is_some_and(|v| self.board.space(v).is_some()) =>
            {
                self.visit(format!(
                    "/workspaces/{}/tasks/new",
                    self.path.split('/').nth(2).unwrap()
                ))
            }
            "n" => self.popup = Some(Popup::New),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
    fn picker(&mut self, popup: Popup, p: Palette, w: &mut Window, cx: &mut Context<Self>) {
        use ui::overlay::{Kind, Options, Outcome, Overlay};
        let mut links = Vec::new();
        let mut machine_rows = None;
        let title = match popup {
            Popup::Find => {
                let names: HashMap<_, _> = self
                    .board
                    .spaces
                    .iter()
                    .map(|s| (&s.id, s.name.as_str()))
                    .collect();
                for task in self.search_tasks() {
                    let space = names.get(&task.key.space).copied().unwrap_or("");
                    links.push((
                        format!("{}  ·  {space}  ·  {}", task.title, task.key.id),
                        task.key.path(&format!("{}/tasks/active", self.team())),
                    ));
                }
                "Find a task by title or ID"
            }
            Popup::Machines => {
                let Some(machines) = self.machines.take() else {
                    return;
                };
                links = machine_links(&machines, "");
                machine_rows = Some(machines);
                "Switch machine"
            }
            Popup::New | Popup::Workspaces => {
                if popup == Popup::New {
                    "New task in workspace"
                } else {
                    "Switch workspace"
                }
            }
            _ => return,
        };
        self.popup = None;
        let (actions, paths): (Vec<_>, Vec<_>) = links.into_iter().unzip();
        let paths = std::rc::Rc::new(std::cell::RefCell::new(paths));
        let options = Options {
            kind: Kind::Palette,
            title: title.into(),
            description: String::new(),
            content: None,
            actions,
        };
        let overlay = cx.new(|cx| Overlay::open(options, p, w, cx));
        if let Some(rows) = machine_rows
            && let Some(field) = overlay.read(cx).search_field().cloned()
        {
            field.update(cx, |e, _| e.placeholder = Some("Search machines by name"));
            let paths = paths.clone();
            let picker = overlay.downgrade();
            cx.subscribe(
                &field,
                move |_, field, event: &ui::editor::EditorEvent, cx| {
                    if matches!(event, ui::editor::EditorEvent::Changed) {
                        let q = field.read(cx).value().to_owned();
                        let (labels, routes) = machine_links(&rows, &q).into_iter().unzip();
                        *paths.borrow_mut() = routes;
                        let _ = picker.update(cx, |picker, cx| {
                            picker.results(labels, format!("No machine matches “{q}”."), cx)
                        });
                    }
                },
            )
            .detach();
        }
        if matches!(popup, Popup::New | Popup::Workspaces) {
            let new = popup == Popup::New;
            overlay.update(cx, |menu, cx| {
                sidebar::populate(&self.board, "", new, p, menu, &mut paths.borrow_mut(), cx)
            });
            let field = overlay.read(cx).search_field().unwrap().clone();
            let picker = overlay.downgrade();
            let paths = paths.clone();
            cx.subscribe(
                &field,
                move |this, field, event: &ui::editor::EditorEvent, cx| {
                    if matches!(event, ui::editor::EditorEvent::Changed) {
                        let value = field.read(cx).value().to_owned();
                        let _ = picker.update(cx, |menu, cx| {
                            sidebar::populate(
                                &this.board,
                                &value,
                                new,
                                p,
                                menu,
                                &mut paths.borrow_mut(),
                                cx,
                            )
                        });
                    }
                },
            )
            .detach();
        }
        if popup == Popup::Find && !self.demo && self.team().is_empty() {
            self.find_tasks(&overlay, paths.clone(), cx);
        }
        cx.subscribe_in(&overlay, w, move |t, _, event, _, cx| {
            t.commands = None;
            if let Outcome::Chosen(i) = event {
                t.visit(paths.borrow()[*i].clone())
            }
            cx.notify()
        })
        .detach();
        self.commands = Some(overlay);
    }
    fn overlay(
        &self,
        popup: Popup,
        scope: &FocusHandle,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let mut panel = column()
            .id("popup")
            .role(Role::Dialog)
            .aria_label(popup.title())
            .track_focus(scope)
            .occlude()
            .px(px(12.))
            .py(px(10.))
            .gap(px(4.))
            .w(px(400.))
            .max_w_full()
            .max_h_full()
            .overflow_y_scroll()
            .bg(rgb(p.stage))
            .rounded(px(8.))
            .shadow(ui::theme::shadow_2xl())
            .border_1()
            .border_color(rgb(p.line))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                if this.popup == Some(Popup::Agent) {
                    this.apply_pick(cx)
                }
                this.dismiss();
                cx.notify()
            }));
        let link = |s: String, path: String| {
            button(path.clone(), s.clone(), p, cx, move |this, _, _| {
                this.visit(path.clone())
            })
            .px(px(8.))
            .min_h(px(32.))
            .child(text(s, 13., 18., p.button).truncate())
        };
        match popup {
            Popup::Workspace => return self.workspace_context(scope, p, w, cx),
            Popup::Fork | Popup::Merge => return self.workspace_dialog(scope, p, w, cx),
            Popup::Task | Popup::Move | Popup::Delete | Popup::Rename => {
                panel = panel.child(self.task_menu(p, cx))
            }
            Popup::Agent => panel = panel.child(self.agent_menu(p, cx)),
            Popup::Emoji | Popup::React => {
                let mut options = row().flex_wrap().gap(px(2.));
                for emoji in ["👍", "❤️", "😂", "😮", "🙏", "✅", "👀", "🎉"] {
                    options = options.child(
                        button(emoji, emoji, p, cx, move |t, w, cx| {
                            t.dismiss();
                            if popup == Popup::React {
                                if let Some(k) = Key::from_path(&t.path) {
                                    t.queue_reply(&k, emoji.into(), vec![], cx);
                                }
                                return;
                            }
                            if let Some(editor) = Key::from_path(&t.path)
                                .and_then(|k| t.threads.get(&k))
                                .and_then(|t| t.editor.clone())
                            {
                                editor.update(cx, |e, cx| {
                                    use gpui::EntityInputHandler;
                                    e.replace_text_in_range(None, emoji, w, cx);
                                    w.focus(&e.focus_handle(cx), cx)
                                });
                            }
                        })
                        .size(px(28.))
                        .rounded_full()
                        .text_size(px(16.))
                        .justify_center()
                        .child(emoji),
                    );
                }
                if popup == Popup::Emoji {
                    options = options.child(
                        button("all-emoji", "All emoji", p, cx, |t, w, cx| {
                            t.dismiss();
                            if let Some(editor) = Key::from_path(&t.path)
                                .and_then(|k| t.threads.get(&k))
                                .and_then(|t| t.editor.clone())
                            {
                                w.focus(&editor.focus_handle(cx), cx);
                                #[cfg(target_os = "macos")]
                                w.show_character_palette();
                                #[cfg(windows)]
                                system::show_emoji(w);
                                #[cfg(target_os = "linux")]
                                {
                                    t.toast =
                                        Some("Use your system's emoji picker for all emoji".into());
                                }
                            }
                        })
                        .size(px(28.))
                        .rounded_full()
                        .justify_center()
                        .child(icon(PLUS, 14., p.quiet)),
                    );
                }
                panel = panel
                    .p(px(4.))
                    .w(px(if popup == Popup::Emoji { 278. } else { 248. }))
                    .rounded_full()
                    .child(options)
            }
            Popup::Application(index) => return self.application_dropdown(index, panel, p, cx),
            Popup::WindowMenu | Popup::ProfileCard => {
                let card = popup == Popup::ProfileCard;
                return column()
                    .absolute()
                    .inset_0()
                    .items_end()
                    .pr(px(if card { 92. } else { 12. }))
                    .pt(px(42.))
                    .child(ui::overlay::menu(
                        panel
                            .w(px(288.))
                            .rounded(px(6.))
                            .gap_0()
                            .p(px(if card { 8. } else { 0. }))
                            .child(if card {
                                self.profile_card(p, cx)
                            } else {
                                self.window_menu(p, w, cx)
                            }),
                        px(288.),
                    ));
            }
            Popup::Profile => {
                return column()
                    .absolute()
                    .inset_0()
                    .justify_end()
                    .pl(px(if self.collapsed && !self.menu {
                        68.
                    } else {
                        16.
                    }))
                    .pb(px(60.))
                    .pt(px(8.))
                    .child(ui::overlay::menu(
                        panel
                            .p(px(4.))
                            .gap_0()
                            .w(px(if self.menu { 248. } else { 224. }))
                            .border_color(rgb(if self.dark { 0x343438 } else { 0xeaecf0 }))
                            .shadow(vec![
                                gpui::BoxShadow::new(
                                    px(0.),
                                    px(12.),
                                    rgba(if self.dark { 0x00000099 } else { 0x0000002e }).into(),
                                )
                                .blur_radius(px(16.))
                                .spread_radius(px(-8.)),
                            ])
                            .rounded(px(12.))
                            .child(self.account_menu(p, cx)),
                        px(if self.menu { 248. } else { 224. }),
                    ));
            }
            Popup::RemoveProfile => {
                return column()
                    .absolute()
                    .inset_0()
                    .justify_center()
                    .items_center()
                    .p(px(16.))
                    .occlude()
                    .bg(rgba(0x10182899))
                    .child(ui::overlay::dialog(
                        panel.p_0().rounded(px(4.)).max_w(px(448.)).child(
                            self.remove_confirmation(
                                p,
                                ui::scale::units(w.viewport_size().width) < 640.,
                                cx,
                            ),
                        ),
                    ));
            }
            Popup::More => {
                if self.team().is_empty()
                    && router::resolve(&self.path).main == "V026"
                    && let Some(key) = Key::from_path(&self.path)
                {
                    panel = panel.child(
                        button("terminal", "Agent terminal", p, cx, move |t, _, _| {
                            t.open_terminal(&key)
                        })
                        .h(px(32.))
                        .px(px(8.))
                        .child("Agent terminal"),
                    );
                }
                if !self.demo {
                    panel = panel
                        .when(!self.titlebar.mac, |d| d.child(self.profile_list(p, cx)))
                        .child(
                            button("out", "Sign out", p, cx, |t, _, _| t.leave(Command::Logout))
                                .p(px(8.))
                                .child("Sign out"),
                        );
                    for (id, name) in &self.connection.teams {
                        panel =
                            panel.child(link(name.clone(), format!("/teams/{id}/tasks/active")));
                    }
                }
                for (name, path) in
                    screens::account::menu(self.team(), &self.connection.addons, self.demo)
                {
                    panel = panel.child(link(name.into(), path));
                }
                panel = panel
                    .child(
                        text(self.account.clone(), 14., 24., p.ink).font_weight(FontWeight::BOLD),
                    )
                    .child(link("Account settings".into(), "/settings".into()))
                    .child(self.theme_picker(p, cx))
                    .child(
                        button("help", "Shortcuts", p, cx, |this, _, _| {
                            this.popup = Some(Popup::Help)
                        })
                        .h(px(32.))
                        .px(px(8.))
                        .child("Keyboard shortcuts"),
                    )
                    .child(
                        button("find", "Find a task", p, cx, |this, _, _| {
                            this.popup = Some(Popup::Find)
                        })
                        .h(px(32.))
                        .px(px(8.))
                        .child("Find a task"),
                    );
            }
            Popup::Status => {
                if let Some(key) = Key::from_path(&self.path) {
                    let target = key.clone();
                    panel = panel.child(
                        button("task-actions", "Task actions", p, cx, move |t, _, _| {
                            t.selected = target.clone();
                            t.popup = Some(Popup::Task)
                        })
                        .p(px(8.))
                        .child("Task actions…"),
                    );
                    for status in ["notstarted", "ongoing", "completed", "rejected"] {
                        let key = key.clone();
                        panel = panel.child(
                            button(status, status, p, cx, move |t, _, _| {
                                t.dismiss();
                                if t.demo {
                                    if let Some(task) =
                                        t.board.tasks.iter_mut().find(|task| task.key == key)
                                    {
                                        task.status = status.to_owned();
                                    }
                                } else {
                                    t.dispatch(Command::Status(key.clone(), status.into()));
                                }
                            })
                            .px(px(8.))
                            .h(px(32.))
                            .child(caps(status, p.button)),
                        );
                    }
                }
            }
            Popup::TeamFilter(by) => {
                panel = panel.child(self.team_options(by, p, cx));
            }
            Popup::Filters => {
                for id in [
                    "active",
                    "notstarted",
                    "pending",
                    "ongoing",
                    "completed",
                    "scheduled",
                ] {
                    if id == "pending" && !self.team().is_empty() {
                        continue;
                    }
                    panel = panel.child(link(
                        label(id).into(),
                        format!("{}/tasks/{id}", self.team()),
                    ))
                }
            }
            Popup::Find | Popup::New | Popup::Workspaces | Popup::Machines => {
                panel = panel.child("Loading…")
            }
            Popup::Projects => {
                let left = if w.viewport_size().width < px(1024.) {
                    16.
                } else if self.collapsed {
                    72.
                } else {
                    264.
                };
                return column().absolute().inset_0().pl(px(left)).pt(px(174.)).child(
                    panel.w(px(240.)).rounded(px(12.)).p(px(4.))
                    .child(text("Projects is part of AgentRQ Pro: plan your team's work in projects and issues.",12.,20.,p.quiet).whitespace_normal().px(px(8.)).py(px(6.)))
                    .child(button("pro-mail","Ask about AgentRQ Pro",p,cx,|t,_,cx|{
                        t.dismiss();
                        cx.open_url("mailto:license@agentrq.com?subject=AgentRQ%20Pro%3A%20projects&body=Hi%20AgentRQ%20team%2C%0A%0AWe%20would%20like%20to%20use%20projects%20on%20our%20server.%20Please%20tell%20us%20about%20AgentRQ%20Pro.%0A%0AThanks!")
                    }).px(px(8.)).py(px(6.)).child("Ask about AgentRQ Pro"))
                );
            }
            Popup::Report => return self.report_dialog(scope, p, w, cx),
            Popup::Help => {
                for line in [
                    shortcut_hint!("", "K", "    Find a task"),
                    "/    Search",
                    "W    Workspaces",
                    "M    Machines",
                    "N    New task",
                    "P    Pano",
                    "C / T    Chat / Trajectory",
                    shortcut_hint!("", enter, "    Send"),
                    "Alt + ← / →    Back / Forward",
                    "F6    Leave terminal or switch page focus",
                    "Esc    Close",
                    "Single-key shortcuts pause while you are typing in a field.",
                ] {
                    panel = panel.child(text(line, 13., 26., p.button))
                }
            }
        }
        column()
            .absolute()
            .inset_0()
            .items_center()
            .pt(px(70.))
            .pb(px(16.))
            .px(px(12.))
            .bg(rgba(0x00000044))
            .occlude()
            .child(
                if matches!(
                    popup,
                    Popup::Help | Popup::Delete | Popup::Rename | Popup::Move
                ) {
                    ui::overlay::dialog(panel.max_w(px(400.))).into_any_element()
                } else {
                    ui::overlay::menu(panel, px(400.)).into_any_element()
                },
            )
    }
}
impl Desktop {
    pub(crate) fn open_account_page(&mut self, url: String, cx: &mut Context<Self>) {
        self.close_guest(cx);
        self.panel_url = Some(url);
        self.panel = true;
        cx.notify();
    }
    pub(crate) fn reload_account(&mut self) {
        self.leave(Command::Activate(self.profile.clone()));
    }

    pub(crate) fn close_guest(&mut self, cx: &mut Context<Self>) {
        self.panel_url = None;
        self.request += 1;
        self.pending_file = None;
        self.connection.login = None;
        self.panel = false;
        if let Some(panel) = self.guest.take() {
            panel.update(cx, |panel, cx| panel.close(cx));
        }
    }

    fn sync_guest(&mut self, w: &Window, cx: &mut Context<Self>) {
        let profile = self.profile.clone();
        if let Some(panel) = &self.guest {
            if !self.panel || self.pending_file.is_some() {
                self.guest
                    .take()
                    .unwrap()
                    .update(cx, |panel, cx| panel.close(cx));
            } else {
                panel.update(cx, |panel, cx| panel.session_changed(Some(&profile), cx));
            }
        }
        if self.panel
            && self.guest.is_none()
            && let Ok(root) = system::directory()
        {
            let destination = self
                .pending_file
                .take()
                .map(guest::Guest::Attachment)
                .unwrap_or_else(|| {
                    guest::Guest::SidePanel(self.panel_url.take().unwrap_or_default())
                });
            let panel =
                cx.new(|cx| guest::Panel::new(destination, root, profile, self.dark, w, cx));
            cx.subscribe(&panel, |this, source, _: &guest::Closed, cx| {
                if this.guest.as_ref() == Some(&source) {
                    this.guest = None;
                    this.panel = false;
                    cx.notify();
                }
            })
            .detach();
            cx.subscribe(&panel, |this, source, event: &guest::Download, cx| {
                if this.guest.as_ref() == Some(&source) {
                    this.download_file(event.0.clone(), event.1.clone(), Some(source), cx);
                }
            })
            .detach();
            self.guest = Some(panel);
        }
    }

    fn show_file(&mut self, key: &Key, request: u64, display: crate::attachment::Display) {
        let source = self
            .path
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .trim_end_matches('/');
        let owner = source.strip_suffix("/instances").unwrap_or(source);
        if request != self.request || Key::from_path(owner).as_ref() != Some(key) {
            return;
        }
        self.present_file(display)
    }
    fn download_file(
        &mut self,
        name: String,
        bytes: std::sync::Arc<[u8]>,
        panel: Option<Entity<guest::Panel>>,
        cx: &mut Context<Self>,
    ) {
        let pick = cx.prompt_for_new_path(
            std::path::Path::new("."),
            Some(&crate::attachment::save_name(&name)),
        );
        cx.spawn(async move |this, cx| {
            let notice = match pick.await {
                Ok(Ok(Some(dest))) => {
                    let data = bytes.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move { crate::attachment::save(&dest, &data) })
                        .await;
                    Some(match result {
                        Ok(()) => "File saved".into(),
                        Err(e) => e.to_string(),
                    })
                }
                Ok(Err(e)) => Some(e.to_string()),
                _ => None,
            };
            let _ = this.update(cx, |t, cx| {
                if let Some(panel) = panel {
                    panel.update(cx, |p, cx| {
                        p.downloading = false;
                        cx.notify()
                    });
                } else if let Some(doc) = &mut t.preview
                    && std::sync::Arc::ptr_eq(&doc.data, &bytes)
                {
                    doc.downloading = false;
                }
                if notice.is_some() {
                    t.toast = notice;
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn present_file(&mut self, display: crate::attachment::Display) {
        match display {
            crate::attachment::Display::Unavailable => {
                self.toast = Some("File no longer available".into())
            }
            crate::attachment::Display::Panel(file) => {
                self.preview = None;
                self.pending_file = Some(file);
                self.panel = true;
            }
            crate::attachment::Display::Native(doc) => {
                self.preview = Some(doc);
            }
        }
    }
}

impl Render for Desktop {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        ui::scale::configure(
            self.zoom.factor(),
            self.text_scale.max(cx.text_scale_factor()),
        );
        w.set_rem_size(px(16.));
        theme::set_high_contrast(self.contrast);
        let p = theme::palette(self.dark);
        let width = ui::scale::units(w.viewport_size().width);
        let compact = width < 1024.;
        if self.demo || self.connection.signed {
            self.sync_guest(w, cx);
        }
        let sidebar = !compact || self.menu;
        let sidebar_width = if !sidebar {
            0.
        } else if !compact && self.collapsed {
            64.
        } else {
            256.
        };
        let narrow = width - sidebar_width - if compact { 0. } else { 34. } < 768.;
        let focus = self
            .focus
            .get_or_insert_with(|| {
                let f = cx.focus_handle();
                w.focus(&f, cx);
                f
            })
            .clone();
        if w.focused(cx).is_none() {
            w.focus(&focus, cx)
        }
        let route = router::resolve(&self.path);
        if (compact && self.menu) || self.guest.as_ref().is_some_and(|g| g.read(cx).full) {
            self.cancel_voice();
        }
        let surface = if self.dark && compact {
            0x09090b
        } else {
            p.stage
        };
        let root = div()
            .children(self.announcements.iter().map(|(id, label, urgent)| {
                ui::rows::status_message(format!("announcement-{id}"), label.clone(), *urgent)
            }))
            .relative()
            .flex()
            .size_full()
            .overflow_hidden()
            .track_focus(&focus)
            .on_key_down(cx.listener(Self::key))
            .on_scroll(cx.listener(|this, _, _, cx| {
                if this.popup == Some(Popup::Workspace) {
                    this.popup = None;
                    cx.notify()
                }
            }))
            .font_family(ui::fonts::SANS)
            .text_size(px(12.))
            .line_height(px(16.))
            .bg(rgb(if self.dark { 0x09090b } else { 0xf4f4f5 }))
            .text_color(rgb(if self.dark { 0xe4e4e7 } else { p.button }));
        let public = (!self.demo && !self.connection.signed)
            || matches!(
                route.main,
                "V002" | "V015" | "V016" | "AV001" | "AV002" | "AV003" | "AV009"
            );
        let bar = self
            .titlebar
            .mac
            .then(|| self.title_bar(&route, public, p, w, cx));
        let tabs = self.titlebar.active.is_some();
        let menus = self.show_menus(w, cx).then(|| self.application_bar(p, cx));
        let height = if bar.is_some() {
            px(40.).max(gpui::px(36.))
        } else if menus.is_some() {
            titlebar::menu_height()
        } else {
            px(0.)
        };
        let mut frame = div().relative().flex().size_full();
        let body = if !self.demo && !self.connection.signed {
            if let Some(login) = self.connection.login.take() {
                let panel = cx.new(|cx| guest::Panel::sign_in(login, self.dark, w, cx));
                cx.subscribe(&panel, |this, source, _: &guest::Closed, cx| {
                    if this.guest.as_ref() == Some(&source) {
                        this.guest = None;
                        cx.notify();
                    }
                })
                .detach();
                self.guest = Some(panel);
            }
            if let Some(panel) = &self.guest {
                Some(div().size_full().child(panel.clone()))
            } else if self.connection.config.is_none() {
                Some(self.server_form(p, cx))
            } else {
                Some(self.sign_in(p, !compact, cx))
            }
        } else if self.demo && route.main == "V002" {
            Some(self.server_form(p, cx))
        } else if self.demo && route.main == "V016" {
            Some(self.sign_in(p, !compact, cx))
        } else if public && let Outlet::Account(draw) = screens::renderer(route.main) {
            Some(div().size_full().child(screens::account::mount(
                draw,
                &self.path,
                &self.profile,
                self.demo,
                self.dark,
                w,
                cx,
            )))
        } else {
            None
        };
        if let Some(body) = body {
            frame = frame.child(body);
        } else {
            // A breakpoint change is a new layout, not a request to open the
            // menu. Do not leave offscreen navigation in the tab order.
            let target = if compact && sidebar {
                280.
            } else {
                sidebar_width
            };
            let inset = ui::motion::transition(
                ("sidebar-motion", usize::from(compact)),
                target,
                ui::motion::PANEL,
                w,
                cx,
            );
            if sidebar {
                // The phone menu takes input across its full width at once.
                let content = self.sidebar(p, w, cx);
                frame = frame.child(if compact {
                    content.opacity(inset / target)
                } else {
                    div()
                        .flex_none()
                        .h_full()
                        .overflow_hidden()
                        .w(px(inset))
                        .child(content)
                });
            } else if inset > 0. {
                frame = frame.child(
                    div()
                        .absolute()
                        .left_0()
                        .w(px(inset))
                        .h_full()
                        .bg(rgb(p.stage))
                        .opacity(inset / 280.),
                );
            }
            if (!compact || !self.menu) && !self.guest.as_ref().is_some_and(|g| g.read(cx).full) {
                let mut page = div()
                    .flex()
                    .size_full()
                    .overflow_hidden()
                    .bg(rgb(surface))
                    .when(!compact, |d| {
                        d.rounded(px(4.)).border_1().border_color(rgb(p.line))
                    });
                for id in [Some(route.main), route.chat.filter(|_| compact)]
                    .into_iter()
                    .flatten()
                {
                    let body = match screens::renderer(id) {
                        _ if id == "V034" && screens::webhooks::selected(&self.path) => {
                            screens::account::mount(
                                screens::webhooks::render,
                                &self.path,
                                &self.profile,
                                self.demo,
                                self.dark,
                                w,
                                cx,
                            )
                        }
                        Outlet::Account(draw) => screens::account::mount(
                            draw,
                            &self.path,
                            &self.profile,
                            self.demo,
                            self.dark,
                            w,
                            cx,
                        ),
                        Outlet::Operations(key) => screens::operations::page(
                            key,
                            self.new_hook_url.take(),
                            &self.path,
                            &self.profile,
                            self.demo,
                            p,
                            narrow,
                            w,
                            cx,
                        ),
                        Outlet::Workspace => self.workspace_page(
                            id,
                            p,
                            width,
                            ui::scale::units(w.viewport_size().height - height),
                            cx,
                        ),
                        Outlet::Boards => self.board_page(id, p, compact, w, cx),
                        Outlet::Connect | Outlet::Login => self.tasks(p, narrow, cx),
                        Outlet::Tasks => self.tasks(
                            p,
                            width - sidebar_width - if compact { 0. } else { 18. } < 768.,
                            cx,
                        ),
                        Outlet::Conversation => self.conversation(p, narrow, w, cx),
                        Outlet::Page(render) => render(&Screen {
                            client: &self.client,
                            path: &self.path,
                            compact,
                        }),
                    };
                    page = page.child(body)
                }
                if let Some(reason) = cx
                    .try_global::<terminal::SessionClient>()
                    .and_then(|s| s.0.account_refusal())
                {
                    let lost = reason == client::api::AccountRefusal::NotAllowed;
                    let message = if lost {
                        "You can no longer work in this account."
                    } else {
                        "This tab still shows another account."
                    };
                    let ink = if self.dark { 0xfee685 } else { 0x973c00 };
                    let banner = row()
                        .id("account-refusal")
                        .role(Role::Alert)
                        .aria_label(message)
                        .flex_none()
                        .flex_wrap()
                        .justify_center()
                        .gap(px(8.))
                        .px(px(16.))
                        .py(px(6.))
                        .bg(rgb(if self.dark { 0x302519 } else { 0xfffbeb }))
                        .child(text(message, 12., 16., ink))
                        .child(
                            button("reload-account", "Reload", p, cx, |t, _, _| {
                                t.reload_account()
                            })
                            .child(
                                text("Reload", 12., 16., ink)
                                    .underline()
                                    .font_weight(FontWeight::SEMIBOLD),
                            ),
                        )
                        .when(lost, |d| {
                            d.child(
                                button(
                                    "own-account",
                                    "Go to your own account",
                                    p,
                                    cx,
                                    |t, _, cx| {
                                        boards::run(
                                            t.profile.clone(),
                                            cx,
                                            |api| async move {
                                                client::routes::post_auth_refresh_account(
                                                    &client::routes::PostAuthRefreshAccountBody {
                                                        account_id: Some(String::new()),
                                                        ..Default::default()
                                                    },
                                                )
                                                .send(&api)
                                                .await
                                            },
                                            |t, _, _| t.reload_account(),
                                        );
                                    },
                                )
                                .child(
                                    text("Go to your own account", 12., 16., ink)
                                        .underline()
                                        .font_weight(FontWeight::SEMIBOLD),
                                ),
                            )
                        });
                    page = column()
                        .size_full()
                        .child(banner)
                        .child(page.flex_1().min_h_0());
                }
                if !compact && route.chat.is_some() {
                    page = self.with_board_chat(page, p, w, cx);
                }
                if !self.team().is_empty() {
                    let top = width < 768.;
                    let bar = self.team_bar(p, top, cx);
                    page = column()
                        .size_full()
                        .overflow_hidden()
                        .bg(rgb(surface))
                        .when(!compact, |d| {
                            d.rounded(px(4.)).border_1().border_color(rgb(p.line))
                        })
                        .when(top, |d| d.flex_col_reverse())
                        .child(page.border_0().flex_1().min_h_0())
                        .child(bar);
                }
                frame = frame.child(
                    fill()
                        .h_full()
                        .when(!compact, |d| {
                            d.pb(px(16.)).pr(px(16.)).when(!tabs, |d| d.pt(px(16.)))
                        })
                        .child(page),
                )
            }
            let open = self.guest.is_some();
            let fraction =
                ui::motion::transition("guest-motion", f32::from(open), ui::motion::PANEL, w, cx);
            if let Some(panel) = &self.guest {
                self.panel_width = panel.read(cx).layout_width((width - inset).max(0.));
                panel.update(cx, |panel, cx| {
                    panel.layout(
                        inset,
                        self.popup.is_some()
                            || self.menu
                            || self.commands.is_some()
                            || self.preview.is_some(),
                        cx,
                    );
                });
                // Let the guest measure its real slot. Never clip an embedded
                // OS window with a GPUI mask or retain it after dismissal.
                frame = frame.child(
                    div()
                        .flex()
                        .h_full()
                        .flex_none()
                        .w(px(self.panel_width * fraction))
                        .child(panel.clone()),
                );
            } else if fraction > 0. {
                frame = frame.child(
                    div()
                        .flex_none()
                        .w(px(self.panel_width * fraction))
                        .h_full()
                        .bg(rgb(p.stage))
                        .opacity(fraction),
                );
            }
            if compact && self.menu {
                frame = frame.child(div().flex_1().h_full().bg(rgba(0x000000b3)).on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.menu = false;
                        cx.notify();
                    }),
                ));
            } else if compact {
                // Keep the floating button clear of both the native guest and
                // composer controls. Center under the conversation when it fits.
                let mut room = width;
                if let Some(panel) = &self.guest {
                    frame = frame.pb(px(41.));
                    let pane = width - panel.read(cx).layout_width(width);
                    if pane >= 96. {
                        room = pane;
                    }
                }
                frame = frame.child(
                    row()
                        .absolute()
                        .bottom(px(12.))
                        .left_0()
                        .w(px(room))
                        .justify_center()
                        .child(
                            button("menu", "Menu", p, cx, move |this, _, _| {
                                this.menu = !this.menu
                            })
                            .debug_selector(|| "floating-menu".into())
                            .aria_label(if self.menu { "Close menu" } else { "Menu" })
                            .aria_expanded(self.menu)
                            .occlude()
                            .gap(px(8.))
                            .px(px(16.))
                            .h(px(29.))
                            .rounded_full()
                            .bg(rgb(if self.dark { 0xcecece } else { 0x333333 }))
                            .text_color(rgb(p.stage))
                            .text_size(px(10.))
                            .line_height(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon(
                                r#"<path stroke-width="2" d="M4 6h16M4 12h16m-7 6h7"/>"#,
                                14.,
                                p.stage,
                            ))
                            .child(if self.menu {
                                "Close"
                            } else {
                                "Menu"
                            }),
                        ),
                )
            }
        }
        let mut frame = root.pt(height).child(frame).children(bar).children(menus);
        if let Some(popup) = self.popup {
            self.picker(popup, p, w, cx)
        }
        let scope = self
            .navigation
            .layer(self.popup, self.preview.is_some(), w, cx);
        if let Some(crate::attachment::Document {
            name,
            preview,
            raw,
            downloading,
            ..
        }) = &self.preview
        {
            let label = if *downloading {
                "Downloading…"
            } else {
                "Download"
            };
            let v = content::View::new(
                p,
                std::rc::Rc::new(cx.processor(|t, event, _, cx| {
                    if let content::Action::Source(raw) = event
                        && let Some(preview) = &mut t.preview
                    {
                        preview.raw = raw;
                        cx.notify()
                    }
                })),
                cx,
            );
            frame = frame.child(
                column()
                    .id("preview-dialog")
                    .role(Role::Dialog)
                    .aria_label(name.clone())
                    .when(self.popup.is_none(), |d| {
                        d.track_focus(scope.as_ref().unwrap())
                    })
                    .absolute()
                    .inset(px(20.))
                    .top(height + px(20.))
                    .occlude()
                    .bg(rgb(p.stage))
                    .p(px(16.))
                    .shadow(ui::theme::shadow_lg())
                    .child(
                        row()
                            .child(div().flex_1().truncate().child(name.clone()))
                            .child(
                                button("download-file", label, p, cx, |t, _, cx| {
                                    if let Some(doc) = &mut t.preview
                                        && !doc.downloading
                                    {
                                        doc.downloading = true;
                                        let (name, data) = (doc.name.clone(), doc.data.clone());
                                        t.download_file(name, data, None, cx);
                                        cx.notify();
                                    }
                                })
                                .p(px(8.))
                                .child(label),
                            )
                            .child(
                                button("close-file", "Close", p, cx, |t, _, _| t.preview = None)
                                    .p(px(8.))
                                    .child("Close"),
                            ),
                    )
                    .child(preview.view(*raw, &v)),
            );
        }
        if let (Some(popup), Some(scope)) = (self.popup, scope) {
            let layer = self.overlay(popup, &scope, p, w, cx);
            frame = if matches!(
                popup,
                Popup::RemoveProfile
                    | Popup::Merge
                    | Popup::Fork
                    | Popup::Report
                    | Popup::Help
                    | Popup::Delete
                    | Popup::Rename
                    | Popup::Move
            ) {
                frame.child(ui::overlay::fade(layer))
            } else {
                frame.child(layer)
            }
        }
        let showing = self.toast.is_some();
        let amount = ui::motion::transition(
            "toast-motion",
            f32::from(showing),
            if showing {
                ui::motion::PANEL
            } else {
                ui::motion::FADE
            },
            w,
            cx,
        );
        if let Some(s) = &self.toast {
            self.last_toast = Some(s.clone());
            frame = frame.child(
                button("toast", format!("Dismiss, {s}"), p, cx, |this, _, _| {
                    this.toast = None
                })
                .a11y_synthetic_children(ui::rows::announce)
                .absolute()
                .right(px(16.))
                .top(height + px(16.) + ui::motion::slide(12., amount))
                .opacity(amount)
                .p(px(12.))
                .bg(rgb(p.stage))
                .shadow(ui::theme::shadow_md())
                .child(s.clone()),
            )
        } else if amount > 0. {
            if let Some(s) = &self.last_toast {
                frame = frame.child(
                    div()
                        .absolute()
                        .top(height + px(16.))
                        .right(px(16.) - ui::motion::slide(24., amount))
                        .opacity(amount)
                        .p(px(12.))
                        .rounded(px(6.))
                        .bg(rgb(p.stage))
                        .shadow(ui::theme::shadow_md())
                        .child(s.clone()),
                );
            }
        } else {
            self.last_toast = None;
        }
        frame.children(self.commands.clone())
    }
}
#[gpui::test]
fn navigation_survives_resize(cx: &mut gpui::TestAppContext) {
    use gpui::{point, size};
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/".into(), true, false));
    cx.simulate_resize(size(px(1050.), px(720.)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_click(point(px(65.), px(161.)), Default::default());
    cx.update(|_, cx| assert_eq!(app.read(cx).path, "/pano"));
    cx.simulate_resize(size(px(420.), px(680.)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_click(point(px(210.), px(653.)), Default::default());
    cx.update(|window, cx| {
        assert!(app.read(cx).menu);
        window.draw(cx).clear(cx);
    });
    cx.simulate_click(point(px(65.), px(191.)), Default::default());
    cx.update(|_, cx| {
        assert_eq!(app.read(cx).path, "/tasks/active");
        assert!(!app.read(cx).menu);
    });
}

impl Desktop {
    pub(crate) fn system_action(&mut self, action: system::ActionId) {
        use system::ActionId::*;
        match action {
            ResetZoom | ZoomIn | ZoomOut => self.zoom.apply(action),
            LogOut => self.leave(Command::Logout),
            NewTask => self.popup = Some(Popup::New),
            ToggleSidePanel => self.panel = !self.panel,
            SwitchServer => {
                self.popup = Some(if self.titlebar.mac && self.connection.signed {
                    Popup::ProfileCard
                } else {
                    Popup::Profile
                })
            }
            Reload | ForceReload => self.dismiss(),
            _ => {}
        }
    }
    pub(crate) fn recent(&self) -> Vec<system::RecentWorkspace> {
        self.client
            .workspaces
            .iter()
            .take(5)
            .map(|w| system::RecentWorkspace {
                id: w.id.clone(),
                name: w.name.clone(),
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
