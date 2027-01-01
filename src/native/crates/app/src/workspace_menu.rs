// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Actions are bound to the workspace that opened the menu, even when the
//! row's ordinary link points at a task or at another workspace.
use super::*;
#[path = "workspace_menu/batch.rs"]
mod batch;
pub(super) use batch::Batch;
use client::{
    api::{Api, Error, Result},
    routes as r,
};
use gpui::{MouseButton, MouseDownEvent, Pixels, Point};
use ui::editor::{Editor, EditorEvent, Mode};

pub(super) fn context_position(
    anchor: Point<Pixels>,
    viewport: gpui::Size<Pixels>,
    width: Pixels,
    height: Pixels,
) -> (Pixels, Pixels) {
    let left = anchor.x.min(viewport.width - width - px(8.)).max(px(8.));
    let top = if anchor.y + height > viewport.height - px(8.) {
        (anchor.y - height).max(px(8.))
    } else {
        anchor.y
    };
    (left, top)
}

#[test]
fn context_menu_fits_the_window() {
    let place = |x, y| {
        context_position(
            gpui::point(px(x), px(y)),
            gpui::size(px(470.), px(860.)),
            px(160.),
            px(42.5),
        )
    };
    assert_eq!(place(510., 850.), (px(302.), px(807.5)));
    assert_eq!(place(1., 33.), (px(8.), px(33.)));
    assert_eq!(place(90., 140.), (px(90.), px(140.)));
}

impl Desktop {
    // Pointer menus follow the list and board. Shift+F10 still offers the
    // complete keyboard action list, including actions normally behind hover.
    pub(super) fn task_context(
        &self,
        at: Point<Pixels>,
        scope: &FocusHandle,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let viewport = w.viewport_size();
        let width = px(160.).min(viewport.width - px(16.));
        let (left, top) = context_position(at, viewport, width, px(42.5));
        let menu = column()
            .id("task-context")
            .role(Role::Menu)
            .aria_label("Task actions")
            .track_focus(scope)
            .occlude()
            .w(width)
            .py(px(4.))
            .rounded(px(8.))
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
            .shadow(theme::shadow_2xl())
            .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                t.popup = None;
                cx.notify()
            }))
            .child(
                button("context-move", "Move Task", p, cx, move |t, w, cx| {
                    cx.stop_propagation();
                    t.move_dialog(false, p, w, cx);
                })
                .role(Role::MenuItem)
                .w_full()
                .px(px(12.))
                .h(px(32.5))
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if self.dark { 0xd4d4d8 } else { 0x364153 }))
                .group("context-action")
                .child(
                    div()
                        .group_hover("context-action", move |d| d.text_color(rgb(p.accent)))
                        .child("Move Task"),
                ),
            );
        div()
            .absolute()
            .left(left)
            .top(top)
            .child(ui::overlay::menu(menu, width))
    }
}

pub(crate) enum Request {
    Archived,
    Restore,
    Open(bool),
    Count,
    Fork(String),
    Merge(bool),
}
pub(crate) enum Reply {
    Archived(Vec<(String, String)>),
    Restored,
    Session(Option<String>),
    Count(Option<i64>),
    Forked(Option<String>),
    Merged(Option<String>, i64),
}

fn total(c: r::GetWorkspacesIdTasksCountsReply) -> i64 {
    [c.ongoing, c.notstarted, c.scheduled, c.completed]
        .into_iter()
        .flatten()
        .sum()
}

