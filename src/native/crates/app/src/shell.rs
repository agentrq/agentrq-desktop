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
use ui::popover::Opener;
use ui::scale::px;
use ui::{
    icons::{self, icon},
    theme::{self, Palette, Tone},
};

mod find;
mod frame;
mod merged;
mod popups;
pub(crate) mod receipt;
mod shortcuts;
mod toasts;
pub(crate) use toasts::stream_toast;
pub use toasts::view::DesktopWindow;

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
    /// How many messages it would delete, and whether a page without the app
    /// around it asks.
    Logout(usize, bool),
    Find,
    Workspaces,
    Machines,
    Filters,
    SessionActions(gpui::Point<gpui::Pixels>, bool),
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
enum FilePreview {
    Fetch {
        key: Key,
        file: Attachment,
        request: u64,
        error: Option<&'static str>,
    },
    Ready(crate::attachment::Document),
}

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
    reads: crate::navigation::Reads,
    page_generation: usize,
    board: Board,
    threads: HashMap<Key, Thread>,
    scrolls: HashMap<String, ScrollHandle>,
    lists: HashMap<String, gpui::ListState>,
    list_rows: HashMap<String, ListRows>,
    /// Fork and merge requests not yet answered, with the name to tell of.
    merge_batch: Option<workspace_menu::Batch>,
    workspace_writes: HashMap<u64, String>,
    sections: ui::virtual_list::Sections,
    dark: bool,
    theme_mode: preferences::ThemeMode,
    contrast: bool,
    text_scale: f32,
    zoom: system::Zoom,
    menu: bool,
    collapsed: bool,
    unfolded_at: Option<gpui::Point<gpui::Pixels>>,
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
    task_layout: Option<task_list::Layout>,
    toasts: Vec<(usize, Toast, Entity<toasts::view::Card>)>,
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
    pub(crate) crash_log: Option<std::path::PathBuf>,
    report: Option<report_issue::Report>,
    rename: Option<Entity<ui::editor::Editor>>,
    title_edit: Option<task_detail::TitleEdit>,
    title_unsaved: Option<(Key, String)>,
    moving: actions::Moving,
    agent_panel: Option<Entity<crate::agent_picker::Picker>>,
    agent_box: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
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
    find: Option<find::Find>,
    panel: bool,
    preview: Option<FilePreview>,
    connection: connection::Connection,
    work: work::Pages,
    profile: String,
    pending_file: Option<guest::Attachment>,
    attachment_route: String,
    panel_url: Option<String>,
    request: u64,
    guest: Option<Entity<guest::Panel>>,
}
#[derive(Default)]
struct ListRows {
    keys: Vec<String>,
}

