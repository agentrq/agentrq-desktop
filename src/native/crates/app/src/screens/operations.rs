// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Route-local state. Dropping a page drops its editors and disconnects its
//! completion listeners. Requests keep the API of the original signed-in profile.
use crate::shell::Desktop;
use client::{
    api::{Api, Result},
    routes::*,
};
use gpui::{prelude::*, *};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    future::Future,
};
use ui::scale::px;
use ui::{
    editor::{Editor, EditorEvent, Mode},
    icons::icon,
    rows::{button, text},
    theme::Palette,
};

pub(crate) struct SessionChanged(pub Value);
impl EventEmitter<SessionChanged> for Desktop {}

type Cx<'a> = Context<'a, Ops>;
type Row = Stateful<Div>;
const PENCIL: &str = r#"<path stroke-width="2" d="M16.862 4.487l1.687-1.688a1.875 1.875 0 112.652 2.652L10.582 16.07a4.5 4.5 0 01-1.897 1.13L6 18l.8-2.685a4.5 4.5 0 011.13-1.897l8.932-8.931z" />"#;
const BIN: &str = r#"<path stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />"#;
const PLUS: &str = r#"<path d="M12 4v16m8-8H4" stroke-width="3"/>"#;

/// Shape the examples with their surrounding prose so both wrap as one paragraph.
fn example(parts: &[(&str, bool)], size: f32, height: f32, color: u32) -> Div {
    let mut words = String::new();
    let mut runs = Vec::with_capacity(parts.len());
    for &(part, code) in parts {
        words.push_str(part);
        runs.push(gpui::TextRun {
            len: part.len(),
            font: gpui::font(if code {
                ui::fonts::system_mono()
            } else {
                ui::fonts::SANS
            }),
            color: rgb(color).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        });
    }
    div()
        .text_size(px(size))
        .line_height(px(height))
        .child(StyledText::new(words).with_runs(runs))
}

