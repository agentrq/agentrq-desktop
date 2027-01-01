// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Route-local account state, dropped on navigation or profile switch.
use crate::shell::Desktop;
use gpui::{Context, Div, FontWeight, Role, WeakEntity, Window, div, rgb};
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
pub(crate) use request;
pub(crate) type Draw = fn(&mut Page, &mut Context<Page>) -> Div;
pub(crate) struct ProjectKey(pub String);
impl gpui::EventEmitter<ProjectKey> for Desktop {}
pub(crate) struct TeamChanged(pub String);
impl gpui::EventEmitter<TeamChanged> for Desktop {}

type SubmitProject = std::rc::Rc<dyn Fn(&mut Page, &mut Context<Page>)>;
pub(crate) struct Page {
    project_submit: Option<SubmitProject>,
    pub(super) issue_handles: std::collections::HashMap<String, gpui::FocusHandle>,
    pub(super) project_menu: Option<super::team_project::ProjectMenu>,
    pub(super) property_fields:
        std::collections::HashMap<&'static str, super::team_project::PropertyField>,
    scroll: gpui::ScrollHandle,
    pub sections: ui::virtual_list::Sections,
    pub(super) team_changed: bool,
    pub(super) watching_team: bool,
    subscribed: bool,
    desktop: WeakEntity<Desktop>,
    draw: Draw,
    pub p: Palette,
    pub dark: bool,
    pub small: bool,
    pub(super) compact: bool,
    pub(super) project_layout: super::team_project::Layout,
    pub(super) tight: bool,
    pub(super) team_dialog: std::cell::Cell<Option<&'static str>>,
    pub(super) question: std::cell::Cell<Option<(&'static str, Div)>>,
    dialog_focus: Option<(gpui::FocusHandle, Option<gpui::FocusHandle>)>,
    pub path: String,
    pub profile: String,
    pub demo: bool,
    pub data: Value,
    pub upload_bytes: Option<std::sync::Arc<Vec<u8>>>,
    pub error: String,
    pub message: String,
    pub busy: bool,
    pub pending_label: Option<&'static str>,
    pub mode: String,
    pub agent_panel: Option<gpui::Entity<crate::agent_picker::Picker>>,
    pub fields: std::collections::HashMap<String, gpui::Entity<ui::editor::Editor>>,
    pub(super) selects: std::collections::HashMap<String, gpui::Entity<ui::forms::Select>>,
    pub choices: std::collections::HashMap<String, String>,
    // Base values allow a fresh read to update untouched controls while
    // retaining a local edit and showing the remote value alongside it.
    originals: std::collections::HashMap<String, String>,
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
    // Keep the newly issued secret in this entity through the create → detail
    // transition. Neither history nor a deep link carries a signing key.
    let webhook = super::webhooks::selected(path) && crate::router::resolve(path).main == "V034";
    let key = if webhook {
        path.split('?').next().unwrap_or(path)
    } else {
        path
    };
    let view = window.use_keyed_state(format!("account-{profile}-{key}"), cx, |_, cx| {
        if !demo && crate::router::resolve(path).main == "V005" {
            super::account_settings::watch_settings(cx);
        }
        Page::new(desktop.clone(), draw, path, profile, demo, dark)
    });
    let owner = cx.entity();
    view.update(cx, |page, cx| {
        if page.path != path {
            *page = Page::new(desktop.clone(), draw, path, profile, demo, dark);
        }
        if !page.subscribed && !team_path(path).is_empty() {
            page.subscribed = true;
            cx.subscribe(&owner, |p, _, event: &ProjectKey, cx| {
                if !p.mode.is_empty() || p.busy {
                    return;
                }
                match (crate::router::resolve(&p.path).main, event.0.as_str()) {
                    ("AV006", "c") => p.set_mode("create"),
                    ("AV005", "c") if p.query("tab") == "issues" => p.set_mode("issue"),
                    ("AV004", "s") => p.set_mode("work"),
                    ("AV006" | "AV005", "/") if p.fields.contains_key("q") => {
                        p.choices.insert("focus-search".into(), String::new());
                    }
                    _ => return,
                }
                cx.notify()
            })
            .detach();
            cx.subscribe(&owner, |p, _, change: &TeamChanged, cx| {
                if change.0 == p.segment(2) {
                    p.team_changed = true;
                    cx.notify();
                }
            })
            .detach();
        }
        if page.data["gone"] == true && !owner.read(cx).account_panel_open() {
            page.data["gone"] = Value::Null;
            page.data["returned"] = json!(true);
            cx.notify();
        }
        page.dark = dark;
        page.p = theme::palette(dark);
        page.compact = window.viewport_size().width < px(1024.);
        page.tight = window.viewport_size().width < px(640.);
        page.small = window.viewport_size().width < px(768.);
    });
    div()
        .when_else(webhook, |d| d.w_full().flex_none(), |d| d.size_full())
        .child(view)
}
impl Page {
    pub(super) fn avatar(
        &self,
        person: &serde_json::Value,
        size: f32,
        cx: &Context<Self>,
    ) -> gpui::Stateful<Div> {
        let name = person["name"]
            .as_str()
            .filter(|n| !n.is_empty())
            .or_else(|| person["email"].as_str())
            .unwrap_or("?");
        let picture = person["picture"]
            .as_str()
            .and_then(|url| self.desktop.upgrade()?.read(cx).picture(url));
        ui::rows::avatar(name, self.p, size, picture)
    }

