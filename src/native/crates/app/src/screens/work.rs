// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Native workspace pages share editor lifetimes, navigation and the signed-in client.
use super::*;
use client::{
    api::{Api, Result as ApiResult},
    routes as r,
};
use serde_json::{Value, json};
use std::rc::Rc;
use ui::editor::{Editor, EditorEvent, Mode};

type Cx<'a> = Context<'a, Desktop>;

// Keep route constructors typed. The view can also consume an offline fixture.
macro_rules! call {
    ($req:expr) => {{
        let req = $req;
        move |api: Api| async move { Ok(serde_json::to_value(req.send(&api).await?)?) }
    }};
}
#[path = "analytics.rs"]
mod analytics;
#[path = "task_detail/blockers.rs"]
pub(super) mod blockers;
#[path = "memories.rs"]
mod memories;
#[path = "paused_work.rs"]
mod paused_work;
#[path = "scheduled_task_instances.rs"]
mod scheduled_task_instances;
#[path = "skills.rs"]
mod skills;
#[path = "task_form.rs"]
mod task_form;
#[path = "team_analytics.rs"]
mod team_analytics;
#[path = "task_detail/terminal_text.rs"]
mod terminal_text;
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../../client/src/test_server.rs"]
mod test_server;
#[path = "workspace_analytics.rs"]
mod workspace_analytics;
#[path = "workspace_detail.rs"]
mod workspace_detail;
pub(super) use workspace_detail::listed_as;
#[path = "workspace_form.rs"]
mod workspace_form;
#[path = "workspace_settings.rs"]
mod workspace_settings;
pub(super) use workspace_settings::search_hint;
pub(crate) use workspace_settings::{
    access as git_access, hosts as git_hosts, matches as git_matches, provider as git_provider,
};

#[derive(Default)]
pub(super) struct Pages {
    pub(super) confirmation: std::cell::Cell<Option<Div>>,
    terminals: [terminal_text::TerminalText; 2],
    offered: terminal_text::OfferedTerminal,
    form_terminal: terminal_text::OfferedTerminal,
    reader: skills::Reader,
    list_poll: Option<u64>,
    skill_columns: usize,
    team_picker: Option<(String, Entity<ui::forms::Select>)>,
    pub(super) gift: Option<skills::Gift>,
    launch_panel: Option<Entity<crate::agent_picker::Picker>>,
    machine_read: Rc<()>,
    pub(super) signing_in: Option<(Entity<crate::agent_picker::Picker>, bool)>,
    form_size: task_form::FormSize,
    title_request: Option<task_form::Generation>,
    form_focus: Option<gpui::FocusHandle>,
    stack: bool,
    show_search_hint: bool,
    compact: bool,
    narrow: bool,
    git_enabled: Option<bool>,
    checking_git: bool,
    places: Option<Vec<r::Workplace>>,
    places_revision: Option<u64>,
    organization_picker: Option<Entity<ui::forms::Select>>,
    charts: HashMap<(String, bool), Entity<ui::charts::Chart>>,
    files: HashMap<String, Vec<Upload>>,
    schedules: HashMap<String, Entity<ui::forms::Select>>,
    #[cfg(feature = "voice")]
    languages: HashMap<String, Entity<ui::forms::Select>>,
    completions: HashMap<String, Entity<ui::forms::Select>>,
    clocks: HashMap<(String, String), Entity<ui::forms::ClockInput>>,
    dates: HashMap<(String, String), Entity<ui::forms::DateInput>>,
    originals: HashMap<String, Value>,
    conflicts: HashMap<String, serde_json::Map<String, Value>>,
    session: Rc<()>,
    route: String,
    fields: HashMap<(String, String), Entity<Editor>>,
    values: HashMap<(String, String), String>,
    data: Option<Value>,
    previous_report: Option<analytics::PreviousReport>,
    arriving: bool,
    loading: bool,
    retry_seconds: u64,
    saving: bool,
    choosing_directory: bool,
    error: String,
    revision: u64,
}
fn base(path: &str) -> &str {
    path.split(['?', '#'])
        .next()
        .unwrap_or_default()
        .trim_end_matches('/')
}
// Skill switches and sharing changes don't consistently emit workspace.updated.
// Only poll the visible list. Ignore old sessions and responses racing a save.
fn watch_list<T: Send + 'static, F: Future<Output = ApiResult<T>> + Send + 'static>(
    t: &mut Desktop,
    cx: &mut Cx,
    request: impl FnOnce(Api) -> F + Send + 'static,
    apply: impl FnOnce(&mut Pages, T) + 'static,
) {
    let revision = t.work.revision;
    if t.demo || t.work.list_poll == Some(revision) {
        return;
    }
    t.work.list_poll = Some(revision);
    let session = t.work.session.clone();
    let route = t.path.clone();
    cx.spawn(async move |this, cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_secs(5))
            .await;
        let current = move |t: &Desktop| {
            t.path == route && t.work.revision == revision && Rc::ptr_eq(&session, &t.work.session)
        };
        let _ = this.update(cx, |t, cx| {
            if !current(t) {
                return;
            }
            if t.work.saving || t.connection.offline {
                t.work.list_poll = None;
                cx.notify();
                return;
            }
            boards::run(t.profile.clone(), cx, request, move |t, reply, _| {
                if !current(t) {
                    return;
                }
                t.work.list_poll = None;
                if !t.work.saving
                    && let Ok(reply) = reply
                {
                    apply(&mut t.work, reply);
                }
            });
        });
    })
    .detach();
}

impl Pages {
    pub(super) fn workspace_name(&self, path: &str) -> Option<&str> {
        if self.route != path {
            return None;
        }
        self.data.as_ref()?["workspace"]["name"].as_str()
    }

    // The workspace may have paged farther than the global task cache.
    pub(super) fn pending_feed_task(&self, key: &Key) -> Option<Task> {
        if self.loading || !self.error.is_empty() {
            return None;
        }
        let row = self.data.as_ref()?["tasks"]
            .as_array()?
            .iter()
            .find(|row| row["id"] == key.id && row["workspaceId"] == key.space)?;
        crate::records::summary(serde_json::from_value(row.clone()).ok()?)
    }

    pub(super) fn set_task_pick(&mut self, pick: Pick, cx: &mut Cx) {
        for (k, v) in [
            ("Agent", pick.agent),
            ("Model", pick.model),
            ("Effort", pick.effort),
            ("Mode", pick.mode),
        ] {
            self.replace(k, &v, cx)
        }
    }

