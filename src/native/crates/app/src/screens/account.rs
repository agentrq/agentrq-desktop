// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Route-local account state, dropped on navigation or profile switch.
use crate::shell::Desktop;
use gpui::{Context, Div, FontWeight, Role, WeakEntity, Window, div, prelude::*, px, rgb};
use ui::theme::{self, Palette};

macro_rules! request {
    ($req:expr) => {{
        let req = $req;
        move |api: Api, account: String| async move {
            let req = if account.is_empty() {
                req
            } else {
                req.account(&account)
            };
            Ok(serde_json::to_value(req.send(&api).await?)?)
        }
    }};
}
pub(super) use request;
pub(crate) type Draw = fn(&mut Page, &mut Context<Page>) -> Div;
pub(crate) struct Page {
    desktop: WeakEntity<Desktop>,
    draw: Draw,
    pub p: Palette,
    pub dark: bool,
    pub small: bool,
    pub path: String,
    pub demo: bool,
    pub data: Value,
    pub error: String,
    pub message: String,
    pub busy: bool,
    pub mode: String,
    pub fields: std::collections::HashMap<String, gpui::Entity<ui::editor::Editor>>,
    pub choices: std::collections::HashMap<String, String>,
    serial: std::cell::Cell<usize>,
}
pub(crate) fn mount(
    draw: Draw,
    path: &str,
    profile: &str,
    demo: bool,
    dark: bool,
    window: &mut Window,
    cx: &mut Context<Desktop>,
) -> Div {
    let desktop = cx.weak_entity();
    let view = window.use_keyed_state(format!("account-{profile}-{path}"), cx, |_, _| Page {
        desktop,
        draw,
        p: theme::LIGHT,
        dark,
        small: false,
        path: path.to_owned(),
        demo,
        data: json!({}),
        error: String::new(),
        message: String::new(),
        busy: false,
        mode: String::new(),
        fields: Default::default(),
        choices: Default::default(),
        serial: Default::default(),
    });
    view.update(cx, |page, _| {
        page.dark = dark;
        page.p = if dark { theme::DARK } else { theme::LIGHT };
        page.small = window.viewport_size().width < px(768.);
    });
    div().size_full().child(view)
}
impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.serial.set(0);
        let id = crate::router::resolve(&self.path).main;
        if !matches!(id, "V019" | "V015" | "V002" | "V016") {
            let Some(user) = self.read("user", demo_user(), request!(r::get_auth_user()), cx)
            else {
                return self.wait(cx);
            };
            if user["license"]["locked"] == true {
                return super::license_locked::render(self, cx);
            }
            if !enabled(id, &user) {
                return super::not_found::render(self, cx);
            }
        }
        let body = (self.draw)(self, cx);
        col()
            .size_full()
            .when(!self.error.is_empty(), |d| {
                d.child(line(self.error.clone(), 13., 19., 0xef4444).p(px(12.)))
            })
            .when(!self.message.is_empty(), |d| {
                d.child(line(self.message.clone(), 13., 19., self.p.quiet).p(px(12.)))
            })
            .child(body)
    }
}
pub(super) fn col() -> Div {
    div().flex().flex_col()
}
pub(super) fn line(s: impl Into<gpui::SharedString>, size: f32, height: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(height))
        .text_color(rgb(color))
        .child(s.into())
}
impl Page {
    pub fn go(&self, path: &str, cx: &mut Context<Self>) {
        let _ = self.desktop.update(cx, |d, cx| {
            d.visit(path.into());
            cx.notify()
        });
    }
    pub fn button(
        &self,
        label: &str,
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Div {
        let index = self.serial.get();
        self.serial.set(index + 1);
        div().flex_shrink_0().child(
            div()
                .id(("account-action", index))
                .role(Role::Button)
                .aria_label(label.to_owned())
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .h(px(38.))
                .px(px(21.))
                .rounded(px(4.))
                .bg(rgb(self.p.accent))
                .text_color(rgb(if self.dark { 0x18181b } else { 0xffffff }))
                .text_size(px(11.))
                .line_height(px(20.))
                .font_weight(FontWeight::BLACK)
                .hover(|d| d.opacity(0.9))
                .focus_visible(|d| d.border_2().border_color(rgb(0x51a2ff)))
                .child(label.to_uppercase())
                .on_click(cx.listener(move |this, _, w, cx| {
                    act(this, w, cx);
                    cx.notify()
                })),
        )
    }
    pub fn link(&self, label: &str, path: impl Into<String>, cx: &Context<Self>) -> Div {
        let path = path.into();
        self.button(label, cx, move |this, _, cx| this.go(&path, cx))
    }
}

pub(super) use client::{
    api::{Api, Error},
    routes as r,
};
pub(super) use gpui::{Context as Ctx, Div as View, prelude::*};
pub(super) use serde_json::{Value, json};

pub fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
pub fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
pub fn has(user: &Value, addon: &str) -> bool {
    list(&user["addons"]).iter().any(|a| a == addon)
}
fn enabled(id: &str, user: &Value) -> bool {
    match id {
        "AV001" | "AV002" | "AV003" => has(user, "authn"),
        "AV004" | "AV005" | "AV006" => has(user, "teams") && has(user, "projects"),
        "AV007" | "AV008" => has(user, "stripe"),
        "AV009" | "AV010" | "AV013" | "AV016" | "AV017" => has(user, "teams"),
        _ => true,
    }
}
fn demo_user() -> Value {
    json!({"id":"kai","name":"Kai Patel","email":"kai@example.org","addons":["teams","projects","authn","stripe","webhooks"],"organizationName":"Studio","organizationRole":"owner"})
}
fn query(path: &str, key: &str) -> String {
    let search = path
        .split('#')
        .next()
        .unwrap_or_default()
        .split_once('?')
        .map_or("", |(_, q)| q);
    client::form_urlencoded::parse(search.as_bytes())
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default()
}
fn explain(error: Error) -> String {
    match error {
        Error::Http(code, body) => body
            .pointer("/error/message")
            .or_else(|| body.get("error"))
            .or_else(|| body.get("message"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Server returned HTTP {code}")),
        Error::Network(_) | Error::Timeout => {
            "Server unavailable. Check your connection and try again.".into()
        }
        other => other.to_string(),
    }
}

impl Page {
    pub fn query(&self, key: &str) -> String {
        query(&self.path, key)
    }
    pub fn segment(&self, index: usize) -> String {
        self.path
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .split('/')
            .nth(index)
            .unwrap_or_default()
            .to_owned()
    }
    pub fn run<F>(
        &mut self,
        work: impl FnOnce(Api, String) -> F + Send + 'static,
        done: impl FnOnce(&mut Self, Value, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) where
        F: Future<Output = client::api::Result<Value>> + Send + 'static,
    {
        if self.busy {
            return;
        }
        self.error.clear();
        self.message.clear();
        if self.demo {
            self.message = "Demo mode · Changes are not sent to a server.".into();
            return;
        }
        let Some(api) = cx
            .try_global::<terminal::SessionClient>()
            .map(|v| v.0.clone())
        else {
            self.error = "Sign in again to continue.".into();
            return;
        };
        let account = s(&self.data["user"]["accountId"]).to_owned();
        self.busy = true;
        cx.spawn(async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?
                        .block_on(work(api, account))
                })
                .await;
            let _ = view.update(cx, |page, cx| {
                page.busy = false;
                match result {
                    Ok(value) => done(page, value, cx),
                    Err(err) => page.error = explain(err),
                }
                cx.notify()
            });
        })
        .detach();
    }
    pub fn read<F>(
        &mut self,
        key: &str,
        demo: Value,
        work: impl FnOnce(Api, String) -> F + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Option<Value>
    where
        F: Future<Output = client::api::Result<Value>> + Send + 'static,
    {
        if self.demo && self.data.get(key).is_none() {
            self.data[key] = demo
        }
        if let Some(value) = self.data.get(key) {
            return Some(value.clone());
        }
        if self.error.is_empty() {
            let key = key.to_owned();
            self.run(work, move |page, value, _| page.data[key] = value, cx);
        }
        None
    }
    pub fn wait(&self, cx: &Context<Self>) -> Div {
        col()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(16.))
            .when(self.error.is_empty(), |d| {
                d.child(line("Loading…", 14., 20., self.p.quiet))
            })
            .when(!self.error.is_empty(), |d| {
                d.child(line(self.error.clone(), 14., 20., 0xef4444))
                    .child(self.button("Try again", cx, |page, _, _| page.error.clear()))
                    .child(self.link("Go to Tasks", "/", cx))
            })
    }
    pub fn center(&self, body: Div) -> Div {
        col()
            .size_full()
            .p(px(16.))
            .items_center()
            .justify_center()
            .bg(rgb(if self.dark { 0x09090b } else { 0xfafafa }))
            .child(self.card().max_w(px(448.)).rounded(px(12.)).child(body))
    }
    pub fn card(&self) -> Div {
        col()
            .w_full()
            .flex_shrink_0()
            .gap(px(16.))
            .p(px(if self.small { 16. } else { 32. }))
            .bg(rgb(self.p.stage))
            .border_1()
            .border_color(rgb(if self.dark { self.p.line } else { 0xf3f4f6 }))
            .rounded(px(4.))
            .shadow_sm()
    }
    pub fn title(&self, t: impl Into<gpui::SharedString>) -> Div {
        line(t, 20., 25., self.p.ink).font_weight(FontWeight::BLACK)
    }
    pub fn help(&self, t: impl Into<gpui::SharedString>) -> Div {
        line(t, 12., 16., self.p.quiet)
    }
    pub fn heading(&self, t: impl Into<gpui::SharedString>) -> Div {
        line(t, 14., 20., self.p.ink).font_weight(FontWeight::BOLD)
    }
    pub fn layout(&self, title: &str, subtitle: &str, body: Div) -> Div {
        col().size_full().min_h_0().child(
            col()
                .id("account-scroll")
                .overflow_y_scroll()
                .size_full()
                .px(px(16.))
                .pt(px(8.))
                .pb(px(80.))
                .child(
                    line(
                        title.to_owned(),
                        if self.small { 18. } else { 24. },
                        if self.small { 22.5 } else { 30. },
                        self.p.button,
                    )
                    .font_weight(FontWeight::BLACK),
                )
                .child(self.help(subtitle.to_owned()).mt(px(2.)).mb(px(32.)))
                .child(body.flex_shrink_0()),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gates() {
        for id in [
            "AV001", "AV004", "AV005", "AV006", "AV007", "AV008", "AV009", "AV010", "AV013",
            "AV016", "AV017",
        ] {
            assert!(!enabled(id, &json!({})));
            assert!(enabled(id, &demo_user()))
        }
        assert!(!enabled("AV006", &json!({"addons":["projects"]})));
        assert!(!enabled("AV004", &json!({"addons":["teams"]})));
        assert!(enabled("V005", &Value::Null))
    }
    #[test]
    fn callback_query() {
        assert_eq!(query("/auth?code=a%2Bb+c&code=x#z", "code"), "a+b c");
        assert_eq!(query("/auth#?code=x", "code"), "")
    }
    #[test]
    fn errors() {
        assert_eq!(
            explain(Error::Http(403, json!({"error":{"message":"Denied"}}))),
            "Denied"
        );
        assert_eq!(
            explain(Error::Http(404, Value::Null)),
            "Server returned HTTP 404"
        );
        assert!(explain(Error::Timeout).contains("connection"));
        assert_eq!(explain(Error::Expired), "session expired")
    }
}

impl Page {
    /// Submit a provider return exactly once during this visit. A failed
    /// exchange requires a new authorization code, never a background replay.
    pub fn callback<F>(
        &mut self,
        provider: &str,
        back: &str,
        reason: &str,
        exchange: impl FnOnce(Api, String) -> F + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Div
    where
        F: Future<Output = client::api::Result<Value>> + Send + 'static,
    {
        let failed = !reason.is_empty() || !self.error.is_empty();
        let title = if provider == "GitHub" && self.query("setup_action") == "request" {
            "Waiting for approval".into()
        } else if failed {
            format!("{provider} was not connected")
        } else {
            format!("Connecting {provider}…")
        };
        if !failed && self.mode.is_empty() {
            self.mode = "submitted".into();
            let target = back.to_owned();
            self.run(exchange, move |p, _, cx| p.go(&target, cx), cx);
        }
        self.center(
            col()
                .gap(px(20.))
                .child(self.title(title))
                .when(!reason.is_empty(), |d| {
                    d.child(line(reason.to_owned(), 14., 20., self.p.quiet))
                })
                .when(failed || self.demo, |d| {
                    d.child(self.link("Back to AgentRQ", back, cx))
                }),
        )
    }
}