    pub(crate) fn new(
        desktop: WeakEntity<Desktop>,
        draw: Draw,
        path: &str,
        profile: &str,
        demo: bool,
        dark: bool,
    ) -> Self {
        Page {
            sections: Default::default(),
            scroll: Default::default(),
            team_changed: false,
            watching_team: false,
            subscribed: false,
            desktop,
            draw,
            p: theme::LIGHT,
            dark,
            small: false,
            compact: false,
            project_layout: Default::default(),
            tight: false,
            team_dialog: Default::default(),
            question: Default::default(),
            project_submit: None,
            issue_handles: Default::default(),
            project_menu: None,
            property_fields: Default::default(),
            dialog_focus: None,
            path: path.to_owned(),
            profile: profile.to_owned(),
            demo,
            data: json!({}),
            upload_bytes: None,
            error: String::new(),
            message: String::new(),
            busy: false,
            pending_label: None,
            mode: String::new(),
            fields: Default::default(),
            agent_panel: None,
            selects: Default::default(),
            choices: Default::default(),
            originals: Default::default(),
            serial: Default::default(),
        }
    }
}
impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.serial.set(0);
        if self.choices.remove("focus-search").is_some()
            && let Some(field) = self.fields.get("q")
        {
            use gpui::Focusable;
            window.focus(&field.focus_handle(cx), cx);
        }
        if self.team_changed
            && !self.busy
            && self.error.is_empty()
            && self.mode.is_empty()
            && self.data["detailConflict"] != true
            && !self.choices.contains_key("skill-delete")
            && !(self.choices.contains_key("skill")
                && (self.edited("content", cx) || self.edited("path", cx)))
        {
            self.reload_team();
        }
        if self.path == "account-menu" {
            return (self.draw)(self, cx);
        }
        let id = crate::router::resolve(&self.path).main;
        if id == "AV001" && !self.demo && !cx.has_global::<terminal::SessionClient>() {
            self.data["public"] = json!(true);
        } else if !matches!(id, "V019" | "V015" | "V002" | "V016") {
            let demo = if self.demo && self.query("demo") == "core" {
                json!({"id":"root","name":"Root"})
            } else {
                demo_user()
            };
            let Some(user) = self.read("user", demo, request!(r::get_auth_user()), cx) else {
                return self.wait(cx);
            };
            if user["license"]["locked"] == true {
                return super::license_locked::render(self, cx);
            }
            if !enabled(id, &user) {
                return super::not_found::render(self, cx);
            }
        }
        self.project_submit = None;
        let mut body = (self.draw)(self, cx);
        if id == "V005" && self.choices.remove("bind-preset-name").is_some() {
            super::account_settings::bind_preset_name(self, window, cx);
        }
        if let Some(key) = self.choices.remove("team-autofocus")
            && let Some(field) = self.fields.get(&key)
        {
            use gpui::Focusable;
            window.focus(&field.focus_handle(cx), cx);
        }
        if id == "V034" && super::webhooks::selected(&self.path) {
            super::webhooks::watch_fields(self, window, cx);
        }
        let team_title = self.team_dialog.take();
        let deleting_account =
            id == "V005" && self.mode == "delete" && self.query("tab") == "danger";
        let question = self.question.take();
        let question_title = question.as_ref().map(|(title, _)| *title);
        let modal = if let Some((_, form)) = question {
            if team_title.is_some() {
                let mode = std::mem::take(&mut self.mode);
                body = (self.draw)(self, cx);
                self.mode = mode;
            }
            Some((
                form,
                super::account_delete::dismiss as fn(&mut Page, &mut Context<Page>),
            ))
        } else if team_title.is_some() {
            // A form shares the route's data and drafts. Keep the current view
            // behind it, including its filters and scroll position.
            let mode = std::mem::take(&mut self.mode);
            let form = std::mem::replace(&mut body, (self.draw)(self, cx));
            self.mode = mode;
            Some((
                form,
                super::team_projects::dismiss as fn(&mut Page, &mut Context<Page>),
            ))
        } else if deleting_account {
            Some((
                super::account_delete::render(self, None, cx),
                super::account_delete::dismiss as fn(&mut Page, &mut Context<Page>),
            ))
        } else if self.mode == "change" && self.data["changeTitle"].is_string() {
            Some((
                super::billing::dialog(self, cx),
                super::billing::close as fn(&mut Page, &mut Context<Page>),
            ))
        } else if matches!(self.mode.as_str(), "delete-hook" | "rotate-hook") {
            Some((
                super::webhooks::dialog(self, cx),
                super::webhooks::cancel as fn(&mut Page, &mut Context<Page>),
            ))
        } else if self.mode == "person-confirm" {
            Some((
                super::account_organization::question(self, cx),
                super::account_organization::cancel as fn(&mut Page, &mut Context<Page>),
            ))
        } else {
            None
        };
        let billing_dialog = self.mode == "change" && self.data["changeTitle"].is_string();
        let confirmation = question_title.is_some()
            || deleting_account
            || billing_dialog
            || matches!(
                self.mode.as_str(),
                "person-confirm" | "rotate-hook" | "delete-hook"
            );
        let large_team_form = !confirmation
            && matches!(
                team_title,
                Some("Edit project" | "New project" | "New issue")
            );
        let top = if large_team_form {
            self.desktop
                .upgrade()
                .map_or(px(0.), |d| d.read(cx).content_top(window, cx))
        } else {
            px(0.)
        };
        let overlay = modal.map(|(content, close)| {
            let opening = self.dialog_focus.is_none();
            let (focus, _) = self
                .dialog_focus
                .get_or_insert_with(|| (cx.focus_handle(), window.focused(cx)));
            // On a cold issue the dialog mounts before the project and
            // parent choices arrive. Move focus when its editor mounts, but
            // never take it away from an editor the user has already chosen.
            if opening || focus.is_focused(window) {
                let field = team_title.filter(|_| !confirmation).and_then(|_| {
                    if self.mode == "describe" {
                        return self.fields.get("description");
                    }
                    ["name", "title", "find-doc", "url", "body"]
                        .iter()
                        .find_map(|k| self.fields.get(*k))
                });
                if let Some(field) = field {
                    use gpui::Focusable;
                    window.focus(&field.focus_handle(cx), cx);
                } else if opening {
                    window.focus(focus, cx);
                }
            }
            let overlay = div()
                .bg(gpui::rgba(0x10182899))
                .flex()
                .items_center()
                .justify_center()
                .p(px(16.))
                .when(large_team_form && self.tight, |d| {
                    d.items_start()
                        .pt((window.viewport_size().height - top) * 0.08)
                })
                .occlude()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |p, _, _, cx| {
                        close(p, cx);
                        cx.notify()
                    }),
                )
                .child({
                    let card = col()
                        .id("account-confirm")
                        .role(Role::Dialog)
                        .when_some(team_title, |d, title| d.aria_label(title))
                        .track_focus(focus)
                        .capture_key_down(cx.listener(|p, e: &gpui::KeyDownEvent, w, cx| {
                            if e.keystroke.key != "enter"
                                || p.busy
                                || p.choices.contains_key("calendar")
                                || p.choices.contains_key("menu")
                            {
                                return;
                            }
                            let Some(submit) = p.project_submit.clone() else {
                                return;
                            };
                            use gpui::Focusable;
                            let primary =
                                e.keystroke.modifiers.control || e.keystroke.modifiers.platform;
                            let field = p.fields.iter().any(|(key, editor)| {
                                (matches!(
                                    key.as_str(),
                                    "name"
                                        | "summary"
                                        | "issueKey"
                                        | "title"
                                        | "url"
                                        | "link_title"
                                ) || primary && matches!(key.as_str(), "description" | "body"))
                                    && editor.focus_handle(cx).is_focused(w)
                            });
                            if field {
                                submit(p, cx);
                                w.prevent_default();
                                cx.stop_propagation();
                                cx.notify();
                            }
                        }))
                        .on_key_down(cx.listener(move |p, e: &gpui::KeyDownEvent, _, cx| {
                            if e.keystroke.key == "escape" {
                                close(p, cx);
                                cx.stop_propagation();
                                cx.notify()
                            }
                        }))
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .max_w(px(if team_title.is_some() { 672. } else { 512. }))
                        .max_h_full()
                        .overflow_y_scroll()
                        .bg(rgb(self.p.stage))
                        .rounded(px(12.))
                        .shadow_lg()
                        .p(px(24.))
                        .when(large_team_form, |d| {
                            d.p_0()
                                .rounded(px(4.))
                                .border_1()
                                .border_color(rgb(self.p.line))
                                .w_full()
                                .max_w(px(if window.viewport_size().width >= px(1024.) {
                                    768.
                                } else {
                                    512.
                                }))
                        })
                        .when(deleting_account, |d| {
                            d.w_full()
                                .max_w(px(if self.small {
                                    448.
                                } else if self.data["subscriptions"]["subscriptions"]
                                    .as_array()
                                    .is_some_and(|s| !s.is_empty())
                                {
                                    672.
                                } else {
                                    448.
                                }))
                                .rounded(px(4.))
                                .aria_label("Delete your account?")
                        })
                        .when(confirmation, |d| {
                            d.p_0()
                                .w_full()
                                .rounded(px(4.))
                                .border_1()
                                .border_color(rgb(self.p.line))
                                .max_w(px(if deleting_account && !self.tight {
                                    512.
                                } else {
                                    448.
                                }))
                                .when_some(question_title, |d, title| d.aria_label(title))
                                .when(billing_dialog, |d| {
                                    d.aria_label(s(&self.data["changeTitle"]).to_owned())
                                })
                        })
                        .when(
                            team_title.is_some() || deleting_account || question_title.is_some(),
                            |d| {
                                d.gap(px(16.))
                                    .when(!self.error.is_empty(), |d| {
                                        d.child(
                                            line(self.error.clone(), 13., 19., 0xef4444)
                                                .id("dialog-error")
                                                .role(Role::Alert)
                                                .aria_label(self.error.clone()),
                                        )
                                    })
                                    .when(self.data["detailConflict"] == true, |d| {
                                        d.child(self.conflict_notice(cx))
                                    })
                            },
                        )
                        .child(content);
                    if billing_dialog && self.demo && self.query("demo") == "quote" {
                        card.into_any_element()
                    } else {
                        ui::overlay::dialog(card).into_any_element()
                    }
                });
            if team_title.is_some() && !confirmation && !large_team_form {
                overlay.absolute().inset_0().size_full().into_any_element()
            } else {
                // The confirmation covers the viewport even in a scrolled settings tab.
                let size = window.viewport_size();
                gpui::deferred(
                    gpui::anchored()
                        .position(gpui::point(px(0.), top))
                        .child(overlay.w(size.width).h(size.height - top)),
                )
                .with_priority(2)
                .into_any_element()
            }
        });
        if overlay.is_none()
            && let Some((_, Some(prev))) = self.dialog_focus.take()
        {
            window.focus(&prev, cx)
        }
        let webhook = id == "V034" && super::webhooks::selected(&self.path);
        col()
            .when_else(webhook, |d| d.w_full().flex_none(), |d| d.size_full())
            .when(
                !webhook
                    && !self.error.is_empty()
                    && team_title.is_none()
                    && question_title.is_none()
                    && !deleting_account
                    && !(matches!(id, "AV004" | "AV005") && self.data.get("detail").is_none()),
                |d| {
                    d.child(
                        line(self.error.clone(), 13., 19., 0xef4444)
                            .id("error")
                            .role(Role::Alert)
                            .aria_label(self.error.clone())
                            .a11y_synthetic_children(ui::rows::alert)
                            .p(px(12.)),
                    )
                },
            )
            .when(!self.message.is_empty(), |d| {
                d.child(
                    line(self.message.clone(), 13., 19., self.p.quiet)
                        .id("notice")
                        .role(Role::Status)
                        .aria_label(self.message.clone())
                        .a11y_synthetic_children(ui::rows::announce)
                        .p(px(12.)),
                )
            })
            .when(
                self.data["detailConflict"] == true && team_title.is_none(),
                |d| d.child(self.conflict_notice(cx)),
            )
            .when(
                self.team_changed && !self.busy && self.data["detailConflict"] != true,
                |d| {
                    d.child(
                        row()
                            .p(px(12.))
                            .child(
                                self.help(
                                    "Team data changed. Reload to review it with your edits.",
                                ),
                            )
                            .child(self.button("Reload", cx, |p, _, cx| {
                                if p.choices.contains_key("skill") {
                                    super::team_workspace_settings::reload_file(p, cx)
                                } else {
                                    p.reload_team()
                                }
                            })),
                    )
                },
            )
            .child(body)
            .children(overlay)
    }
}
pub(super) fn col() -> Div {
    div().flex().flex_col()
}
pub(super) fn line(s: impl Into<gpui::SharedString>, size: f32, height: f32, color: u32) -> Div {
    ui::rows::text(s, size, height, color)
}
impl Page {
    pub(super) fn refresh_workspaces(&self, cx: &mut Context<Self>) {
        let _ = self.desktop.update(cx, |d, _| {
            d.dispatch(crate::worker::Command::ReloadWorkspaces)
        });
    }
    pub fn refresh_teams(&self, cx: &mut Context<Self>) {
        let _ = self
            .desktop
            .update(cx, |d, _| d.dispatch(crate::worker::Command::Teams));
    }
    pub fn go(&self, path: &str, cx: &mut Context<Self>) {
        let _ = self.desktop.update(cx, |d, cx| {
            d.visit(path.into());
            cx.notify()
        });
    }
    pub(super) fn project_action(
        &mut self,
        label: &str,
        cx: &Context<Self>,
        submit: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Div {
        let disabled = match label {
            "Create issue" => {
                self.value("title", cx).is_empty()
                    && super::team_projects::issue_title(&self.value("description", cx)).is_none()
            }
            "Save" | "Create project" if self.fields.contains_key("name") => {
                self.value("name", cx).is_empty()
            }
            _ => false,
        };
        let disabled = disabled
            || label == "Create project"
                && self.fields.contains_key("issueKey")
                && self.value("issueKey", cx).len() != 3;
        self.form_action(label, disabled, cx, submit)
    }
    pub(super) fn form_action(
        &mut self,
        label: &str,
        disabled: bool,
        cx: &Context<Self>,
        submit: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Div {
        let action: SubmitProject = std::rc::Rc::new(submit);
        self.project_submit = (!disabled).then(|| action.clone());
        let full = self.tight && matches!(label, "Create issue" | "Create project" | "Save");
        div().flex().when(full, |d| d.w_full()).child(
            ui::forms::Action::Primary
                .render(
                    "project-submit",
                    label,
                    self.p,
                    disabled || self.busy,
                    cx.listener(move |p, _, _, cx| {
                        action(p, cx);
                        cx.notify()
                    }),
                )
                .when(full, |d| d.w_full()),
        )
    }
    pub fn button(
        &self,
        label: &str,
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Div {
        self.action(ui::forms::Action::Primary, false, label, cx, act)
    }
    pub fn action(
        &self,
        style: ui::forms::Action,
        disabled: bool,
        label: &str,
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Div {
        let index = self.serial.get();
        self.serial.set(index + 1);
        div()
            .flex()
            .max_w_full()
            .flex_shrink_0()
            .child(style.render(
                ("account-action", index),
                label,
                self.p,
                disabled || self.busy,
                cx.listener(move |this, _, w, cx| {
                    if !this.busy {
                        act(this, w, cx);
                        cx.notify()
                    }
                }),
            ))
    }
    pub fn link(&self, label: &str, path: impl Into<String>, cx: &Context<Self>) -> Div {
        let path = path.into();
        self.button(label, cx, move |this, _, cx| this.go(&path, cx))
    }
}

pub(crate) use client::{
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
pub(super) fn membership_closed(user: &Value) -> bool {
    has(user, "authn") && user["closed"]["pages"] == json!(["/settings"])
}
/// Only redirect to native, enabled recovery pages. Never treat server
/// strings as navigation targets.
pub(crate) fn landing(user: &r::AuthenticatedUser) -> Option<&'static str> {
    let has = |name: &str| user.addons.iter().flatten().any(|v| v == name);
    if user
        .additional
        .get("license")
        .is_some_and(|v| v["locked"] == true)
    {
        Some("/license-locked")
    } else if has("authn") && user.no_account.is_some() {
        Some("/no-organization")
    } else if has("authn")
        && user
            .additional
            .get("closed")
            .is_some_and(|v| v["pages"] == json!(["/settings"]))
    {
        Some("/settings")
    } else if has("stripe") && user.additional.get("closed").is_some_and(Value::is_object) {
        Some("/billing")
    } else {
        None
    }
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
    json!({"id":"kai","name":"Kai Patel","email":"kai@example.org","addons":["teams","projects","authn","stripe","webhook"],"organizationName":"Studio","organizationRole":"owner"})
}
pub(crate) fn query(path: &str, key: &str) -> String {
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
pub(crate) fn explain(error: Error) -> String {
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
        self.execute(true, work, done, cx)
    }
    fn execute<F>(
        &mut self,
        write: bool,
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
            .or_else(|| {
                if self.data["public"] != true {
                    return None;
                }
                let d = self.desktop.upgrade()?;
                Api::new(&d.read(cx).invitation_server(cx)).ok()
            })
        else {
            self.error = "Sign in again to continue.".into();
            return;
        };
        let account = s(&self.data["user"]["accountId"]).to_owned();
        self.busy = true;
        let route = self.path.clone();
        let owner = self.desktop.clone();
        let profile = self.profile.clone();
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
            if write
                && route.starts_with('/')
                && owner
                    .update(cx, |d, cx| {
                        d.report_background_save(&profile, &route, &result, cx)
                    })
                    .unwrap_or(false)
            {
                return;
            }
            let _ = view.update(cx, |page, cx| {
                if page.path != route {
                    return;
                }
                page.busy = false;
                page.pending_label = None;
                match result {
                    Ok(value) => done(page, value, cx),
                    Err(err) => page.failed(err),
                }
                cx.notify()
            });
        })
        .detach();
    }
    pub(super) fn notify(&self, text: String, cx: &mut Context<Self>) {
        let _ = self.desktop.update(cx, |app, cx| {
            app.toast = Some(text);
            cx.notify()
        });
    }
    fn conflict_notice(&self, cx: &Context<Self>) -> gpui::Stateful<Div> {
        row()
            .id("detail-conflict")
            .role(Role::Status)
            .gap(px(12.))
            .px(px(12.))
            .min_h(px(36.))
            .rounded(px(6.))
            .bg(rgb(self.p.hover))
            .child(self.help("Changed by someone else: reload to see it"))
            .child(self.button("Reload", cx, |p, _, _| p.reload_team()))
    }
    pub(super) fn reload_team(&mut self) {
        self.team_changed = false;
        self.error.clear();
        if matches!(self.mode.as_str(), "delete" | "leave")
            || ["delete-", "revoke-", "remove-", "unshare-"]
                .iter()
                .any(|prefix| self.mode.starts_with(prefix))
        {
            self.set_mode("");
        }
        self.data
            .as_object_mut()
            .unwrap()
            .retain(|k, _| k == "user");
    }
    fn failed(&mut self, error: Error) {
        if super::webhooks::selected(&self.path) && matches!(error, Error::Http(429, _)) {
            self.error = super::webhooks::THROTTLED.into();
            return;
        }
        // The invitation's error panel is only mounted after the signed-in
        // user read. Otherwise a failed user read would restart every frame.
        if self.data["user"].is_null() && self.data["public"] != true {
            self.error = explain(error);
            return;
        }
        if crate::router::resolve(&self.path).main == "AV001" {
            self.mode = if matches!(error, Error::Http(410, _)) {
                "gone"
            } else {
                "load-error"
            }
            .into();
            return;
        }
        if crate::router::resolve(&self.path).main == "AV009"
            && let Error::Http(status, body) = &error
            && let Some(title) = super::invitation_accept::refusal(*status as u16, body)
        {
            self.data["refusal"] = json!({"title":title,"status":*status,"message":explain(error)});
            return;
        }
        if matches!(&error, Error::Http(409, body) if body["conflict"] == true) {
            if matches!(crate::router::resolve(&self.path).main, "AV004" | "AV005")
                && self.data["detail"].is_object()
            {
                self.data["detailConflict"] = json!(true);
                self.error.clear();
                return;
            }
            // Fetch a fresh version and its lists. Never replay a write, or
            // carry a destructive confirmation over to the new version.
            self.reload_team();
            self.message =
                "Someone else made a change. Review the updated values before trying again.".into();
            self.error.clear();
        } else {
            self.error = explain(error);
        }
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
            // A read is not an action of the person's: "Saved" stays up while
            // the page it saved loads again.
            let said = self.message.clone();
            self.execute(
                false,
                work,
                move |page, value, _| page.data[key] = value,
                cx,
            );
            self.message = said;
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
                d.child(
                    line("Loading…", 14., 20., self.p.quiet)
                        .flex()
                        .id("account-loading")
                        .role(Role::Status)
                        .aria_label("Loading…")
                        .items_center()
                        .gap(px(8.))
                        .child(ui::motion::spinner(self.p.quiet)),
                )
            })
            .when(!self.error.is_empty(), |d| {
                d.child(
                    line(self.error.clone(), 14., 20., 0xef4444)
                        .id("load-error")
                        .role(Role::Alert)
                        .aria_label(self.error.clone())
                        .a11y_synthetic_children(ui::rows::alert),
                )
                .child(self.button("Try again", cx, |page, _, _| page.error.clear()))
                .child(self.link("Go to Tasks", "/", cx))
            })
    }
    pub fn center(&self, body: Div) -> Div {
        col().size_full().child(
            col()
                .size_full()
                .id("account-dialog")
                .map(|d| ui::scale::scroll(d, &self.scroll))
                .overflow_y_scroll()
                .p(px(16.))
                .items_center()
                .bg(rgb(if self.dark { 0x09090b } else { 0xfafafa }))
                .child(
                    self.card()
                        .my_auto()
                        .when(self.path.starts_with("/invite"), |d| d.p(px(24.)))
                        .max_w(px(448.))
                        .rounded(px(12.))
                        .child(body),
                ),
        )
    }
    pub fn card(&self) -> Div {
        col()
            .w_full()
            .flex_shrink_0()
            .gap(px(16.))
            .p(px(if self.tight { 16. } else { 32. }))
            .bg(rgb(self.p.stage))
            .border_1()
            .border_color(rgb(if self.dark { self.p.line } else { 0xf3f4f6 }))
            .rounded(px(4.))
            .shadow(ui::theme::shadow_sm())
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
        self.with_header(
            col()
                .child(self.page_title(title))
                .child(self.help(subtitle.to_owned()).mt(px(2.))),
            body,
        )
    }
    pub fn page_title(&self, title: &str) -> Div {
        ui::typography::page_title(title.to_owned(), self.small, false, self.p)
    }
    pub fn with_header(&self, header: Div, body: Div) -> Div {
        let inset = if self.compact { 24. } else { 16. };
        col()
            .size_full()
            .min_h_0()
            .when(self.compact, |d| d.pb(px(24.)))
            .child(
                col()
                    .id("account-scroll")
                    .map(|d| ui::scale::scroll(d, &self.scroll))
                    .overflow_y_scroll()
                    .size_full()
                    .pl(px(inset))
                    .pr(px(inset
                        + if self.small
                            && matches!(
                                crate::router::resolve(&self.path).main,
                                "AV016" | "AV017" | "AV004"
                            )
                        {
                            6.
                        } else {
                            0.
                        }))
                    .pt(px(inset))
                    .pb(px(80.))
                    .child(header.flex_shrink_0().mb(px(32.)))
                    .child(body.flex_shrink_0()),
            )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use ::core::prelude::v1::test;
    #[gpui::test]
    fn team_board_moves_a_card_with_the_keyboard(cx: &mut gpui::TestAppContext) {
        let (page, cx) = cx.add_window_view(|_, _| {
            Page::new(
                gpui::WeakEntity::new_invalid(),
                super::super::team_project::render,
                "/teams/red/projects/design?tab=issues&view=board",
                "p",
                true,
                false,
            )
        });
        cx.simulate_resize(gpui::size(px(1280.), px(800.)));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let handle = page.read(cx).issue_handles["i0"].clone();
            w.focus(&handle, cx);
            w.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes("shift-f10");
        cx.update(|_, cx| assert_eq!(page.read(cx).choices["moving"], "i0"));
        cx.simulate_keystrokes("end enter");
        cx.update(|_, cx| {
            let p = page.read(cx);
            assert!(!p.choices.contains_key("moving"));
            assert_eq!(p.data["issues"]["issues"][0]["status"], "rejected");
        });
    }
    #[gpui::test]
    fn team_project_forms_keep_the_view_and_close_the_innermost_menu_first(
        cx: &mut gpui::TestAppContext,
    ) {
        let (page, cx) = cx.add_window_view(|_, _| {
            Page::new(
                gpui::WeakEntity::new_invalid(),
                super::super::team_projects::render,
                "/teams/red/projects",
                "p",
                true,
                false,
            )
        });
        cx.simulate_resize(gpui::size(px(1200.), px(800.)));
        cx.update(|w, cx| {
            page.update(cx, |p, cx| {
                p.set_mode("create");
                cx.notify()
            });
            w.draw(cx).clear(cx);
            let p = page.read(cx);
            assert!(p.dialog_focus.is_some());
            assert!(p.fields.contains_key("q"));
            assert!(p.fields.contains_key("name"));
        });
        cx.simulate_keystrokes("s k y enter");
        cx.update(|w, cx| {
            page.update(cx, |p, cx| {
                assert_eq!(p.value("name", cx), "sky");
                assert!(p.message.contains("Demo mode"));
                p.choices.insert("menu".into(), "priority".into());
                cx.notify()
            });
            w.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes("escape");
        cx.update(|_, cx| assert_eq!(page.read(cx).mode, "create"));
        cx.simulate_keystrokes("escape");
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(page.read(cx).mode.is_empty());
            assert!(page.read(cx).dialog_focus.is_none());
        });
    }

    #[gpui::test]
    fn team_issue_description_opens_in_the_description_field(cx: &mut gpui::TestAppContext) {
        let (page, cx) = cx.add_window_view(|_, _| {
            let mut p = Page::new(
                gpui::WeakEntity::new_invalid(),
                super::super::team_issue::render,
                "/teams/red/issues/DES-12",
                "p",
                true,
                false,
            );
            p.set_mode("describe");
            p
        });
        cx.simulate_resize(gpui::size(px(1200.), px(800.)));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let p = page.read(cx);
            assert!(p.dialog_focus.is_some());
            use gpui::Focusable;
            assert!(p.fields["description"].focus_handle(cx).is_focused(w));
        });
        cx.simulate_keystrokes("escape");
        cx.update(|_, cx| assert!(page.read(cx).mode.is_empty()));
    }

    #[gpui::test]
    fn a_reload_keeps_the_confirmation(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        let page = cx.new(|_| {
            Page::new(
                gpui::WeakEntity::new_invalid(),
                |_, _| gpui::div(),
                "/account",
                "p",
                false,
                false,
            )
        });
        page.update(cx, |page, cx| {
            page.refresh();
            let data = page.read("x", Value::Null, |_, _| async { Ok(Value::Null) }, cx);
            assert!(data.is_none());
            assert_eq!(page.message, "Saved");
        });
    }
    #[gpui::test]
    fn failed_writes_preserve_edits_and_refresh_versions(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        let page = cx.new(|_| {
            Page::new(
                gpui::WeakEntity::new_invalid(),
                |_, _| gpui::div(),
                "/teams/t/settings",
                "p",
                false,
                false,
            )
        });
        page.update(cx, |p, cx| {
            p.data = json!({"user":{"id":"me"},"team":{"version":4},"members":[]});
            p.set_mode("edit");
            p.field("name", "Team name", "First", cx);
            p.area("description", "Description", "Old", cx);
            assert!(!p.edited("name", cx));
            assert!(!p.edited("missing", cx));
            p.fields["name"].update(cx, |e, cx| e.set_value("My draft", cx));
            assert!(p.edited("name", cx));
            for error in [
                Error::Timeout,
                Error::Http(400, json!({"error":"Rejected"})),
                Error::Http(409, json!({})),
            ] {
                p.failed(error);
                assert!(!p.error.is_empty());
                assert_eq!(p.data["team"]["version"], 4);
                assert_eq!(p.value("name", cx), "My draft");
            }
            let stale = || Error::Http(409, json!({"conflict":true,"version":5}));
            p.team_changed = true;
            p.failed(stale());
            assert!(!p.team_changed);
            assert_eq!(p.data, json!({"user":{"id":"me"}}));
            assert!(p.error.is_empty());
            assert!(!p.message.is_empty());
            assert_eq!(p.mode, "edit");
            p.field("name", "Team name", "Theirs", cx);
            p.area("description", "Description", "Remote", cx);
            assert_eq!(p.value("description", cx), "Remote");
            assert_eq!(p.value("name", cx), "My draft");
            assert_eq!(p.originals["name"], "First");
            p.set_mode("delete");
            p.field("confirm", "Confirmation", "First", cx);
            p.failed(stale());
            assert!(p.mode.is_empty());
            assert!(p.fields.is_empty());
            p.path = "/teams/t/issues/KEY-5".to_string();
            p.data["detail"] = json!({"issue":{"version":4}});
            p.set_mode("edit");
            p.failed(stale());
            assert_eq!(p.data["detailConflict"], true);
            assert_eq!(p.data["detail"]["issue"]["version"], 4);
            p.reload_team();
            assert_eq!(p.mode, "edit");
            assert!(p.data.get("detailConflict").is_none());
        })
    }
    #[test]
    fn recovery_pages() {
        let target = |v| landing(&serde_json::from_value(v).unwrap());
        let removed = json!({"addons":["authn","stripe"],"closed":{"pages":["/settings"]}});
        assert!(membership_closed(&removed));
        assert_eq!(target(removed), Some("/settings"));
        assert!(!membership_closed(&demo_user()));
        assert_eq!(target(json!({"closed":{},"noAccount":{}})), None);
        assert_eq!(
            target(json!({"addons":["stripe"],"closed":{}})),
            Some("/billing")
        );
        assert_eq!(
            target(
                json!({"addons":["authn","stripe"],"closed":{},"noAccount":{"pages":["https://example.org"]}})
            ),
            Some("/no-organization")
        );
        assert_eq!(
            target(json!({"addons":["authn"],"noAccount":{},"license":{"locked":true}})),
            Some("/license-locked")
        );
    }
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