    pub(super) fn question_session(&self) -> Option<String> {
        self.terminals[1].session.clone()
    }
    /// The workspace's session to watch, and the button's name for it.
    pub(super) fn offered_terminal(&self) -> Option<(String, &'static str)> {
        self.offered.offer()
    }
    pub(super) fn task_question(&self, id: &str) -> bool {
        self.terminals[1].asking(id)
    }
    pub(super) fn refresh_team(&mut self) {
        if !self.saving && !self.loading && self.error.is_empty() {
            self.refresh()
        }
    }
    #[cfg(test)]
    pub(super) fn pending_read(&self) -> bool {
        (self.loading && self.retry_seconds == 0) || self.saving
    }
    // Editors and attachments outlive navigation. Move their scopes too,
    // including a half-written form on a page further back in history.
    pub(super) fn merge_workspace(&mut self, old: &str, into: &str, cx: &mut Cx) {
        // Only extract the old scopes, so collisions always append to the
        // existing draft in the same order, independent of hash iteration.
        fn move_scopes<K: Clone + Eq + std::hash::Hash, V>(
            map: &mut HashMap<K, V>,
            old: &str,
            into: &str,
            path: fn(&mut K) -> &mut String,
            mut combine: impl FnMut(&mut V, V),
        ) {
            let moved = map
                .keys()
                .filter_map(|key| {
                    let mut next = key.clone();
                    router::replace_workspace(path(&mut next), old, into)
                        .then(|| (key.clone(), next))
                })
                .collect::<Vec<_>>();
            for (key, next) in moved {
                let value = map.remove(&key).unwrap();
                if let Some(dest) = map.get_mut(&next) {
                    combine(dest, value);
                } else {
                    map.insert(next, value);
                }
            }
        }
        for ((_, label), value) in &mut self.values {
            if label == "target" && value == old {
                *value = into.into();
            }
        }
        fn labeled(key: &mut (String, String)) -> &mut String {
            &mut key.0
        }
        fn replace<T>(dest: &mut T, source: T) {
            *dest = source;
        }
        move_scopes(&mut self.fields, old, into, labeled, |editor, field| {
            let mut text = editor.read(cx).value().to_owned();
            crate::drafts::append_text(&mut text, field.read(cx).value());
            editor.update(cx, |e, cx| e.set_value(&text, cx));
        });
        move_scopes(
            &mut self.files,
            old,
            into,
            |p| p,
            |files, more| files.extend(more),
        );
        move_scopes(&mut self.values, old, into, labeled, replace);
        move_scopes(&mut self.clocks, old, into, labeled, replace);
        move_scopes(&mut self.dates, old, into, labeled, replace);
        move_scopes(&mut self.schedules, old, into, |p| p, replace);
        move_scopes(&mut self.completions, old, into, |p| p, replace);
        move_scopes(&mut self.originals, old, into, |p| p, replace);
        move_scopes(&mut self.conflicts, old, into, |p| p, replace);
        #[cfg(feature = "voice")]
        move_scopes(&mut self.languages, old, into, |p| p, replace);
    }
    pub(super) fn leave(&mut self) {
        self.title_request = None;
        self.gift = None;
        self.launch_panel = None;
        self.signing_in = None;
        self.terminals = Default::default();
        self.offered = Default::default();
        self.form_terminal = Default::default();
        self.set("confirm", "");
        self.refresh();
        self.route.clear();
    }
    pub(super) fn editing(&self, w: &Window, cx: &Cx) -> bool {
        self.fields
            .values()
            .any(|e| e.focus_handle(cx).is_focused(w))
    }
    fn scope(&self) -> String {
        let path = base(&self.route);
        if path.ends_with("/settings") && query(&self.route, "tab") == "general" {
            path.to_owned()
        } else if path.ends_with("/settings") || path.contains("/skills") {
            self.route.clone()
        } else {
            path.to_string()
        }
    }
    fn key(&self, k: &str) -> (String, String) {
        (self.scope(), k.into())
    }
    fn get(&self, k: &str) -> &str {
        self.values.get(&self.key(k)).map_or("", String::as_str)
    }
    pub(super) fn close_row(&mut self) {
        self.set("row", "");
    }

    fn set(&mut self, k: &str, v: impl Into<String>) {
        self.values.insert(self.key(k), v.into());
    }
    // Resolve just the disputed field. A second conflict must still compare
    // against its own original value, even after choosing Keep mine.
    fn resolve(&mut self, saved: Value, use_saved: bool) {
        let key = self.get("conflict").to_owned();
        self.resolve_field(key, saved, use_saved);
        self.set("conflict", "");
    }
    fn resolve_field(&mut self, key: String, saved: Value, use_saved: bool) {
        let scope = self.scope();
        if let Some(base) = self.originals.get_mut(&scope) {
            base[&key] = saved;
        }
        if use_saved {
            let field = match key.as_str() {
                "name" => "Workspace Name",
                "workingDirectory" => "Working directory",
                "description" => "Mission",
                "selfLearningLoopNote" => "Self-learning loop",
                "title" => "Task Title",
                "body" => "Instructions",
                "cronSchedule" => {
                    self.schedules.remove(&scope);
                    self.set("schedule-mode", "");
                    for field in ["Launch date", "Launch time", "Repeat time"] {
                        self.fields.remove(&(scope.clone(), field.into()));
                        self.clocks.remove(&(scope.clone(), field.into()));
                        self.dates.remove(&(scope.clone(), field.into()));
                    }
                    "Cron (UTC)"
                }
                "allowAllCommands" if base(&self.route).ends_with("/settings") => {
                    "YOLO Mode (Execute All)"
                }
                "allowAllCommands" => "YOLO",
                "clearContext" => "Clear context",
                "clearContextDefault" => "Clear context before each task",
                "inputSendDelaySeconds" => "delay",
                "autoAllowedTools" => {
                    self.values
                        .retain(|(s, k), _| *s != scope || !k.starts_with("remove:"));
                    ""
                }
                "notificationSettings" => {
                    for (_, label) in workspace_settings::EVENTS {
                        self.values.remove(&self.key(label));
                    }
                    "Email Delivery"
                }
                _ => task_form::CHOICE
                    .iter()
                    .find(|(_, k)| *k == key)
                    .map_or(key.as_str(), |(label, _)| *label),
            };
            self.fields.remove(&self.key(field));
            self.values.remove(&self.key(field));
        }
    }
    fn clear(&mut self) {
        let scope = self.scope();
        let path = scope.as_str();
        self.files.remove(path);
        self.schedules.remove(path);
        self.completions.remove(path);
        #[cfg(feature = "voice")]
        self.languages.remove(path);
        self.clocks.retain(|(k, _), _| k != path);
        self.dates.retain(|(k, _), _| k != path);
        self.originals.remove(path);
        self.conflicts.remove(path);
        self.fields.retain(|(k, _), _| k != path);
        self.values.retain(|(k, _), _| k != path);
    }
    /// What the form on show holds, to compare once its save is answered.
    fn snapshot(&self, cx: &gpui::App) -> Sent {
        let scope = self.scope();
        let fields = self.fields.iter().filter(|((k, _), _)| *k == scope);
        let values = self.values.iter().filter(|((k, _), _)| *k == scope);
        Sent {
            fields: fields
                .map(|(k, e)| (k.clone(), e.read(cx).value().to_owned()))
                .collect(),
            values: values.map(|(k, v)| (k.clone(), v.clone())).collect(),
        }
    }
    /// Start over from what was saved, but keep what was typed since.
    fn clear_sent(&mut self, sent: &Sent, cx: &gpui::App) {
        let now = self.snapshot(cx);
        let typed = now.fields.into_iter().filter_map(|(k, text)| {
            let editor = self.fields.get(&k)?.clone();
            (sent.fields.get(&k) != Some(&text)).then_some((k, editor))
        });
        let typed: Vec<_> = typed.collect();
        let picked = now.values.into_iter();
        let picked: Vec<_> = picked
            .filter(|(k, v)| sent.values.get(k) != Some(v))
            .collect();
        self.clear();
        self.fields.extend(typed);
        self.values.extend(picked);
    }
    fn refresh(&mut self) {
        self.places_revision = None;
        self.organization_picker = None;
        self.charts.clear();
        self.set("hover-period", "");
        self.revision += 1;
        self.loading = false;
        self.retry_seconds = 0;
        self.error.clear();
        self.data = None;
    }
    fn value(&self, k: &str, cx: &Cx) -> String {
        self.fields
            .get(&self.key(k))
            .map(|e| e.read(cx).value().to_string())
            .unwrap_or_default()
    }
    fn replace(&mut self, k: &str, s: &str, cx: &mut Cx) {
        if let Some(e) = self.fields.get(&self.key(k)) {
            e.update(cx, |e, cx| e.set_value(s, cx))
        }
    }
}

