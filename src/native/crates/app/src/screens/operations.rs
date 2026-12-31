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
use ui::{
    editor::{Editor, EditorEvent, Mode},
    icons::icon,
    rows::{button, text},
    theme::Palette,
};

type Cx<'a> = Context<'a, Ops>;
type Row = Stateful<Div>;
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
fn identifier(raw: &str) -> Option<String> {
    let clean: String = raw
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_whitespace() { '_' } else { c })
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    (clean.starts_with(|c: char| c.is_ascii_lowercase()) && clean.len() <= 129).then_some(clean)
}
fn age(v: &Value) -> String {
    let Ok(t) = chrono::DateTime::parse_from_rfc3339(s(v)) else {
        return String::new();
    };
    let secs = (chrono::Utc::now() - t.to_utc()).num_seconds().max(0);
    match secs {
        0..60 => "now".into(),
        60..3600 => format!("{}m", secs / 60),
        3600..86400 => format!("{}h", secs / 3600),
        _ => format!("{}d", secs / 86400),
    }
}
macro_rules! save {
    ($o:expr,$cx:expr,$request:expr,$done:expr) => {{
        let req = $request;
        $o.request(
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
    path: &str,
    profile: &str,
    demo: bool,
    p: Palette,
    narrow: bool,
    w: &mut Window,
    cx: &mut Context<Desktop>,
) -> Div {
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
            error: String::new(),
            tab: match path.split_once("#").map(|(_, v)| v) {
                Some("info") => "Machine Info",
                Some("settings") => "Settings",
                Some("custom-agents") => "Custom Agents",
                Some("new-session") => "New Session",
                _ => "",
            }
            .into(),
            panel: String::new(),
            item: Value::Null,
            term: None,
            auth: false,
            drag: None,
            secrets: HashMap::new(),
            fields: HashMap::new(),
            folded: HashSet::new(),
            selected: 0,
            links: vec![],
            scroll: ScrollHandle::new(),
        };
        page.reload(cx);
        page
    });
    view.update(cx, |o, cx| {
        if o.p.stage != p.stage || o.narrow != narrow {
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
    grow().h_full().child(view)
}
struct Ops {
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
    error: String,
    tab: String,
    panel: String,
    item: Value,
    term: Option<Entity<terminal::Terminal>>,
    auth: bool,
    drag: Option<(String, Point<Pixels>, Point<Pixels>, bool)>,
    secrets: HashMap<String, (FocusHandle, String, bool)>,
    fields: HashMap<String, Entity<Editor>>,
    folded: HashSet<String>,
    selected: usize,
    links: Vec<String>,
    scroll: ScrollHandle,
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
        self.busy = true;
        let task = cx.background_executor().spawn(async move {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(run(api))
        });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |o, cx| {
                o.busy = false;
                match result {
                    Ok(data) => done(o, data, cx),
                    Err(client::api::Error::Network(_) | client::api::Error::Timeout) => {
                        o.error = "Offline. Check your connection and try again.".into()
                    }
                    Err(client::api::Error::Http(_, body)) => {
                        o.error = body["error"]["message"]
                            .as_str()
                            .or(body["error"].as_str())
                            .unwrap_or("The server refused the request.")
                            .into()
                    }
                    Err(e) => o.error = e.to_string(),
                }
                cx.notify()
            });
        })
        .detach()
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
                |o, d, _| o.data = d,
            )
        }
    }
    fn saved(&mut self, _: Value, cx: &mut Cx) {
        self.close();
        if !self.demo {
            self.reload(cx)
        }
    }
    fn go(&self, path: String, cx: &mut Cx) {
        let _ = self.owner.update(cx, |d, cx| {
            d.visit(path);
            cx.notify()
        });
    }
    fn close(&mut self) {
        self.panel.clear();
        self.secrets.clear();
        self.item = Value::Null;
        self.fields.retain(|k, _| k == "search");
        self.error.clear()
    }
    fn open(&mut self, panel: &str, item: Value) {
        self.close();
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
        button(key.into(), label.clone(), self.p, move |_, _, cx| {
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
        .child(label)
    }
    fn primary(&self, label: &str, cx: &Cx, f: impl Fn(&mut Self, &mut Cx) + 'static) -> Row {
        self.action(format!("primary-{label}"), label.to_uppercase(), cx, f)
            .bg(rgb(self.p.ink))
            .text_color(rgb(self.p.stage))
            .text_size(px(10.))
            .font_weight(FontWeight::BOLD)
            .px(px(12.))
            .rounded(px(4.))
    }
    fn link(&self, label: impl Into<String>, path: impl Into<String>, cx: &Cx) -> Row {
        let path = path.into();
        self.action(path.clone(), label, cx, move |o, cx| o.go(path.clone(), cx))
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
                    e.set_value(initial, cx);
                    e
                });
                cx.subscribe(&editor, |o, _, event, cx| {
                    if matches!(event, EditorEvent::Changed) {
                        o.selected = 0;
                        cx.notify()
                    }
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
            .child(
                text(
                    title,
                    if self.narrow { 18. } else { 24. },
                    if self.narrow { 23. } else { 30. },
                    self.p.button,
                )
                .font_weight(FontWeight::BLACK)
                .truncate(),
            )
            .child(text(sub, 12., 16., self.p.quiet).truncate())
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
    fn tabs(&self, tabs: &[&'static str], cx: &Cx) -> Div {
        let mut bar = line()
            .gap_0()
            .p(px(3.))
            .bg(rgb(self.p.hover))
            .rounded(px(6.));
        for (i, &t) in tabs.iter().enumerate() {
            let active = self.tab == t || (i == 0 && self.tab.is_empty());
            bar = bar.child(
                self.action(t, t, cx, move |o, _| {
                    o.close();
                    o.tab = t.into()
                })
                .h(px(26.))
                .when(active, |d| d.bg(rgb(self.p.stage)).shadow_sm()),
            )
        }
        bar
    }
    fn search(&mut self, what: &str, cx: &mut Cx) -> Div {
        div()
            .w(px(if self.narrow { 144. } else { 224. }))
            .child(self.field("search", &format!("Search {what}"), "", 1, cx))
    }
    fn group(&self, label: &str, n: usize, hint: &str, cx: &Cx) -> Div {
        let key = label.to_owned();
        let folded = self.folded.contains(label);
        line()
            .mt(px(16.))
            .mb(px(2.))
            .child(
                self.action(key.clone(), "", cx, move |o, _| {
                    if !o.folded.remove(&key) {
                        o.folded.insert(key.clone());
                    }
                })
                .child(icon(
                    if folded {
                        r#"<path d="m9 6 6 6-6 6"/>"#
                    } else {
                        r#"<path d="m6 9 6 6 6-6"/>"#
                    },
                    12.,
                    self.p.muted,
                ))
                .child(label.to_owned())
                .child(self.note(n.to_string())),
            )
            .child(text(hint.to_owned(), 11., 16., self.p.muted).truncate())
    }
    fn entry(&mut self, path: String, cx: &Cx) -> Row {
        self.links.push(path.clone());
        self.link("", path, cx)
            .justify_start()
            .gap(px(12.))
            .font_weight(FontWeight::NORMAL)
            .w_full()
            .h(px(40.))
            .when(self.links.len() == self.selected, |d| {
                d.bg(rgb(self.p.hover))
            })
    }
    fn delete(&self, v: &Value, cx: &Cx) -> Row {
        let item = v.clone();
        self.action(format!("delete-{}", id(v)), "", cx, move |o, _| {
            o.open("Delete", item.clone())
        })
        .aria_label("Delete")
        .w(px(32.))
        .child(icon(
            r#"<path d="M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14M10 11v6m4-6v6"/>"#,
            14.,
            self.p.muted,
        ))
    }
    fn form(
        &self,
        title: impl Into<SharedString>,
        body: Div,
        submit: &str,
        cx: &Cx,
        f: impl Fn(&mut Self, &mut Cx) + 'static,
    ) -> Div {
        self.card()
            .bg(rgb(self.p.stage))
            .child(text(title, 16., 24., self.p.ink).font_weight(FontWeight::BOLD))
            .child(body)
            .child(
                line()
                    .justify_end()
                    .child(self.action("cancel", "Cancel", cx, |o, _| o.close()))
                    .child(self.primary(submit, cx, f)),
            )
    }
    fn keys(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx) {
        let key = e.keystroke.key.as_str();
        if key == "escape" {
            self.close();
            w.focus(&self.focus, cx)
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
        } else if !self.focus.is_focused(w) {
            return;
        } else if key == "/" {
            if let Some(editor) = self.fields.get("search") {
                w.focus(&editor.focus_handle(cx), cx)
            }
        } else if key == "c" && e.keystroke.modifiers == Modifiers::default() {
            match self.key {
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
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .px(px(if self.narrow { 24. } else { 16. }))
            .pt(px(if self.narrow { 24. } else { 16. }))
            .pb(px(if self.narrow { 80. } else { 32. }));
        if terminal {
            page = page
                .px(px(if self.narrow { 8. } else { 16. }))
                .pb(px(if self.narrow { 48. } else { 16. }));
        }
        if !self.error.is_empty() {
            page = page.child(
                wrap()
                    .child(text(self.error.clone(), 13., 20., 0xef4444))
                    .child(self.action("retry", "Try again", cx, |o, cx| o.reload(cx))),
            )
        }
        if !self.data.is_null() {
            page = page.child(match self.key {
                // Draw page
                "V024" => session_terminal::render(self, cx),
                "V017" => machine_detail::render(self, cx),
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
            page = page.child(self.note("Loading…").py(px(64.)).text_center())
        }
        page
    }
}
#[cfg(test)]
mod tests {
    use super::identifier;
    #[test]
    fn names() {
        assert_eq!(identifier("Sky Scan!").as_deref(), Some("sky_scan"));
        for bad in ["", "1test", "_", "é", &"a".repeat(130)] {
            assert!(identifier(bad).is_none())
        }
    }
}

#[cfg(test)]
#[path = "operations_live.rs"]
mod live_tests;