pub(super) use ui::scale::px;
pub(super) fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(8.))
}
impl Page {
    pub fn field(&mut self, key: &str, label: &str, value: &str, cx: &mut Context<Self>) -> Div {
        self.input(key, label, value, ui::editor::Mode::Field, cx)
    }
    pub fn submit_field(
        &mut self,
        key: &str,
        label: &str,
        value: &str,
        cx: &mut Context<Self>,
        submit: fn(&mut Page, &mut Context<Page>),
    ) -> Div {
        let new = !self.fields.contains_key(key);
        let field = self.field(key, label, value, cx);
        if new {
            cx.subscribe(&self.fields[key], move |p, editor, event, cx| {
                if matches!(event, ui::editor::EditorEvent::Submit(_))
                    && !p.busy
                    && p.fields.values().any(|e| e == &editor)
                {
                    submit(p, cx);
                    cx.notify()
                }
            })
            .detach();
        }
        field
    }
    pub fn area(&mut self, key: &str, label: &str, value: &str, cx: &mut Context<Self>) -> Div {
        self.input(key, label, value, ui::editor::Mode::TextArea(6), cx)
    }
    pub(super) fn input_editor(
        &mut self,
        key: &str,
        label: &str,
        value: &str,
        mode: ui::editor::Mode,
        cx: &mut Context<Self>,
    ) -> (gpui::Entity<ui::editor::Editor>, bool) {
        let new = !self.fields.contains_key(key);
        if new {
            self.originals.insert(key.into(), value.to_owned());
        }
        let editor = self
            .fields
            .entry(key.into())
            .or_insert_with(|| {
                cx.new(|cx| {
                    let mut e = ui::editor::Editor::new(mode, label, self.p, cx);
                    e.set_value(value, cx);
                    e
                })
            })
            .clone();
        if new && key == "issueKey" {
            cx.subscribe(&editor, |_, editor, event, cx| {
                if matches!(event, ui::editor::EditorEvent::Changed) {
                    let key = super::team_settings::normalize_key(editor.read(cx).value());
                    if editor.read(cx).value() != key {
                        editor.update(cx, |e, cx| e.set_value(&key, cx));
                    }
                    cx.notify();
                }
            })
            .detach();
        }
        if new
            && matches!(
                key,
                "name"
                    | "title"
                    | "description"
                    | "confirm"
                    | "confirmation"
                    | "find-issue"
                    | "find-doc"
                    | "mission"
                    | "url"
                    | "property-search"
                    | "repo"
                    | "content"
            )
        {
            cx.subscribe(&editor, |_, _, event, cx| {
                if matches!(event, ui::editor::EditorEvent::Changed) {
                    cx.notify()
                }
            })
            .detach();
        }
        let original = self.originals.entry(key.into()).or_default();
        let conflict = editor.update(cx, |e, cx| {
            e.disabled = self.busy;
            e.error = (self.error == format!("Enter {key}.")).then(|| self.error.clone());
            e.palette = self.p;
            if *original != value {
                if e.value() == original {
                    e.set_value(value, cx);
                } else if e.value() != value {
                    return true;
                }
                *original = value.to_owned();
            }
            false
        });
        (editor, conflict)
    }
    pub(super) fn input(
        &mut self,
        key: &str,
        label: &str,
        value: &str,
        mode: ui::editor::Mode,
        cx: &mut Context<Self>,
    ) -> Div {
        let (editor, conflict) = self.input_editor(key, label, value, mode, cx);
        col()
            .min_w_0()
            .gap(px(8.))
            .child(if matches!(key, "confirm" | "confirmation") {
                line(label.to_owned(), 12., 16., self.p.quiet).font_weight(FontWeight::MEDIUM)
            } else {
                ui::typography::Style::Label.text(label.to_owned(), self.p)
            })
            .child(editor)
            .when(conflict, |d| {
                d.child(self.help(format!("Current server value · {value}")))
            })
    }
    pub(super) fn edited(&self, key: &str, cx: &Context<Self>) -> bool {
        self.fields.get(key).is_some_and(|editor| {
            self.originals
                .get(key)
                .is_some_and(|original| original != editor.read(cx).value())
        })
    }
    pub fn value(&self, key: &str, cx: &Context<Self>) -> String {
        self.fields
            .get(key)
            .map(|v| v.read(cx).value().trim().to_owned())
            .unwrap_or_default()
    }
    pub fn set_mode(&mut self, mode: &str) {
        if mode == "delete"
            && let Some(data) = self.data.as_object_mut()
        {
            data.remove("subscriptions");
            data.remove("cancelErrors");
        }
        self.mode = mode.into();
        self.project_menu = None;
        self.property_fields.clear();
        self.project_submit = None;
        self.agent_panel = None;
        self.error.clear();
        self.message.clear();
        self.choices.retain(|k, _| {
            k.starts_with("filter:") || matches!(k.as_str(), "q" | "period" | "skill" | "path")
        });
        self.selects.clear();
        self.originals.clear();
        self.fields.clear()
    }
    pub fn choose(&self, label: &str, mode: &str, cx: &Context<Self>) -> Div {
        let mode = mode.to_owned();
        let style = match mode.as_str() {
            "delete" => ui::forms::Action::QuietDanger,
            "" => ui::forms::Action::Cancel,
            _ => ui::forms::Action::Primary,
        };
        self.action(style, false, label, cx, move |p, _, _| p.set_mode(&mode))
    }
    pub fn refresh(&mut self) {
        self.team_changed = false;
        self.set_mode("");
        self.data
            .as_object_mut()
            .unwrap()
            .retain(|k, _| k == "user");
        self.message = "Saved".into();
    }
    pub fn saved(p: &mut Self, _: Value, _: &mut Context<Self>) {
        p.refresh()
    }
    pub fn copy(&self, label: &str, value: String, _cx: &Context<Self>) -> Div {
        let index = self.serial.get();
        self.serial.set(index + 1);
        let c = ui::forms::Action::Primary.colors(self.p);
        let p = Palette {
            hover: c.hover,
            ..self.p
        };
        div().flex().child(
            ui::copy::button(("account-action", index), label, value, p)
                .ink(c.ink)
                .caption(label)
                .h(px(38.))
                .px(px(20.))
                .bg(rgb(c.fill))
                .text_color(rgb(c.ink))
                .font_weight(FontWeight::SEMIBOLD),
        )
    }
    pub fn toggle(&self, key: &str, label: &str, on: bool, cx: &Context<Self>) -> Div {
        let key = key.to_owned();
        self.button(
            &format!("{} {label}", if on { "✓" } else { "○" }),
            cx,
            move |p, _, _| {
                p.choices.insert(key.clone(), (!on).to_string());
            },
        )
    }
    pub fn checked(&self, key: &str, default: bool) -> bool {
        self.choices.get(key).map_or(default, |s| s == "true")
    }
    pub fn tabs(&self, tabs: &[(&str, &str)], current: &str, body: Div, cx: &Context<Self>) -> Div {
        let mut menu = col()
            .gap(px(4.))
            .flex_shrink_0()
            .when(!self.small, |d| d.w(px(192.)));
        let path = self.path.split(['?', '#']).next().unwrap_or_default();
        for (index, &(id, name)) in tabs.iter().enumerate() {
            let active = current == id;
            let danger = id == "danger";
            let target = format!("{path}?tab={id}");
            if danger {
                menu = menu.child(div().h(px(1.)).my(px(16.)).bg(rgb(self.p.line)))
            }
            let ink = if active {
                if self.dark && !danger {
                    0x18181b
                } else {
                    0xffffff
                }
            } else if danger {
                0xfb2c36
            } else {
                self.p.quiet
            };
            let palette = self.p.on(if danger {
                ui::theme::Interaction::Danger
            } else {
                ui::theme::Interaction::Menu
            });
            let svg = super::account_icons::path(id);
            menu = menu.child(
                div()
                    .id(format!("settings-tab-{id}"))
                    .role(Role::Tab)
                    .aria_selected(active)
                    .focus_visible(move |d| d.shadow(ui::theme::ring(palette.ring, 2.)))
                    .on_key_down(ui::rows::tab_arrows(index, tabs.len()))
                    .aria_label(name.to_owned())
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .h(px(36.))
                    .gap(px(12.))
                    .px(px(16.))
                    .rounded(px(4.))
                    .when(!active, |d| {
                        d.hover(|s| s).child(ui::motion::control(palette, 4.))
                    })
                    .when(active, |d| {
                        d.bg(rgb(if danger {
                            0xe7000b
                        } else if self.dark {
                            0xffffff
                        } else {
                            self.p.ink
                        }))
                        .shadow(palette.settings_shadow())
                    })
                    .child(ui::icons::icon(
                        &format!("<path stroke-width=\"2\" d=\"{svg}\"/>"),
                        16.,
                        ink,
                    ))
                    .child(
                        div()
                            .flex()
                            .gap(px(1.))
                            .children(name.to_uppercase().chars().map(|ch| {
                                line(ch.to_string(), 10., 15., ink).font_weight(FontWeight::BOLD)
                            })),
                    )
                    .when(id == "invitations", |d| {
                        let count = list(&self.data["pending"]["invitations"]).len();
                        d.when(count > 0, |d| {
                            d.child(
                                line(count.to_string(), 10., 16., ink)
                                    .font_weight(FontWeight::BOLD)
                                    .px(px(6.))
                                    .rounded_full()
                                    .bg(gpui::rgba(0x80808033)),
                            )
                        })
                    })
                    .on_click(cx.listener(move |p, _, _, cx| p.go(&target, cx))),
            );
        }
        div()
            .flex()
            .when(self.small, |d| d.flex_col())
            .gap(px(32.))
            .child(menu)
            .child(self.card().flex_1().min_w_0().min_h(px(500.)).child(body))
    }
}

