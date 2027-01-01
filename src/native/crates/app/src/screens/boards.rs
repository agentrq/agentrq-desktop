// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Shared session and layout for pages with an optional conversation outlet.
use super::*;
use client::{
    api::{Api, Error, Result},
    routes as r,
};
use serde_json::json;
use std::future::Future;
#[path = "kanban_board.rs"]
mod kanban_board;

#[path = "kanban.rs"]
mod kanban;

#[path = "pano.rs"]
mod pano;

#[path = "pano_doc.rs"]
mod pano_doc;

#[path = "team_pano.rs"]
mod team_pano;

#[path = "team_pano_doc.rs"]
mod team_pano_doc;

#[cfg(target_os = "linux")]
#[test]
fn pano_editor_focus_pixels() {
    for (path, key, label) in [
        ("/pano/new", "new", "Title"),
        ("/pano/new", "new", "Write in markdown"),
        ("/pano", "board", "Filter by title"),
        ("/pano", "board", "Message supervisor"),
    ] {
        super::tests::editor_focus_pixels(path, label, false, |d| {
            d.pages.notes.fields[&(key.into(), label.into())].clone()
        });
    }
}

#[derive(Default)]
pub(super) struct Pages {
    board: kanban_board::State,
    notes: pano::Notes,
    shared: HashMap<String, pano::Notes>,
    articles: HashMap<String, pano_doc::Article>,
    // Titles of tasks a document links that no loaded page holds.
    titles: HashMap<Key, Option<String>>,
    revision: u64,
    board_revision: u64,
    narrow_board: bool,
    hide_workspace_header: bool,
    board_hint: bool,
    chat_width: Option<f32>,
    sizing_chat: Option<f32>,
}
impl Pages {
    #[cfg(test)]
    pub(super) fn pending_read(&self) -> bool {
        self.board.loading
            || self.notes.loading
            || self.shared.values().any(|v| v.loading)
            || self.articles.values().any(|v| v.loading)
    }
    pub(super) fn forget_team(&mut self, id: &str) {
        self.board.forget_team(id);
        self.shared.remove(id);
        self.articles
            .retain(|path, _| !path.starts_with(&format!("/teams/{id}/")));
    }
    pub(super) fn refresh_board(&mut self) {
        self.board_revision += 1;
    }
    pub(super) fn refresh(&mut self) {
        self.refresh_board();
        self.revision += 1
    }
}
fn failure(e: &Error) -> String {
    match e {
        Error::Maintenance(_) | Error::Network(_) | Error::Timeout => {
            "Server offline. Check your connection and retry.".into()
        }
        Error::Http(_, v) => v["error"]["message"]
            .as_str()
            .or_else(|| v["error"].as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| e.to_string()),
        _ => e.to_string(),
    }
}
fn base(path: &str) -> &str {
    path.split(['?', '#'])
        .next()
        .unwrap()
        .split("/chat/")
        .next()
        .unwrap()
        .trim_end_matches('/')
}
fn suffix(path: &str) -> &str {
    path.find(['?', '#']).map_or("", |i| &path[i..])
}
pub(super) fn run<T: Send + 'static, F: Future<Output = Result<T>> + Send + 'static>(
    profile: String,
    cx: &mut Context<Desktop>,
    job: impl FnOnce(Api) -> F + Send + 'static,
    done: impl FnOnce(&mut Desktop, Result<T>, &mut Context<Desktop>) + 'static,
) {
    let Some(session) = cx.try_global::<terminal::SessionClient>() else {
        return;
    };
    let api = session.0.clone();

    cx.spawn(async move |this, cx| {
        let result = cx
            .background_executor()
            .spawn(async move {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?
                    .block_on(job(api))
            })
            .await;
        let _ = this.update(cx, |t, cx| {
            if t.connection.signed && t.profile == profile {
                done(t, result, cx);
                cx.notify()
            }
        });
    })
    .detach()
}
impl Desktop {
    pub(super) fn board_page(
        &mut self,
        id: &str,
        p: Palette,
        compact: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if !compact && self.path.contains("/chat/") && self.pages.chat_width.is_none() {
            let saved = (!self.demo)
                .then(|| system::directory().ok())
                .flatten()
                .and_then(|root| std::fs::read_to_string(root.join("board-chat-width")).ok())
                .and_then(|s| s.parse::<u32>().ok());
            self.pages.chat_width = Some(saved.map_or(480., |v| v as f32));
        }
        let room = pano::width(self, w);
        self.pages.narrow_board = room < 768.;
        self.pages.hide_workspace_header = hide_workspace_header(&self.path, room);
        self.pages.board_hint = room >= 1024.;
        self.launch_picker(p, w, cx);
        match id {
            "V013" if compact => {
                self.path = kanban::compact_workspace(&self.path);
                self.route_changed();
                let main = router::resolve(&self.path).main;
                if main == "V026" {
                    return div();
                }
                self.workspace_page(
                    main,
                    p,
                    ui::scale::units(w.viewport_size().width),
                    ui::scale::units(w.viewport_size().height),
                    w,
                    cx,
                )
            }
            "V013" => self.kanban_page(p, compact, cx),
            "V014" => self.global_board(p, compact, cx),
            "V021" => self.notes_page(p, w, cx),
            "V020" => self.personal_doc(p, w, cx),
            "AV015" => self.team_notes(p, w, cx),
            "AV014" => self.team_doc(p, w, cx),
            _ => unreachable!(),
        }
    }
}
impl Desktop {
    /// A yes or no question, with what saying yes does spelled out.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn ask(
        &mut self,
        title: &str,
        message: String,
        yes: &str,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
        run: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) {
        use ui::overlay::{Kind, Options, Outcome, Overlay};
        let options = Options {
            kind: Kind::Confirm,
            title: title.into(),
            description: message,
            content: None,
            actions: vec!["Cancel".into(), yes.into()],
        };
        let overlay = cx.new(|cx| Overlay::open(options, p, w, cx));
        cx.subscribe(&overlay, move |t, source, evt, cx| {
            if t.commands.as_ref() != Some(&source) {
                return;
            }
            t.commands = None;
            if *evt == Outcome::Chosen(1) {
                run(t, cx)
            }
            cx.notify()
        })
        .detach();
        self.commands = Some(overlay);
        cx.notify()
    }
    fn choose(
        &mut self,
        title: &str,
        actions: Vec<String>,
        content: Option<gpui::AnyView>,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
        pick: impl Fn(&mut Self, usize, &mut Window, &mut Context<Self>) + 'static,
    ) {
        use ui::overlay::{Kind, Options, Outcome, Overlay};
        let options = Options {
            kind: if content.is_none() && actions.len() > 4 {
                Kind::Palette
            } else {
                Kind::Dialog
            },
            title: title.into(),
            description: String::new(),
            content,
            actions,
        };
        let overlay = cx.new(|cx| Overlay::open(options, p, w, cx));
        cx.subscribe_in(&overlay, w, move |t, _, evt, w, cx| {
            t.commands = None;
            if let Outcome::Chosen(i) = evt {
                pick(t, *i, w, cx)
            }
            cx.notify()
        })
        .detach();
        self.commands = Some(overlay);
        cx.notify()
    }
}