fn chip(
    label: impl Into<String>,
    selected: bool,
    p: Palette,
    cx: &Cx,
    act: impl Fn(&mut Desktop, &mut Window, &mut Cx) + 'static,
) -> Stateful<Div> {
    let name = label.into();
    button(
        name.clone(),
        name.clone(),
        if selected {
            Palette {
                hover: p.accent,
                ..p
            }
        } else {
            p
        },
        cx,
        act,
    )
    .flex_shrink_0()
    .justify_center()
    .px(px(10.))
    .h(px(27.))
    .border_1()
    .border_color(rgb(if selected { p.accent } else { p.rail }))
    .when(selected, |b| b.bg(rgb(p.accent)))
    .child(
        text(name, 11., 16., if selected { p.stage } else { p.button })
            .font_weight(FontWeight::SEMIBOLD),
    )
}
fn link(label: impl Into<String>, to: impl Into<String>, p: Palette, cx: &Cx) -> Stateful<Div> {
    let path = to.into();
    chip(label, false, p, cx, move |t, _, _| t.visit(path.clone()))
}
fn heading(name: impl Into<SharedString>, small: bool, p: Palette) -> Div {
    ui::typography::page_title(name, small, true, p)
        .min_w_0()
        .truncate()
}
fn caption(name: impl Into<SharedString>, p: Palette) -> Div {
    ui::typography::Style::Label.text(name, p)
}
fn hint(name: impl Into<SharedString>, p: Palette) -> Div {
    ui::typography::Style::Help.text(name, p)
}
/// Keep inline filenames and examples in the same wrapping paragraph as their help text.
fn code_help(parts: &[(&str, bool)], size: f32, line: f32, p: Palette) -> Div {
    let mut words = String::new();
    let mut runs = Vec::with_capacity(parts.len());
    for &(part, code) in parts {
        let mut font = gpui::font(if code {
            ui::fonts::system_mono()
        } else {
            ui::fonts::SANS
        });
        font.weight = FontWeight::MEDIUM;
        words.push_str(part);
        runs.push(gpui::TextRun {
            len: part.len(),
            font,
            color: rgb(if code { p.ink } else { p.quiet }).into(),
            background_color: code.then(|| {
                rgb(if p.stage == ui::theme::DARK.stage {
                    p.line
                } else {
                    0xf3f4f6
                })
                .into()
            }),
            underline: None,
            strikethrough: None,
        });
    }
    div()
        .text_size(px(size))
        .line_height(px(line))
        .whitespace_normal()
        .child(gpui::StyledText::new(words).with_runs(runs))
}
fn card(p: Palette) -> Div {
    column()
        .flex_shrink_0()
        .rounded(px(12.))
        .bg(rgb(p.stage))
        .border_1()
        .border_color(rgb(p.line))
        .shadow(ui::theme::shadow_sm())
}
fn scroll(id: &str) -> Stateful<Div> {
    column()
        .id(id.to_owned())
        .min_h_0()
        .flex_1()
        .overflow_y_scroll()
        .pb(px(80.))
}
fn actions() -> Div {
    row().flex_wrap().gap(px(6.))
}
fn string<'a>(data: &'a Value, k: &str) -> &'a str {
    data[k].as_str().unwrap_or_default()
}
fn list<'a>(data: &'a Value, k: &str) -> &'a [Value] {
    data[k].as_array().map_or(&[], Vec::as_slice)
}

impl Desktop {
    pub(super) fn refresh_launch_machine(&mut self, m: &Value, cx: &mut Cx) {
        if router::resolve(&self.path).main != "V032" || !self.team().is_empty() {
            return;
        }
        let Some(data) = self.work.data.as_ref().filter(|d| d["machines"].is_array()) else {
            return;
        };
        let old = list(data, "machines").iter().find(|v| v["id"] == m["id"]);
        if old.is_some_and(|old| {
            ["name", "online", "enabled", "needsConfirmation"]
                .iter()
                .all(|&k| m[k].is_null() || m[k] == old[k])
        }) {
            return;
        }
        let read = Rc::new(());
        self.work.machine_read = read.clone();
        let route = self.path.clone();
        boards::run(
            self.profile.clone(),
            cx,
            move |api| async move { r::get_machines().send(&api).await },
            move |t, result, _| {
                if t.path == route
                    && Rc::ptr_eq(&read, &t.work.machine_read)
                    && let Ok(response) = result
                    && let Some(data) = t.work.data.as_mut()
                {
                    data["machines"] = json!(response.machines);
                    let chosen = t.work.get("machine");
                    if !chosen.is_empty()
                        && !list(t.work.data.as_ref().unwrap(), "machines")
                            .iter()
                            .any(|v| {
                                v["id"] == chosen
                                    && v["online"] == true
                                    && v["enabled"] == true
                                    && v["needsConfirmation"] != true
                            })
                    {
                        t.work.launch_panel = None;
                        t.work.signing_in = None;
                        t.work.set("allow-install", "");
                        t.work.set("machine", "");
                    }
                }
            },
        )
    }
    pub(super) fn webhook_settings(
        &mut self,
        p: Palette,
        width: f32,
        panel: Div,
        cx: &mut Cx,
    ) -> Div {
        self.work.compact = width < 640.;
        self.work.narrow = width < 768.;
        self.work.stack = width < 1024.;
        self.work.show_search_hint = width - if self.collapsed { 82. } else { 274. } >= 1024.;
        column()
            .size_full()
            .min_w_0()
            .child(workspace_settings::render(
                self,
                p,
                width < 768.,
                Some(panel),
                cx,
            ))
    }