impl Page {
    pub fn required(&mut self, key: &str, cx: &Context<Self>) -> Option<String> {
        let v = self.value(key, cx);
        if v.is_empty() {
            self.error = format!("Enter {key}.");
            None
        } else {
            Some(v)
        }
    }
    pub fn confirm_with(
        &self,
        label: &str,
        id: &str,
        title: &'static str,
        message: String,
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Div {
        use ui::confirmation::{Confirmation, Variant};
        if self.mode == id {
            let key = id.to_owned();
            let variant = Variant::Danger;
            let prompt = Confirmation::new(variant, title, self.p, self.tight);
            let content = prompt.prompt(
                message,
                match label {
                    "Stop syncing" => "Stop",
                    "Unlink task" => "Unlink",
                    _ => label,
                },
                self.busy,
                cx,
                super::account_delete::dismiss,
                move |p, cx| {
                    if p.mode == key && !p.busy {
                        act(p, cx)
                    }
                },
            );
            self.question.set(Some((title, content)));
        }
        if label == "Disconnect"
            && id.starts_with("disconnect-")
            && self.query("tab") == "connections"
        {
            let id = id.to_string();
            return div().child(
                ui::rows::pressable(id.clone(), title, self.p)
                    .size(px(20.))
                    .justify_center()
                    .child(ui::icons::icon(
                        r#"<path stroke-width="2.5" d="M6 6l12 12M18 6L6 18"/>"#,
                        12.,
                        self.p.muted,
                    ))
                    .on_click(cx.listener(move |p, _, _, cx| {
                        if !p.busy {
                            p.set_mode(&id);
                            cx.notify();
                        }
                    })),
            );
        }
        if id == "leave" {
            return div().child(
                ui::forms::Action::Secondary
                    .render(
                        "leave-team",
                        label,
                        self.p,
                        self.busy,
                        cx.listener(|p, _, _, cx| {
                            p.set_mode("leave");
                            cx.notify()
                        }),
                    )
                    .when(self.small, |d| d.w_full()),
            );
        }
        self.choose(label, id, cx)
    }
}

impl Page {
    pub fn save_device(&self, prefs: Value, cx: &mut Context<Self>) {
        if !self.demo {
            let _ = self
                .desktop
                .update(cx, |d, _| d.dispatch(crate::worker::Command::Device(prefs)));
        }
    }
    pub(super) fn invitation_login(&self, token: &str, cx: &mut Context<Self>) {
        let _ = self
            .desktop
            .update(cx, |d, cx| d.invitation_login(token, cx));
    }
    pub fn sign_out(&self, cx: &mut Context<Self>) {
        let _ = self
            .desktop
            .update(cx, |d, _| d.leave(crate::worker::Command::Logout));
    }
    pub fn reload(&self, cx: &mut Context<Self>) {
        let _ = self.desktop.update(cx, |d, _| d.reload_account());
    }
    pub fn panel(&mut self, url: &str, cx: &mut Context<Self>) {
        if !url.starts_with("https://") {
            self.error = "The server did not return a secure link.".into();
            return;
        }
        let _ = self
            .desktop
            .update(cx, |d, cx| d.open_account_page(url.to_owned(), cx));
    }
    pub fn switch(p: &mut Self, reply: Value, cx: &mut Context<Self>) {
        let Some(id) = reply["accountId"].as_str().filter(|id| !id.is_empty()) else {
            p.reload(cx);
            return;
        };
        p.run(
            request!(r::post_auth_refresh_account(
                &r::PostAuthRefreshAccountBody {
                    account_id: Some(id.into()),
                    ..Default::default()
                }
            )),
            |p, _, cx| p.reload(cx),
            cx,
        )
    }
    pub fn accounts(&mut self, cx: &mut Context<Self>) -> Option<Value> {
        let role = if self.path.starts_with("/no-plan") {
            "member"
        } else {
            "admin"
        };
        let accounts = self.read("accounts",json!({"accounts":[{"role":role,"accountId":"kai","name":"Studio","founder":true}],"canCreate":true}),request!(r::get_organizations()),cx);
        if accounts.is_none()
            && !self.error.is_empty()
            && !self.error.starts_with("Could not load your accounts.")
        {
            self.error = format!("Could not load your accounts. {}", self.error);
        }
        accounts
    }
    pub fn member(&self) -> bool {
        let user = &self.data["user"];
        let id = user
            .get("accountId")
            .filter(|s| !s.is_null())
            .unwrap_or(&user["id"]);
        list(&self.data["accounts"]["accounts"])
            .iter()
            .any(|a| a["accountId"] == *id && a["role"] == "member")
    }
}

#[cfg(test)]
#[path = "account_qa.rs"]
mod qa;

pub(crate) fn team_path(path: &str) -> &str {
    let Some(rest) = path.strip_prefix("/teams/") else {
        return "";
    };
    let Some((id, _)) = rest.split_once('/') else {
        return "";
    };
    if id.is_empty() {
        return "";
    }
    &path[.."/teams/".len() + id.len()]
}

#[test]
fn team_path_excludes_unscoped_routes() {
    assert_eq!(team_path("/teams/t/issues/DES-1?tab=history"), "/teams/t");
    assert_eq!(team_path("/teams/t/settings"), "/teams/t");
    assert_eq!(team_path("/teams//tasks"), "");
    assert_eq!(team_path("/invitations"), "");
    assert_eq!(team_path("/teams/t"), "");
}

pub(crate) fn team_skill_delete_prompt(name: &str, path: &str) -> (&'static str, String) {
    if path.is_empty() {
        (
            "Delete team skill",
            format!(
                "Deletes {} for every workspace in the team.",
                if name.is_empty() { "it" } else { name }
            ),
        )
    } else {
        (
            "Delete file",
            format!(
                "Deletes {path} from {}.",
                if name.is_empty() { "the skill" } else { name }
            ),
        )
    }
}
