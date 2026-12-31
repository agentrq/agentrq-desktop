// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Sign-in and the delivery boundary for the background worker.
use super::*;
use crate::worker::{self, Command, Update};
use ui::editor::{Editor, Mode};

#[path = "screens/connection.rs"]
mod server;

#[derive(Default)]
pub(super) struct Connection {
    tx: Option<async_channel::Sender<Command>>,
    pump: Option<gpui::Task<()>>,
    address: Option<Entity<Editor>>,
    locked: bool,
    pub(super) config: Option<client::routes::GetAuthConfigReply>,
    password: String,
    secret: Option<FocusHandle>,
    busy: bool,
    pub(super) login: Option<guest::SignIn>,
    profiles: Vec<(String, String)>,
    pub signed: bool,
    pub drafts: crate::drafts::Drafts,
    pub teams: Vec<(String, String)>,
    pub team_tasks: Vec<Task>,
    pub team_id: String,
}
impl Desktop {
    pub(crate) fn dispatch(&self, cmd: Command) {
        if let Some(tx) = &self.connection.tx {
            let _ = tx.try_send(cmd);
        }
    }
    pub(super) fn connect(&mut self, p: Palette, cx: &mut Context<Self>) {
        if self.demo || self.connection.tx.is_some() {
            return;
        }
        self.connection.address = Some(cx.new(|cx| Editor::new(Mode::Field, "https://app.agentrq.com", p, cx)));
        self.connection.secret = Some(cx.focus_handle().tab_stop(true));
        let (tx, updates) = worker::start(cx.try_global::<system::Events>().cloned());
        self.connection.tx = Some(tx);
        self.connection.pump = Some(cx.spawn(async move |view, cx| {
            while let Ok(event) = updates.recv().await {
                if view
                    .update(cx, |this, cx| {
                        this.receive(event, cx);
                        cx.notify()
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }
    pub(super) fn route_changed(&mut self) {
        self.request += 1;
        self.work.leave();
        self.preview = None;
        self.trajectory = false;
        let team = self.team().trim_start_matches("/teams/").to_string();
        if team != self.connection.team_id {
            self.connection.team_id = team.clone();
            self.connection.team_tasks.clear();
            self.dispatch(Command::Team(team));
        }
        let r = router::resolve(&self.path);
        let key = if r.main == "V026" || r.chat == Some("V026") {
            Key::from_path(&self.path)
        } else {
            None
        };
        self.dispatch(Command::Open(key))
    }
    fn receive(&mut self, event: Update, cx: &mut Context<Self>) {
        match event {
            Update::Profiles(url, profiles, locked) => {
                self.connection.config = None;
                self.connection.password.clear();
                self.connection.profiles = profiles;
                self.connection.locked = locked;
                if !url.is_empty()
                    && let Some(addr) = &self.connection.address
                {
                    addr.update(cx, |e, cx| {
                        e.disabled = locked;
                        e.set_value(&url, cx)
                    });
                }
            }
            Update::Browser(login) => {
                self.close_guest(cx);
                self.connection.login = Some(login);
            }
            Update::LoginEnded(message) => {
                self.close_guest(cx);
                self.connection.busy = false;
                self.toast = message;
            }
            Update::Signed(name, api, id, drafts) => {
                self.connection.drafts = drafts;
                cx.set_global(terminal::SessionClient(api));
                self.profile = id;
                self.account = name;
                self.connection.signed = true;
                self.connection.busy = false;
                self.dismiss();
                self.route_changed()
            }
            Update::SignedOut => {
                self.work = Default::default();
                self.close_guest(cx);
                if cx.has_global::<terminal::SessionClient>() {
                    cx.remove_global::<terminal::SessionClient>();
                }
                self.dismiss();
                self.connection.signed = false;
                self.connection.drafts = Default::default();
                self.connection.busy = false;
                self.threads.clear();
                self.registry.clear();
                self.pages = Default::default();
                self.board = Board::default();
                self.scrolls.clear();
                self.history = History::default();
                self.path = "/tasks/active".into();
                self.client = client::Client::default();
                self.connection.teams.clear();
                self.connection.team_tasks.clear();
                self.connection.team_id.clear();
                self.preview = None;
                self.panel = false;
                self.connection.password.clear();
                if let Some(addr) = &self.connection.address {
                    addr.update(cx, |e, cx| e.set_value("", cx))
                }
            }
            Update::Board(board) => {
                self.client.workspaces = board
                    .spaces
                    .iter()
                    .map(|w| client::Workspace {
                        id: w.id.clone(),
                        name: w.name.clone(),
                    })
                    .collect();
                if let Some(key) = Key::from_path(&self.path)
                    && self.board.space(&key.space).map(|w| &w.commands)
                        != board.space(&key.space).map(|w| &w.commands)
                    && let Some(thread) = self.threads.get(&key)
                    && let Some(editor) = &thread.editor
                {
                    editor.update(cx, |e, cx| {
                        e.candidates = board.candidates(&key, &thread.skills);
                        cx.notify()
                    });
                }
                self.pages.refresh();
                self.board = board
            }
            Update::Team(id, tasks) => {
                if self.connection.team_id == id {
                    self.connection.team_tasks = tasks
                }
            }
            Update::Teams(teams) => {
                self.client.team = teams.first().map(|v| v.1.clone());
                self.connection.teams = teams;
            }
            Update::Feed(key, start, changes, activity) => {
                let t = self.threads.entry(key).or_default();
                let end = t.messages.len();
                if start <= end {
                    if end != start || !changes.is_empty() {
                        let anchor =
                            (!t.list.is_following_tail()).then(|| t.list.logical_scroll_top());
                        t.list.splice(start..end, changes.len());
                        if let Some(anchor) = anchor {
                            t.list.scroll_to(anchor)
                        }
                        t.messages.truncate(start);
                        t.messages.extend(changes);
                        t.views.retain(|i, _| *i < start);
                    }
                    t.activity = Some(activity)
                }
            }
            Update::Suggestions(key, skills) => {
                let t = self.threads.entry(key.clone()).or_default();
                t.skills = skills;
                if let Some(editor) = &t.editor {
                    let options = self.board.candidates(&key, &t.skills);
                    editor.update(cx, |e, cx| {
                        e.candidates = options;
                        cx.notify()
                    });
                }
            }
            Update::Changed(key, path) => {
                if Key::from_path(&self.path).as_ref() == Some(&key) {
                    self.visit(path)
                }
            }
            Update::Terminal(key, id) => {
                if Key::from_path(&self.path).as_ref() == Some(&key) {
                    self.visit(format!("/sessions/{id}"));
                }
            }
            Update::Registry(agents) => self.registry = agents,
            Update::Yolo(k, value) => {
                if let Some(t) = self.board.tasks.iter_mut().find(|t| t.key == k) {
                    t.yolo = value;
                }
                self.toast = Some(
                    if value {
                        "YOLO active. Commands run without approval."
                    } else {
                        "YOLO disabled. Sensitive commands require approval."
                    }
                    .into(),
                );
            }
            Update::Sent(k, handoff) => {
                self.connection.drafts.write(&k, "");
                if let Some(t) = self.threads.get_mut(&k) {
                    t.sending = false;
                    t.empty = true;
                    t.staged = None;
                    if !handoff {
                        t.uploads.clear();
                    } else if !t.uploads.is_empty() {
                        self.toast = Some("Files kept for your next message.".into());
                    }
                    if let Some(e) = &t.editor {
                        e.update(cx, |e, cx| {
                            if !handoff {
                                e.attachments.clear();
                            }
                            e.allow_empty = false;
                            e.disabled = false;
                            e.set_value("", cx)
                        })
                    }
                }
            }
            Update::Failed(k, error) => {
                self.connection.busy = false;
                if let Some(k) = k
                    && let Some(t) = self.threads.get_mut(&k)
                {
                    t.sending = false;
                    if let Some(e) = &t.editor {
                        e.update(cx, |e, cx| {
                            e.disabled = false;
                            cx.notify()
                        })
                    }
                }
                self.toast = Some(error);
            }
            Update::Preview(k, request, display) => self.show_file(&k, request, display),
            Update::Notice(error) => self.toast = Some(error),
        }
    }
    fn login(&mut self, provider: Option<&str>, cx: &mut Context<Self>) {
        if self.connection.busy {
            return;
        }
        let url = self
            .connection
            .address
            .as_ref()
            .unwrap()
            .read(cx)
            .value()
            .trim()
            .to_string();
        if url.is_empty() {
            self.toast = Some("Enter the server URL".into());
            return;
        }
        self.connection.busy = true;
        self.toast = None;
        let secret = std::mem::take(&mut self.connection.password);
        self.dispatch(if let Some(provider) = provider {
            Command::Browser(url, provider.into())
        } else {
            Command::Login(url, secret)
        })
    }
    pub(super) fn profile_list(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut menu = column();
        for (id, label) in &self.connection.profiles {
            let id = id.clone();
            menu = menu.child(
                button(
                    format!("profile-{id}"),
                    label.clone(),
                    p,
                    cx,
                    move |t, _, _| t.dispatch(Command::Activate(id.clone())),
                )
                .p(px(8.))
                .child(label.clone()),
            )
        }
        menu.child(
            button("add-profile", "Add profile", p, cx, |t, _, _| {
                t.dispatch(Command::Add)
            })
            .p(px(8.))
            .child("Add profile"),
        )
    }
    pub(super) fn sign_in(&self, p: Palette, cx: &Context<Self>) -> Div {
        let secret = self.connection.secret.clone().unwrap();
        let focus = secret.clone();
        let password = row()
            .id("token")
            .role(Role::TextInput)
            .aria_label("Root access token")
            .w_full()
            .track_focus(&secret)
            .tab_stop(true)
            .h(px(42.))
            .px(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(p.rail))
            .focus(move |s| s.border_color(rgb(p.accent)))
            .on_click(cx.listener(move |_, _, w, cx| w.focus(&focus, cx)))
            .on_key_down(cx.listener(|t, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                match k.key.as_str() {
                    "backspace" => {
                        t.connection.password.pop();
                    }
                    "escape" | "delete" => t.connection.password.clear(),
                    "enter" => t.login(None, cx),
                    "v" if k.modifiers.control || k.modifiers.platform => {
                        if let Some(s) = cx.read_from_clipboard().and_then(|i| i.text()) {
                            t.connection.password = s.trim().into()
                        }
                    }
                    _ if k.modifiers.control || k.modifiers.platform => return,
                    _ => {
                        if let Some(s) = &k.key_char {
                            t.connection.password.push_str(s)
                        } else {
                            return;
                        }
                    }
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(if self.connection.password.is_empty() {
                text("Root access token", 13., 18., p.muted)
            } else {
                text(
                    "•".repeat(self.connection.password.len().min(32)),
                    13.,
                    18.,
                    p.ink,
                )
            });
        let mut box_ = column()
            .w(px(380.))
            .max_w_full()
            .p(px(24.))
            .bg(rgb(p.stage))
            .rounded(px(12.))
            .gap(px(12.))
            .border_1()
            .border_color(rgb(p.line))
            .child(text("Sign in to AgentRQ", 22., 32., p.button).font_weight(FontWeight::BOLD))
            .child(text("Server URL", 12., 16., p.quiet))
            .child(
                div()
                    .child(self.connection.address.clone().unwrap())
                    .on_key_down(cx.listener(move |_, ev: &KeyDownEvent, w, cx| {
                        if ev.keystroke.key == "enter" {
                            w.focus(&secret, cx)
                        }
                    })),
            )
            .child(password)
            .child(
                button("sign-in", "Sign in", p, cx, |t, _, cx| t.login(None, cx))
                    .h(px(40.))
                    .justify_center()
                    .bg(rgb(p.ink))
                    .text_color(rgb(p.stage))
                    .child(if self.connection.busy {
                        "Signing in…"
                    } else {
                        "Sign in"
                    }),
            );
        for provider in client::auth::OAUTH_PROVIDERS {
            let label = match provider {
                "google" => "Google",
                "github" => "GitHub",
                other => other,
            };
            box_ = box_.child(
                button(provider, provider, p, cx, move |t, _, cx| {
                    t.login(Some(provider), cx)
                })
                .h(px(28.))
                .justify_center()
                .child(format!("Continue with {label}")),
            )
        }
        box_ = box_.child(
            button(
                "other-provider",
                "Other sign-in options",
                p,
                cx,
                |t, _, cx| t.login(Some(""), cx),
            )
            .h(px(28.))
            .justify_center()
            .child("Other sign-in options"),
        );
        if self.connection.profiles.len() > 1 {
            box_ = box_.child(self.profile_list(p, cx))
        }
        if let Some(s) = &self.toast {
            box_ = box_.child(text(s.clone(), 12., 18., 0xef4444))
        }
        column()
            .size_full()
            .justify_center()
            .items_center()
            .p(px(16.))
            .child(box_)
    }
}