    pub(super) fn workspace_page(
        &mut self,
        id: &str,
        p: Palette,
        width: f32,
        height: f32,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Div {
        self.work.skill_columns = skills::columns(width);
        self.work.stack = width < 1024.;
        self.work.show_search_hint = width - if self.collapsed { 82. } else { 274. } >= 1024.;
        self.work.compact = width < 640.;
        let small = width < 768.;
        self.work.narrow = small;
        if self.work.route != self.path {
            self.work.set("confirm", "");
            self.work.reader = Default::default();
            self.work.form_size = Default::default();
            self.work.form_focus = None;
            self.work.previous_report = None;
            self.work.refresh();
            self.work.route = self.path.clone();
            self.work.arriving = true;
            if id == "V033" {
                let name = self.field("Name", "", 1, p, cx);
                w.focus(&name.focus_handle(cx), cx);
            }
        }
        if id == "V034" && query(&self.path, "tab") == "git" {
            let focused = self
                .work
                .fields
                .get(&self.work.key("Repository"))
                .is_some_and(|e| e.focus_handle(cx).is_focused(w));
            if self.work.enabled("repo-focus", false) != focused {
                self.work.set("repo-focus", focused.to_string());
                if focused {
                    self.work.set("repos-open", "true");
                }
            }
        }
        let mut page = column().size_full().min_w_0();
        let memory_read_failed =
            id == "V034" && query(&self.path, "tab") == "memories" && self.work.data.is_none();
        let move_refused = id == "V034"
            && query(&self.path, "tab") == "addon-authn-organization"
            && self.work.data.is_some();
        if !self.work.error.is_empty() && !memory_read_failed && !move_refused {
            page = page.child(
                row()
                    .p(px(10.))
                    .gap(px(12.))
                    .child(
                        text(self.work.error.clone(), 12., 18., 0xef4444)
                            .flex_1()
                            .id("workspace-error")
                            .role(gpui::Role::Alert)
                            .aria_label(self.work.error.clone()),
                    )
                    // A form that loaded is sent again by its own button.
                    .when(id != "V027" || self.work.data.is_none(), |row| {
                        row.child(chip("Retry", false, p, cx, |t, _, _| t.work.refresh()))
                    }),
            );
        }
        if self.work.saving {
            page = page.child(hint("Saving…", p).p(px(8.)))
        }
        page.child(match id {
            "V033" => workspace_form::render(self, p, small, cx),
            "V034" => workspace_settings::render(self, p, small, None, cx),
            "AV011" => skills::render(self, p, small, cx),
            "AV012" => team_analytics::render(self, p, small, cx),
            "V031" => workspace_analytics::render(self, p, small, cx),
            "V036" => analytics::render(self, p, small, cx),
            "V027" => task_form::render(self, p, width, height, w, cx),
            "V032" => workspace_detail::render(self, p, small, width, cx),
            "V023" => scheduled_task_instances::render(self, p, small, cx),
            "V022" => paused_work::render(self, p, small, cx),
            _ => unreachable!(),
        })
    }
    fn field(
        &mut self,
        k: &str,
        initial: &str,
        lines: u16,
        p: Palette,
        cx: &mut Cx,
    ) -> Entity<Editor> {
        let key = self.work.key(k);
        let e = self.work.fields.entry(key.clone()).or_insert_with(|| {
            let mode = if lines == 1 {
                Mode::Field
            } else {
                Mode::TextArea(lines)
            };
            let e = cx.new(|cx| {
                let mut e = Editor::new(mode, k, p, cx);
                if k == "Preset text"
                    || (key.0.ends_with("/settings")
                        && matches!(k, "Mission" | "Self-learning loop"))
                {
                    e.textarea_line_height = 20.;
                }
                if key.0 == "/workspaces/new" && matches!(k, "Name" | "Working directory") {
                    e.leading_icon = true;
                    e.inline = Some(ui::editor::Inline {
                        size: 14.,
                        line: 20.,
                        height: 20.,
                        weight: if k == "Name" {
                            FontWeight::BOLD
                        } else {
                            FontWeight::NORMAL
                        },
                    });
                    if k == "Working directory" {
                        e.code_face = Some(ui::fonts::system_mono());
                    }
                }
                if k == "Repository" && key.0.contains("/settings") {
                    e.leading_icon = true;
                }
                e.placeholder = match k {
                    "Repository" => Some("Search, or type owner/name"),
                    "Branch" => Some("agentrq"),
                    "Channel ID" => Some("e.g. C08AB7C89DE"),
                    "Channel name" => Some("e.g. agentrq-general"),
                    "Preset name" => Some("pull-n-push"),
                    "Preset text" => Some("pull latest main, tag and push"),
                    _ => None,
                };
                if k == "Instructions" && !key.0.ends_with("/edit") {
                    e.take_files();
                }
                e.set_value(initial, cx);
                e
            });
            cx.subscribe(&e, move |t, e, event, cx| {
                if let EditorEvent::Attach(entries) = event {
                    let form = base(&t.path).to_owned();
                    task_form::take_files(t, form, Upload::from_clipboard(entries), cx);
                }
                if let EditorEvent::Changed = event {
                    if key.1 == "Repository URL" {
                        t.work.set("import-report", "");
                        t.work.set("url-error", "");
                    }
                    if key.1 == "Repository" {
                        t.work.set("repo-index", "0");
                        t.work.set("repos-open", "true");
                    }
                    if matches!(key.1.as_str(), "Name" | "Workspace Name") {
                        let v = e.read(cx).value();
                        let clean = workspace_form::live_name(v);
                        if clean != v {
                            e.update(cx, |e, cx| e.set_value(&clean, cx))
                        }
                    }
                    cx.notify();
                }
            })
            .detach();
            e
        });
        if e.read(cx).palette.stage != p.stage {
            e.update(cx, |e, cx| {
                e.palette = p;
                cx.notify()
            });
        }
        e.clone()
    }
    fn load<F: Future<Output = ApiResult<Value>> + Send + 'static>(
        &mut self,
        demo: Value,
        request: impl FnOnce(Api) -> F + Send + 'static,
        cx: &mut Cx,
    ) -> Option<Value> {
        if self.demo {
            return Some(demo);
        }
        if self.work.data.is_none() && !self.work.loading && self.work.error.is_empty() {
            self.work.loading = true;
            if std::mem::take(&mut self.work.arriving) {
                self.work.data = self.reads.get(&self.path, "workspace");
            }
            self.run_request(
                request,
                Ask::Read,
                |t, data, _| {
                    if data["away"] != true {
                        t.reads.put(&t.path, "workspace", &data);
                    }
                    t.work.data = Some(data);
                },
                cx,
            );
        }
        self.work.data.clone()
    }
    fn workspace_pending(&self, p: Palette) -> Div {
        if self.work.retry_seconds > 0 {
            return hint("The server is not available right now. Trying again…", p).p(px(24.));
        }
        self.pending(p)
    }
    fn pending(&self, p: Palette) -> Div {
        if self.work.loading {
            ui::loading::pending(&self.path, p).px(px(16.))
        } else {
            hint("Unable to load this page.", p).p(px(24.))
        }
    }
    fn save<F: Future<Output = ApiResult<Value>> + Send + 'static>(
        &mut self,
        request: impl FnOnce(Api) -> F + Send + 'static,
        done: impl FnOnce(&mut Desktop, Value, &mut Cx) + 'static,
        cx: &mut Cx,
    ) {
        self.submit(request, Ask::Write, done, cx)
    }
    /// A button that only asks for something: nothing of it is saved, so
    /// nothing is said of it once the page was left.
    fn look_up<F: Future<Output = ApiResult<Value>> + Send + 'static>(
        &mut self,
        request: impl FnOnce(Api) -> F + Send + 'static,
        done: impl FnOnce(&mut Desktop, Value, &mut Cx) + 'static,
        cx: &mut Cx,
    ) {
        self.submit(request, Ask::Question, done, cx)
    }
    fn submit<F: Future<Output = ApiResult<Value>> + Send + 'static>(
        &mut self,
        request: impl FnOnce(Api) -> F + Send + 'static,
        ask: Ask,
        done: impl FnOnce(&mut Desktop, Value, &mut Cx) + 'static,
        cx: &mut Cx,
    ) {
        if self.work.saving {
            return;
        }
        self.work.error.clear();
        if self.demo {
            done(self, Value::Null, cx);
            return;
        }
        self.work.saving = true;
        self.run_request(request, ask, done, cx);
    }
    fn run_request<F: Future<Output = ApiResult<Value>> + Send + 'static>(
        &mut self,
        request: impl FnOnce(Api) -> F + Send + 'static,
        ask: Ask,
        done: impl FnOnce(&mut Desktop, Value, &mut Cx) + 'static,
        cx: &mut Cx,
    ) {
        let write = ask != Ask::Read;
        let api = cx
            .try_global::<terminal::SessionClient>()
            .map(|a| a.0.clone());
        let session = self.work.session.clone();
        let revision = self.work.revision;
        let route = self.path.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let Some(api) = api else {
                        return Err(client::api::Error::Expired);
                    };
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?
                        .block_on(request(api))
                })
                .await;
            let _ = this.update(cx, |t, cx| {
                if !Rc::ptr_eq(&session, &t.work.session) {
                    return;
                }
                if write {
                    t.work.saving = false;
                    cx.notify()
                }
                if write
                    && let Ok(data) = &result
                    && query(&route, "tab") == "danger"
                    && let Some(old) = data["clearWorkspace"].as_str()
                    && !old.is_empty()
                    && old == segment(&route, "workspaces")
                {
                    t.dispatch(Command::Device(json!({"clearWorkspace":old})));
                }
                if write && route != t.path {
                    if ask == Ask::Write {
                        t.answered_elsewhere(&route, result);
                    }
                    cx.notify();
                    return;
                }
                if !write && (revision != t.work.revision || route != t.path) {
                    return;
                }
                if let Err(client::api::Error::WorkspaceMerged(old, into)) = &result
                    && t.merge_workspace(old, into, cx)
                {
                    cx.notify();
                    return;
                }
                if !write {
                    if let Err(error) = &result
                        && t.work.data.is_none()
                        && retry_workspace_read(&route, error)
                    {
                        t.work.retry_seconds = next_retry(t.work.retry_seconds);
                        let half = t.work.retry_seconds * 500;
                        let delay = half + getrandom::u64().unwrap_or(half) % (half + 1);
                        cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(delay))
                                .await;
                            let _ = this.update(cx, |t, cx| {
                                if revision == t.work.revision
                                    && route == t.path
                                    && Rc::ptr_eq(&session, &t.work.session)
                                {
                                    t.work.loading = false;
                                    cx.notify();
                                }
                            });
                        })
                        .detach();
                        cx.notify();
                        return;
                    }
                    t.work.retry_seconds = 0;
                    t.work.loading = false
                }
                match result {
                    Ok(data) => {
                        if write {
                            t.work.refresh()
                        }
                        done(t, data, cx)
                    }
                    Err(e) => {
                        if !write {
                            t.reads.remove(&route, "workspace");
                            t.work.data = None;
                        }
                        t.work.error = failure(e)
                    }
                }
                cx.notify()
            });
        })
        .detach();
    }
    // A write answered after its page was left. Say what became of it, and
    // empty a create form that did its job so it is not sent twice.
    fn answered_elsewhere(&mut self, route: &str, result: ApiResult<Value>) {
        self.work.refresh();
        let failed = match result {
            Ok(data) => {
                // The form is kept, and a retry goes to the fork it made.
                if let Some(fork) = data["forked"].as_str().filter(|id| !id.is_empty()) {
                    let form = (base(route).to_owned(), "target".into());
                    self.work.values.insert(form, fork.to_owned());
                }
                match crate::shell::receipt::refused(&data) {
                    Some(why) => Ok(why),
                    None => {
                        self.toast = Some(
                            crate::shell::receipt::unfinished(&data)
                                .unwrap_or("Saved.")
                                .into(),
                        );
                        if self.show_hook_address(&data) {
                            return;
                        }
                        Err(data["launchError"].as_str().map(String::from))
                    }
                }
            }
            Err(e) => {
                self.toast = Some(Self::save_failure(&e, &failure_reason(&e)));
                return;
            }
        };
        match failed {
            Ok(why) => self.toast = Some(why),
            Err(launch) if base(route).ends_with("/new") => {
                let here = std::mem::replace(&mut self.work.route, route.into());
                self.work.clear();
                self.work.route = here;
                self.toast = Some(match launch {
                    Some(reason) => format!("Created. {reason}"),
                    None => "Created.".into(),
                });
            }
            Err(_) => {}
        }
    }
}
/// What a request of a page is: its contents, a change, or a button's question.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Read,
    Write,
    Question,
}
struct Sent {
    fields: HashMap<(String, String), String>,
    values: HashMap<(String, String), String>,
}
fn next_retry(delay: u64) -> u64 {
    delay.saturating_mul(2).clamp(1, 30)
}
fn retry_workspace_read(route: &str, error: &client::api::Error) -> bool {
    use client::api::Error;
    let page = matches!(router::resolve(route).main, "V032" | "V034")
        && !base(route).contains("/settings/skills/")
        && !matches!(query(route, "tab"), "skills" | "memories");
    page && matches!(
        error,
        Error::Timeout
            | Error::Maintenance(_)
            | Error::Network(_)
            | Error::Http(429 | 501..=599, _)
    )
}
#[test]
fn workspace_read_outages_back_off_without_retrying_refusals() {
    use client::api::Error;
    for page in ["/workspaces/w", "/workspaces/w/settings?tab=general"] {
        for status in [429, 501, 502, 503] {
            assert!(retry_workspace_read(
                page,
                &Error::Http(status, Value::Null)
            ))
        }
        for status in [403, 404, 409, 500] {
            assert!(!retry_workspace_read(
                page,
                &Error::Http(status, Value::Null)
            ))
        }
        assert!(retry_workspace_read(page, &Error::Timeout));
    }
    for page in [
        "/workspaces/w/settings?tab=memories",
        "/workspaces/w/settings/skills/review",
        "/tasks/new",
    ] {
        assert!(!retry_workspace_read(page, &Error::Timeout))
    }
    assert_eq!([0, 1, 2, 16, 30].map(next_retry), [1, 2, 4, 30, 30]);
}
#[std::prelude::v1::test]
fn agent_refusal_is_readable() {
    let reason = "the connected agent does not offer that mode";
    for response in [json!({"error":{"message":reason}}), json!({"error":reason})] {
        assert_eq!(failure(client::api::Error::Http(400, response)), reason)
    }
}
fn failure(e: client::api::Error) -> String {
    failure_reason(&e)
}
fn failure_reason(e: &client::api::Error) -> String {
    match e {
        client::api::Error::Http(_, v) => v["error"]["message"]
            .as_str()
            .or_else(|| v["error"].as_str())
            .map(str::to_string)
            .unwrap_or_else(|| e.to_string()),
        client::api::Error::Network(_) | client::api::Error::Timeout => {
            "Offline. Check your connection and try again.".into()
        }
        _ => e.to_string(),
    }
}
fn document(body: &str, raw: bool, p: Palette, cx: &mut Cx) -> Div {
    if raw {
        return text(body.to_owned(), 13., 20., p.button);
    }
    let desktop = cx.weak_entity();
    let mut view = content::View::new(
        p,
        Rc::new(move |action, _, cx| {
            if let content::Action::Link(path) = action {
                if path.starts_with('/') && !path.starts_with("//") {
                    let _ = desktop.update(cx, |t, cx| {
                        t.visit(path);
                        cx.notify()
                    });
                } else if path.starts_with("https://") || path.starts_with("http://") {
                    system::open::url(cx, &path)
                }
            }
        }),
        cx,
    );
    inline_image::install(&mut view, cx, vec![]);
    view.markdown_size = Some(13.);
    content::Document::parse(body).view(&view)
}