impl Request {
    pub(crate) async fn send(self, api: &Api, id: &str) -> Result<Reply> {
        Ok(match self {
            Self::Archived => {
                let rows = r::get_workspaces()
                    .query("archived", true)
                    .send(api)
                    .await?
                    .workspaces
                    .unwrap_or_default();
                Reply::Archived(
                    rows.into_iter()
                        .filter_map(|w| {
                            w.archived_at.filter(|v| !v.is_empty())?;
                            Some((w.id?, w.name?))
                        })
                        .collect(),
                )
            }
            Self::Restore => {
                r::post_workspaces_id_unarchive(id).send(api).await?;
                Reply::Restored
            }
            Self::Open(false) => Reply::Session(None),
            Self::Open(true) => {
                let session = r::get_workspaces_id_session(id)
                    .send(api)
                    .await
                    .ok()
                    .and_then(|r| r.session?.id)
                    .filter(|id| !id.is_empty());
                Reply::Session(session)
            }
            Self::Count => Reply::Count(
                r::get_workspaces_id_tasks_counts(id)
                    .send(api)
                    .await
                    .ok()
                    .map(total),
            ),
            Self::Fork(name) => {
                let body = r::PostWorkspacesIdForksBody {
                    name: Some(name),
                    ..Default::default()
                };
                Reply::Forked(
                    r::post_workspaces_id_forks(id, &body)
                        .send(api)
                        .await?
                        .workspace
                        .and_then(|s| s.id),
                )
            }
            Self::Merge(delete) => {
                let body = r::PostWorkspacesIdMergeBody {
                    delete_folder: Some(delete),
                    ..Default::default()
                };
                let reply = r::post_workspaces_id_merge(id, &body).send(api).await?;
                Reply::Merged(reply.parent_id, reply.moved_tasks.unwrap_or_default())
            }
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Fork,
    NewTask,
    Terminal,
    Start,
    Merge,
    MergeForks,
}

struct Item {
    action: Action,
    label: String,
    disabled: bool,
    detail: String,
}

impl Item {
    fn new(action: Action, label: impl Into<String>) -> Self {
        Self {
            action,
            label: label.into(),
            disabled: false,
            detail: String::new(),
        }
    }
}

#[derive(Default)]
pub(super) struct State {
    pub(super) id: String,
    /// The last request this menu made.
    serial: u64,
    name: String,
    parent: String,
    parent_name: String,
    directory: String,
    anchor: Point<Pixels>,
    keyboard: bool,
    session: Option<String>,
    loading: bool,
    count: Option<i64>,
    delete: bool,
    busy: bool,
    forks: Vec<batch::Fork>,
    field: Option<Entity<Editor>>,
}

fn parent_name(space: &Space, board: &Board) -> String {
    if !space.parent_name.is_empty() {
        return space.parent_name.clone();
    }
    board
        .space(&space.parent)
        .map_or_else(|| "its parent".into(), |s| s.name.clone())
}

impl State {
    fn items(&self, board: &Board) -> Vec<Item> {
        use Action::*;
        let Some(space) = board.space(&self.id) else {
            return vec![];
        };
        if space.parent.is_empty() {
            let mut items = vec![Item::new(Fork, "Fork workspace")];
            if board.spaces.iter().any(|s| s.parent == space.id) {
                let mut merge = Item::new(MergeForks, "Merge forks");
                if !board.spaces.iter().any(|s| batch::inactive(s, &space.id)) {
                    merge.disabled = true;
                    merge.detail = "Every fork is online or has unfinished tasks".into();
                }
                items.push(merge);
            }
            return items;
        }
        let agent = if self.session.is_some() || space.connected {
            let mut item = Item::new(Terminal, "Open terminal");
            item.disabled = self.session.is_none();
            if item.disabled && !self.loading {
                item.detail = "No agent terminal is running".into()
            }
            item
        } else {
            let mut item = Item::new(Start, "Start agent");
            item.disabled = self.loading;
            item
        };
        let mut merge = Item::new(Merge, format!("Merge into {}", parent_name(space, board)));
        let n = space.unfinished;
        if n > 0 {
            merge.disabled = true;
            merge.detail = if n == 1 {
                "1 task is not finished".into()
            } else {
                format!("{n} tasks are not finished")
            };
        }
        vec![Item::new(NewTask, "New task"), agent, merge]
    }

    fn message(&self) -> String {
        let tasks = match self.count {
            None => "its tasks move".into(),
            Some(1) => "1 task moves".into(),
            Some(n) => format!("{n} tasks move"),
        };
        let folder = if self.directory.is_empty() {
            "It has no folder on a machine yet.".to_owned()
        } else if self.delete {
            format!(
                "Its folder on the machine is deleted, and its git branch is kept: {}",
                self.directory
            )
        } else {
            format!(
                "Its folder on the machine is left as it is: {}",
                self.directory
            )
        };
        format!(
            "The fork's agent is stopped, {tasks} back to {}, and the fork is removed. {folder}",
            self.parent_name
        )
    }
}

fn live_name(raw: &str) -> String {
    let mut gap = false;
    raw.chars()
        .take(128)
        .filter_map(|c| {
            let space = c.is_whitespace() || c == '_';
            let was = std::mem::replace(&mut gap, space);
            if space {
                (!was).then_some('-')
            } else {
                (c.is_ascii_alphanumeric() || c == '-').then(|| c.to_ascii_lowercase())
            }
        })
        .collect()
}

fn reason(error: Error) -> String {
    if let Error::Http(_, body) = &error
        && let Some(s) = body["error"]["message"]
            .as_str()
            .or_else(|| body["error"].as_str())
            .or_else(|| body["message"].as_str())
    {
        return s.to_owned();
    }
    error.to_string()
}

impl Desktop {
    fn request_workspace(&mut self, request: Request) {
        // Not the page's `request`, which every route change moves on.
        self.request += 1;
        self.workspace_menu.serial = self.request;
        // A write's result is told wherever the person has gone since.
        let subject = match request {
            Request::Fork(_) => Some(&self.workspace_menu.name),
            Request::Merge(_) => Some(&self.workspace_menu.parent_name),
            _ => None,
        };
        if let Some(subject) = subject {
            self.workspace_writes.insert(self.request, subject.clone());
        }
        self.dispatch(Command::Workspace(
            self.request,
            self.workspace_menu.id.clone(),
            request,
        ));
    }

    fn open_workspace_menu(&mut self, id: &str, anchor: Point<Pixels>, keyboard: bool) {
        let Some(space) = self.board.space(id) else {
            return;
        };
        let fork = !space.parent.is_empty();
        self.workspace_menu = State {
            id: id.to_owned(),
            name: space.name.clone(),
            parent: space.parent.clone(),
            parent_name: parent_name(space, &self.board),
            directory: space.directory.clone(),
            anchor,
            keyboard,
            loading: fork && !self.demo,
            ..Default::default()
        };
        self.popup = Some(Popup::Workspace);
        self.request_workspace(Request::Open(fork));
    }

    pub(super) fn fork_from_tab(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.team().is_empty() && self.board.space(id).is_some_and(|s| s.parent.is_empty()) {
            self.open_workspace_menu(id, Point::default(), false);
            self.choose_workspace(Action::Fork, cx);
        }
    }

    pub(super) fn merge_from_settings(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(space) = self.board.space(id) else {
            return;
        };
        if space.parent.is_empty() || space.unfinished > 0 {
            return;
        }
        self.workspace_menu = State {
            id: id.to_owned(),
            name: space.name.clone(),
            parent: space.parent.clone(),
            ..Default::default()
        };
        self.popup = Some(Popup::Workspace);
        self.choose_workspace(Action::Merge, cx);
    }

    fn choose_workspace(&mut self, action: Action, cx: &mut Context<Self>) {
        if self.popup != Some(Popup::Workspace)
            || !self
                .workspace_menu
                .items(&self.board)
                .iter()
                .any(|i| i.action == action && !i.disabled)
        {
            return;
        }
        let menu = &mut self.workspace_menu;
        let Some(space) = self.board.space(&menu.id) else {
            return;
        };
        match action {
            Action::NewTask => self.visit(work::new_task(&space.id, &space.parent)),
            Action::Start => self.visit(format!("/workspaces/{}", space.id)),
            Action::Terminal => {
                if let Some(id) = &menu.session {
                    let path = format!("/sessions/{id}");
                    self.visit(path);
                }
            }
            Action::Fork => {
                let name = work::fork_name(&space.name, &self.board);
                let field = cx.new(|cx| {
                    let mut field = Editor::new(Mode::Field, "Name", theme::palette(self.dark), cx);
                    field.set_value(&name, cx);
                    field.select_all(cx);
                    field
                });
                cx.subscribe(&field, |this, field, event, cx| {
                    match event {
                        EditorEvent::Changed => {
                            let value = live_name(field.read(cx).value());
                            if value != field.read(cx).value() {
                                field.update(cx, |e, cx| e.set_value(&value, cx));
                            }
                        }
                        EditorEvent::Submit(_) => this.confirm_workspace(cx),
                        _ => return,
                    }
                    cx.notify()
                })
                .detach();
                menu.field = Some(field);
                self.popup = Some(Popup::Fork);
            }
            Action::MergeForks => {
                menu.forks = batch::candidates(&self.board, space);
                menu.name = space.name.clone();
                self.popup = Some(Popup::Merge);
            }
            Action::Merge => {
                menu.parent_name = parent_name(space, &self.board);
                menu.directory = space.directory.clone();
                menu.loading = !self.demo;
                self.popup = Some(Popup::Merge);
                self.request_workspace(Request::Count);
            }
        }
    }

    fn confirm_workspace(&mut self, cx: &mut Context<Self>) {
        let m = &mut self.workspace_menu;
        if m.busy || m.loading || self.merge_batch.is_some() {
            return;
        }
        if self.demo && matches!(self.popup, Some(Popup::Fork | Popup::Merge)) {
            self.popup = None;
            self.toast = Some("Sign in to change workspaces.".into());
            return;
        }
        let request = match self.popup {
            Some(Popup::Fork) => {
                let Some(field) = &m.field else { return };
                let name = sidebar::sidebar_name(field.read(cx).value());
                if name.is_empty() {
                    return;
                }
                Request::Fork(name)
            }
            Some(Popup::Merge) if !m.forks.is_empty() => return self.start_batch(cx),
            Some(Popup::Merge) => Request::Merge(m.delete && !m.directory.is_empty()),
            _ => return,
        };
        m.busy = true;
        self.request_workspace(request)
    }

    pub(super) fn workspace_reply(&mut self, serial: u64, reply: Result<Reply>) {
        if self.archive.read == Some(serial) {
            self.archive.read = None;
            self.archive.rows = Some(match reply {
                Ok(Reply::Archived(rows)) => Ok(rows),
                _ => Err(()),
            });
            return;
        }
        if self
            .archive
            .restoring
            .as_ref()
            .is_some_and(|(n, _)| *n == serial)
        {
            let (_, id) = self.archive.restoring.take().unwrap();
            match reply {
                Ok(Reply::Restored) => {
                    if let Some(Ok(rows)) = &mut self.archive.rows
                        && let Some(i) = rows.iter().position(|(k, _)| k == &id)
                    {
                        let (_, name) = rows.remove(i);
                        self.toast = Some(format!("Restored {name}"));
                    }
                    if self.archive.open {
                        self.load_archive();
                    }
                }
                Err(e) => self.toast = Some(reason(e)),
                _ => {}
            }
            return;
        }
        let write = self.workspace_writes.remove(&serial);
        // Whether the menu that asked is still the one open.
        let shown = serial == self.workspace_menu.serial;
        if !shown && write.is_none() {
            return;
        }
        let m = &mut self.workspace_menu;
        if shown {
            m.busy = false;
            m.loading = false;
        }
        let subject = write.unwrap_or_default();
        match reply {
            Ok(Reply::Archived(_) | Reply::Restored) => return,
            Ok(Reply::Session(id)) => m.session = id,
            Ok(Reply::Count(n)) => m.count = n,
            Ok(Reply::Forked(id)) => {
                if shown && self.popup == Some(Popup::Fork) {
                    self.popup = None;
                    if let Some(id) = id {
                        self.visit(format!("/workspaces/{id}"))
                    }
                }
                self.toast = Some(format!("Forked {subject}"));
            }
            Ok(Reply::Merged(id, n)) => {
                let msg = format!(
                    "Merged into {subject}: {n} {} moved back",
                    if n == 1 { "task" } else { "tasks" }
                );
                if shown && self.popup == Some(Popup::Merge) {
                    let id = id.unwrap_or_else(|| m.parent.clone());
                    self.visit(format!("/workspaces/{id}"));
                }
                self.toast = Some(msg);
            }
            Err(e) => {
                if shown && self.popup == Some(Popup::Merge) {
                    self.popup = None;
                }
                self.toast = Some(reason(e));
            }
        }
    }
}

fn context_key(k: &gpui::Keystroke) -> bool {
    matches!(k.key.as_str(), "menu" | "contextmenu" | "context-menu")
        || k.key == "f10" && k.modifiers.shift
}

impl Desktop {
    pub(super) fn workspace_row(
        active_menu: Option<&str>,
        content: impl IntoElement,
        space: &Space,
        right: Option<f32>,
        phone: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        use std::{cell::Cell, rc::Rc};
        let bounds = Rc::new(Cell::new((Point::default(), Point::default())));
        let measure = bounds.clone();
        let key_bounds = bounds.clone();
        let id = space.id.clone();
        let key_id = id.clone();
        let click_id = id.clone();
        let label = format!("{} actions", space.name);
        let dark = p.stage == theme::DARK.stage;
        const DOTS: &str = r#"<g fill="black" stroke="none"><circle cx="5" cy="12" r="1.75"/><circle cx="12" cy="12" r="1.75"/><circle cx="19" cy="12" r="1.75"/></g>"#;
        div()
            .relative()
            .group("workspace-row")
            .flex_none()
            .on_children_prepainted(move |children, _, _| {
                if let Some(first) = children.first() {
                    measure.set((first.bottom_left(), children.last().unwrap().bottom_left()));
                }
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    this.open_workspace_menu(&id, e.position, false);
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(move |this, e: &KeyDownEvent, w, cx| {
                if context_key(&e.keystroke) {
                    this.open_workspace_menu(&key_id, key_bounds.get().0, true);
                    w.prevent_default();
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(content)
            .when_some(right, |d, right| {
                let color = if dark { 0x71717b } else { 0x99a1af };
                d.child(
                    button(
                        format!("workspace-actions-{}", space.id),
                        label,
                        p,
                        cx,
                        move |t, _, cx| {
                            t.open_workspace_menu(&click_id, bounds.get().1, true);
                            cx.stop_propagation();
                        },
                    )
                    .opener(
                        active_menu == Some(space.id.as_str()),
                        cx.listener(Desktop::close_menu),
                    )
                    .tooltip(ui::tooltip::title("Actions"))
                    .absolute()
                    .right(px(right))
                    .top(gpui::relative(0.5))
                    .mt(px(-9.))
                    .size(px(18.))
                    .justify_center()
                    .rounded(px(4.))
                    .when(!phone, |d| {
                        d.opacity(0.)
                            .group_hover("workspace-row", |s| s.opacity(1.))
                            .focus(|s| s.opacity(1.))
                            .bg(rgb(p.line))
                    })
                    .child(icon(DOTS, 14., color)),
                )
            })
    }

    pub(super) fn workspace_context(
        &self,
        scope: &FocusHandle,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let state = &self.workspace_menu;
        let items = state.items(&self.board);
        let viewport = w.viewport_size();
        let width = px(if items.len() > 2 {
            280.
        } else if items.iter().any(|i| !i.detail.is_empty()) {
            244.
        } else {
            160.
        })
        .min(viewport.width - px(16.));
        let height = px(10.
            + items
                .iter()
                .map(|item| if item.detail.is_empty() { 32.5 } else { 49.5 })
                .sum::<f32>());
        let (left, top) = context_position(state.anchor, viewport, width, height);
        let color = if self.dark { 0xd4d4d8 } else { 0x364153 };
        let line = if self.dark { p.line } else { 0xf3f4f6 };
        let mut menu = column()
            .id("workspace-menu")
            .role(Role::Menu)
            .aria_label("Workspace actions")
            .track_focus(scope)
            .occlude()
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(line))
            .rounded(px(8.))
            .pt(px(4.))
            .pb(px(4.))
            .w(width)
            .max_h(viewport.height - px(16.))
            .overflow_y_scroll()
            .shadow(theme::shadow_2xl())
            .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                t.popup = None;
                cx.notify()
            }));
        for item in items {
            let action = item.action;
            let label = item.label;
            let detail = item.detail.clone();
            let entry = column()
                .id(format!("workspace-{action:?}"))
                .role(Role::MenuItem)
                .aria_label(label.clone())
                .flex_none()
                .px(px(12.))
                .py(px(8.))
                .text_color(rgb(color))
                .text_size(px(11.))
                .line_height(px(16.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(label.clone());
            #[cfg(test)]
            let entry = ui::rows::watch_target(entry, label);
            let mut entry = entry;
            if !detail.is_empty() {
                entry = entry.aria_description(detail.clone()).child(
                    text(detail, 10., 15., p.quiet)
                        .font_weight(FontWeight::MEDIUM)
                        .mt(px(2.)),
                );
            }
            menu = menu.child(if item.disabled {
                entry
                    .when(!item.detail.is_empty(), |d| {
                        d.tooltip(ui::tooltip::title(item.detail))
                    })
                    .a11y_synthetic_children(ui::rows::disabled)
                    .opacity(0.5)
            } else {
                entry
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .hover(move |s| s.text_color(rgb(p.accent)))
                    .child(ui::motion::control(p.on(theme::Interaction::Row), 0.))
                    .when(state.keyboard, |d| d.focus(move |s| s.bg(rgb(p.hover))))
                    .focus_visible(move |s| s.bg(rgb(p.hover)))
                    .on_key_down(cx.listener(move |this, e: &KeyDownEvent, w, cx| {
                        if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                            w.prevent_default();
                            cx.stop_propagation();
                            this.choose_workspace(action, cx);
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choose_workspace(action, cx);
                        cx.stop_propagation();
                        cx.notify()
                    }))
            });
        }
        div()
            .absolute()
            .left(left)
            .top(top)
            .child(ui::overlay::menu(menu, width))
    }
}

impl Desktop {
    pub(super) fn workspace_dialog(
        &self,
        scope: &FocusHandle,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        use ui::forms::Action as Button;
        let m = &self.workspace_menu;
        let narrow = w.viewport_size().width < px(640.);
        let fork = self.popup == Some(Popup::Fork);
        let batch = !m.forks.is_empty();
        let title = if batch {
            format!("Merge forks into {}", m.name)
        } else if fork {
            "Fork workspace".to_owned()
        } else {
            format!("Merge into {}", m.parent_name)
        };
        let color = if self.dark { 0xd4d4d8 } else { 0x364153 };
        let mark = if fork {
            icons::FORK.to_owned()
        } else {
            format!(r#"<g transform="rotate(180 12 12)">{}</g>"#, icons::FORK)
        };
        let mut prompt = ui::confirmation::Confirmation::new(
            ui::confirmation::Variant::Neutral,
            title.clone(),
            p,
            narrow,
        )
        .icon(icon(&mark, 20., color));
        if batch {
            // The tracked heading draws a single line. Let longer names wrap
            // normally instead of clipping them at the close button.
            let width = (w.viewport_size().width - px(32.)).min(px(448.));
            let available = width - px(2. + 24. + if narrow { 48. } else { 64. + 56. });
            let mut run = w.text_style().to_run(title.len());
            run.font.family = ui::fonts::SANS.into();
            run.font.weight = FontWeight::BOLD;
            let line = w
                .text_system()
                .shape_line(title.clone().into(), px(20.), &[run], None);
            if line.width <= available {
                prompt = prompt.heading(ui::typography::Style::Dialog.text(title.clone(), p));
            }
        }
        let mut body = column().min_w_0();
        let busy = m.busy || self.merge_batch.is_some();
        let mut disabled = busy || m.loading;
        if let Some(field) = &m.field {
            disabled |= sidebar::sidebar_name(field.read(cx).value()).is_empty();
            let intro = "A workspace of its own, with its own queue and agent. Settings, memory and skills stay ";
            let message = format!(
                "{intro}{}'s, and it is merged back when its tasks are done.",
                m.name
            );
            body = body
                .child(
                    div().child(gpui::StyledText::new(message).with_highlights([(
                        intro.len()..intro.len() + m.name.len(),
                        gpui::HighlightStyle {
                            font_weight: Some(FontWeight::SEMIBOLD),
                            color: Some(rgb(p.accent).into()),
                            ..Default::default()
                        },
                    )])),
                )
                .child(
                    text("Name", 12., 16., p.button)
                        .mt(px(16.))
                        .mb(px(6.))
                        .font_weight(FontWeight::BOLD),
                )
                .child(field.clone());
        } else {
            let folder = if batch {
                let mut list = column()
                    .id("merge-forks-list")
                    .max_h(px(160.))
                    .overflow_y_scroll()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(if self.dark { 0x3f3f46 } else { 0xe5e7eb }))
                    .mt(px(16.));
                for (i, fork) in m.forks.iter().enumerate() {
                    list = list.child(
                        text(fork.label.clone(), 13., 21.125, color)
                            .id(("merge-fork", i))
                            .flex_none()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .px(px(12.))
                            .py(px(6.))
                            .when(i > 0, |d| {
                                d.border_t_1().border_color(rgb(if self.dark {
                                    0x27272a
                                } else {
                                    0xf3f4f6
                                }))
                            })
                            .tooltip(ui::tooltip::title(fork.name.clone())),
                    );
                }
                body = body.child(div().child(m.batch_message())).child(list);
                m.forks.iter().any(|f| f.folder)
            } else {
                body = body.child(m.message());
                !m.directory.is_empty()
            };
            if folder {
                let label = if batch {
                    "Delete the forks' folders on the machine"
                } else {
                    "Delete the fork's folder on the machine"
                };
                body = body.child(
                    button("delete-folder", label, p, cx, |this, _, _| {
                        let m = &mut this.workspace_menu;
                        if !m.busy && this.merge_batch.is_none() {
                            m.delete = !m.delete
                        }
                    })
                    .role(Role::CheckBox)
                    .when(busy, |d| {
                        d.tab_stop(false)
                            .a11y_synthetic_children(ui::rows::disabled)
                            .cursor_default()
                    })
                    .aria_toggled(if m.delete {
                        gpui::Toggled::True
                    } else {
                        gpui::Toggled::False
                    })
                    .mt(px(16.))
                    .items_start()
                    .gap(px(10.))
                    .child(
                        div()
                            .size(px(13.))
                            .flex_none()
                            .mt(px(2.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rgb(p.rail))
                            .when(m.delete, |d| {
                                d.bg(rgb(p.accent)).child(icon(
                                    r#"<path stroke-width="3" d="M5 13l4 4L19 7"/>"#,
                                    11.,
                                    p.stage,
                                ))
                            }),
                    )
                    .child(
                        text(label, 13., 17.875, color)
                            .min_w_0()
                            .whitespace_normal()
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
                );
            }
        }
        let confirm = match (fork, busy) {
            (true, false) => "Fork",
            (true, true) => "Forking…",
            (false, false) => "Merge",
            (false, true) => "Merging…",
        };
        let footer = prompt
            .footer()
            .child(Button::Cancel.render(
                "cancel-workspace",
                "Cancel",
                p,
                false,
                cx.listener(|t, _, _, cx| {
                    t.popup = None;
                    cx.notify()
                }),
            ))
            .child(Button::Primary.render(
                "confirm-workspace",
                confirm,
                p,
                disabled,
                cx.listener(|t, _, _, cx| {
                    t.confirm_workspace(cx);
                    cx.notify()
                }),
            ));
        let card = column()
            .id("workspace-dialog")
            .track_focus(scope)
            .role(Role::Dialog)
            .aria_label(title)
            .occlude()
            .w_full()
            .max_w(px(448.))
            .max_h_full()
            .overflow_y_scroll()
            .bg(rgb(p.stage))
            .rounded(px(4.))
            .shadow(theme::shadow_2xl())
            .border_1()
            .border_color(rgb(p.line))
            .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                t.popup = None;
                cx.notify()
            }))
            .child(prompt.render(
                body,
                footer,
                cx.listener(|t, _, _, cx| {
                    t.popup = None;
                    cx.notify()
                }),
            ));
        column()
            .absolute()
            .inset_0()
            .occlude()
            .p(px(16.))
            .when(batch, |d| d.pt(px(16.) + self.content_top(w, cx)))
            .bg(rgba(0x10182899))
            .items_center()
            .justify_center()
            .child(ui::overlay::dialog(card))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn menu_follows_connection_session_and_live_counts() {
        let mut board = Board::demo();
        let mut m = State::default();
        assert!(m.items(&board).is_empty());
        m.id = "w0".into();
        assert_eq!(m.items(&board).len(), 2);
        assert_eq!(m.items(&board)[0].label, "Fork workspace");
        m.id = "w2".into();
        m.loading = true;
        let list = m.items(&board);
        assert_eq!(
            list.iter().map(|i| i.action).collect::<Vec<_>>(),
            [Action::NewTask, Action::Start, Action::Merge]
        );
        assert!(list[1].disabled);
        assert_eq!(list[2].label, "Merge into Observatory");
        m.loading = false;
        assert!(!m.items(&board)[1].disabled);
        m.session = Some("starting".into());
        assert_eq!(m.items(&board)[1].action, Action::Terminal);
        assert!(!m.items(&board)[1].disabled);
        m.session = None;
        board.spaces[2].connected = true;
        m.loading = true;
        assert!(m.items(&board)[1].detail.is_empty());
        m.loading = false;
        assert_eq!(m.items(&board)[1].detail, "No agent terminal is running");
        for (n, msg) in [
            (2, "2 tasks are not finished"),
            (1, "1 task is not finished"),
            (0, ""),
        ] {
            board.spaces[2].unfinished = n;
            assert_eq!(m.items(&board)[2].disabled, n > 0);
            assert_eq!(m.items(&board)[2].detail, msg);
        }
        board.spaces[2].parent = "missing".into();
        assert_eq!(m.items(&board)[2].label, "Merge into its parent");
        board.spaces[2].parent_name = "Archived parent".into();
        assert_eq!(m.items(&board)[2].label, "Merge into Archived parent");
        assert!(
            crate::records::workspace(
                serde_json::from_value(json!({"id":"old","name":"Old","archivedAt":"yesterday"}))
                    .unwrap()
            )
            .is_none()
        );
    }

    #[test]
    fn prompt_text_and_folder_choice() {
        let mut m = State {
            parent_name: "Observatory".into(),
            ..Default::default()
        };
        assert_eq!(
            m.message(),
            "The fork's agent is stopped, its tasks move back to Observatory, and the fork is removed. It has no folder on a machine yet."
        );
        m.count = Some(1);
        m.directory = "/work".into();
        assert!(m.message().contains("1 task moves back"));
        assert!(m.message().ends_with("left as it is: /work"));
        m.count = Some(2);
        m.delete = true;
        assert!(m.message().contains("2 tasks move back"));
        assert!(
            m.message()
                .ends_with("is deleted, and its git branch is kept: /work")
        );
        assert_eq!(live_name("A __ B#Z--"), "a-bz--");
        assert_eq!(live_name(&"A".repeat(140)).len(), 128);
        let mut b = Board::demo();
        b.spaces[1].name = "a-b-fork999".into();
        assert_eq!(work::fork_name("A / B", &b), "a-b-fork1000");
        assert_eq!(work::fork_name("..", &b), "fork001");
    }

    #[gpui::test]
    fn late_session_and_disabled_items_cannot_navigate(cx: &mut gpui::TestAppContext) {
        let app = cx.new(|_| Desktop::new("/".into(), true, false));
        app.update(cx, |d, cx| {
            d.open_workspace_menu("w1", Point::default(), false);
            let serial = d.workspace_menu.serial;
            d.open_workspace_menu("w2", Point::default(), true);
            d.workspace_reply(serial, Ok(Reply::Session(Some("wrong".into()))));
            assert!(d.workspace_menu.session.is_none());
            d.choose_workspace(Action::Terminal, cx);
            assert_eq!(d.path, "/");
            d.choose_workspace(Action::Start, cx);
            assert_eq!(d.path, "/workspaces/w2");
            d.open_workspace_menu("w1", Point::default(), true);
            d.workspace_reply(
                d.workspace_menu.serial,
                Ok(Reply::Session(Some("right".into()))),
            );
            d.choose_workspace(Action::Terminal, cx);
            assert_eq!(d.path, "/sessions/right");
            d.open_workspace_menu("w2", Point::default(), true);
            d.choose_workspace(Action::NewTask, cx);
            assert_eq!(d.path, "/workspaces/w0/tasks/new?fork=w2");
        });
    }

    #[gpui::test]
    fn confirmation_resets_delete_and_refusal_is_shown(cx: &mut gpui::TestAppContext) {
        let app = cx.new(|_| Desktop::new("/".into(), true, false));
        app.update(cx, |d, cx| {
            d.demo = false;
            d.open_workspace_menu("w0", Point::default(), true);
            d.choose_workspace(Action::Fork, cx);
            let field = d.workspace_menu.field.clone().unwrap();
            assert_eq!(field.read(cx).value(), "observatory-fork001");
            d.confirm_workspace(cx);
            let serial = d.workspace_menu.serial;
            d.confirm_workspace(cx);
            assert_eq!(serial, d.workspace_menu.serial);
            d.workspace_reply(serial, Err(Error::Timeout));
            assert!(d.popup == Some(Popup::Fork));
            d.confirm_workspace(cx);
            d.workspace_reply(
                d.workspace_menu.serial,
                Ok(Reply::Forked(Some("w3".into()))),
            );
            assert_eq!(d.path, "/workspaces/w3");
            assert_eq!(d.toast.as_deref(), Some("Forked Observatory"));
            d.board.spaces[3].directory = "/work".into();
            for refused in [true, false] {
                d.open_workspace_menu("w3", Point::default(), true);
                d.choose_workspace(Action::Merge, cx);
                assert!(!d.workspace_menu.delete);
                d.workspace_reply(d.workspace_menu.serial, Ok(Reply::Count(Some(3))));
                d.workspace_menu.delete = true;
                d.confirm_workspace(cx);
                if refused {
                    d.workspace_reply(
                        d.workspace_menu.serial,
                        Err(Error::Http(
                            409,
                            json!({"error":{"message":"Still running"}}),
                        )),
                    );
                    assert_eq!(d.toast.as_deref(), Some("Still running"));
                    assert_eq!(d.path, "/workspaces/w3");
                } else {
                    d.workspace_reply(d.workspace_menu.serial, Ok(Reply::Merged(None, 1)));
                    assert_eq!(d.path, "/workspaces/w0");
                    assert_eq!(
                        d.toast.as_deref(),
                        Some("Merged into Observatory: 1 task moved back")
                    );
                }
                assert!(d.popup.is_none());
            }

            // Told even after another page and another menu, which stays.
            for refused in [true, false] {
                d.open_workspace_menu("w3", Point::default(), true);
                d.choose_workspace(Action::Merge, cx);
                d.workspace_reply(d.workspace_menu.serial, Ok(Reply::Count(Some(1))));
                d.confirm_workspace(cx);
                let serial = d.workspace_menu.serial;
                d.popup = None;
                d.visit("/tasks/active".into());
                d.open_workspace_menu("w0", Point::default(), true);
                d.choose_workspace(Action::Fork, cx);
                d.toast = None;
                let reply = if refused {
                    Err(Error::Timeout)
                } else {
                    Ok(Reply::Merged(None, 2))
                };
                d.workspace_reply(serial, reply);
                assert!(d.toast.is_some());
                assert!(d.popup == Some(Popup::Fork));
                assert_eq!(d.path, "/tasks/active");
            }
            assert_eq!(
                d.toast.as_deref(),
                Some("Merged into Observatory: 2 tasks moved back")
            );
        });
    }
}

#[tokio::test]
async fn menu_uses_the_workspace_session_and_sends_the_confirmed_fields() {
    use std::io::{BufRead, BufReader, Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let api = Api::new(&format!("http://{}", server.local_addr().unwrap())).unwrap();
    let requests = std::thread::spawn(move || {
        for (method, tail, expected, response) in [
            (
                "GET",
                "session",
                "",
                r#"{"session":{"id":"running","kind":"gateway"},"sessions":[{"id":"other"}]}"#,
            ),
            (
                "GET",
                "tasks/counts",
                "",
                r#"{"ongoing":1,"notstarted":2,"scheduled":3,"completed":4,"blocked":1}"#,
            ),
            (
                "POST",
                "forks",
                r#"{"name":"sky-fork001"}"#,
                r#"{"workspace":{"id":"new"}}"#,
            ),
            (
                "POST",
                "merge",
                r#"{"deleteFolder":false}"#,
                r#"{"parentId":"sky","movedTasks":10}"#,
            ),
        ] {
            let (stream, _) = server.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            assert!(
                first.starts_with(&format!("{method} /api/v1/workspaces/w/{tail} ")),
                "{first}"
            );
            for line in reader.by_ref().lines() {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            let mut body = vec![0; expected.len()];
            reader.read_exact(&mut body).unwrap();
            assert_eq!(body, expected.as_bytes());
            write!(reader.get_mut(),"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{response}",response.len()).unwrap();
        }
    });
    assert!(matches!(
        Request::Open(false).send(&api, "w").await,
        Ok(Reply::Session(None))
    ));
    assert!(
        matches!(Request::Open(true).send(&api,"w").await,Ok(Reply::Session(Some(id))) if id=="running")
    );
    assert!(matches!(
        Request::Count.send(&api, "w").await,
        Ok(Reply::Count(Some(10)))
    ));
    assert!(
        matches!(Request::Fork("sky-fork001".into()).send(&api,"w").await, Ok(Reply::Forked(Some(id))) if id=="new")
    );
    assert!(
        matches!(Request::Merge(false).send(&api,"w").await,Ok(Reply::Merged(Some(id),10)) if id=="sky")
    );
    requests.join().unwrap();
    assert!(matches!(
        Request::Count.send(&api, "w").await,
        Ok(Reply::Count(None))
    ));
    assert!(matches!(
        Request::Open(true).send(&api, "w").await,
        Ok(Reply::Session(None))
    ));
}