fn col() -> Div {
    div().flex().flex_col().min_w_0()
}
fn line() -> Div {
    div().flex().items_center().gap(px(8.)).min_w_0()
}
fn wrap() -> Div {
    line().flex_wrap()
}
fn grow() -> Div {
    div().flex_1().min_w_0()
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn id(v: &Value) -> String {
    s(&v["id"]).to_owned()
}
fn name(v: &Value) -> String {
    s(&v["name"]).to_owned()
}
fn count(v: &Value) -> usize {
    v.as_u64().unwrap_or_default() as usize
}
fn delete_detail(title: &str) -> String {
    let slug = title
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    format!("Are you sure you want to delete {slug}? This action cannot be undone.")
}

fn dependent_deletion(n: usize, noun: &str) -> String {
    match n {
        0 => String::new(),
        1 => format!(" Its {noun} goes with it."),
        _ => format!(" Its {n} {noun}s go with it."),
    }
}

#[std::prelude::v1::test]
fn delete_subject_and_dependents() {
    assert_eq!(
        delete_detail(" A__B.c! "),
        "Are you sure you want to delete a-b-c? This action cannot be undone."
    );
    assert_eq!(dependent_deletion(0, "step"), "");
    assert_eq!(dependent_deletion(1, "step"), " Its step goes with it.");
    assert_eq!(dependent_deletion(2, "step"), " Its 2 steps go with it.");
}

fn run_icon(status: &str, p: Palette) -> Div {
    let frame = r#"<path d="M7 1.25 12.75 7 7 12.75 1.25 7Z"/>"#;
    let (color, shape, inner) = match status {
        "ongoing" | "processing" | "routed" => (
            0x00c950,
            frame,
            r#"<path d="M7 4.75 9.25 7 7 9.25 4.75 7Z" stroke="none" fill="black"/>"#,
        ),
        "completed" | "published" => (
            0x00c950,
            "",
            r#"<mask id="m"><path d="M7 .75 13.25 7 7 13.25 .75 7Z" fill="white"/><path d="m4.9 7.1 1.5 1.4 2.7-2.9" stroke-width="1.5"/></mask><rect width="14" height="14" fill="black" mask="url(#m)"/>"#,
        ),
        "blocked" | "failed" => (
            0xfb2c36,
            "",
            r#"<path fill-rule="evenodd" fill="black" stroke="none" d="M7 .75 13.25 7 7 13.25 .75 7ZM5 6h4a1 1 0 0 1 0 2H5a1 1 0 0 1 0-2Z"/>"#,
        ),
        "rejected" => (
            0xff6467,
            frame,
            r#"<path d="m5.6 5.6 2.8 2.8m0-2.8L5.6 8.4" stroke-width="1.25"/>"#,
        ),
        "cron" => (p.muted, frame, r#"<path d="M7 4.75V7H8.75"/>"#),
        "ignored" | "duplicate" => (p.muted, frame, r#"<path d="M5 7h4"/>"#),
        _ => (p.muted, frame, ""),
    };
    let glyph = |shape: &str, inner: &str| {
        let xml = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" fill="none" stroke="black" stroke-linecap="round" stroke-linejoin="round">{shape}{inner}</svg>"#
        );
        svg()
            .data(xml.as_bytes())
            .size(px(14.))
            .flex_none()
            .text_color(rgb(color))
    };
    let mark = div().relative().flex_none().size(px(14.));
    if matches!(status, "ongoing" | "processing" | "routed") {
        mark.child(glyph(shape, "")).child(ui::motion::pulse(
            glyph("", inner).absolute().inset_0(),
            2400,
            0.45,
        ))
    } else {
        mark.child(glyph(shape, inner))
    }
}

// Issue and task groups fold independently even when the statuses match.
fn run_heading(key: &str) -> &str {
    key.strip_prefix("Issues · ").unwrap_or(key)
}

// Keep unknown statuses at the end in the order received. Within a
// status the server already returns newest first.
fn run_groups<'a>(
    items: impl Iterator<Item = &'a Value>,
    issues: bool,
    requests: bool,
) -> Vec<(String, Vec<&'a Value>)> {
    let order: &[&str] = if requests {
        &[
            "queued",
            "processing",
            "routed",
            "failed",
            "published",
            "rejected",
            "ignored",
            "duplicate",
        ]
    } else {
        &[
            "backlog",
            "notstarted",
            "ongoing",
            "blocked",
            "completed",
            "rejected",
            "cron",
            "paused",
        ]
    };
    let mut groups: Vec<(&str, Vec<&Value>)> = vec![];
    for v in items {
        let status = s(&v["status"]);
        if let Some((_, group)) = groups.iter_mut().find(|(k, _)| *k == status) {
            group.push(v)
        } else {
            groups.push((status, vec![v]))
        }
    }
    groups.sort_by_key(|(k, _)| order.iter().position(|v| v == k).unwrap_or(order.len()));
    groups
        .into_iter()
        .map(|(k, rows)| {
            let mut label = match k {
                "notstarted" => "Not started".to_owned(),
                "completed" if !issues => "Done".into(),
                "cron" if !issues => "Scheduled".into(),
                "" => "Unknown".to_owned(),
                _ => k.to_owned(),
            };
            if let Some(first) = label.get_mut(..1) {
                first.make_ascii_uppercase()
            }
            if issues {
                label = format!("Issues · {label}")
            }
            (label, rows)
        })
        .collect()
}
fn clean_identifier(raw: &str) -> String {
    raw.to_lowercase()
        .chars()
        .map(|c| if c.is_whitespace() { '_' } else { c })
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}
fn identifier(raw: &str, kind: &str) -> std::result::Result<String, String> {
    let clean = clean_identifier(raw);
    if clean.is_empty() {
        return Err(format!("Give the {kind} a name."));
    }
    if !clean.starts_with(|c: char| c.is_ascii_lowercase()) {
        return Err("Start with a letter, then use only letters, digits and underscores.".into());
    }
    if clean.len() > 129 {
        return Err("Use at most 129 characters.".into());
    }
    Ok(clean)
}
fn tipped(element: Div, key: String, tip: String) -> Row {
    element
        .id(key)
        .aria_label(tip.clone())
        .tooltip(ui::tooltip::title(tip.clone()))
}
fn updated(v: &Value) -> String {
    chrono::DateTime::parse_from_rfc3339(s(v))
        .map(|d| {
            format!(
                "Updated {}",
                d.with_timezone(&chrono::Local).format("%b %-d, %Y, %H:%M")
            )
        })
        .unwrap_or_default()
}
fn count_tip(n: usize, empty: &str, prefix: &str, noun: &str) -> String {
    if n == 0 {
        empty.into()
    } else {
        format!("{prefix}{n} {noun}{}", if n == 1 { "" } else { "s" })
    }
}
#[std::prelude::v1::test]
fn counts_and_update_labels() {
    assert_eq!(count_tip(0, "No steps yet", "", "step"), "No steps yet");
    assert_eq!(count_tip(1, "", "In ", "workflow"), "In 1 workflow");
    assert_eq!(count_tip(2, "", "", "trigger"), "2 triggers");
    assert!(updated(&Value::Null).is_empty());
    assert!(updated(&json!("2026-01-01T00:00:00Z")).starts_with("Updated "));
}
fn full_time(v: &Value) -> String {
    chrono::DateTime::parse_from_rfc3339(s(v))
        .map(|time| {
            time.with_timezone(&chrono::Local)
                .format("%a, %b %-d, %Y, %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}
#[std::prelude::v1::test]
fn dates_show_local_time_only_when_valid() {
    assert!(full_time(&Value::Null).is_empty());
    assert!(full_time(&json!("2026-05-07T12:34:00Z")).contains("2026, "));
}
fn age(v: &Value) -> String {
    let Ok(t) = chrono::DateTime::parse_from_rfc3339(s(v)) else {
        return String::new();
    };
    let secs = (chrono::Utc::now() - t.to_utc()).num_seconds().max(0);
    elapsed_label(secs)
}
fn elapsed_label(secs: i64) -> String {
    match secs {
        ..60 => "now".into(),
        60..3600 => format!("{}m ago", secs / 60),
        3600..86400 => format!("{}h ago", secs / 3600),
        _ => format!("{}d ago", secs / 86400),
    }
}
#[std::prelude::v1::test]
fn short_age_boundaries() {
    for (secs, label) in [
        (59, "now"),
        (60, "1m ago"),
        (3599, "59m ago"),
        (3600, "1h ago"),
        (86400, "1d ago"),
    ] {
        assert_eq!(elapsed_label(secs), label);
    }
}
fn request_error(body: &Value) -> String {
    let error = &body["error"];
    let msg = error["message"]
        .as_str()
        .or(error.as_str())
        .unwrap_or("The server refused the request.");
    match error["line"].as_u64() {
        Some(n) if n > 0 => format!("Line {n}: {msg}"),
        _ => msg.to_owned(),
    }
}
#[std::prelude::v1::test]
fn line_errors_keep_the_server_message() {
    assert_eq!(
        request_error(&json!({"error":{"line":4,"message":"Indent"}})),
        "Line 4: Indent"
    );
    assert_eq!(request_error(&json!({"error":"Conflict"})), "Conflict");
    assert_eq!(
        request_error(&Value::Null),
        "The server refused the request."
    );
}
macro_rules! save {
    ($o:expr,$cx:expr,$request:expr,$done:expr) => {{
        let req = $request;
        $o.execute(
            true,
            $cx,
            move |api| async move { Ok(json!(req.send(&api).await?)) },
            $done,
        );
    }};
}
// Screen modules
#[path = "event_detail.rs"]
mod event_detail;
#[path = "events.rs"]
mod events;
#[path = "hook_new.rs"]
mod hook_new;
#[path = "hook_registration.rs"]
mod hook_registration;
#[path = "hooks.rs"]
mod hooks;
#[path = "machine_detail.rs"]
mod machine_detail;
pub(crate) use machine_detail::version_at_least;
#[path = "machines.rs"]
mod machines;
#[path = "session_terminal.rs"]
mod session_terminal;
#[path = "workflow_detail.rs"]
mod workflow_detail;
#[path = "workflows.rs"]
mod workflows;

pub(crate) fn page(
    key: &'static str,
    handoff: Option<(String, String)>,
    signing_in: Option<(Entity<crate::agent_picker::Picker>, bool)>,
    path: &str,
    profile: &str,
    demo: bool,
    p: Palette,
    narrow: bool,
    w: &mut Window,
    cx: &mut Context<Desktop>,
) -> Div {
    let narrow = if matches!(key, "V017" | "V018") {
        ui::scale::units(w.viewport_size().width) < 768.
    } else {
        narrow
    };
    let owner = cx.weak_entity();
    let api = (!demo)
        .then(|| {
            cx.try_global::<terminal::SessionClient>()
                .map(|a| a.0.clone())
        })
        .flatten();
    let id = path
        .split(['?', '#'])
        .next()
        .unwrap()
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap()
        .to_owned();
    let view = w.use_keyed_state(format!("ops/{profile}/{path}"), cx, |w, cx| {
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        let mut page = Ops {
            profile: profile.to_owned(),
            route: path.to_owned(),
            token_url: hook_url(handoff, key, &id),
            modal: Default::default(),
            navigation: Default::default(),
            dialog_scroll: Default::default(),
            workspace_scroll: Default::default(),
            owner,
            key,
            id,
            api,
            demo,
            p,
            narrow,
            focus,
            data: Value::Null,
            busy: false,
            saving_agent: false,
            uploading: false,
            flight: Flight::default(),
            quiet: false,
            error: String::new(),
            tab: match path.split_once("#").map(|(_, v)| v) {
                Some("sessions") => "Sessions",
                Some("info") => "Machine Info",
                Some("settings") => "Settings",
                Some("custom-agents") => "Custom Agents",
                Some("new-session") => "New Session",
                _ => "",
            }
            .into(),
            picker: String::new(),
            selects: HashMap::new(),
            target: None,
            panel: String::new(),
            item: Value::Null,
            term: None,
            agent_login: None,
            auth: false,
            drag: None,
            secrets: HashMap::new(),
            fields: HashMap::new(),
            agent_panel: None,
            folded: if matches!(key, "V006" | "V029" | "V011") {
                [
                    "Done",
                    "Rejected",
                    "Issues · Completed",
                    "Issues · Rejected",
                    "Published",
                    "Ignored",
                    "Duplicate",
                ]
                .into_iter()
                .map(String::from)
                .collect()
            } else {
                HashSet::new()
            },
            stacked_graph: false,
            columns: 1,
            selected: 0,
            links: vec![],
            sections: Default::default(),
            scroll: ScrollHandle::new(),
        };
        if key=="V017" && page.tab=="New Session" && let Some((picker,consent))=signing_in
            && picker.read(cx).machine==page.id {
            let choice=picker.read(cx);
            page.item=json!({"workspaceId":choice.workspace,"agent":choice.draft.agent,"consentFor":choice.draft.agent,"consent":consent,"openSignIn":true,"spin":path.contains("?spin#"),"workspaceLaunch":path.contains("?launch#")});
            machine_detail::attach_picker(&mut page,picker,cx);
        }
        if key == "V024" && !demo && let Some(owner) = page.owner.upgrade() {
            cx.subscribe(&owner, |o, _, change: &SessionChanged, cx| {
                if session_terminal::apply_end(&mut o.data, &o.id, &change.0) {
                    cx.notify();
                }
            }).detach();
        }
        page.reload(cx);
        if demo && key=="V006" && crate::screens::account::query(path,"demo")=="target"{
            page.tab="Triggers".into();
            page.open("Trigger",json!({"assignee":"agent","showPicker":true}));
        }
        if !demo && matches!(key, "V018" | "V017" | "V024" | "V011" | "V006" | "V029" | "V007" | "V012" | "V030") {
            cx.spawn(async move |weak, cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(6))
                        .await;
                    if weak.update(cx, |o, cx| o.refresh(cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        page
    });
    view.update(cx, |o, cx| {
        if o.p.stage != p.stage || o.p.line != p.line || o.narrow != narrow {
            o.p = p;
            o.narrow = narrow;
            for field in o.fields.values() {
                field.update(cx, |e, cx| {
                    e.palette = p;
                    cx.notify()
                })
            }
            cx.notify()
        }
    });
    if view.read(cx).item["workspaceLaunch"] == true {
        col().max_h_full().child(view)
    } else {
        grow()
            .h_full()
            .when(key == "V017", |d| d.flex().flex_col())
            .child(view)
    }
}
fn hook_url(handoff: Option<(String, String)>, key: &str, id: &str) -> Option<String> {
    handoff
        .filter(|(created, url)| key == "V011" && created == id && !url.is_empty())
        .map(|(_, url)| url)
}

#[std::prelude::v1::test]
fn one_time_url_belongs_only_to_the_created_registration() {
    let url = || Some(("one".into(), "token-url".into()));
    assert_eq!(hook_url(url(), "V011", "one").as_deref(), Some("token-url"));
    assert!(hook_url(url(), "V011", "two").is_none());
    assert!(hook_url(url(), "V010", "one").is_none());
    assert!(hook_url(None, "V011", "one").is_none());
}

// Launch dialogs use a synthetic machine route while the window stays on
// the workspace or board. Their callbacks belong to the active dialog.
fn report_after_navigation(write: bool, item: &Value) -> bool {
    write && item["workspaceLaunch"] != true && item["spin"] != true
}

#[std::prelude::v1::test]
fn embedded_launch_keeps_its_completion_callback() {
    assert!(report_after_navigation(true, &Value::Null));
    assert!(!report_after_navigation(false, &Value::Null));
    for key in ["spin", "workspaceLaunch"] {
        assert!(!report_after_navigation(true, &json!({(key):true})));
    }
}

struct Ops {
    profile: String,
    route: String,
    token_url: Option<String>,
    // Collected while rendering a page, mounted outside its scroll area.
    modal: std::cell::RefCell<Option<Div>>,
    navigation: crate::shell::keyboard::Navigation,
    dialog_scroll: ScrollHandle,
    workspace_scroll: ScrollHandle,
    owner: WeakEntity<Desktop>,
    key: &'static str,
    id: String,
    api: Option<Api>,
    demo: bool,
    p: Palette,
    narrow: bool,
    focus: FocusHandle,
    data: Value,
    busy: bool,
    saving_agent: bool,
    uploading: bool,
    flight: Flight,
    // Set while `refresh` dispatches: its request must not count as `busy`.
    quiet: bool,
    error: String,
    tab: String,
    picker: String,
    selects: HashMap<String, Entity<ui::forms::Select>>,
    target: Option<Entity<event_detail::TargetPicker>>,
    panel: String,
    item: Value,
    term: Option<Entity<terminal::Terminal>>,
    agent_login: Option<machine_detail::AgentLogin>,
    auth: bool,
    drag: Option<(String, Point<Pixels>, Point<Pixels>, bool)>,
    secrets: HashMap<String, (Entity<Editor>, bool)>,
    fields: HashMap<String, Entity<Editor>>,
    agent_panel: Option<Entity<crate::agent_picker::Picker>>,
    folded: HashSet<String>,
    stacked_graph: bool,
    columns: usize,
    selected: usize,
    links: Vec<String>,
    sections: ui::virtual_list::Sections,
    scroll: ScrollHandle,
}
/// Which answers still count. A background refresh never blocks an action, and
/// its answer is dropped when an action or a reload started after it.
#[derive(Default)]
struct Flight {
    refreshing: bool,
    generation: u64,
}
impl Flight {
    fn start(&mut self, quiet: bool) -> Option<u64> {
        if quiet {
            if self.refreshing {
                return None;
            }
            self.refreshing = true;
        } else {
            self.generation += 1;
        }
        Some(self.generation)
    }
    fn finish(&mut self, quiet: bool, started: u64) -> bool {
        if quiet {
            self.refreshing = false;
        }
        !quiet || started == self.generation
    }
}
// Keep polling for newly enrolled machines and session exits. An identical
// response needs neither a replacement of the rows nor a new window frame.
fn unchanged_poll(page: &str, current: &Value, reply: &Value) -> bool {
    match page {
        "V018" => current["machines"] == reply["machines"],
        "V017" => {
            current["machine"] == reply["machine"] && current["sessions"] == reply["sessions"]
        }
        "V024" => current == reply,
        _ => false,
    }
}

#[std::prelude::v1::test]
fn unchanged_machine_polls_preserve_the_scene() {
    let list = json!({"machines":[{"id":"a"}], "enrol":{"code":"1"}});
    let detail = json!({"machine":{"id":"a"}, "sessions":[]});
    let terminal = json!({"session":{"id":"s", "status":"running"}});
    assert!(unchanged_poll(
        "V018",
        &list,
        &json!({"machines":[{"id":"a"}]})
    ));
    assert!(!unchanged_poll("V018", &list, &json!({"machines":[]})));
    assert!(unchanged_poll("V017", &detail, &detail));
    assert!(!unchanged_poll(
        "V017",
        &detail,
        &json!({"machine":{"id":"a"},"sessions":[1]})
    ));
    assert!(!unchanged_poll(
        "V017",
        &detail,
        &json!({"machine":{"id":"b"},"sessions":[]})
    ));
    assert!(unchanged_poll("V024", &terminal, &terminal));
    assert!(!unchanged_poll("V024", &terminal, &json!({"session":null})));
    assert!(!unchanged_poll("V011", &list, &list));
}

// The text editor owns its opened version until Save or Discard. Runs
// have a separate, cheaper refresh which also preserves delivery pagination.
fn can_refresh_tab(page: &str, tab: &str, dirty: bool) -> bool {
    !dirty && tab != "Runs" && !(page == "V029" && tab == "Text")
}

#[std::prelude::v1::test]
fn refresh_skips_versioned_editors_and_run_pages() {
    assert!(!can_refresh_tab("V029", "Text", false));
    assert!(!can_refresh_tab("V029", "Graph", true));
    assert!(!can_refresh_tab("V011", "Runs", false));
    for (page, tab) in [
        ("V006", "Triggers"),
        ("V029", "Graph"),
        ("V011", "Configure"),
        ("V007", ""),
        ("V012", ""),
        ("V030", ""),
    ] {
        assert!(can_refresh_tab(page, tab, false));
    }
}
async fn load(key: &str, api: Api, id: &str) -> Result<Value> {
    match key {
        // Fetch page
        "V024" => session_terminal::load(api, id).await,
        "V017" => machine_detail::load(api, id).await,
        "V018" => machines::load(api, id).await,
        "V029" => workflow_detail::load(api, id).await,
        "V030" => workflows::load(api, id).await,
        "V011" => hook_registration::load(api, id).await,
        "V010" => hook_new::load(api, id).await,
        "V012" => hooks::load(api, id).await,
        "V006" => event_detail::load(api, id).await,
        "V007" => events::load(api, id).await,
        _ => unreachable!(),
    }
}
impl Ops {
    fn request<F: Future<Output = Result<Value>> + Send + 'static>(
        &mut self,
        cx: &mut Cx,
        run: impl FnOnce(Api) -> F + Send + 'static,
        done: impl FnOnce(&mut Self, Value, &mut Cx) + 'static,
    ) {
        self.execute(false, cx, run, done)
    }
    fn execute<F: Future<Output = Result<Value>> + Send + 'static>(
        &mut self,
        write: bool,
        cx: &mut Cx,
        run: impl FnOnce(Api) -> F + Send + 'static,
        done: impl FnOnce(&mut Self, Value, &mut Cx) + 'static,
    ) {
        let quiet = std::mem::take(&mut self.quiet);
        if self.busy {
            return;
        }
        self.error.clear();
        if self.demo {
            done(self, Value::Null, cx);
            cx.notify();
            return;
        }
        let Some(api) = self.api.clone() else {
            self.error = "Offline".into();
            return;
        };
        let Some(started) = self.flight.start(quiet) else {
            return;
        };
        self.busy = !quiet;
        // A successful mutation closes the form. Do not let a keystroke
        // after submission become an unsaved edit in the closing editor.
        if !quiet && (!self.panel.is_empty() || self.key == "V010") {
            for field in self.fields.values() {
                field.update(cx, |e, cx| {
                    e.disabled = true;
                    cx.notify()
                })
            }
        }
        let task = cx.background_executor().spawn(async move {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(run(api))
        });
        let receipt = report_after_navigation(write, &self.item)
            .then(|| (self.owner.clone(), self.profile.clone(), self.route.clone()));
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            if let Some((owner, profile, route)) = receipt
                && owner
                    .update(cx, |d, cx| {
                        d.report_background_save(&profile, &route, &result, cx)
                    })
                    .unwrap_or(false)
            {
                return;
            }
            let _ = weak.update(cx, |o, cx| {
                if !o.flight.finish(quiet, started) {
                    return;
                }
                if !quiet {
                    o.busy = false;
                    o.saving_agent = false;
                    o.uploading = false;
                    for field in o.fields.values() {
                        if field.read(cx).disabled {
                            field.update(cx, |e, cx| {
                                e.disabled = false;
                                cx.notify()
                            })
                        }
                    }
                }
                match result {
                    Ok(data) if quiet && unchanged_poll(o.key, &o.data, &data) => return,
                    Ok(data) => done(o, data, cx),
                    Err(client::api::Error::Network(_) | client::api::Error::Timeout) => {
                        o.error = "Offline. Check your connection and try again.".into()
                    }
                    Err(client::api::Error::Http(_, body)) => o.error = request_error(&body),
                    Err(e) => o.error = e.to_string(),
                }
                cx.notify()
            });
        })
        .detach()
    }
    // Refresh volatile rows only. Never overwrite an editor or request a
    // second enrolment code just because the first machine is still offline.
    fn refresh(&mut self, cx: &mut Cx) {
        if self.busy || !self.error.is_empty() || !self.panel.is_empty() || self.data.is_null() {
            return;
        }
        if self.flight.refreshing {
            return;
        }
        let key = self.id.clone();
        self.quiet = true;
        match self.key {
            "V018" => save!(self, cx, get_machines(), |o, d, cx| {
                if o.data["enrol"]["code"].is_string()
                    && let Some(new) = list(&d["machines"]).iter().find(|m| {
                        !list(&o.data["machines"])
                            .iter()
                            .any(|old| old["id"] == m["id"])
                    })
                {
                    o.go(format!("/machines/{}#info", id(new)), cx);
                    return;
                }
                o.data["machines"] = d["machines"].clone()
            }),
            "V017"
                if self.tab.is_empty()
                    || matches!(
                        self.tab.as_str(),
                        "Sessions" | "Machine Info" | "Settings" | "New Session"
                    ) =>
            {
                self.request(
                    cx,
                    move |api| async move {
                        let (m, s) = tokio::try_join!(
                            get_machines_id(&key).send(&api),
                            get_machines_id_sessions(&key).send(&api)
                        )?;
                        Ok(json!({"machine":m.machine,"sessions":s.sessions}))
                    },
                    |o, d, cx| {
                        machine_detail::update_machine(o, &d["machine"], cx);
                        o.data["sessions"] = d["sessions"].clone()
                    },
                )
            }
            "V024" if machine_detail::live(&self.data["session"]) => self.reload(cx),
            "V011" if self.tab == "Runs" && list(&self.data["deliveries"]).len() <= 50 => save!(
                self,
                cx,
                get_hooks_registrations_id_deliveries(&key).query("limit", 50),
                |o, d, _| {
                    o.data["deliveries"] = d["deliveries"].clone();
                    o.data["failed"] = json!(false)
                }
            ),
            "V006" if self.tab == "Runs" => {
                save!(self, cx, get_events_id_tasks(&key), |o, d, _| {
                    o.data["tasks"] = d["tasks"].clone();
                    o.data["runsError"] = Value::Null;
                    o.data["made"] = d["made"].clone()
                })
            }
            "V029" if self.tab == "Runs" => save!(
                self,
                cx,
                get_workflows_id_tasks(&key),
                |o, d, _| o.data["tasks"] = d["tasks"].clone()
            ),
            "V006" | "V007" | "V011" | "V012" | "V029" | "V030" if self.can_refresh_page(cx) => {
                let page = self.key;
                self.request(
                    cx,
                    move |api| async move { load(page, api, &key).await },
                    |o, mut data, cx| {
                        // A form or drag can start while the server is still answering.
                        if !o.can_refresh_page(cx) {
                            return;
                        }
                        if o.key == "V011" && list(&o.data["deliveries"]).len() > 50 {
                            data["deliveries"] = o.data["deliveries"].take();
                            data["end"] = o.data["end"].take();
                        }
                        o.data = data;
                    },
                );
            }
            _ => {}
        }
        self.quiet = false;
    }
    fn can_refresh_page(&self, cx: &App) -> bool {
        self.panel.is_empty()
            && self.drag.is_none()
            && self.error.is_empty()
            && can_refresh_tab(self.key, &self.tab, self.workflow_dirty(cx))
    }
    fn reload(&mut self, cx: &mut Cx) {
        let key = self.key;
        let id = self.id.clone();
        if self.demo {
            self.data = match key {
                // Demo page
                "V024" => session_terminal::demo(&id),
                "V017" => machine_detail::demo(&id),
                "V018" => machines::demo(&id),
                "V029" => workflow_detail::demo(&id),
                "V030" => workflows::demo(&id),
                "V011" => hook_registration::demo(&id),
                "V010" => hook_new::demo(&id),
                "V012" => hooks::demo(&id),
                "V006" => event_detail::demo(&id),
                "V007" => events::demo(&id),
                _ => unreachable!(),
            };
        } else {
            self.request(
                cx,
                move |api| async move { load(key, api, &id).await },
                |o, d, _| {
                    if o.key == "V024" {
                        session_terminal::apply_read(&mut o.data, d)
                    } else {
                        o.data = d;
                    }
                },
            )
        }
    }
    fn saved(&mut self, _: Value, cx: &mut Cx) {
        self.close();
        if !self.demo {
            self.reload(cx)
        }
    }
    fn created(&self, path: String, name: &str, cx: &mut Cx) {
        let _ = self.owner.update(cx, |d, cx| {
            d.visit(path);
            d.toast = Some(format!("Created {name}"));
            cx.notify();
        });
    }

    fn name_error(&self) -> Option<Div> {
        (!self.error.is_empty()
            && matches!(
                self.panel.as_str(),
                "New event" | "New workflow" | "Edit workflow"
            ))
        .then(|| text(self.error.clone(), 12., 18., 0xe7000b).whitespace_normal())
    }

    fn notice(&self, message: impl Into<String>, cx: &mut Cx) {
        let _ = self.owner.update(cx, |d, cx| {
            d.toast = Some(message.into());
            cx.notify()
        });
    }
    fn go(&self, path: String, cx: &mut Cx) {
        let _ = self.owner.update(cx, |d, cx| {
            d.visit(path);
            cx.notify()
        });
    }
    fn close(&mut self) {
        if self.panel == "Sign in" && self.key == "V017" {
            machine_detail::close_login(self);
            return;
        }
        if self.panel == "Remove custom agent" {
            machine_detail::dismiss_removal(self);
            return;
        }
        self.agent_panel = None;
        self.target = None;
        self.agent_login = None;
        self.picker.clear();
        self.selects.clear();
        self.panel.clear();
        self.secrets.clear();
        self.item = Value::Null;
        self.fields
            .retain(|k, _| k == "search" || k == "issue-search");
        self.error.clear()
    }
    fn open(&mut self, panel: &str, item: Value) {
        self.close();
        self.dialog_scroll = Default::default();
        self.panel = panel.into();
        self.item = item
    }
    fn action(
        &self,
        key: impl Into<String>,
        label: impl Into<String>,
        cx: &Cx,
        f: impl Fn(&mut Self, &mut Cx) + 'static,
    ) -> Row {
        let label = label.into();
        let weak = cx.weak_entity();
        let key = key.into();
        let mut palette = self.p;
        if !self.tab.is_empty() && self.tab == key && matches!(self.key, "V006" | "V011" | "V029") {
            palette.interaction = ui::theme::Interaction::Selected;
        } else if key == "Stop" || key == "delete" || key.starts_with("delete-") {
            palette.interaction = ui::theme::Interaction::Danger;
        } else if key.starts_with("primary-")
            || (self.key == "V011" && key == "copy")
            || (self.key == "V017"
                && (self.tab == key
                    || (self.tab.is_empty() && key == "Sessions")
                    || key.starts_with("term-")))
        {
            palette.hover = if palette.stage == ui::theme::DARK.stage {
                0xe4e4e7
            } else {
                0x1e2939
            }
        }
        button(key, label.clone(), palette, move |_, _, cx| {
            cx.stop_propagation();
            let _ = weak.update(cx, |o, cx| {
                if !o.busy {
                    f(o, cx);
                    cx.notify()
                }
            });
        })
        .px(px(8.))
        .h(px(32.))
        .flex_none()
        .gap(px(6.))
        .justify_center()
        .font_weight(FontWeight::SEMIBOLD)
        .when(!label.is_empty(), |d| d.child(label))
    }
    fn primary(&self, label: &str, cx: &Cx, f: impl Fn(&mut Self, &mut Cx) + 'static) -> Row {
        let add = label.starts_with('+');
        let title = label.trim_start_matches('+').trim().to_uppercase();
        self.action(format!("primary-{label}"), "", cx, f)
            .aria_label(if title.is_empty() {
                "Create".to_owned()
            } else {
                title.clone()
            })
            .when(add, |d| d.child(icon(PLUS, 14., self.p.stage)))
            .when(add, |d| d.shadow(ui::theme::shadow_sm()))
            .when(!title.is_empty(), |d| {
                if add {
                    d.child(ui::rows::tracked(
                        &title,
                        10.,
                        1.,
                        self.p.stage,
                        FontWeight::BOLD,
                    ))
                } else {
                    d.child(title)
                }
            })
            .when(label == "+", |d| d.w(px(32.)))
            .gap(px(8.))
            .bg(rgb(self.p.ink))
            .text_color(rgb(self.p.stage))
            .text_size(px(10.))
            .font_weight(FontWeight::BOLD)
            .px(px(if label == "+" { 0. } else { 12. }))
            .rounded(px(4.))
    }
    fn link(&self, label: impl Into<String>, path: impl Into<String>, cx: &Cx) -> Row {
        let path = path.into();
        let label = label.into();
        self.action(format!("{path}-{label}"), label, cx, move |o, cx| {
            o.go(path.clone(), cx)
        })
    }
    fn field(
        &mut self,
        key: &str,
        label: &str,
        initial: &str,
        lines: u16,
        cx: &mut Cx,
    ) -> Entity<Editor> {
        self.fields
            .entry(key.into())
            .or_insert_with(|| {
                let editor = cx.new(|cx| {
                    let mut e = Editor::new(
                        if lines > 1 {
                            Mode::TextArea(lines)
                        } else {
                            Mode::Field
                        },
                        label,
                        self.p,
                        cx,
                    );
                    if key == "name" && matches!(self.panel.as_str(), "New event" | "New workflow" | "Edit workflow") {
                        e.input_filter = Some(clean_identifier);
                        e.code_face = Some(ui::fonts::system_mono());
                    }
                    if matches!(key, "search" | "issue-search") {
                        e.inline = Some(ui::editor::Inline {size:12.,weight:FontWeight::NORMAL,line:16.,height:28.});
                    }
                    if key == "workflow-text" || (key=="body" && self.panel=="Step") {
                        e.code_face = Some(ui::fonts::system_mono());
                        e.on_field();
                        let (size, line) = if key == "workflow-text" { (12., 19.5) } else { (14., 20.) };
                        e.inline = Some(ui::editor::Inline {size,weight:FontWeight::NORMAL,line,height:line*f32::from(lines)});
                    }
                    e.placeholder=match (self.panel.as_str(),key) {
                        (_, "name") if matches!(self.key,"V010"|"V011")=>Some("agentrq/agentrq CI"),
                        ("Guidelines","guide")=>Some("The commit SHA, the failing job's name and a link to its log."),
                        ("Trigger","title")=>Some("Review the latest deploy"),
                        ("Trigger","body")=>Some("Look into the failed deploy below and open a fix.\n\n{{EVENT_PAYLOAD}}"),
                        ("Step","title")=>Some("Update the changelog"),
                        ("Step","body")=>Some("What should the agent do when this fires?"),
                        ("New workflow"|"Edit workflow","description")=>Some("What this workflow does"),
                        ("New workflow"|"Edit workflow","name")=>Some("release_pipeline"),
                        _=>None,
                    };
                    e.set_value(initial, cx);
                    e
                });
                let named = key == "name";
                let machine_field = self.key == "V017" && matches!(key, "name" | "id" | "command" | "program" | "limit");
                let gateway = key == "program";
                cx.subscribe(&editor, move |o, _, event, cx| match event {
                    EditorEvent::Changed => {
                        if named && o.name_error().is_some(){o.error.clear();}
                        o.selected = 0;
                        cx.notify()
                    }
                    EditorEvent::Submit(_) if machine_field && !o.busy && !o.navigation.has_dialog() => {
                        machine_detail::submit_field(o, gateway, cx)
                    }
                    // Enter in the name sends the form, as on the web.
                    EditorEvent::Submit(_) if named && !o.busy => match o.panel.as_str() {
                        "New event" => events::create(o, cx),
                        "New workflow" | "Edit workflow" => workflows::submit(o, cx),
                        _ => {}
                    },
                    _ => {}
                })
                .detach();
                editor
            })
            .clone()
    }
    fn input(&mut self, key: &str, label: &str, initial: &str, lines: u16, cx: &mut Cx) -> Div {
        col()
            .gap(px(5.))
            .child(text(label.to_owned(), 12., 16., self.p.quiet).font_weight(FontWeight::SEMIBOLD))
            .child(self.field(key, label, initial, lines, cx))
    }
    fn val(&self, key: &str, cx: &App) -> String {
        self.fields
            .get(key)
            .map(|e| e.read(cx).value().trim().to_owned())
            .unwrap_or_default()
    }
    fn note(&self, msg: impl Into<SharedString>) -> Div {
        text(msg, 12., 18., self.p.quiet)
    }
    fn title(&self, title: impl Into<SharedString>, sub: impl Into<SharedString>) -> Div {
        col()
            .flex_1()
            .gap(px(2.))
            .mr(px(4.))
            .child(ui::typography::page_title(title, self.narrow, false, self.p).truncate())
            .child(text(sub, 12., 16., self.p.quiet).when(
                !self.narrow || matches!(self.key, "V007" | "V012" | "V030"),
                |d| d.truncate(),
            ))
    }
    fn card(&self) -> Div {
        col()
            .border_1()
            .border_color(rgb(self.p.line))
            .rounded(px(12.))
            .p(px(16.))
            .gap(px(12.))
            .flex_none()
    }
    fn detail_card(&self) -> Div {
        let dark = self.p.stage == ui::theme::DARK.stage;
        self.card().bg(rgb(self.p.stage)).border_color(rgb(if dark {
            self.p.line
        } else {
            0xf3f4f6
        }))
    }
    fn detail_heading(
        &self,
        root: &str,
        path: &str,
        title: String,
        description: &str,
        cx: &Cx,
    ) -> Div {
        let size = if self.narrow { 18. } else { 24. };
        let h = if self.narrow { 22.5 } else { 30. };
        col()
            .flex_1()
            .gap(px(4.))
            .child(
                line()
                    .gap(px(6.))
                    .h(px(h))
                    .font_weight(FontWeight::BLACK)
                    .text_size(px(size))
                    .line_height(px(h))
                    .child(
                        self.link("", path.to_owned(), cx)
                            .aria_label(root.to_owned())
                            .child(ui::rows::letterspaced(root, -size * 0.025))
                            .font_weight(FontWeight::BLACK)
                            .px_0()
                            .h(px(h))
                            .opacity(0.5),
                    )
                    .child(text("/", size, h, self.p.rail).font_weight(FontWeight::MEDIUM))
                    .child(
                        grow()
                            .font_family(ui::fonts::system_mono())
                            .font_weight(FontWeight::BLACK)
                            .truncate()
                            .child(
                                ui::rows::letterspaced(&title, -size * 0.025)
                                    .relative()
                                    .top(px(0.)),
                            ),
                    ),
            )
            .when(!description.is_empty(), |d| {
                d.child(text(description.to_owned(), 12., 16., self.p.quiet).truncate())
            })
    }
    fn switches(&self, tabs: &[&'static str], events: bool, cx: &Cx) -> Div {
        let dark = self.p.stage == ui::theme::DARK.stage;
        let mut bar = line()
            .id("page-tabs")
            .role(Role::RadioGroup)
            .aria_label(if events {
                "Events or hooks"
            } else {
                "Sections"
            })
            .gap_0()
            .p(px(if events { 3. } else { 4. }))
            .border_1()
            .border_color(rgb(self.p.line))
            .bg(rgb(if dark { 0x09090b } else { 0xf3f4f6 }))
            .rounded(px(8.))
            .flex_none();
        if self.narrow && self.key == "V017" {
            bar = bar.w_full().flex_wrap();
        }
        for (i, &t) in tabs.iter().enumerate() {
            let active = if events {
                (self.key == "V007") == (i == 0)
            } else {
                self.tab == t || (i == 0 && self.tab.is_empty())
            };
            let label = if events {
                t.to_owned()
            } else {
                t.to_uppercase()
            };
            bar = bar.child(
                self.action(t, label, cx, move |o, cx| {
                    if events {
                        o.go(if i == 0 { "/events" } else { "/events/hooks" }.into(), cx)
                    } else if !active {
                        if o.workflow_dirty(cx) {
                            if t == "Graph" {
                                o.error = "Save or discard your text changes first.".into();
                                return;
                            }
                            o.error.clear();
                        } else {
                            o.close();
                        }
                        if o.key == "V006" {
                            o.fields.remove("search");
                            o.fields.remove("issue-search");
                        }
                        o.selected = 0;
                        o.tab = t.into()
                    }
                })
                .role(Role::RadioButton)
                .aria_toggled(if active {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .on_key_down(ui::rows::tab_arrows(i, tabs.len()))
                .h(px(if events { 24. } else { 29. }))
                .min_w(px(if events {
                    75.
                } else if t == "Configure" {
                    101.
                } else if t == "Triggers" {
                    92.
                } else if self.key == "V029" && t == "Graph" {
                    77.
                } else if self.key == "V029" && t == "Text" {
                    67.
                } else {
                    70.
                }))
                .text_size(px(10.))
                .text_color(rgb(if active {
                    self.p.ink
                } else if dark {
                    self.p.muted
                } else {
                    self.p.quiet
                }))
                .when(active, |d| {
                    d.when(
                        events || matches!(self.key, "V006" | "V011" | "V029"),
                        |d| {
                            d.border_1()
                                .border_color(rgb(if dark { 0x3f3f46 } else { 0xe5e7eb }))
                        },
                    )
                    .bg(rgb(if dark { 0x27272a } else { self.p.stage }))
                    .shadow(ui::theme::shadow_sm())
                }),
            )
        }
        div().child(bar)
    }
    fn tabs(&self, tabs: &[&'static str], cx: &Cx) -> Div {
        line().child(self.switches(tabs, false, cx))
    }
    fn search(&mut self, what: &str, cx: &mut Cx) -> Div {
        self.search_field("search", what, cx)
    }
    fn search_field(&mut self, key: &'static str, what: &str, cx: &mut Cx) -> Div {
        let editor = self.field(key, &format!("Search {what}"), "", 1, cx);
        let empty = editor.read(cx).value().is_empty();
        let focus = editor.focus_handle(cx);
        let p = self.p;
        line()
            .relative()
            .gap_0()
            .h(px(32.))
            .w(px(if self.narrow { 144. } else { 224. }))
            .rounded(px(8.))
            .overflow_hidden()
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(p.line))
            .pl(px(10.))
            .child(icon(ui::icons::SEARCH, 14., p.muted))
            .child(
                grow()
                    .overflow_hidden()
                    .child(div().ml(px(8.)).child(editor)),
            )
            .when(empty, |d| {
                d.child(
                    text("Search", 12., 16., p.muted)
                        .absolute()
                        .left(px(32.))
                        .cursor_text()
                        .on_mouse_down(MouseButton::Left, move |_, w, cx| w.focus(&focus, cx)),
                )
            })
            .when(empty && !self.narrow, |d| {
                d.child(
                    text("/", 10., 14., p.muted)
                        .absolute()
                        .right(px(8.))
                        .w(px(16.))
                        .h(px(16.))
                        .text_center()
                        .border_1()
                        .border_color(rgb(p.line))
                        .rounded(px(4.)),
                )
            })
            .when(!empty, |d| {
                d.child(
                    self.action(format!("clear-{key}"), "×", cx, move |o, cx| {
                        o.fields[key].update(cx, |e, cx| e.set_value("", cx))
                    })
                    .aria_label("Clear search"),
                )
            })
    }
    fn group(&self, label: &str, n: usize, hint: &str, cx: &Cx) -> Div {
        self.group_heading(label, n, hint, None, cx)
    }
    fn group_heading(&self, label: &str, n: usize, hint: &str, mark: Option<Div>, cx: &Cx) -> Div {
        let key = label.to_owned();
        let folded = self.folded.contains(label);
        let label = run_heading(label);
        line()
            .mt(px(16.))
            .mb(px(2.))
            .child(
                self.action(key.clone(), "", cx, move |o, _| {
                    if !o.folded.remove(&key) {
                        o.folded.insert(key.clone());
                    }
                })
                .aria_label(format!("{label}, {n}"))
                .aria_expanded(!folded)
                .child(icon(
                    if folded {
                        r#"<path d="m9 6 6 6-6 6"/>"#
                    } else {
                        r#"<path stroke-width="2" d="M19 9l-7 7-7-7"/>"#
                    },
                    12.,
                    self.p.muted,
                ))
                .h(px(32.))
                .px(px(8.))
                .gap(px(8.))
                .children(mark)
                .child(
                    text(label.to_owned(), 12., 16., self.p.button)
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate(),
                )
                .child(text(n.to_string(), 12., 16., self.p.muted)),
            )
            .child(text(hint.to_owned(), 11., 16., self.p.muted).truncate())
    }
    fn compact_count(&self, n: usize, shape: &'static str) -> Div {
        line().flex_none().gap(px(3.)).when(n > 0, |r| {
            r.child(self.note(n.to_string()))
                .child(icon(shape, 14., self.p.muted))
        })
    }
    fn list_delete(&self, index: usize, v: &Value, cx: &Cx) -> Row {
        self.delete(v, cx).when(index != self.selected, |d| {
            d.opacity(0.)
                .group_hover("ops-row", |d| d.opacity(1.))
                .focus_visible(|d| d.opacity(1.))
        })
    }
    // Keep keyboard order in a separate buffer so rows can borrow their records.
    fn entry(&self, links: &mut Vec<String>, path: String, record: &Value, cx: &Cx) -> Row {
        links.push(path.clone());
        self.link("", path, cx)
            .aria_label(
                record["name"]
                    .as_str()
                    .or_else(|| record["title"].as_str())
                    .unwrap_or("Open item")
                    .to_owned(),
            )
            .group("ops-row")
            .justify_start()
            .gap(px(12.))
            .font_weight(FontWeight::NORMAL)
            .w_full()
            .h(px(40.))
            .when(links.len() == self.selected, |d| d.bg(rgb(self.p.hover)))
    }
    fn delete(&self, v: &Value, cx: &Cx) -> Row {
        self.delete_button(v, "Delete", cx)
    }
    fn delete_button(&self, v: &Value, panel: &'static str, cx: &Cx) -> Row {
        let item = v.clone();
        let label = match self.key {
            "V006" if panel == "Delete trigger" => "Delete trigger",
            "V006" | "V007" => "Delete event",
            "V029" | "V030" => "Delete workflow",
            "V011" => "Delete registration",
            "V012" => "Delete hook",
            _ => "Delete",
        };
        self.action(format!("delete-{}", id(v)), "", cx, move |o, _| {
            o.open(panel, item.clone())
        })
        .aria_label(label)
        .tooltip(ui::tooltip::title(label))
        .w(px(32.))
        .child(icon(BIN, 14., self.p.muted))
    }
    fn confirm(
        &self,
        title: impl Into<SharedString>,
        message: impl Into<SharedString>,
        submit: &str,
        cx: &Cx,
        run: impl Fn(&mut Self, &mut Cx) + 'static,
    ) -> Div {
        use ui::confirmation::{Confirmation, Variant};
        let variant = match submit {
            "Restart" | "Update" | "Rotate" => Variant::Warning,
            "Confirm" => Variant::Neutral,
            _ => Variant::Danger,
        };
        let p = self.p;
        let title = title.into();
        let mut prompt = Confirmation::new(variant, title.clone(), p, self.narrow);
        if matches!(self.panel.as_str(), "Stop" | "Restart") {
            prompt = prompt.icon(machine_detail::session_icon(
                submit,
                if submit == "Stop" { 0xe7000b } else { p.ink },
            ));
        }
        let message: SharedString = message.into();
        let body = col().child(message).when(!self.error.is_empty(), |d| {
            d.child(
                text(self.error.clone(), 13., 20., 0xef4444)
                    .id("error")
                    .role(Role::Alert)
                    .aria_label(self.error.clone()),
            )
        });
        let content = prompt.prompt(
            body,
            submit,
            self.busy,
            cx,
            |o, _| o.close(),
            move |o, cx| {
                if !o.busy {
                    run(o, cx)
                }
            },
        );
        let card = col()
            .id("modal-body")
            .role(Role::Dialog)
            .aria_label(title)
            .map(|d| ui::scale::scroll(d, &self.dialog_scroll))
            .occlude()
            .max_w(px(448.))
            .max_h_full()
            .overflow_y_scroll()
            .bg(rgb(p.stage))
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(p.line))
            .shadow(ui::theme::shadow_2xl())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(content);
        self.modal.replace(Some(
            div()
                .flex()
                .justify_center()
                .w_full()
                .max_h_full()
                .child(ui::overlay::dialog(card)),
        ));
        div()
    }

    fn form(
        &self,
        title: impl Into<SharedString>,
        body: Div,
        submit: &str,
        cx: &Cx,
        f: impl Fn(&mut Self, &mut Cx) + 'static,
    ) -> Div {
        let p = self.p;
        let title = title.into();
        let dark = p.stage == ui::theme::DARK.stage;
        let event = self.panel == "New event";
        let inset = if !self.narrow { 32. } else { 24. };
        let large = matches!(
            self.panel.as_str(),
            "New event" | "New workflow" | "Edit workflow" | "Step" | "Trigger"
        );
        let mut dialog = col()
            .id("modal-body")
            .role(Role::Dialog)
            .aria_label(title.clone())
            .map(|d| ui::scale::scroll(d, &self.dialog_scroll))
            .occlude()
            .w_full()
            .max_w(px(if large && !self.narrow && self.panel != "Step" {
                768.
            } else if large {
                512.
            } else {
                448.
            }))
            .max_h_full()
            .overflow_y_scroll()
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(4.))
            .shadow(ui::theme::shadow_2xl())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                line()
                    .flex_none()
                    .px(px(inset))
                    .pt(px(if self.narrow { 28. } else { 32. }))
                    .gap(px(16.))
                    .child(ui::typography::Style::Dialog.text(title, p).flex_1())
                    .child(
                        self.action("dismiss-form", "", cx, |o, _| o.close())
                            .aria_label("Close")
                            .when(self.narrow && self.panel == "Step", |d| d.mr(px(-10.)))
                            .child(icon(
                                r#"<path d="M6 18L18 6M6 6l12 12" stroke-width="2"/>"#,
                                16.,
                                p.muted,
                            )),
                    ),
            )
            .child(
                body.flex_none()
                    .px(px(inset))
                    .pt(px(if self.panel == "Step" { 12. } else { 8. }))
                    .pb(px(if self.narrow { 24. } else { 28. })),
            );
        if !self.error.is_empty() && self.name_error().is_none() {
            dialog = dialog.child(
                text(self.error.clone(), 13., 20., 0xef4444)
                    .px(px(24.))
                    .pb(px(16.)),
            );
        }
        self.modal.replace(Some(
            div()
                .child({
                    let card = dialog.child(
                        line()
                            .flex_none()
                            .px(px(if self.narrow { 16. } else { 20. }))
                            .gap(px(if self.narrow { 8. } else { 12. }))
                            .when(self.narrow, |d| d.flex_col_reverse().items_stretch())
                            .border_t_1()
                            .border_color(rgb(if dark { p.line } else { 0xf3f4f6 }))
                            .bg(rgb(if dark { 0x121215 } else { 0xfbfcfd }))
                            .py(px(12.))
                            .when(
                                (event
                                    || matches!(
                                        self.panel.as_str(),
                                        "Trigger" | "Guidelines" | "New workflow" | "Edit workflow"
                                    ))
                                    && !self.narrow,
                                |d| {
                                    d.child(
                                        text(
                                            if event || self.panel == "New workflow" {
                                                shortcut_hint!(
                                                    "",
                                                    enter,
                                                    " to create · Esc to cancel"
                                                )
                                            } else {
                                                shortcut_hint!(
                                                    "",
                                                    enter,
                                                    " to save · Esc to cancel"
                                                )
                                            },
                                            10.,
                                            15.,
                                            p.muted,
                                        )
                                        .flex_1(),
                                    )
                                },
                            )
                            .border_t_1()
                            .border_color(rgb(if dark { p.line } else { 0xf3f4f6 }))
                            .justify_end()
                            .child(ui::forms::Action::Cancel.render(
                                "cancel",
                                "Cancel",
                                p,
                                self.busy,
                                cx.listener(|o, _, _, cx| {
                                    o.close();
                                    cx.notify()
                                }),
                            ))
                            .child(ui::forms::Action::Primary.render(
                                "submit-form",
                                submit,
                                p,
                                self.busy,
                                cx.listener(move |o, _, _, cx| {
                                    cx.stop_propagation();
                                    if !o.busy {
                                        f(o, cx);
                                        cx.notify()
                                    }
                                }),
                            )),
                    );
                    if self.demo && self.item["showPicker"] == true {
                        card.into_any_element()
                    } else {
                        ui::overlay::dialog(card).into_any_element()
                    }
                })
                .flex()
                .justify_center()
                .w_full()
                .max_h_full(),
        ));
        div()
    }
    fn keys(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx) {
        let key = e.keystroke.key.as_str();
        if key == "tab"
            && self.navigation.has_dialog()
            && !e.keystroke.modifiers.alt
            && !e.keystroke.modifiers.platform
            && !e.keystroke.modifiers.control
        {
            self.navigation.step(e.keystroke.modifiers.shift, w, cx);
            cx.stop_propagation();
            return;
        }
        if self.busy {
            return;
        }
        if key == "enter"
            && (e.keystroke.modifiers.control || e.keystroke.modifiers.platform)
            && hook_new::registration_open(self.key, &self.panel)
        {
            hook_new::submit_registration(self, self.key == "V011", cx);
            cx.stop_propagation();
        } else if key == "escape" {
            if let Some(field) = self.fields.iter().find_map(|(name, field)| {
                (name.ends_with("search")
                    && field.focus_handle(cx).is_focused(w)
                    && !field.read(cx).value().is_empty())
                .then(|| field.clone())
            }) {
                field.update(cx, |e, cx| e.set_value("", cx));
                cx.stop_propagation();
                cx.notify();
                return;
            }
            if self.key == "V010" && self.picker.is_empty() {
                self.go("/events/hooks".into(), cx);
                cx.stop_propagation();
            } else if !self.picker.is_empty() {
                self.picker.clear()
            } else if !self.panel.is_empty() && !self.workflow_dirty(cx) {
                self.close();
            }
            if !self.navigation.has_dialog() {
                w.focus(&self.focus, cx)
            }
        } else if matches!(
            self.panel.as_str(),
            "New event" | "Trigger" | "Guidelines" | "New workflow" | "Edit workflow"
        ) && key == "enter"
            && (e.keystroke.modifiers.control || e.keystroke.modifiers.platform)
        {
            match self.panel.as_str() {
                "New workflow" | "Edit workflow" => workflows::submit(self, cx),
                "Trigger" => event_detail::save_trigger(self, cx),
                "Guidelines" => event_detail::save_guidelines(self, cx),
                _ => events::create(self, cx),
            }
        } else if !self.panel.is_empty() {
            return;
        } else if key == "down" && !self.links.is_empty() {
            self.selected = (self.selected + 1).min(self.links.len())
        } else if key == "up" {
            self.selected = self.selected.saturating_sub(1)
        } else if key == "enter" && self.selected > 0 {
            if let Some(path) = self.links.get(self.selected - 1) {
                self.go(path.clone(), cx)
            }
        } else if !self.focus.is_focused(w)
            && (!matches!(self.key, "V006" | "V007" | "V012" | "V030")
                || self
                    .fields
                    .values()
                    .any(|field| field.focus_handle(cx).is_focused(w)))
        {
            return;
        } else if key == "/" {
            if let Some(editor) = self.fields.get("search") {
                w.focus(&editor.focus_handle(cx), cx)
            }
        } else if key == "c" && e.keystroke.modifiers == Modifiers::default() {
            match self.key {
                "V006" if self.tab == "Triggers" => {
                    self.open("Trigger", json!({"assignee":"agent"}))
                }
                "V007" => self.open("New event", Value::Null),
                "V030" => self.open("New workflow", json!({})),
                "V012" => self.go("/events/hooks/new".into(), cx),
                _ => return,
            }
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify()
    }
}
impl Render for Ops {
    fn render(&mut self, window: &mut Window, cx: &mut Cx) -> impl IntoElement {
        self.stacked_graph = window.viewport_size().width < px(1024.);
        self.columns = match ui::scale::units(window.viewport_size().width) {
            w if self.key == "V017" => machine_detail::session_columns(w),
            w if w >= 1280. => 3,
            w if w >= 640. && matches!(self.key, "V010" | "V011") => 2,
            w if w >= 960. => 2,
            _ => 1,
        };
        self.links.clear();
        let terminal = self.key == "V024";
        if terminal {
            session_terminal::prepare(self, window, cx)
        }
        let mut page = col()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::keys))
            .id("operations")
            .map(|d| ui::scale::scroll(d, &self.scroll))
            .overflow_y_scroll()
            .px(px(if self.narrow { 24. } else { 16. }))
            .pt(px(if self.narrow { 24. } else { 16. }))
            .pb(px(if self.narrow { 80. } else { 32. }))
            .when(self.key == "V017", |d| {
                // The machine page reserves a 6 px scrollbar when its contents overflow.
                d.when(
                    self.scroll.max_offset().y > px(0.) && self.item["workspaceLaunch"] != true,
                    |d| d.pr(px(if self.narrow { 30. } else { 22. })),
                )
                .mb(px(if self.narrow { 24. } else { 16. }))
                .flex_1()
                .min_h_0()
            });
        if self.item["workspaceLaunch"] == true {
            page = page
                .flex_none()
                .h_auto()
                .max_h(window.viewport_size().height - px(56.))
                .p_0()
                .mb_0();
        }
        if terminal {
            page = page
                .px(px(if self.narrow { 8. } else { 16. }))
                .pb(px(if self.narrow { 48. } else { 16. }));
        }
        if !self.error.is_empty()
            && !(self.key == "V029"
                && self.tab == "Text"
                && self.fields.contains_key("workflow-text")
                && self.panel.is_empty())
        {
            page = page.child(
                wrap()
                    .when(self.data.is_null(), |d| {
                        d.child(self.note(match self.key {
                            "V007" => "The events didn't load",
                            "V030" => "The workflows didn't load",
                            _ => "",
                        }))
                    })
                    .child(
                        text(self.error.clone(), 13., 20., 0xef4444)
                            .id("operation-error")
                            .role(Role::Alert)
                            .aria_label(self.error.clone()),
                    )
                    .child(self.action("retry", "Try again", cx, |o, cx| {
                        if !o.panel.is_empty() {
                            o.error.clear()
                        } else if o.workflow_dirty(cx) {
                            o.tab = "Text".into();
                            o.error.clear()
                        } else {
                            o.reload(cx)
                        }
                    })),
            )
        }
        let focus_workspace =
            self.picker == "workspaceId" && !self.fields.contains_key("workspace-search");
        let focus_name = matches!(
            self.panel.as_str(),
            "New event" | "New workflow" | "Edit workflow"
        ) && !self.fields.contains_key("name");
        if !self.data.is_null() {
            page = page.child(match self.key {
                // Draw page
                "V024" => session_terminal::render(self, cx),
                "V017" => machine_detail::render(self, window, cx),
                "V018" => machines::render(self, cx),
                "V029" => workflow_detail::render(self, cx),
                "V030" => workflows::render(self, cx),
                "V011" => hook_registration::render(self, cx),
                "V010" => hook_new::render(self, cx),
                "V012" => hooks::render(self, cx),
                "V006" => event_detail::render(self, cx),
                "V007" => events::render(self, cx),
                _ => unreachable!(),
            })
        } else if self.busy {
            page = page.child(
                self.note(if self.key == "V018" {
                    "Loading machines…"
                } else {
                    "Loading…"
                })
                .flex()
                .items_center()
                .gap(px(8.))
                .child(ui::motion::spinner(self.p.muted))
                .py(px(64.))
                .id("operation-loading")
                .role(Role::Status)
                .aria_label("Loading…")
                .text_center(),
            )
        }
        let panel = self.modal.take();
        let scope = self.navigation.dialog(panel.is_some(), window, cx);
        if focus_workspace && let Some(editor) = self.fields.get("workspace-search") {
            window.focus(&editor.focus_handle(cx), cx);
            editor.update(cx, |e, cx| e.select_all(cx));
        }
        if focus_name && let Some(editor) = self.fields.get("name") {
            window.focus(&editor.focus_handle(cx), cx);
        }
        if let (Some(panel), Some(scope)) = (panel, scope) {
            let backdrop = div()
                .id("operation-modal")
                .track_focus(&scope)
                .occlude()
                .w(window.viewport_size().width)
                .h(window.viewport_size().height)
                .flex()
                .items_center()
                .justify_center()
                .p(px(16.))
                .when(
                    (!self.narrow || self.panel == "Step") && self.panel != "Sign in",
                    |d| d.pt(px(40.)),
                )
                .when(self.panel == "Sign in" && self.narrow, |d| {
                    d.items_start().pt(window.viewport_size().height * 0.08)
                })
                .when(
                    matches!(
                        self.panel.as_str(),
                        "Trigger" | "New event" | "New workflow" | "Edit workflow"
                    ) && self.narrow,
                    |d| {
                        d.items_start()
                            .pt(window.viewport_size().height * 0.08 + px(22.))
                    },
                )
                .bg(rgba(0x10182899))
                .on_click(cx.listener(|o, _, _, cx| {
                    if !o.busy {
                        o.close();
                        cx.notify();
                    }
                    cx.stop_propagation();
                }))
                .child(panel);
            page = page.child(
                deferred(anchored().position(point(px(0.), px(0.))).child(
                    if self.demo && self.item["showPicker"] == true {
                        backdrop.into_any_element()
                    } else {
                        ui::overlay::fade(backdrop).into_any_element()
                    },
                ))
                .with_priority(2),
            );
        }
        page
    }
}
#[cfg(test)]
mod tests {
    use super::{clean_identifier, identifier};
    #[test]
    fn run_group_order_and_stable_rows() {
        use super::{id, json, list, run_groups};
        let data = json!([{"status":"new"},{"status":"completed"},{"status":"ongoing","id":"2"},{"status":"ongoing","id":"1"},{"status":"notstarted"}]);
        let task_groups = run_groups(list(&data).iter(), false, false);
        assert_eq!(task_groups[2].0, "Done");
        let groups = run_groups(list(&data).iter(), true, false);
        assert_ne!(groups[0].0, task_groups[0].0);
        assert_eq!(
            super::run_heading(&groups[0].0),
            super::run_heading(&task_groups[0].0)
        );
        assert_eq!(
            groups.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
            [
                "Issues · Not started",
                "Issues · Ongoing",
                "Issues · Completed",
                "Issues · New"
            ]
        );
        assert_eq!(
            groups[1].1.iter().map(|v| id(v)).collect::<Vec<_>>(),
            ["2", "1"]
        );
    }

    #[test]
    fn a_refresh_yields_to_what_started_after_it() {
        let mut flight = super::Flight::default();
        let refresh = flight.start(true).unwrap();
        assert!(flight.start(true).is_none());
        let action = flight.start(false).unwrap();
        assert!(!flight.finish(true, refresh));
        assert!(flight.finish(false, action));
        let refresh = flight.start(true).unwrap();
        assert!(flight.finish(true, refresh));
    }

    #[test]
    fn names() {
        assert_eq!(identifier("Sky Scan!", "event").unwrap(), "sky_scan");
        assert_eq!(clean_identifier("Red  Sun.2"), "red__sun2");
        assert_eq!(
            identifier("", "workflow").unwrap_err(),
            "Give the workflow a name."
        );
        assert!(identifier(&"a".repeat(129), "event").is_ok());
        for bad in ["", "1test", "_", "é", &"a".repeat(130)] {
            assert!(identifier(bad, "event").is_err())
        }
    }
}

#[cfg(test)]
#[path = "operations_live.rs"]
mod live_tests;