fn query<'a>(path: &'a str, name: &str) -> &'a str {
    path.split('#')
        .next()
        .and_then(|p| p.split_once('?'))
        .and_then(|(_, q)| {
            q.split('&')
                .filter_map(|s| s.split_once('='))
                .find(|(k, _)| *k == name)
        })
        .map_or("", |(_, v)| v)
}
fn segment(path: &str, after: &str) -> String {
    base(path)
        .split_once(&format!("/{after}/"))
        .and_then(|(_, s)| s.split('/').next())
        .unwrap_or("")
        .into()
}
pub(super) fn new_task(space: &str, parent: &str) -> String {
    if parent.is_empty() {
        format!("/workspaces/{space}/tasks/new")
    } else {
        format!("/workspaces/{parent}/tasks/new?fork={space}")
    }
}
pub(super) fn fork_name(parent: &str, board: &Board) -> String {
    let short = sidebar::sidebar_name(parent);
    let head = if short.is_empty() {
        "fork".into()
    } else {
        format!(
            "{}-fork",
            short[..short.len().min(119)].trim_end_matches('-')
        )
    };
    let next = board
        .spaces
        .iter()
        .filter_map(|w| w.name.strip_prefix(&head)?.parse::<u32>().ok())
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    format!("{head}{next:03}")
}
fn choice(
    t: &Desktop,
    k: &'static str,
    caption: impl Into<String>,
    value: impl Into<String>,
    default: &str,
    p: Palette,
    cx: &Cx,
) -> Stateful<Div> {
    let v = value.into();
    let current = t.work.get(k);
    let selected = if current.is_empty() { default } else { current } == v;
    chip(caption, selected, p, cx, move |t, _, _| t.work.set(k, &v))
}
fn field_row(
    t: &mut Desktop,
    label: &str,
    initial: &str,
    lines: u16,
    p: Palette,
    cx: &mut Cx,
) -> Div {
    column()
        .flex_shrink_0()
        .gap(px(6.))
        .child(caption(label.to_string(), p))
        .child(t.field(label, initial, lines, p, cx))
}
impl Pages {
    fn enabled(&self, k: &str, initial: bool) -> bool {
        self.get(k).parse().unwrap_or(initial)
    }
    fn or<'a>(&'a self, k: &str, fallback: &'a str) -> &'a str {
        match self.get(k) {
            "" => fallback,
            v => v,
        }
    }
}
fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
fn decode(value: &str) -> String {
    let mut bytes = Vec::new();
    let mut iter = value.bytes();
    while let Some(b) = iter.next() {
        if b == b'%' {
            let Some(a) = iter.next().and_then(|v| (v as char).to_digit(16)) else {
                return value.into();
            };
            let Some(b) = iter.next().and_then(|v| (v as char).to_digit(16)) else {
                return value.into();
            };
            bytes.push((a * 16 + b) as u8)
        } else {
            bytes.push(if b == b'+' { b' ' } else { b })
        }
    }
    String::from_utf8(bytes).unwrap_or_else(|_| value.into())
}
fn warning(
    t: &Desktop,
    key: impl Into<String>,
    label: &'static str,
    message: String,
    p: Palette,
    cx: &Cx,
    run: impl Fn(&mut Desktop, &mut Cx) + 'static,
) -> Div {
    use ui::{
        confirmation::{Confirmation, Variant},
        forms::Action,
    };
    let key = key.into();
    if t.work.get("confirm") != key {
        if key == "delete-skill" && t.work.compact {
            return div().child(button(key.clone(), label, p, cx, move |t, _, _| {if !t.work.saving { t.work.set("confirm", &key) }})
                .when(t.work.saving, |d| d.opacity(0.3).a11y_synthetic_children(ui::rows::disabled))
                .h(px(32.)).w(px(36.)).justify_center().rounded(px(4.)).border_1()
                .border_color(rgb(if t.dark { 0x4d181b } else { 0xffc9c9 }))
                .child(icon(r#"<path stroke-width="2" d="M19 7l-1 13H6L5 7m5 4v6m4-6v6M4 7h16M9 7V4h6v3"/>"#,14.,if t.dark {0xff6467} else {0xe7000b})));
        }
        let compact = key == "confirm-remove-skill";
        return div().child(
            Action::QuietDanger
                .render(
                    key.clone(),
                    label,
                    p,
                    t.work.saving,
                    cx.listener(move |t, _, _, cx| {
                        t.work.set("confirm", &key);
                        cx.notify()
                    }),
                )
                .when(compact, |d| d.h(px(25.)).px(px(10.))),
        );
    }
    let (title, submit) = match key.as_str() {
        "archive" => ("Archive Workspace", label),
        "purge" => ("Purge Workspace", label),
        "reset" => ("Reset Workspace ID", label),
        "skip" => ("Some Files Could Not Be Copied", label),
        "stop-sync" => ("Stop syncing", "Stop"),
        "delete-skill" => ("Delete Skill", label),
        "confirm-remove-skill" => ("Delete team skill", "Delete"),
        "confirm-remove-file" => ("Delete file", "Delete"),
        "disconnect-gitlab" => ("Disconnect GitLab", label),
        _ if key.starts_with("disconnect-github-") => ("Disconnect GitHub", label),
        _ if key.starts_with("hooks-") => ("Give the address a new secret?", label),
        _ if key.starts_with("slackChannels-") => ("Disconnect Slack?", label),
        _ => (label, label),
    };
    let variant = if key == "archive" {
        Variant::Warning
    } else {
        Variant::Danger
    };
    let content = Confirmation::new(variant, title, p, t.work.compact).prompt(
        message,
        submit,
        t.work.saving,
        cx,
        |t, _| t.work.set("confirm", ""),
        move |t, cx| {
            if t.work.get("confirm") != key || t.work.saving {
                return;
            }
            t.work.set("confirm", "");
            run(t, cx)
        },
    );
    show_confirmation(t, title, content, p);
    div()
}

fn show_confirmation(t: &Desktop, title: &'static str, content: Div, p: Palette) {
    t.work.confirmation.set(Some(
        div()
            .flex()
            .justify_center()
            .w_full()
            .max_h_full()
            .child(ui::overlay::dialog(
                div()
                    .id("workspace-confirmation")
                    .role(Role::Dialog)
                    .aria_label(title)
                    .occlude()
                    .overflow_y_scroll()
                    .max_w(px(448.))
                    .max_h_full()
                    .border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(p.stage))
                    .rounded(px(4.))
                    .shadow(ui::theme::shadow_2xl())
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(content),
            )),
    ));
}
impl Desktop {
    pub(super) fn cancel_work_confirmation(&mut self) {
        self.work.set("confirm", "")
    }
}
fn saved(t: &mut Desktop, _: Value, _: &mut Cx) {
    t.toast = Some("Saved".into())
}
#[test]
fn deep_links() {
    let name = "Sky + 星 & tasks";
    assert_eq!(decode(&encode(name)), name);
    assert_eq!(decode("%zz"), "%zz");
    assert_eq!(query("/x?a=1&b=abc#top", "b"), "abc");
}

#[test]
fn resolve_one_field_at_a_time() {
    let mut pages = Pages {
        route: "/workspaces/a/settings".into(),
        ..Default::default()
    };
    pages
        .originals
        .insert(pages.scope(), json!({"name":"old","description":"draft"}));
    pages.route.push_str("?tab=general");
    pages.set("conflict", "name");
    pages.resolve(json!("new"), false);
    assert_eq!(
        pages.originals[&pages.scope()],
        json!({"name":"new","description":"draft"})
    );
    for (key, field) in [
        ("inputSendDelaySeconds", "delay"),
        ("notificationSettings", "Email Delivery"),
        ("autoAllowedTools", "remove:test"),
        ("allowAllCommands", "YOLO Mode (Execute All)"),
        ("clearContextDefault", "Clear context before each task"),
        ("cronSchedule", "schedule-mode"),
        ("assignee", "assignee"),
        ("clearContext", "Clear context"),
        ("chosenModel", "Model"),
    ] {
        pages.set("unrelated", "draft");
        pages.set("conflict", key);
        pages.set(field, "mine");
        pages.resolve(Value::Null, true);
        assert_eq!(pages.get(field), "");
        assert_eq!(pages.get("unrelated"), "draft");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::core::prelude::v1::test;
    use gpui::TestAppContext;
    use serde_json::json;

    #[gpui::test]
    fn new_workspace_accepts_typing_immediately_and_keeps_the_draft(cx: &mut TestAppContext) {
        let (app, cx) =
            cx.add_window_view(|_, _| Desktop::new("/workspaces/new".into(), true, false));
        cx.simulate_resize(gpui::size(px(420.), px(860.)));
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_keystrokes("s t u d i o");
        cx.update(|_, cx| {
            app.update(cx, |d, cx| assert_eq!(d.work.value("Name", cx), "studio"));
        });
    }

    fn draft(d: &mut Desktop) -> String {
        d.work.route = "/workspaces/new".into();
        d.work.set("target", "kept");
        d.work.route = "/tasks/active".into();
        d.work.route.clone()
    }
    fn kept(d: &mut Desktop) -> bool {
        d.work.route = "/workspaces/new".into();
        !d.work.get("target").is_empty()
    }

    #[gpui::test]
    fn a_write_answered_after_leaving_is_not_forgotten(cx: &mut TestAppContext) {
        let (app, cx) =
            cx.add_window_view(|_, _| Desktop::new("/workspaces/new".into(), true, false));
        cx.update(|_, cx| {
            app.update(cx, |d, cx| {
                d.demo = false;
                d.save(
                    |_| async { Ok(Value::Null) },
                    |_, _, _| panic!("the form is gone"),
                    cx,
                );
                d.visit("/tasks/active".into());
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            app.update(cx, |d, _| {
                assert!(!d.work.saving);
                // A frame may already have moved the notice into the visible stack.
                let toast = d
                    .toast
                    .as_deref()
                    .or_else(|| d.toasts.last().map(|(_, toast, _)| toast.message.as_str()))
                    .unwrap_or_default();
                assert!(toast.starts_with("Not saved: "), "{toast}");
                for (answer, said, keeps) in [
                    (json!({}), "Created.", false),
                    (
                        json!({"launchError":"No agent."}),
                        "Created. No agent.",
                        false,
                    ),
                    (json!({"error":"No room."}), "Not saved: No room.", true),
                    (
                        json!({"conflict":"title"}),
                        "Not saved: it changed on the server",
                        true,
                    ),
                    (
                        json!({"conflicts":{"Mission":"theirs"}}),
                        "Not saved: it changed on the server",
                        true,
                    ),
                ] {
                    draft(d);
                    d.answered_elsewhere("/workspaces/new", Ok(answer));
                    assert_eq!(d.toast.as_deref(), Some(said));
                    assert_eq!(d.work.route, "/tasks/active");
                    assert_eq!(kept(d), keeps, "{said}");
                }
                draft(d);
                d.toast = None;
                d.answered_elsewhere("/workspaces/w0/settings", Ok(json!({})));
                assert_eq!(d.toast.as_deref(), Some("Saved."));
                assert!(kept(d));
                // A task that was refused goes to the fork already made for it.
                let fork = json!({"forked":"made","error":"No room."});
                d.answered_elsewhere("/tasks/new?fork=a", Ok(fork));
                d.work.route = "/tasks/new".into();
                assert_eq!(d.work.get("target"), "made");
                // The new address of a hook is in this answer only.
                let hook = json!({"id":"h1","urlWithToken":"https://hook.test/?t=1"});
                d.answered_elsewhere("/tasks/paused", Ok(hook));
                assert_eq!(d.path, "/events/hooks/h1");
                let address = ("h1".to_owned(), "https://hook.test/?t=1".to_owned());
                assert_eq!(d.new_hook_url, Some(address));
                assert!(d.toast.as_deref().unwrap().contains("Copy the new address"));
            })
        });
    }
    #[gpui::test]
    fn an_answer_after_leaving_is_told_and_finished(cx: &mut TestAppContext) {
        use crate::screens::account::Page;
        let (app, cx) =
            cx.add_window_view(|_, _| Desktop::new("/teams/t/settings".into(), true, false));
        let route = "/teams/t/settings";
        // What was asked, the answer, what is said, and whether the rest is done.
        for (write, here, answer, said, rest) in [
            (true, false, json!({}), Some("Saved."), true),
            (
                true,
                false,
                json!({"failure":"Maybe paid."}),
                Some("Maybe paid."),
                false,
            ),
            (true, false, json!("No."), Some("Not saved: No."), false),
            (false, false, json!({"failure":"No."}), None, false),
            // The page is open again, but is not the one that asked.
            (true, true, json!("No."), Some("Not saved: No."), false),
        ] {
            cx.update(|_, cx| {
                cx.set_global(terminal::SessionClient(
                    Api::new("http://127.0.0.1:1").unwrap(),
                ));
                app.update(cx, |d, _| {
                    d.connection.signed = true;
                    d.toast = None;
                    d.toasts.clear();
                    d.path = route.into();
                });
                let owner = app.downgrade();
                let profile = app.read(cx).profile.clone();
                let page =
                    cx.new(|_| Page::new(owner, |p, _| p.title(""), route, &profile, false, false));
                page.update(cx, |p, cx| {
                    let reply = answer.clone();
                    let work = move |_, _| async move { Ok(reply) };
                    if write {
                        p.run_then(
                            work,
                            |d, _, _| d.account = "the rest".into(),
                            |_, _, _| panic!("the page is gone"),
                            cx,
                        )
                    } else {
                        p.fetch(work, |_, _, _| panic!("the page is gone"), cx)
                    }
                });
                app.update(cx, |d, _| {
                    d.account = "before".into();
                    if !here {
                        d.path = "/tasks/active".into()
                    }
                });
            });
            cx.run_until_parked();
            cx.update(|_, cx| {
                let d = app.read(cx);
                let toast = d.toast.as_deref();
                let toast = toast.or_else(|| d.toasts.last().map(|(_, t, _)| t.message.as_str()));
                assert_eq!(toast, said, "{answer}");
                assert_eq!(d.account == "the rest", rest, "{answer}");
            });
        }
    }
    #[gpui::test]
    fn what_is_typed_during_a_save_stays(cx: &mut TestAppContext) {
        let app = cx.new(|_| Desktop::new("/workspaces/w0/settings".into(), true, false));
        app.update(cx, |d, cx| {
            let p = ui::theme::LIGHT;
            let mission = d.field("Mission", "saved", 4, p, cx);
            let name = d.field("Name", "shop", 1, p, cx);
            d.work.set("icon", "a");
            d.work.set("color", "red");
            let sent = d.work.snapshot(cx);
            mission.update(cx, |e, cx| e.set_value("typed since", cx));
            d.work.set("color", "blue");
            d.work.clear_sent(&sent, cx);
            assert_eq!(d.work.value("Mission", cx), "typed since");
            assert_eq!((d.work.get("icon"), d.work.get("color")), ("", "blue"));
            // What was sent starts over from the saved text.
            assert_ne!(d.field("Name", "store", 1, p, cx), name);
            assert_eq!(d.work.value("Name", cx), "store");
        });
    }
}

#[gpui::test]
fn merged_workspace_preserves_form_fields_files_and_target(cx: &mut gpui::TestAppContext) {
    let app = cx.new(|_| Desktop::new("/workspaces/a/tasks/new".into(), true, false));
    app.update(cx, |d, cx| {
        d.work.route = "/workspaces/b/tasks/new".into();
        d.field("Instructions", "other", 3, theme::LIGHT, cx);
        d.work.set("target", "b");
        d.work
            .files
            .insert(d.work.route.clone(), vec![Upload::File("first.txt".into())]);
        d.work.route = d.path.clone();
        d.field("Instructions", "draft", 3, theme::LIGHT, cx);
        d.work
            .files
            .insert(d.path.clone(), vec![Upload::File("file.txt".into())]);
        d.work.set("target", "a");
        d.work
            .originals
            .insert(d.path.clone(), json!({"title":"before"}));
        assert!(d.merge_workspace("a", "b", cx));
        d.work.route = d.path.clone();
        assert_eq!(d.work.value("Instructions", cx), "other\n\ndraft");
        assert_eq!(d.work.get("target"), "b");
        assert_eq!(d.work.files[&d.path][0].name(), "first.txt");
        assert_eq!(d.work.files[&d.path][1].name(), "file.txt");
        assert_eq!(d.work.originals[&d.path]["title"], "before");
    });
}
