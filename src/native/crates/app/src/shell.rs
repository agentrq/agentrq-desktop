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
    AnimationExt, Context, Div, ElementId, Entity, FocusHandle, Focusable, FontWeight,
    KeyDownEvent, PathPromptOptions, Role, ScrollHandle, SharedString, Stateful, Window, div, list,
    prelude::*, rgb, rgba,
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
#[path = "notices.rs"]
mod notices;
#[path = "preferences.rs"]
mod preferences;
#[path = "report_issue.rs"]
mod report_issue;
#[path = "titlebar.rs"]
mod titlebar;
pub(crate) use titlebar::traffic_lights;
#[path = "screens/task_detail/trace.rs"]
pub(crate) mod trace;
use actions::Change;
pub(crate) use preferences::AccountClock;
#[path = "connection.rs"]
mod connection;
use crate::worker::Command;
#[path = "screens/boards.rs"]
mod boards;
#[path = "screens/task_detail/finder.rs"]
mod finder;
#[path = "inline_image.rs"]
mod inline_image;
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
pub(crate) use work::{git_access, git_hosts, git_matches, git_provider};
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
    TaskContext(gpui::Point<gpui::Pixels>),
    Move,
    Delete,
    Rename,
    Agent,
    Emoji(gpui::Point<gpui::Pixels>),
    React(gpui::Point<gpui::Pixels>),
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
    TeamFilter(task_list::Dimension, gpui::Point<gpui::Pixels>),
    CloneTask,
    GiveSkill,
    Status(gpui::Point<gpui::Pixels>, bool),
    Help,
    Report,
    Projects,
    ProTeam,
    New,
}
#[cfg(feature = "preview")]
pub use connection::smoke;
pub struct Desktop {
    #[cfg(feature = "voice")]
    voice: Option<dictation::State>,
    /// Whether the chat leaves out tool calls, as last chosen on this device.
    pub(crate) hide_tools: bool,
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
    prefer_board: bool,
    help_scroll: ScrollHandle,
    maintenance: Option<client::routes::MaintenanceNotice>,
    maintenance_focus: Option<(FocusHandle, Option<FocusHandle>)>,
    banners: Banners,
    sidebar_initialized: bool,
    pro_row: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    pro_size: gpui::Size<gpui::Pixels>,
    titlebar: titlebar::TitleBar,
    families: Families,
    folded: HashSet<String>,
    folding: HashMap<String, ui::motion::Tween>,
    panel_width: f32,
    toasts: Vec<(usize, Toast, gpui::Task<()>)>,
    toast_serial: usize,
    plain_toast: Option<usize>,
    disconnects: HashMap<String, gpui::Task<()>>,
    saved: Option<(std::path::PathBuf, gpui::Task<()>)>,
    focus: Option<FocusHandle>,
    navigation: keyboard::Navigation,
    popup: Option<Popup>,
    archive: sidebar::Archive,
    workspace_menu: workspace_menu::State,
    team_extra: usize,
    cloning: task_detail::CloneTask,
    selected: Key,
    // The record a menu was opened on. A task list reads its own tasks, and
    // some of them are on none of the board's loaded pages.
    picked: Option<Task>,
    report: Option<report_issue::Report>,
    rename: Option<Entity<ui::editor::Editor>>,
    title_edit: Option<task_detail::TitleEdit>,
    moving: actions::Moving,
    agent_panel: Option<Entity<crate::agent_picker::Picker>>,
    agent_anchor: std::rc::Rc<std::cell::Cell<(gpui::Pixels, gpui::Pixels)>>,
    registry: Vec<(String, String)>,
    commands: Option<Entity<ui::overlay::Overlay>>,
    /// The open "wait for" list, and the task it changes: none in the new
    /// task form.
    blockers: Option<(
        Option<crate::model::Key>,
        Entity<work::blockers::BlockerList>,
    )>,
    machines: Option<Result<Vec<client::routes::MachineView>, String>>,
    machine_search: Option<Entity<ui::editor::Editor>>,
    machine_cursor: usize,
    machine_scroll: ScrollHandle,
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

// Compare borrowed IDs on scroll. Only materialize the motion and anchoring
// snapshot if a row was inserted, removed or moved.
#[derive(Clone, Copy, PartialEq)]
enum RowKey<'a> {
    Task(&'a str, &'a str),
    Label(&'a str),
}

impl<'a> RowKey<'a> {
    fn task(k: &'a Key) -> Self {
        Self::Task(&k.space, &k.id)
    }

    fn stored(key: &'a str) -> Self {
        match key.split_once('/') {
            Some((space, id)) => Self::Task(space, id),
            None => Self::Label(key),
        }
    }