// Compare borrowed IDs on scroll. Only materialize the scroll anchoring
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
            find: None,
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
            reads: Default::default(),
            page_generation: 0,
            board: if demo {
                Board::demo()
            } else {
                Board::default()
            },
            threads: HashMap::new(),
            scrolls: HashMap::new(),
            lists: HashMap::new(),
            list_rows: HashMap::new(),
            merge_batch: None,
            workspace_writes: HashMap::new(),
            sections: Default::default(),
            dark,
            theme_mode: Default::default(),
            contrast: false,
            text_scale: 1.,
            zoom: Default::default(),
            menu: false,
            collapsed: false,
            unfolded_at: None,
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
            task_layout: None,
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
            crash_log: None,
            report: None,
            rename: None,
            title_edit: None,
            title_unsaved: None,
            moving: Default::default(),
            agent_panel: None,
            agent_box: Default::default(),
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
            attachment_route: String::new(),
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
        open: bool,
        result: &client::api::Result<serde_json::Value>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.profile != profile || !self.connection.signed || (self.path == route && open) {
            return false;
        }
        self.toast = Some(match result {
            Err(error) => Self::save_failure(error, "The server refused the change."),
            Ok(data) => match receipt::refused(data) {
                Some(why) => why,
                None => receipt::unfinished(data).map_or("Saved.", |why| why).into(),
            },
        });
        if let Ok(data) = result {
            self.show_hook_address(data);
        }
        cx.notify();
        true
    }
    /// A hook's new address is in this one answer and nowhere else, and the
    /// old one no longer works: open the page that shows it.
    pub(crate) fn show_hook_address(&mut self, data: &serde_json::Value) -> bool {
        let (Some(id), Some(url)) = (data["id"].as_str(), data["urlWithToken"].as_str()) else {
            return false;
        };
        let toast = self.toast.take();
        self.visit(format!("/events/hooks/{id}"));
        self.new_hook_url = Some((id.to_owned(), url.to_owned()));
        self.toast = toast;
        true
    }
    /// Work in `account` from now on, and read everything again as it.
    pub(crate) fn switch_account(&mut self, account: String, cx: &mut Context<Self>) {
        boards::run(
            self.profile.clone(),
            cx,
            |api| async move {
                client::routes::post_auth_refresh_account(
                    &client::routes::PostAuthRefreshAccountBody {
                        account_id: Some(account),
                        ..Default::default()
                    },
                )
                .send(&api)
                .await
            },
            |t, result, _| match result {
                Ok(_) => t.reload_account(),
                Err(e) => {
                    t.toast = Some(format!(
                        "Could not change to the other organization: {}",
                        crate::screens::account::explain(e)
                    ))
                }
            },
        )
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
    fn close_menu(&mut self, _: &(), _: &mut Window, cx: &mut Context<Self>) {
        if self.popup == Some(Popup::Agent) {
            self.apply_pick(cx);
        }
        self.popup = None;
        cx.notify();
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
            .min_h(px(35.))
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
            "escape" => {
                if self.menu {
                    self.menu = false;
                } else if let Some((id, _, _)) = self.toasts.last() {
                    self.remove_toast(*id);
                } else if self.panel {
                    self.close_guest(cx);
                } else if let Some(focus) = &self.focus {
                    _w.focus(focus, cx);
                }
            }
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
                    self.machines=Some(Ok(serde_json::from_value(serde_json::json!([{"id":"m0","name":"Station","enabled":true,"online":true,"sessions":1}])).expect("valid demo machine")));
                } else {
                    self.dispatch(Command::Machines)
                }
            }
            "n" => {
                if let Some(id) = self
                    .path
                    .strip_prefix("/workspaces/")
                    .and_then(|rest| rest.split('/').next())
                    .filter(|id| self.board.space(id).is_some())
                {
                    self.visit(format!("/workspaces/{id}/tasks/new"));
                } else {
                    self.popup = Some(Popup::New);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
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
        // File previews belong to the page that opened them. A browsing
        // session, on the other hand, survives navigation.
        if self.attachment_route != self.path
            && (self.pending_file.is_some()
                || self.guest.as_ref().is_some_and(|g| g.read(cx).attachment()))
        {
            self.close_guest(cx);
        }
        if !self.panel || self.pending_file.is_some() {
            self.panel_url = None;
            if let Some(panel) = self.guest.take() {
                self.connection.drafts.browser_open(false);
                panel.update(cx, |panel, cx| panel.close(cx));
            }
        } else if let Some(panel) = &self.guest {
            panel.update(cx, |panel, cx| {
                panel.session_changed(Some(&self.profile), cx)
            });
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
                        self.panel_url.clone().unwrap_or_else(|| state.page.clone()),
                    )
                });
            let panel = cx.new(|cx| {
                guest::Panel::new(destination, root, self.profile.clone(), self.dark, w, cx)
            });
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
                    this.panel_url = None;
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
                } else if let Some(FilePreview::Ready(doc)) = &mut t.preview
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
                self.attachment_route.clone_from(&self.path);
                self.pending_file = Some(file);
                self.panel = true;
            }
            crate::attachment::Display::Native(doc) => {
                self.preview = Some(FilePreview::Ready(doc));
            }
        }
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
            LogOut => self.ask_logout(false),
            NewTask => self.popup = Some(Popup::New),
            ToggleSidePanel => self.panel = !self.panel,
            SwitchServer => {
                self.popup = Some(if self.titlebar.mac && self.connection.signed {
                    Popup::ProfileCard
                } else {
                    Popup::Profile
                })
            }
            Reload | ForceReload => {
                self.dismiss();
                self.page_generation += 1;
                self.pages.refresh();
                if self.connection.signed {
                    // Reconcile the loaded lists and explicitly read the current
                    // team even if its ID has not changed since navigation.
                    self.dispatch(Command::ReloadWorkspaces);
                    if !self.connection.team_id.is_empty() {
                        self.dispatch(Command::Team(self.connection.team_id.clone()));
                    }
                }
                // Reopen the current task and workspace without visiting a new
                // history entry or replacing the profile and its drafts.
                self.route_changed();
            }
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
pub(crate) mod tests;

use ui::overlay::Toast;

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