fn hide_workspace_header(path: &str, room: f32) -> bool {
    path.contains("/chat/") && room < 640.
}

fn split_width(wanted: f32, room: f32) -> f32 {
    wanted.clamp(320., (room - 480.).max(320.)).round()
}

#[test]
fn chat_leaves_space_for_the_board() {
    assert!(!hide_workspace_header("/workspaces/a/board", 420.));
    assert!(hide_workspace_header("/workspaces/a/board/chat/b", 480.));
    assert!(!hide_workspace_header("/workspaces/a/board/chat/b", 640.));
    assert_eq!(split_width(480., 1184.), 480.);
    assert_eq!(split_width(600., 900.), 420.);
    assert_eq!(split_width(200., 760.), 320.);
}

impl Desktop {
    pub(super) fn chat_width(&self, window: f32) -> f32 {
        split_width(
            self.pages.chat_width.unwrap_or(480.),
            window - if self.collapsed { 64. } else { 256. },
        )
    }
    fn remember_width(&self) {
        if !self.demo
            && let Ok(root) = system::directory()
        {
            let _ = std::fs::write(
                root.join("board-chat-width"),
                self.pages.chat_width.unwrap_or(480.).to_string(),
            );
        }
    }
    pub(super) fn with_board_chat(
        &mut self,
        page: Div,
        width: f32,
        card: guest::CardInsets,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        use gpui::{MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, canvas};
        let room = ui::scale::units(w.viewport_size().width);
        let handle = row()
            .id("chat-splitter")
            .group("panel-divider")
            .role(Role::Slider)
            .aria_label("Resize the chat")
            .aria_numeric_value(width as f64)
            .focusable()
            .tab_stop(true)
            .focus_visible(ui::rows::focus_ring)
            .on_key_down(cx.listener(move |t, e: &KeyDownEvent, _, cx| {
                if e.keystroke.modifiers != gpui::Modifiers::default() {
                    return;
                }
                let requested = match e.keystroke.key.as_str() {
                    "left" => width - 32.,
                    "right" => width + 32.,
                    "home" => 320.,
                    "end" => room,
                    "enter" => 480.,
                    _ => return,
                };
                t.pages.chat_width = Some(split_width(
                    requested,
                    room - if t.collapsed { 0. } else { 256. },
                ));
                t.remember_width();
                cx.stop_propagation();
                cx.notify();
            }))
            .flex_none()
            .w(px(guest::CARD_GAP))
            .h_full()
            // Center both grips on the window row even when the title bar lifts the cards.
            .pt(px(card.bottom - card.top))
            .justify_center()
            .cursor_col_resize()
            .tooltip(ui::tooltip::title("Drag to resize · double-click to reset"))
            .child(
                guest::resize_grip(p, self.pages.sizing_chat.is_some())
                    .debug_selector(|| "chat-grip".into()),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |t, e: &MouseDownEvent, _, cx| {
                    if e.click_count == 1 {
                        t.pages.sizing_chat = Some(width - ui::scale::units(e.position.x));
                    } else {
                        t.pages.sizing_chat = None;
                        t.pages.chat_width = Some(480.);
                        t.remember_width()
                    }
                    cx.notify();
                }),
            );
        let mut root = row()
            .size_full()
            .child(
                div()
                    .debug_selector(|| "pano-chat-card".into())
                    .w(px(width - guest::CARD_GAP))
                    .flex_none()
                    .h_full()
                    .overflow_hidden()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(p.stage))
                    .px(px(8.))
                    .pb(px(8.))
                    .child(self.conversation(p, width - guest::CARD_GAP - 18., w, cx)),
            )
            .child(handle)
            .child(page.flex_1().min_w_0());
        if let Some(offset) = self.pages.sizing_chat {
            let host = cx.weak_entity();
            root = root.child(
                canvas(
                    |_, _, _| (),
                    move |_, _, w, _| {
                        let drag = host.clone();
                        w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                            if phase.capture() {
                                let _ = drag.update(cx, |t, cx| {
                                    t.pages.chat_width =
                                        Some(offset + ui::scale::units(e.position.x));
                                    t.pages.chat_width = Some(t.chat_width(room));
                                    cx.notify()
                                });
                            }
                        });
                        w.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                            if phase.capture() {
                                let _ = host.update(cx, |t, cx| {
                                    t.pages.sizing_chat = None;
                                    t.remember_width();
                                    cx.notify()
                                });
                            }
                        });
                    },
                )
                .absolute()
                .inset_0(),
            );
        }
        root
    }
}