    fn snapshot(self) -> String {
        match self {
            Self::Task(space, id) => format!("{space}/{id}"),
            Self::Label(label) => label.to_owned(),
        }
    }
}

/// [`list_state`] for rows with names: rows arriving or leaving above the
/// scrolled place leave what is on screen where it was. At the very top, new
/// rows show.
fn keyed_list_state<'a>(
    lists: &mut HashMap<String, gpui::ListState>,
    shown: &mut HashMap<String, ListRows>,
    key: String,
    rows: impl Iterator<Item = RowKey<'a>> + Clone,
) -> gpui::ListState {
    let records = shown.entry(key.clone()).or_default();
    if let Some(state) = lists.get(&key)
        && state.item_count() == records.keys.len()
        && {
            let mut current = rows.clone();
            records
                .keys
                .iter()
                .all(|old| current.next().is_some_and(|row| row == RowKey::stored(old)))
                && current.next().is_none()
        }
    {
        return state.clone();
    }
    let rows = rows.map(RowKey::snapshot).collect();
    let old = std::mem::replace(&mut records.keys, rows);
    let rows = &records.keys;
    let Some(state) = lists.get(&key).cloned() else {
        return list_state(lists, key, rows.len());
    };
    if old.len() != state.item_count() {
        return list_state(lists, key, rows.len());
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
fn scrolling_keeps_the_same_row_keys_until_order_or_membership_changes() {
    let (mut lists, mut shown) = (HashMap::new(), HashMap::new());
    let keys = [
        RowKey::Label("heading"),
        RowKey::Task("w1", "t"),
        RowKey::Label(""),
    ];
    let mut draw = |rows: &[RowKey<'_>]| {
        let state = keyed_list_state(&mut lists, &mut shown, "tasks".into(), rows.iter().copied());
        assert_eq!(state.item_count(), rows.len());
        shown["tasks"].keys.as_ptr()
    };
    let original = draw(&keys);
    assert_eq!(draw(&keys), original);
    let changed = [keys[0], RowKey::Task("w2", "t"), keys[2]];
    assert_ne!(draw(&changed), original);
    draw(&changed[..2]);
    assert_eq!(shown["tasks"].keys, ["heading", "w2/t"]);
}

#[std::prelude::v1::test]
fn rows_arriving_above_a_scrolled_list_do_not_move_it() {
    let (mut lists, mut shown) = (HashMap::new(), HashMap::new());
    let mut show = |rows: &str| {
        let rows = rows.split(' ').map(RowKey::Label);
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

            Some((
                (rank, !online),
                (name.to_owned(), format!("/machines/{}", m.id.as_ref()?)),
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
fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    p: Palette,
    cx: &Context<Desktop>,
    act: impl Fn(&mut Desktop, &mut Window, &mut Context<Desktop>) + 'static,
) -> Stateful<Div> {
    #[cfg(test)]
    let label = label.into();
    #[cfg(test)]
    let selector = label.to_string();
    let control = pressable(id, label, p);
    #[cfg(test)]
    let control = control.debug_selector(|| selector);
    control.on_click(ui::rows::once(cx.listener(move |this, _, window, cx| {
        act(this, window, cx);
        cx.notify()
    })))
}
use button as answer;
use ui::rows::pressable;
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
fn without_joined(path: &str) -> String {
    let Some((base, query)) = path.split_once('?') else {
        return path.into();
    };
    let rest = query
        .split('&')
        .filter(|s| !s.starts_with("joined="))
        .collect::<Vec<_>>()
        .join("&");
    if rest.is_empty() {
        base.into()
    } else {
        format!("{base}?{rest}")
    }
}
#[test]
fn closing_the_join_offer_preserves_filters() {
    assert_eq!(without_joined("/active"), "/active");
    assert_eq!(without_joined("/active?joined=1"), "/active");
    assert_eq!(
        without_joined("/active?member=b&joined=1&workspace=a"),
        "/active?member=b&workspace=a"
    );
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
        let signup = path == "/signup";
        Self {
            trajectory: demo && path.ends_with("?view=trajectory"),
            path: landing(path),
            #[cfg(feature = "voice")]
            voice: None,
            #[cfg(feature = "voice")]
            voice_languages: Default::default(),
            hide_tools: false,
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
            prefer_board: false,
            help_scroll: Default::default(),
            banners: Default::default(),
            maintenance: None,
            maintenance_focus: None,
            sidebar_initialized: false,
            pro_row: Default::default(),
            pro_size: Default::default(),
            titlebar: titlebar::TitleBar {
                mac: cfg!(all(target_os = "macos", not(test))),
                ..Default::default()
            },
            families: Default::default(),
            folded: HashSet::new(),
            folding: HashMap::new(),
            panel_width: 0.,
            toasts: vec![],
            toast_serial: 0,
            plain_toast: None,
            disconnects: Default::default(),
            saved: None,
            focus: None,
            navigation: Default::default(),
            popup: None,
            archive: Default::default(),
            workspace_menu: Default::default(),
            team_extra: 0,
            cloning: Default::default(),
            selected: Default::default(),
            picked: None,
            report: None,
            rename: None,
            title_edit: None,
            moving: Default::default(),
            agent_panel: None,
            agent_anchor: Default::default(),
            registry: vec![],
            commands: None,
            blockers: None,
            machines: None,
            machine_search: None,
            machine_cursor: 0,
            machine_scroll: ScrollHandle::new(),
            toast: None,
            announcements: Vec::new(),
            new_hook_url: None,

            panel: false,
            guest: None,
            pending_file: None,
            panel_url: None,
            request: 0,
            preview: None,
            connection: if demo {
                connection::Connection::demo()
            } else {
                let mut conn = connection::Connection::default();
                conn.signup = signup;
                conn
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
    pub(crate) fn save_failure(error: &client::api::Error, reason: &str) -> String {
        match error {
            // A dropped reply does not tell us whether the server committed.
            client::api::Error::Network(_) | client::api::Error::Timeout => {
                "Connection lost. Check whether your change was saved.".into()
            }
            _ => format!("Not saved: {reason}"),
        }
    }
    /// A route-local view can disappear while its write is in flight. Report
    /// the outcome to the same signed-in profile without navigating it back.
    pub(crate) fn report_background_save(
        &mut self,
        profile: &str,
        route: &str,
        result: &client::api::Result<serde_json::Value>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.profile != profile || !self.connection.signed || self.path == route {
            return false;
        }
        self.toast = Some(match result {
            Err(error) => Self::save_failure(error, "The server refused the change."),
            Ok(data)
                if data["error"].is_string()
                    || data["problem"].is_string()
                    || data["conflict"] == true =>
            {
                "Not saved. Check the form and try again.".into()
            }
            Ok(_) => "Saved.".into(),
        });
        cx.notify();
        true
    }
    pub(crate) fn visit(&mut self, path: String) {
        self.remember_mode();
        self.history.visit(&mut self.path, landing(path));
        self.route_changed();
        self.dismiss();
    }
    pub(crate) fn close_workspace_login(&mut self, cx: &mut Context<Self>) {
        if let Some((picker, _)) = self.work.signing_in.take() {
            picker.update(cx, |p, cx| p.recheck(cx));
            cx.notify()
        }
    }
    fn dismiss(&mut self) {
        self.work.gift = None;
        self.dismiss_spin();
        self.agent_panel = None;
        self.new_hook_url = None;
        self.menu = false;
        self.preview = None;
        self.popup = None;
        self.rename = None;
        self.title_edit = None;
        self.report = None;
        self.machines = None;
        self.toast = None;
        self.saved = None;
    }
    fn back(&mut self, forward: bool) {
        self.remember_mode();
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
            .unwrap_or(id);
        let settings = format!("{team}/settings");
        let path = &self.path[team.len()..];
        let back = self.switch_target("");
        let editable = sidebar::project_section(path) && self.has_addon("projects");
        let bar = row()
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
                    .child(self.team_name_control(false, name, p, cx))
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
            );
        if screens::account::query(&self.path, "joined") != "1" {
            return bar;
        }
        let target = format!("{team}/settings?tab=workspaces");
        let clean = without_joined(&self.path);
        let offer = row()
            .px(px(16.))
            .py(px(8.))
            .gap(px(12.))
            .bg(rgb(if self.dark { 0x18181b } else { 0xf9fafb }))
            .child(
                text(
                    format!("You joined {name}. Share your workspaces?"),
                    12.,
                    16.,
                    p.button,
                )
                .whitespace_normal()
                .flex_1(),
            )
            .child(
                button("joined-share", "Share", p, cx, move |t, _, _| {
                    t.visit(target.clone())
                })
                .underline()
                .font_weight(FontWeight::BOLD)
                .child("Share"),
            )
            .child(
                button("joined-dismiss", "Dismiss", p, cx, move |t, _, _| {
                    t.path = clean.clone();
                    t.route_changed()
                })
                .child(icon(
                    r#"<path stroke-width="2.5" d="M6 18L18 6M6 6l12 12"/>"#,
                    14.,
                    p.quiet,
                )),
            );
        column()
            .flex_none()
            .when(!top, |d| d.flex_col_reverse())
            .child(bar)
            .child(offer)
    }
    fn team(&self) -> &str {
        screens::account::team_path(&self.path)
    }
    fn key(&mut self, event: &KeyDownEvent, _w: &mut Window, cx: &mut Context<Self>) {
        if self.maintenance.is_some() {
            cx.stop_propagation();
            return;
        }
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
        if k.key == "escape" && self.popup == Some(Popup::Agent) {
            self.agent_panel = None;
            self.popup = None;
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if k.key == "escape" && self.cancel_add() {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.popup == Some(Popup::Help) && !cmd && !k.modifiers.alt {
            let page = _w.viewport_size().height * 0.8;
            let current = self.help_scroll.offset().y;
            let y = match k.key.as_str() {
                "down" => Some(current - px(40.)),
                "up" => Some(current + px(40.)),
                "pagedown" | "space" => Some(current - page),
                "pageup" => Some(current + page),
                "home" => Some(px(0.)),
                "end" => Some(-self.help_scroll.max_offset().y),
                _ => None,
            };
            if let Some(y) = y {
                self.help_scroll.set_offset(gpui::point(
                    px(0.),
                    y.clamp(-self.help_scroll.max_offset().y, px(0.)),
                ));
                cx.stop_propagation();
                cx.notify();
                return;
            }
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
                "tab" if matches!(self.popup, Some(Popup::Status(..))) => self.dismiss(),
                "tab" if matches!(self.popup, Some(Popup::Projects | Popup::ProTeam)) => {
                    self.popup = None;
                    if k.modifiers.shift {
                        _w.focus_prev(cx)
                    } else {
                        _w.focus_next(cx)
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
        if !cmd
            && !k.modifiers.alt
            && matches!(k.key.as_str(), "c" | "/" | "s")
            && matches!(
                router::resolve(&self.path).main,
                "AV004" | "AV005" | "AV006"
            )
        {
            cx.emit(screens::account::ProjectKey(k.key.clone()));
            cx.stop_propagation();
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
            "escape" if !self.toasts.is_empty() => self.remove_toast(self.toasts.last().unwrap().0),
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
            _ if self.trajectory && self.trace_key(&k.key, cx) => {}
            "c" | "t"
                if router::resolve(&self.path).main == "V026"
                    || router::resolve(&self.path).chat == Some("V026") =>
            {
                self.finder_event("ui_shortcut_use", cx);
                if k.key == "t" {
                    self.show_trajectory(cx)
                } else {
                    self.trajectory = false
                }
            }
            // List views handle slash in their own search fields.
            "w" => self.popup = Some(Popup::Workspaces),
            "?" | "f1" => self.popup = Some(Popup::Help),
            "/" if k.modifiers.shift => self.popup = Some(Popup::Help),
            "p" => self.visit("/pano".into()),

            "m" => {
                self.machines = None;
                self.popup = Some(Popup::Machines);
                self.machine_search = None;
                if self.demo {
                    self.machines=Some(Ok(serde_json::from_value(serde_json::json!([{"id":"m0","name":"Station","enabled":true,"online":true,"sessions":1}])).unwrap()));
                } else {
                    self.dispatch(Command::Machines)
                }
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

        let title = match popup {
            // Live search supplies ranked rows asynchronously. Avoid building
            // an entire list of labels and paths that it immediately discards.
            Popup::Find if !self.demo && self.team().is_empty() => "Find a task by title or ID",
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
                if self.machine_search.is_none() {
                    use ui::editor::{Editor, Inline, Mode};
                    let field = cx.new(|cx| {
                        let mut e = Editor::new(Mode::Field, "Search machines by name", p, cx);
                        e.placeholder = Some("Search machines by name");
                        e.inline = Some(Inline {
                            size: 14.,
                            line: 21.,
                            height: 21.,
                            weight: FontWeight::NORMAL,
                        });
                        e
                    });
                    cx.subscribe(&field, |_, _, _, cx| cx.notify()).detach();
                    let handle = field.focus_handle(cx);
                    w.on_next_frame(move |w, cx| {
                        if handle.is_rendered(w) {
                            w.focus(&handle, cx)
                        }
                    });
                    self.machine_search = Some(field);
                    self.machine_cursor = 0;
                    self.machine_scroll = ScrollHandle::new();
                }
                return;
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
        if matches!(popup, Popup::New | Popup::Workspaces) {
            let new = popup == Popup::New;
            overlay.update(cx, |menu, cx| {
                sidebar::populate(self, "", new, p, menu, &mut paths.borrow_mut(), cx)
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
                                this,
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
                if popup == Popup::Find {
                    t.finder_event("ui_search_open", cx);
                }
                t.visit(paths.borrow()[*i].clone())
            }
            cx.notify()
        })
        .detach();
        self.commands = Some(overlay);
    }
    fn machine_switcher(
        &self,
        scope: &FocusHandle,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let field = self.machine_search.as_ref().unwrap();
        let q = field.read(cx).value();
        let machines = self
            .machines
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .map(Vec::as_slice)
            .unwrap_or_default();
        let hits = machine_links(machines, q);
        let count = if machines.is_empty() { 0 } else { hits.len() };
        let active = if self.machine_cursor < count {
            self.machine_cursor
        } else {
            0
        };
        let selected = hits.get(active).map(|h| h.1.clone());
        let key = |s: &str| ui::rows::tracked(s, 9., 0.9, p.muted, FontWeight::BLACK);
        let mut panel = column()
            .id("machine-switcher")
            .role(Role::Dialog)
            .aria_label("Switch machine")
            .track_focus(scope)
            .occlude()
            .w(gpui::relative(0.92))
            .max_w(px(576.))
            .rounded(px(12.))
            .overflow_hidden()
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(p.line))
            .shadow(ui::theme::shadow_2xl())
            .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                t.dismiss();
                cx.notify()
            }))
            .capture_key_down(cx.listener(move |t, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => t.dismiss(),
                    "up" | "down" if count > 0 => {
                        t.machine_cursor = (active
                            + if event.keystroke.key == "up" {
                                count - 1
                            } else {
                                1
                            })
                            % count;
                        t.machine_scroll.scroll_to_item(t.machine_cursor);
                    }
                    "enter" if count > 0 => {
                        if let Some(path) = &selected {
                            t.dismiss();
                            t.visit(path.clone())
                        }
                    }
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify()
            }))
            .child(
                row()
                    .px(px(16.))
                    .py(px(12.))
                    .gap(px(12.))
                    .border_b_1()
                    .border_color(rgb(p.line))
                    .child(icon(icons::MACHINE_ICON, 16., p.muted))
                    .child(div().flex_1().min_w_0().child(field.clone()))
                    .child(
                        row()
                            .h(px(20.))
                            .px(px(6.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(p.line))
                            .child(key("ESC")),
                    ),
            );
        let all = |label: &str, size| {
            button("all-machines", label.to_owned(), p, cx, |t, _, _| {
                t.dismiss();
                t.visit("/machines".into())
            })
            .child(text(label.to_owned(), size, size * 1.5, p.muted))
        };
        if count == 0 {
            let message = match &self.machines {
                None => "Loading machines…".into(),
                Some(Err(e)) => e.clone(),
                Some(Ok(m)) if m.is_empty() => "No machines yet.".into(),
                _ => format!("No machine matches “{q}”."),
            };
            let error = matches!(self.machines, Some(Err(_)));
            panel = panel.child(
                column()
                    .items_center()
                    .py(px(24.))
                    .child(text(
                        message,
                        12.,
                        18.,
                        if error { 0xe7000b } else { p.quiet },
                    ))
                    .when(matches!(&self.machines,Some(Ok(v)) if v.is_empty()), |d| {
                        d.child(all("Set one up from the machines page.", 12.).underline())
                    }),
            );
        } else {
            let mut rows = column()
                .id("machine-hits")
                .track_scroll(&self.machine_scroll)
                .py(px(4.))
                .max_h(px(320.))
                .overflow_y_scroll();
            for (i, (name, path)) in hits.into_iter().enumerate() {
                let Some(m) = machines
                    .iter()
                    .find(|m| m.id.as_deref() == path.strip_prefix("/machines/"))
                else {
                    continue;
                };
                let online = m.online == Some(true);
                let n = m.sessions.unwrap_or_default();
                let current = self.path.split(['?', '#']).next() == Some(&path);
                let status = if online { "Online" } else { "Offline" };
                rows = rows.child(
                    button(
                        ("machine-result", i),
                        format!("{name}, {status}"),
                        p,
                        cx,
                        move |t, _, _| {
                            t.dismiss();
                            t.visit(path.clone())
                        },
                    )
                    .on_hover(cx.listener(move |t, inside, _, cx| {
                        if *inside && t.machine_cursor != i {
                            t.machine_cursor = i;
                            cx.notify()
                        }
                    }))
                    .flex_none()
                    .w_full()
                    .h(px(39.5))
                    .px(px(16.))
                    .gap(px(12.))
                    .when(i == active, |d| {
                        d.bg(rgb(if self.dark { 0x27272a } else { 0xf9fafb }))
                    })
                    .child(
                        div()
                            .id(("machine-state", i))
                            .size(px(6.))
                            .rounded_full()
                            .bg(rgb(if online {
                                0x00bc7d
                            } else if self.dark {
                                0x52525c
                            } else {
                                0xd1d5dc
                            }))
                            .tooltip(ui::tooltip::title(status)),
                    )
                    .child(
                        text(name, 13., 19.5, p.ink)
                            .font_weight(FontWeight::MEDIUM)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(text(
                        format!("{n} agent{}", if n == 1 { "" } else { "s" }),
                        11.,
                        16.5,
                        p.muted,
                    ))
                    .when(m.enabled != Some(true), |d| {
                        d.child(key("OFF").text_color(rgb(0xd97706)).opacity(0.7))
                    })
                    .when(current && m.enabled == Some(true), |d| {
                        d.child(key("CURRENT"))
                    }),
                );
            }
            panel = panel.child(rows);
        }
        let n = machines.len();
        panel = panel.child(
            row()
                .px(px(16.))
                .py(px(8.))
                .border_t_1()
                .border_color(rgb(p.line))
                .bg(if self.dark {
                    rgba(0x27272a4d)
                } else {
                    rgba(0xf9fafb80)
                })
                .gap(px(16.))
                .child(key("↑↓ NAVIGATE"))
                .child(key("↵ OPEN"))
                .child(div().flex_1())
                .when(n > 0, |d| {
                    d.child(all(
                        &format!("All {n} machine{} →", if n == 1 { "" } else { "s" }),
                        9.,
                    ))
                }),
        );
        column()
            .absolute()
            .inset_0()
            .items_center()
            .occlude()
            .bg(rgba(0x10182899))
            .pt(w.viewport_size().height * 0.12)
            .child(panel)
    }
    pub(crate) fn content_top(&self, w: &Window, cx: &gpui::App) -> gpui::Pixels {
        if self.titlebar.mac {
            px(40.).max(gpui::px(36.))
        } else if !w.is_fullscreen() && cx.has_global::<system::Events>() {
            titlebar::menu_height()
        } else {
            px(0.)
        }
    }
    fn choose_task_status(&mut self, key: &Key, status: &str) {
        self.dismiss();
        if self.demo {
            if let Some(task) = self.board.tasks.iter_mut().find(|task| task.key == *key) {
                task.status = status.into();
                self.families.invalidate();
            }
        } else {
            self.dispatch(Command::Status(key.clone(), status.into()));
        }
    }
    fn overlay(
        &self,
        popup: Popup,
        chrome: gpui::Pixels,
        scope: &FocusHandle,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if popup == Popup::Machines {
            return self.machine_switcher(scope, p, w, cx);
        }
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
        match popup {
            Popup::TaskContext(at) => return self.task_context(at, scope, p, w, cx),
            Popup::Workspace => return self.workspace_context(scope, p, w, cx),
            Popup::Fork | Popup::Merge => return self.workspace_dialog(scope, p, w, cx),
            Popup::Task | Popup::Move | Popup::Delete | Popup::Rename => {
                panel = panel.child(self.task_menu(
                    p,
                    ui::scale::units(w.viewport_size().width) < 640.,
                    cx,
                ))
            }
            Popup::Agent => return self.agent_menu(panel, w, cx),
            Popup::Emoji(at) | Popup::React(at) => {
                let composer = matches!(popup, Popup::Emoji(_));
                let mut options = row().flex_wrap().gap(px(2.));
                for emoji in task_detail::QUICK {
                    options = options.child(
                        button(emoji, format!("React {emoji}"), p, cx, move |t, w, cx| {
                            t.dismiss();
                            if !composer {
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
                        .role(Role::MenuItem)
                        .size(px(28.))
                        .rounded_full()
                        .text_size(px(16.))
                        .justify_center()
                        .child(task_detail::reaction_glyph(emoji, 16., cx)),
                    );
                }
                if composer {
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
                        .role(Role::MenuItem)
                        .size(px(28.))
                        .rounded_full()
                        .justify_center()
                        .child(icon(PLUS, 14., p.quiet)),
                    );
                }
                let width = px(if composer { 278. } else { 248. });
                let height = px(38.);
                let top = at.y - height - px(if composer { 8. } else { 4. });
                let (left, top) = workspace_menu::context_position(
                    gpui::point(at.x, top.max(px(8.))),
                    w.viewport_size(),
                    width,
                    height,
                );
                let menu = panel
                    .debug_selector(|| "emoji-menu".into())
                    .role(Role::Menu)
                    .aria_label("Emoji")
                    .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                    .shadow(theme::shadow_xl())
                    .p(px(4.))
                    .w(width)
                    .rounded_full()
                    .child(options);
                return div().absolute().left(left).top(top).child(menu);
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
                let rail = self.collapsed && !self.menu;
                let menu_width = if rail {
                    256.
                } else if self.menu {
                    232.
                } else {
                    224.
                };
                return column()
                    .absolute()
                    .inset_0()
                    .justify_end()
                    .pl(px(if self.collapsed && !self.menu {
                        56.
                    } else if self.menu {
                        24.
                    } else {
                        16.
                    }))
                    .pb(px(if rail { 16. } else { 60. }))
                    .pt(px(8.))
                    .child(ui::overlay::menu(
                        panel
                            .p(px(4.))
                            .gap_0()
                            .w(px(menu_width))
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
                            .child(self.account_menu(p, w, cx)),
                        px(menu_width),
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
            Popup::More => return self.team_switcher(panel, chrome, p, cx),
            Popup::Status(at, narrow) => {
                let width = px(if narrow { 48. } else { 160. });
                let pad = px(if narrow { 4. } else { 8. });
                let choices = [
                    ("notstarted", Tone::NotStarted),
                    ("ongoing", Tone::Ongoing),
                    ("completed", Tone::Completed),
                    ("rejected", Tone::Blocked),
                ];
                let task_key = Key::from_path(&self.path);
                let selected = task_key
                    .as_ref()
                    .and_then(|key| self.board.task(key))
                    .and_then(|task| {
                        choices
                            .iter()
                            .position(|(status, _)| *status == task.status)
                    })
                    .unwrap_or(0);
                // Only the current status is a tab stop. The menu owns focus
                // movement between all four choices while it is open.
                let handles = w.use_keyed_state(("task-status", selected), cx, move |_, cx| {
                    std::array::from_fn::<_, 4, _>(|i| cx.focus_handle().tab_stop(i == selected))
                });
                let targets = handles.read(cx).clone();
                panel = panel
                    .role(Role::Menu)
                    .w(width)
                    .p(pad)
                    .gap(px(0.))
                    .rounded(px(16.))
                    .shadow(theme::shadow_xl())
                    .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                    .on_key_down(move |e: &KeyDownEvent, w, cx| {
                        let i = targets
                            .iter()
                            .position(|f| f.is_focused(w))
                            .unwrap_or(selected);
                        let n = targets.len();
                        let next = match e.keystroke.key.as_str() {
                            "up" => (i + n - 1) % n,
                            "down" => (i + 1) % n,
                            "home" => 0,
                            "end" => n - 1,
                            _ => return,
                        };
                        w.focus(&targets[next], cx);
                        cx.stop_propagation();
                    });
                if let Some(key) = task_key {
                    for (i, (status, tone)) in choices.into_iter().enumerate() {
                        let pointer = key.clone();
                        let keyboard = key.clone();
                        panel = panel.child(
                            button(status, status, p, cx, move |t, _, _| {
                                t.choose_task_status(&pointer, status)
                            })
                            .on_key_down(cx.listener(move |t, e: &KeyDownEvent, w, cx| {
                                if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                                    w.prevent_default();
                                    cx.stop_propagation();
                                    t.choose_task_status(&keyboard, status);
                                    cx.notify();
                                }
                            }))
                            .role(Role::MenuItem)
                            .track_focus(&handles.read(cx)[i])
                            .tab_stop(i == selected)
                            .aria_selected(i == selected)
                            .w_full()
                            .flex_none()
                            .px(px(12.))
                            .gap(px(12.))
                            .rounded(px(12.))
                            .h(px(if narrow { 32. } else { 31. }))
                            .child(div().flex_none().size(px(8.)).rounded_full().when_else(
                                tone == Tone::Ongoing,
                                |d| d.child(ui::motion::pulse_dot(8., tone.color(p))),
                                |d| d.bg(rgb(tone.color(p))),
                            ))
                            .when_else(
                                narrow,
                                |d| d.justify_center().tooltip(ui::tooltip::title(status)),
                                |d| {
                                    d.child(ui::rows::tracked(
                                        &status.to_uppercase(),
                                        10.,
                                        1.,
                                        p.ink,
                                        FontWeight::BOLD,
                                    ))
                                },
                            ),
                        );
                    }
                }
                let (left, top) = workspace_menu::context_position(
                    gpui::point(at.x - width, at.y + px(8.)),
                    w.viewport_size(),
                    width,
                    px(if narrow { 138. } else { 142. }),
                );
                return div().absolute().left(left).top(top).child(panel);
            }
            Popup::GiveSkill => panel = panel.w(px(480.)).child(self.give_skill_form(p, cx)),
            Popup::CloneTask => panel = panel.child(self.clone_form(p, cx)),
            Popup::TeamFilter(by, at) => {
                let width = px(256.);
                let (left, top) = workspace_menu::context_position(
                    gpui::point(at.x - width, at.y + px(8.)),
                    w.viewport_size(),
                    width,
                    px(144.),
                );
                return div().absolute().left(left).top(top).bottom(px(8.)).child(
                    ui::overlay::menu(
                        panel
                            .role(Role::Menu)
                            .p(px(4.))
                            .gap_0()
                            .rounded(px(12.))
                            .shadow(theme::shadow_lg())
                            .on_key_down(cx.listener(|t, e: &KeyDownEvent, w, cx| {
                                if matches!(e.keystroke.key.as_str(), "up" | "down") {
                                    t.navigation.step(e.keystroke.key == "up", w, cx);
                                    cx.stop_propagation();
                                }
                            }))
                            .child(self.team_options(by, p, cx)),
                        width,
                    ),
                );
            }
            Popup::Filters => {
                let board = w.viewport_size().width >= px(1024.);
                let switch = self
                    .task_switcher("", board, p, cx)
                    .track_focus(scope)
                    .occlude()
                    .border_color(rgb(if self.dark { p.line } else { p.ink }))
                    .shadow(theme::shadow_xl())
                    .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                        t.popup = None;
                        cx.notify();
                    }));
                return div()
                    .absolute()
                    .top(chrome + px(70.))
                    .right(px(16.))
                    .child(switch);
            }
            Popup::Find | Popup::New | Popup::Workspaces | Popup::Machines => {
                panel = panel.child("Loading…")
            }
            Popup::Projects | Popup::ProTeam => {
                return self.pro_note(popup, scope, p, w, cx);
            }
            Popup::Report => return self.report_dialog(scope, p, w, cx),
            Popup::Help => return self.shortcuts_help(scope, p, w, cx),
        }
        let centered = matches!(popup, Popup::Move | Popup::Delete);
        let width = if centered { 448. } else { 400. };
        if centered {
            panel = panel.p_0().rounded(px(4.));
        }
        column()
            .absolute()
            .inset_0()
            .items_center()
            .pt(if centered { chrome + px(16.) } else { px(70.) })
            .when(centered, |d| d.justify_center())
            .pb(px(16.))
            .px(px(if centered { 16. } else { 12. }))
            .bg(rgba(if centered { 0x10182899 } else { 0x00000044 }))
            .occlude()
            .child(
                if matches!(popup, Popup::Delete | Popup::Rename | Popup::Move) {
                    ui::overlay::dialog(panel.max_w(px(width))).into_any_element()
                } else {
                    ui::overlay::menu(panel, px(400.)).into_any_element()
                },
            )
    }
}
impl Desktop {
    pub(crate) fn account_panel_open(&self) -> bool {
        self.panel && self.panel_url.is_some()
    }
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
        self.connection.drafts.browser_open(false);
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
                self.connection.drafts.browser_open(false);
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
            // Account authorization and attachment destinations are transient.
            let remember = self.pending_file.is_none() && self.panel_url.is_none();
            let state = &self.connection.drafts.browser;
            let destination = self
                .pending_file
                .take()
                .map(guest::Guest::Attachment)
                .unwrap_or_else(|| {
                    guest::Guest::SidePanel(
                        self.panel_url.take().unwrap_or_else(|| state.page.clone()),
                    )
                });
            let panel =
                cx.new(|cx| guest::Panel::new(destination, root, profile, self.dark, w, cx));
            if remember {
                panel.update(cx, |p, _| p.restore_layout(state.width, state.full));
                self.connection.drafts.browser_open(true);
                cx.subscribe(&panel, |this, source, event: &guest::BrowserChange, _| {
                    if this.guest.as_ref() == Some(&source) {
                        this.connection.drafts.browser_changed(event);
                    }
                })
                .detach();
            }
            cx.subscribe(&panel, |this, source, _: &guest::Closed, cx| {
                if this.guest.as_ref() == Some(&source) {
                    this.connection.drafts.browser_open(false);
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
                    let path = dest.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move { crate::attachment::save(&dest, &data) })
                        .await;
                    Some(result.map(|_| path).map_err(|e| e.to_string()))
                }
                Ok(Err(e)) => Some(Err(e.to_string())),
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
                match notice {
                    Some(Ok(path)) => t.show_download(path, cx),
                    Some(Err(reason)) => t.toast = Some(format!("Download failed. {reason}")),
                    None => {}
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
        if !self.sidebar_initialized {
            self.collapsed = width < 1024.;
            self.sidebar_initialized = true;
        }
        if matches!(self.popup, Some(Popup::Projects | Popup::ProTeam))
            && self.pro_size != w.viewport_size()
        {
            self.popup = None;
        }
        // Reserve the full work area for a narrow native browser panel.
        let compact = width < 768. || (width < 1024. && self.guest.is_some());
        if !compact {
            self.menu = false;
        }
        if self.demo || self.connection.signed {
            self.sync_guest(w, cx);
        }
        let attachment = self
            .guest
            .as_ref()
            .is_some_and(|panel| panel.read(cx).attachment());
        let sidebar = !attachment && (!compact || self.menu);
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
        let route = if self.team_page_enabled() {
            router::resolve(&self.path)
        } else {
            router::resolve("/missing")
        };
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
                if matches!(
                    this.popup,
                    Some(
                        Popup::Workspace | Popup::TaskContext(_) | Popup::Projects | Popup::ProTeam
                    )
                ) {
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
        let height = self.content_top(w, cx);
        let mut frame = div().relative().flex().size_full();
        let mut inline_error = false;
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
            } else if route.main == "AV001"
                && self.path.contains('#')
                && !self.invitation_server(cx).is_empty()
                && let Outlet::Account(draw) = screens::renderer(route.main)
            {
                Some(screens::account::mount(
                    draw,
                    &self.path,
                    &self.profile,
                    false,
                    self.dark,
                    w,
                    cx,
                ))
            } else if self.connection.config.is_none() {
                inline_error = true;
                Some(self.server_form(p, w, cx))
            } else {
                inline_error = true;
                Some(self.sign_in(p, !compact, w, cx))
            }
        } else if self.demo && route.main == "V002" {
            Some(self.server_form(p, w, cx))
        } else if self.demo && route.main == "V016" {
            Some(self.sign_in(p, !compact, w, cx))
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
            let inset = if attachment {
                0.
            } else {
                ui::motion::transition(
                    ("sidebar-motion", usize::from(compact)),
                    target,
                    ui::motion::PANEL,
                    w,
                    cx,
                )
            };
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
            let mut panel_inset = inset;
            // Compact layouts already reserve the floating menu below the whole row.
            let card = guest::CardInsets {
                top: if compact || tabs { 0. } else { 16. },
                bottom: if compact { 0. } else { 16. },
            };
            if (!compact || !self.menu) && !self.guest.as_ref().is_some_and(|g| g.read(cx).full) {
                let mut page = div()
                    .debug_selector(|| "content-card".into())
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
                            let panel = screens::account::mount(
                                screens::webhooks::render,
                                &self.path,
                                &self.profile,
                                self.demo,
                                self.dark,
                                w,
                                cx,
                            );
                            self.webhook_settings(p, width, panel, cx)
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
                            None,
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
                            w,
                            cx,
                        ),
                        Outlet::Boards => self.board_page(id, p, compact, w, cx),
                        Outlet::Connect | Outlet::Login => self.tasks(p, narrow, cx),
                        Outlet::Tasks => self.tasks(
                            p,
                            width - sidebar_width - if compact { 0. } else { 18. } < 768.,
                            cx,
                        ),
                        Outlet::Conversation => {
                            let panel = self
                                .guest
                                .as_ref()
                                .map_or(0., |panel| panel.read(cx).layout_width(width - inset));
                            let gap = if compact && self.guest.is_none() {
                                0.
                            } else {
                                16.
                            };
                            let borders = if compact { 0. } else { 2. };
                            self.conversation(p, width - inset - panel - gap - borders, w, cx)
                        }
                        Outlet::Page(render) => render(&Screen {
                            client: &self.client,
                            path: &self.path,
                            compact,
                        }),
                    };
                    page = page.child(body)
                }
                if !self.banners.grace.is_empty() || self.banners.show_closed(&self.path) {
                    page = column()
                        .size_full()
                        .overflow_hidden()
                        .bg(rgb(surface))
                        .when(!compact, |d| {
                            d.border_1().border_color(rgb(p.line)).rounded(px(4.))
                        })
                        .when(!self.banners.grace.is_empty(), |d| {
                            d.child(self.account_status(false, p, cx))
                        })
                        .when(self.banners.show_closed(&self.path), |d| {
                            d.child(self.account_status(true, p, cx))
                        })
                        .child(page.flex_1().min_h_0().border_0());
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
                    // Only the board and the browser share the remaining width.
                    let chat_width = self.chat_width(width);
                    panel_inset += chat_width;
                    page = self.with_board_chat(page, chat_width, card, p, w, cx);
                }
                if !self.team().is_empty() && self.team_page_enabled() {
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
                        .pt(px(card.top))
                        .pb(px(card.bottom))
                        .when(!compact || self.guest.is_some(), |d| d.pr(px(16.)))
                        .child(page),
                )
            }
            let open = self.guest.is_some();
            let fraction =
                ui::motion::transition("guest-motion", f32::from(open), ui::motion::PANEL, w, cx);
            if let Some(panel) = &self.guest {
                self.panel_width = panel.read(cx).layout_width((width - panel_inset).max(0.));
                panel.update(cx, |panel, cx| {
                    panel.layout(
                        panel_inset,
                        card,
                        self.popup.is_some()
                            || self.maintenance.is_some()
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
            if compact && self.menu && !attachment {
                frame = frame.child(div().flex_1().h_full().bg(rgba(0x000000b3)).on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.menu = false;
                        cx.notify();
                    }),
                ));
            } else if compact && !attachment {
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
        if let Some(notice) = cx.try_global::<system::updates::Notice>().cloned() {
            frame = frame.child(Self::update_banner(notice, height, p, cx));
        }
        if self.popup != Some(Popup::Help) {
            self.help_scroll.set_offset(Default::default());
        }
        if let Some(popup) = self.popup {
            self.picker(popup, p, w, cx)
        }
        let work_confirmation = self.work.confirmation.take();
        let scope = self.navigation.layer(
            self.popup,
            self.preview.is_some() || work_confirmation.is_some(),
            w,
            cx,
        );
        if let (Some(card), Some(focus)) = (work_confirmation, scope.as_ref()) {
            frame = frame.child(
                column()
                    .id("work-confirmation-layer")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .track_focus(focus)
                    .items_center()
                    .justify_center()
                    .p(px(16.))
                    .bg(rgba(0x10182899))
                    .on_key_down(cx.listener(|t, e: &KeyDownEvent, _, cx| {
                        if e.keystroke.key == "escape" {
                            t.cancel_work_confirmation();
                            cx.notify()
                        }
                        cx.stop_propagation()
                    }))
                    .on_click(cx.listener(|t, _, _, cx| {
                        t.cancel_work_confirmation();
                        cx.stop_propagation();
                        cx.notify()
                    }))
                    .child(card),
            );
        }
        if let Some(crate::attachment::Document {
            name,
            mime,
            preview,
            raw,
            downloading,
            public_link,
            ..
        }) = &self.preview
        {
            let bar = guest::FileBar {
                name,
                mime,
                link: public_link.as_deref(),
                downloading: *downloading,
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
            let contents = match preview {
                None | Some(content::preview::Preview::TooLarge) => {
                    let file_icon = r#"<path stroke-width="1" d="M7 21h10a2 2 0 002-2V9.4L12.6 3H7a2 2 0 00-2 2v14a2 2 0 002 2z"/>"#;
                    column()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .gap(px(16.))
                        .p(px(32.))
                        .child(icon(file_icon, 96., 0x333333))
                        .child(
                            div()
                                .text_center()
                                .text_size(px(14.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xffffff))
                                .child(name.clone()),
                        )
                }
                Some(file) => file.view(*raw, &v, width),
            };
            let footer = bar.render(
                width,
                None,
                cx.listener(|t, _, _, cx| {
                    if let Some(doc) = &mut t.preview
                        && !doc.downloading
                    {
                        doc.downloading = true;
                        let (name, data) = (doc.name.clone(), doc.data.clone());
                        t.download_file(name, data, None, cx);
                        cx.notify();
                    }
                }),
                cx.listener(|t, _, _, cx| {
                    t.preview = None;
                    cx.notify()
                }),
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
                    .inset_0()
                    .top(height)
                    .occlude()
                    .bg(rgb(0))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .overflow_hidden()
                            .child(contents),
                    )
                    .child(footer),
            );
        }
        if let (Some(popup), Some(scope)) = (self.popup, scope) {
            let layer = self.overlay(popup, height, &scope, p, w, cx);
            frame = if matches!(
                popup,
                Popup::Machines
                    | Popup::RemoveProfile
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
        if let Some((path, _)) = &self.saved {
            frame = frame.child(Self::download_notice(path, height, p, cx));
        }
        // The server and sign-in forms already announce the error inline.
        if let Some(message) = self.toast.as_ref().filter(|_| !inline_error) {
            if !self
                .toasts
                .iter()
                .any(|(id, t, _)| Some(*id) == self.plain_toast && &t.message == message)
            {
                let tone = if !self.connection.signed && !self.demo
                    || message.starts_with("Not saved:")
                    || message.starts_with("Download failed")
                {
                    "error"
                } else {
                    "info"
                };
                self.add_toast(
                    Toast {
                        message: message.clone(),
                        tone,
                        ..Default::default()
                    },
                    cx,
                );
                self.plain_toast = Some(self.toast_serial);
            }
        } else {
            self.plain_toast = None;
        }
        if !self.toasts.is_empty() {
            let mut stack = ui::overlay::toast_stack(w);
            for (id, toast, _) in &self.toasts {
                let id = *id;
                let card = toast
                    .card(
                        id,
                        p,
                        cx.listener(move |t, _, _, cx| {
                            t.remove_toast(id);
                            cx.notify()
                        }),
                    )
                    .when_some(toast.path.clone(), |d, path| {
                        d.on_click(cx.listener(move |t, _, _, cx| {
                            t.remove_toast(id);
                            t.visit(path.clone());
                            cx.notify()
                        }))
                    })
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .h(px(2.))
                            .bg(rgb(if self.dark { 0x9cc3a2 } else { 0x3d5a42 }))
                            .opacity(0.35)
                            .with_animation(
                                ("countdown", id),
                                gpui::Animation::new(std::time::Duration::from_millis(
                                    toast.duration(),
                                ))
                                .with_max_fps(24.),
                                |d, t| d.w(gpui::relative(1. - t)),
                            ),
                    );
                stack = stack.child(card.with_animation(
                    ("toast-in", id),
                    ui::motion::PANEL.animation(),
                    |d, t| d.opacity(t).top(ui::motion::slide(12., t)),
                ));
            }
            frame = frame.child(stack);
        }
        if let Some((picker, consent)) = self.work.signing_in.clone() {
            let route = format!("/machines/{}?launch#new-session", picker.read(cx).machine);
            let view = screens::operations::page(
                "V017",
                None,
                Some((picker, consent)),
                &route,
                &self.profile,
                self.demo,
                p,
                narrow,
                w,
                cx,
            );
            frame = frame.child(
                column()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .items_center()
                    .justify_center()
                    .p(px(16.))
                    .bg(rgba(0x10182899))
                    .capture_key_down(cx.listener(|t, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "escape" {
                            t.close_workspace_login(cx);
                            cx.stop_propagation()
                        }
                    }))
                    .child(
                        column()
                            .id("workspace-login")
                            .role(Role::Dialog)
                            .aria_label("Sign in")
                            .bg(rgb(p.stage))
                            .rounded(px(4.))
                            .overflow_hidden()
                            .w(px(448.))
                            .max_w_full()
                            .shadow(ui::theme::shadow_lg())
                            .max_h_full()
                            .on_mouse_down_out(
                                cx.listener(|t, _, _, cx| t.close_workspace_login(cx)),
                            )
                            .child(view),
                    ),
            );
        }
        if let Some(layer) = self.spin_layer(p, w, cx) {
            frame = frame.child(layer)
        }
        if let Some(commands) = &self.commands {
            // Palette offsets are relative to the page. Anchored menus already
            // use window coordinates, including the application menu bar.
            frame = if !self.titlebar.mac && height > px(0.) && commands.read(cx).is_palette() {
                frame.child(
                    div()
                        .absolute()
                        .inset_0()
                        .top(height)
                        .child(commands.clone()),
                )
            } else {
                frame.child(commands.clone())
            };
        }
        if let Some(notice) = &self.maintenance {
            let (scope, _) = self
                .maintenance_focus
                .get_or_insert_with(|| (cx.focus_handle(), w.focused(cx)));
            if !scope.is_focused(w) {
                w.focus(scope, cx);
            }
            frame = frame.child(maintenance_page(notice, scope, p, cx));
        } else if let Some((_, Some(previous))) = self.maintenance_focus.take()
            && previous.is_rendered(w)
        {
            w.focus(&previous, cx);
        }
        frame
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
    /// Replace the workspaces, and the tray's with them when they changed.
    pub(crate) fn set_workspaces(&mut self, next: Vec<client::Workspace>, cx: &Context<Self>) {
        let before = self.recent();
        self.client.workspaces = next;
        let now = self.recent();
        if before != now
            && let Some(events) = cx.try_global::<system::Events>()
        {
            events.send(system::Event::Workspaces(now));
        }
    }
    pub(crate) fn recent(&self) -> Vec<system::RecentWorkspace> {
        self.client
            .workspaces
            .iter()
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

use ui::overlay::Toast;

fn snippet(line: &str) -> String {
    let flat = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.encode_utf16().count() <= 280 {
        return flat;
    }
    let mut len = 0;
    let mut result = flat
        .chars()
        .take_while(|c| {
            len += c.len_utf16();
            len <= 279
        })
        .collect::<String>();
    result.push('…');
    result
}

/// Only stream news that adds to the desktop's ordinary reply notifications.
pub(crate) fn stream_toast(event: &str, p: &serde_json::Value) -> Option<Toast> {
    let mut toast = Toast {
        tone: "info",
        ..Default::default()
    };
    let get = |k: &str| p[k].as_str().unwrap_or_default();
    let mut task = get("id");
    let ws = get("workspaceId");
    match event {
        "session.updated" if !get("error").is_empty() && get("kind") != "acp-login" => {
            toast.title = match get("status") {
                "failed" => "Agent could not start",
                "exited" => "Agent exited",
                _ => return None,
            }
            .into();
            toast.kind = "failed";
            toast.tone = "error";
            toast.message = get("error").into();
            return Some(toast);
        }
        "task.status" => {
            task = get("taskId");
            toast.kind = "status";
            toast.from = get("from").into();
            toast.to = get("to").into();
            if toast.to.is_empty() || toast.to == toast.from {
                return None;
            }
            toast.message = match toast.to.as_str() {
                "notstarted" => "Moved back to not started.".into(),
                "ongoing" => "The agent is working on it.".into(),
                "blocked" => {
                    toast.tone = "error";
                    "The agent needs your input.".into()
                }
                "completed" => {
                    toast.tone = "success";
                    "The agent finished this task.".into()
                }
                "rejected" => "The agent declined this task.".into(),
                "cron" => "Turned into a scheduled task.".into(),
                "paused" => "Waits for an admin to start it again.".into(),
                other => format!("Now {other}."),
            };
        }
        "task.created" if !get("parentId").is_empty() => {
            toast.kind = "scheduled";
            toast.message = "A scheduled run just started.".into();
        }
        "task.created" if get("createdBy") == "agent" => {
            toast.kind = "created";
            toast.tone = "success";
            toast.message = "The agent opened a new task.".into();
        }
        "reply.received" => {
            let msg = p["messages"].as_array()?.last()?;
            if msg["sender"] != "agent" {
                return None;
            }
            let meta = &msg["metadata"];
            let field = |k: &str| meta[k].as_str().filter(|v| !v.is_empty());
            match field("type")? {
                "permission_request" if !matches!(field("status"), Some("allow" | "deny")) => {
                    toast.kind = "permission";
                    toast.tone = "error";
                    toast.message = format!(
                        "Permission required: {}",
                        field("toolName")
                            .or_else(|| field("tool_name"))
                            .unwrap_or("undefined")
                    );
                }
                "agent_notice" => {
                    toast.kind = "notice";
                    toast.tone = match field("severity") {
                        Some("error") => "error",
                        Some("warning") => "warning",
                        _ => "info",
                    };
                    toast.message = match (field("title"), field("description")) {
                        (Some(t), Some(d)) => snippet(&format!("{t} — {d}")),
                        (Some(t), _) => snippet(t),
                        _ => snippet(
                            field("text")
                                .or_else(|| msg["text"].as_str())
                                .unwrap_or_default(),
                        ),
                    };
                }
                _ => return None,
            }
        }
        _ => return None,
    }
    toast.title = get("title").into();
    if !ws.is_empty() && !task.is_empty() {
        toast.path = Some(format!("/workspaces/{ws}/tasks/{task}"));
    }
    Some(toast)
}

impl Desktop {
    fn remove_toast(&mut self, id: usize) {
        if self.plain_toast == Some(id) {
            if self
                .toasts
                .iter()
                .any(|(key, t, _)| *key == id && Some(&t.message) == self.toast.as_ref())
            {
                self.toast = None;
            }
            self.plain_toast = None;
        }
        self.toasts.retain(|t| t.0 != id);
    }
    fn add_toast(&mut self, toast: Toast, cx: &mut Context<Self>) {
        self.toast_serial += 1;
        let id = self.toast_serial;
        let duration = std::time::Duration::from_millis(toast.duration());
        let expiry = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(duration).await;
            let _ = view.update(cx, |t, cx| {
                t.remove_toast(id);
                cx.notify()
            });
        });
        if self.toasts.len() == 4 {
            self.remove_toast(self.toasts[0].0);
        }
        self.toasts.push((id, toast, expiry));
        cx.notify();
    }
    fn presence(
        &mut self,
        ws: String,
        before: Option<bool>,
        connected: bool,
        muted: bool,
        cx: &mut Context<Self>,
    ) {
        if ws.is_empty() {
            return;
        }
        if connected && self.disconnects.remove(&ws).is_some() {
            return;
        }
        if before != Some(!connected) || self.disconnects.contains_key(&ws) {
            return;
        }
        let notify = move |t: &mut Desktop, ws: &str, cx: &mut Context<Self>| {
            if muted || screens::account_notifications::muted(&t.profile, ws, "agent.connection") {
                return;
            }
            let (tone, kind, title, message) = if connected {
                (
                    "success",
                    "connected",
                    "Agent connected",
                    "Ready to take tasks.",
                )
            } else {
                (
                    "info",
                    "disconnected",
                    "Agent disconnected",
                    "Tasks will wait until it is back.",
                )
            };
            let workspace = t
                .board
                .space(ws)
                .map(|w| w.name.clone())
                .unwrap_or_default();
            t.add_toast(
                Toast {
                    tone,
                    kind,
                    title: title.into(),
                    message: message.into(),
                    workspace,
                    ..Default::default()
                },
                cx,
            );
        };
        if connected {
            notify(self, &ws, cx);
            return;
        }
        self.disconnects.insert(
            ws.clone(),
            cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(15))
                    .await;
                let _ = view.update(cx, |t, cx| {
                    t.disconnects.remove(&ws);
                    notify(t, &ws, cx);
                });
            }),
        );
    }
}
#[test]
fn stream_card_filters_and_targets() {
    use serde_json::json;
    for status in [
        "blocked",
        "ongoing",
        "completed",
        "rejected",
        "cron",
        "paused",
        "notstarted",
        "future",
    ] {
        let t = stream_toast(
            "task.status",
            &json!({"from":"old","to":status,"workspaceId":"w","taskId":"t"}),
        )
        .unwrap();
        assert_eq!(t.path.as_deref(), Some("/workspaces/w/tasks/t"));
        assert_eq!(t.duration(), if status == "blocked" { 20000 } else { 6000 });
    }
    for payload in [json!({}), json!({"from":"a","to":"a"})] {
        assert!(stream_toast("task.status", &payload).is_none());
    }
    assert!(stream_toast("task.created", &json!({"createdBy":"user"})).is_none());
    assert_eq!(
        stream_toast("task.created", &json!({"createdBy":"agent"}))
            .unwrap()
            .kind,
        "created"
    );
    assert_eq!(
        stream_toast("task.created", &json!({"parentId":"p"}))
            .unwrap()
            .kind,
        "scheduled"
    );
    let reply = |meta| {
        stream_toast(
            "reply.received",
            &json!({"messages":[{"sender":"agent","metadata":meta}]}),
        )
    };
    for m in [
        json!({}),
        json!({"type":"permission_request","status":"allow"}),
        json!({"type":"permission_request","status":"deny"}),
    ] {
        assert!(reply(m).is_none());
    }
    assert_eq!(
        reply(json!({"type":"permission_request","tool_name":"Read"}))
            .unwrap()
            .message,
        "Permission required: Read"
    );
    assert_eq!(
        reply(json!({"type":"agent_notice","title":"Tip","description":" A\nB "}))
            .unwrap()
            .message,
        "Tip — A B"
    );
    assert_eq!(snippet(&"x".repeat(281)), format!("{}…", "x".repeat(279)));
    for status in ["failed", "exited"] {
        let session = |kind| {
            stream_toast(
                "session.updated",
                &json!({"kind":kind,"error":"Oops","status":status}),
            )
        };
        assert!(session("acp-login").is_none());
        assert!(session("agent").unwrap().path.is_none());
    }
}
#[gpui::test]
fn toast_bursts_expire_independently_and_reconnect_cancels(cx: &mut gpui::TestAppContext) {
    let app = cx.new(|_| Desktop::new("/".into(), true, false));
    app.update(cx, |t, cx| {
        t.presence("w".into(), Some(true), false, false, cx);
        t.presence("w".into(), Some(false), true, false, cx);
        assert!(t.disconnects.is_empty() && t.toasts.is_empty());
        for _ in 0..5 {
            t.add_toast(Toast::default(), cx);
        }
        t.presence("w".into(), Some(false), true, false, cx);
        assert_eq!(t.toasts.len(), 4);
        assert_eq!(t.toasts[0].0, 3);
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(4));
    cx.run_until_parked();
    app.update(cx, |t, _| assert_eq!(t.toasts.len(), 1));
}

#[gpui::test]
fn a_live_card_does_not_replace_a_save_error(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    let message = "Not saved: workspace unavailable";
    cx.update(|w, cx| {
        app.update(cx, |d, _| d.toast = Some(message.into()));
        w.draw(cx).clear(cx);
        let id = app.read(cx).plain_toast.unwrap();
        app.update(cx, |d, cx| {
            d.add_toast(
                stream_toast(
                    "task.status",
                    &serde_json::json!({
                        "from":"ongoing", "to":"completed", "taskId":"t1", "workspaceId":"w1"
                    }),
                )
                .unwrap(),
                cx,
            );
        });
        w.draw(cx).clear(cx);
        app.update(cx, |d, _| {
            assert_eq!(d.toast.as_deref(), Some(message));
            assert_eq!(d.toasts.len(), 2);
            let (key, error, _) = &d.toasts[0];
            assert_eq!(*key, id);
            assert_eq!(error.message, message);
            assert_eq!(error.duration(), 20_000);
            assert_eq!(d.toasts[1].1.kind, "status");
            d.remove_toast(d.toasts[1].0);
            assert_eq!(d.toast.as_deref(), Some(message));
            d.remove_toast(id);
            assert!(d.toast.is_none());
        });
        w.draw(cx).clear(cx);
        assert!(app.read(cx).toasts.is_empty());
    });
}

#[gpui::test]
fn wheel_over_shortcuts_scrolls_the_sheet(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    cx.simulate_resize(gpui::size(px(420.), px(530.)));
    cx.update(|w, cx| {
        app.update(cx, |d, _| d.popup = Some(Popup::Help));
        w.draw(cx).clear(cx);
    });
    cx.simulate_event(gpui::ScrollEvent {
        position: gpui::point(px(210.), px(280.)),
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-120.))),
        modifiers: Default::default(),
        touch_phase: gpui::TouchPhase::Moved,
        source: gpui::ScrollSource::Pointer,
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(app.read(cx).help_scroll.offset().y < px(0.));
    });
}

#[gpui::test]
fn maintenance_keeps_the_open_sheet_and_its_scroll_position(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    cx.simulate_resize(gpui::size(px(420.), px(530.)));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let focus = app.read(cx).focus.clone().unwrap();
        w.focus(&focus, cx);
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("shift-/");
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(app.read(cx).popup == Some(Popup::Help));
    });
    cx.simulate_keystrokes("end");
    let offset = cx.update(|w, cx| {
        let offset = app.read(cx).help_scroll.offset().y;
        assert!(offset < px(0.));
        app.update(cx, |d, _| d.maintenance = Some(Default::default()));
        w.draw(cx).clear(cx);
        offset
    });
    cx.simulate_keystrokes("home escape");
    cx.update(|w, cx| {
        assert!(app.read(cx).popup == Some(Popup::Help));
        assert_eq!(app.read(cx).help_scroll.offset().y, offset);
        app.update(cx, |d, _| d.maintenance = None);
        w.draw(cx).clear(cx);
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("home escape");
    cx.update(|_, cx| {
        assert!(app.read(cx).popup.is_none());
        assert_eq!(app.read(cx).help_scroll.offset().y, px(0.));
    });
}

type Shortcut = (&'static str, &'static str, &'static str);
const SEARCH_HINT: &str = "Then ↑ ↓ to move through the rows, Enter to open one, Esc to leave";
const SHORTCUTS: &[(&str, &[Shortcut])] = &[
    (
        "Anywhere",
        &[
            (
                shortcut_hint!("", "K", ""),
                "Find task by ID",
                "Titles from your recent tasks; a full ID reaches any task you own",
            ),
            (
                "N",
                "New task",
                "Opens the task form for the workspace you are in, or asks which",
            ),
            (
                "W",
                "Switch workspace",
                "Search your workspaces by name and jump to one",
            ),
            (
                "M",
                "Switch machine",
                "Search your machines by name and open one",
            ),
            ("P", "Open the Pano", "Your account's shared docs"),
            ("?", "Show keyboard shortcuts", ""),
        ],
    ),
    (
        "In a task",
        &[
            ("C", "Chat view", "The message thread"),
            (
                "T",
                "Trajectory view",
                "The agent's reasoning and tool calls",
            ),
        ],
    ),
    (
        "On Events, Hooks and Workflows",
        &[
            ("/", "Search", SEARCH_HINT),
            ("C", "New event, registration, workflow or trigger", ""),
        ],
    ),
];
const PROJECT_SHORTCUTS: &[(&str, &[Shortcut])] = &[
    (
        "On a team's Projects",
        &[("C", "New project", ""), ("/", "Search", SEARCH_HINT)],
    ),
    (
        "In a project's issues",
        &[("/", "Search issues", ""), ("C", "New issue", "")],
    ),
    (
        "On an issue",
        &[(
            "S",
            "Work on it in my workspace",
            "Starts a task on it in one of your workspaces",
        )],
    ),
];
fn shortcut_groups(
    projects: bool,
) -> impl Iterator<Item = &'static (&'static str, &'static [Shortcut])> {
    SHORTCUTS
        .iter()
        .chain(if projects { PROJECT_SHORTCUTS } else { &[] })
}
#[test]
fn shortcuts_follow_enabled_projects_and_keyboard() {
    let keys = |on| {
        shortcut_groups(on)
            .flat_map(|(_, items)| items.iter().map(|i| i.0))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        keys(false),
        [
            if cfg!(target_os = "macos") {
                "⌘K"
            } else {
                "Ctrl+K"
            },
            "N",
            "W",
            "M",
            "P",
            "?",
            "C",
            "T",
            "/",
            "C"
        ]
    );
    assert_eq!(&keys(true)[10..], ["C", "/", "/", "C", "S"]);
}
impl Desktop {
    fn shortcuts_help(
        &self,
        scope: &FocusHandle,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let ink = if self.dark { p.button } else { p.ink };
        let line = if self.dark { p.line } else { 0xf3f4f6 };
        let key_ink = if self.dark { 0xe4e4e7 } else { 0x364153 };
        let mut sheet = column()
            .id("shortcuts-sheet")
            .track_focus(scope)
            .role(Role::Dialog)
            .aria_label("Keyboard shortcuts")
            .flex_none()
            .rounded(px(4.))
            .overflow_hidden()
            .block_mouse_except_scroll()
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.stage))
            .shadow(theme::shadow_2xl())
            .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                t.popup = None;
                cx.notify()
            }))
            .child(
                row()
                    .px(px(20.))
                    .py(px(16.))
                    .border_b_1()
                    .border_color(rgb(line))
                    .justify_between()
                    .child(
                        ui::rows::tracked("KEYBOARD SHORTCUTS", 11., 1.1, ink, FontWeight::BLACK)
                            .h(px(16.)),
                    )
                    .child(
                        button("close-help", "Close", p, cx, |t, _, _| t.popup = None)
                            .debug_selector(|| "close-help".into())
                            .rounded(px(8.))
                            .m(px(-6.))
                            .p(px(6.))
                            .child(icon(
                                r#"<path stroke-width="2" d="M6 18L18 6M6 6l12 12"/>"#,
                                16.,
                                p.muted,
                            )),
                    ),
            );
        for &(title, items) in shortcut_groups(self.has_addon("projects")) {
            let mut section = column()
                .px(px(20.))
                .py(px(16.))
                .border_b_1()
                .border_color(rgb(line))
                .gap(px(10.))
                .child(
                    ui::rows::tracked(&title.to_uppercase(), 9., 0.9, p.muted, FontWeight::BLACK)
                        .h(px(14.))
                        .mb(px(2.)),
                );
            // Native text layout floors fractional line heights. Round the
            // label up when it shares a 36px row with a 16px hint.
            for &(combo, label, hint) in items {
                section = section.child(
                    row()
                        .items_start()
                        .gap(px(16.))
                        .child(
                            column()
                                .min_w_0()
                                .flex_1()
                                .whitespace_normal()
                                .child(
                                    text(label, 13., if hint.is_empty() { 19. } else { 20. }, ink)
                                        .font_weight(FontWeight::MEDIUM),
                                )
                                .when(!hint.is_empty(), |d| {
                                    d.child(text(hint, 11., 16.5, p.muted))
                                }),
                        )
                        .child(
                            row()
                                .flex_none()
                                .justify_center()
                                .min_w(px(22.))
                                .h(px(18.))
                                .px(px(6.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(rgb(if self.dark { p.rail } else { p.line }))
                                .child(text(combo, 10., 10., key_ink).font_family(ui::fonts::MONO)),
                        ),
                );
            }
            sheet = sheet.child(section);
        }
        sheet = sheet.child(
            text(
                "Single-key shortcuts pause while you are typing in a field.",
                11.,
                16.5,
                p.muted,
            )
            .whitespace_normal()
            .px(px(20.))
            .py(px(12.))
            .bg(rgba(if self.dark { 0x27272a4d } else { 0xf9fafb80 })),
        );
        column()
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x10182899))
            .child(
                column()
                    .id("help-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.help_scroll)
                    .items_center()
                    .px(px(16.))
                    .pt(w.viewport_size().height * 0.14)
                    .pb(px(16.))
                    .child(
                        div()
                            .w_full()
                            .max_w(px(448.))
                            .flex_none()
                            .child(ui::overlay::dialog(sheet)),
                    ),
            )
    }
}

#[derive(Default)]
pub(crate) struct Banners {
    grace: String,
    closed: String,
    pub(crate) pages: Vec<String>,
}
impl Banners {
    pub(crate) fn from_user(user: &client::routes::AuthenticatedUser) -> Self {
        let mut result = Self::default();
        if let Some(license) = user
            .additional
            .get("license")
            .filter(|v| v.is_object() && v["locked"] != true)
        {
            result.grace = license["message"].as_str().unwrap_or_default().into();
            if let Some(date) = license["locksAt"]
                .as_str()
                .and_then(|s| s.parse::<chrono::DateTime<chrono::Local>>().ok())
            {
                let locale = sys_locale::get_locale().unwrap_or_default();
                let fmt = if locale.starts_with("en-US") || locale.is_empty() {
                    "%-m/%-d/%Y"
                } else if locale.starts_with("ja") || locale.starts_with("zh") {
                    "%Y/%m/%d"
                } else {
                    "%d/%m/%Y"
                };
                result
                    .grace
                    .push_str(&format!(" The server locks on {}.", date.format(fmt)));
            }
        }
        if let Some(closed) = user.additional.get("closed") {
            result.closed = closed["message"].as_str().unwrap_or_default().into();
            result.pages = closed["pages"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p.as_str())
                .filter(|p| p.starts_with('/') && !p.starts_with("//"))
                .map(str::to_owned)
                .collect();
        }
        result
    }
    fn show_closed(&self, path: &str) -> bool {
        let path = path.split(['?', '#']).next().unwrap_or_default();
        !self.pages.is_empty()
            && !self.pages.iter().any(|page| {
                path == page || path.strip_prefix(page).is_some_and(|s| s.starts_with('/'))
            })
    }
}
impl Desktop {
    fn account_status(&self, closed: bool, p: Palette, cx: &Context<Self>) -> Stateful<Div> {
        let label = if closed {
            &self.banners.closed
        } else {
            &self.banners.grace
        };
        let ink = if self.dark { 0xfee685 } else { 0x973c00 };
        row()
            .id(if closed {
                "closed-account"
            } else {
                "license-grace"
            })
            .role(Role::Status)
            .aria_label(label.clone())
            .flex_wrap()
            .flex_none()
            .justify_center()
            .gap_x(px(12.))
            .gap_y(px(4.))
            .px(px(16.))
            .py(px(6.))
            .border_b_1()
            .border_color(if self.dark {
                rgba(0xfe9a004d)
            } else {
                rgba(0xfee685ff)
            })
            .bg(if self.dark {
                rgba(0xfe9a001a)
            } else {
                rgba(0xfffbebff)
            })
            .child(
                text(label.clone(), 12., 16., ink)
                    .whitespace_normal()
                    .max_w_full()
                    .when(!closed, |d| d.text_center()),
            )
            .when(closed, |d| {
                d.child(
                    button("continue-closed", "Continue", p, cx, |t, _, _| {
                        if let Some(page) = t.banners.pages.first() {
                            t.visit(page.clone());
                        }
                    })
                    .child(
                        text("Continue", 12., 16., ink)
                            .underline()
                            .font_weight(FontWeight::BOLD),
                    ),
                )
            })
    }
}
fn expected_end(raw: &str, clock24: bool, now: chrono::DateTime<chrono::Local>) -> Option<String> {
    let at = raw.parse::<chrono::DateTime<chrono::Local>>().ok()?;
    (at > now).then(|| {
        at.format(if clock24 {
            "%a, %b %-d, %H:%M"
        } else {
            "%a, %b %-d, %-I:%M %p"
        })
        .to_string()
    })
}
fn maintenance_page(
    notice: &client::routes::MaintenanceNotice,
    scope: &FocusHandle,
    p: Palette,
    cx: &Context<Desktop>,
) -> Stateful<Div> {
    let dark = p.stage == theme::DARK.stage;
    let ink = if dark { 0xd4d4d8 } else { 0x4a5565 };
    let title = "AgentRQ is in maintenance";
    let end = notice.ends_at.as_deref().and_then(|s| {
        expected_end(
            s,
            cx.try_global::<AccountClock>()
                .copied()
                .unwrap_or_else(|| AccountClock::new(""))
                .0,
            chrono::Local::now(),
        )
    });
    let reassurance =
        "Nothing is lost, and you stay signed in. This page goes on by itself once it is over.";
    let card = column()
        .id("maintenance-card")
        .role(Role::Alert)
        .aria_label(title)
        .flex_none()
        .my_auto()
        .w_full()
        .max_w(px(448.))
        .bg(rgb(p.stage))
        .border_1()
        .border_color(rgb(p.line))
        .rounded(px(12.))
        .shadow(theme::shadow_sm())
        .text_center()
        .p(px(32.))
        .whitespace_normal()
        .child(
            text(title, 18., 28., if dark { p.button } else { p.ink })
                .font_weight(FontWeight::BLACK),
        )
        .when_some(
            notice.message.clone().filter(|m| !m.is_empty()),
            |d, message| d.child(text(message, 14., 20., ink).mt(px(8.))),
        )
        .when_some(end, |d, end| {
            d.child(text(format!("Expected to end: {end}"), 14., 20., ink).mt(px(8.)))
        })
        .child(text(reassurance, 12., 16., p.quiet).mx(px(-5.)).mt(px(16.)));
    column()
        .absolute()
        .inset_0()
        .id("maintenance")
        .track_focus(scope)
        .occlude()
        .overflow_y_scroll()
        .p(px(16.))
        .bg(rgb(if dark { 0x09090b } else { 0xfafafa }))
        .items_center()
        .child(card)
}
#[test]
fn server_notices_respect_boundaries_and_deadlines() {
    let user=serde_json::from_value(serde_json::json!({"license":{"message":"Expiring.","locksAt":"2031-01-15T12:00:00Z"},"closed":{"pages":["/billing","/no-plan","//example.org"],"message":"Closed."}})).unwrap();
    let banners = Banners::from_user(&user);
    assert!(banners.grace.starts_with("Expiring. The server locks on "));
    assert_eq!(banners.pages.len(), 2);
    for path in ["/billing", "/billing/settings", "/no-plan?tab=1"] {
        assert!(!banners.show_closed(path));
    }
    assert!(banners.show_closed("/billing-other") && banners.show_closed("/settings"));
    let locked =
        serde_json::from_value(serde_json::json!({"license":{"locked":true,"message":"Expired"}}))
            .unwrap();
    assert!(Banners::from_user(&locked).grace.is_empty());
    let now = "2027-01-02T01:00:00Z".parse().unwrap();
    assert!(expected_end("unknown", true, now).is_none());
    assert!(expected_end("2027-01-02T01:00:00Z", true, now).is_none());
    assert_ne!(
        expected_end("2027-01-02T02:00:00Z", true, now),
        expected_end("2027-01-02T02:00:00Z", false, now)
    );
}
