// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The reply box of a task: its files, the messages held while the agent
//! works, and sending.
use super::*;
use client::api::{Error, Result};

fn preview_upload(file: Upload) -> std::io::Result<crate::attachment::Display> {
    use base64::Engine;
    let name = file.name();
    let (mime, bytes) = match file {
        Upload::File(path) => return crate::attachment::local(&path),
        Upload::Pasted(image) => (image.format.mime_type().to_string(), image.bytes.clone()),
        Upload::Stored { mime, data, .. } => (
            mime,
            base64::engine::general_purpose::STANDARD
                .decode(data.as_bytes())
                .map_err(std::io::Error::other)?,
        ),
    };
    Ok(crate::attachment::open(name, &mime, bytes))
}

/// The server's words for a Stop that found no turn of this task running.
const NOTHING_TO_STOP: &str = "the agent has nothing running for this task";

#[derive(Debug, PartialEq)]
enum Notice<'a> {
    Database,
    Handoff(&'a str, bool),
    Offline,
    Working,
    Paused,
    NotStarted,
}

impl<'a> Notice<'a> {
    // TaskDetailView shows a single notice, in this order.
    fn choose(
        database: bool,
        handoff: Option<(&'a str, bool)>,
        offline: bool,
        working: bool,
        human: bool,
        status: &str,
    ) -> Option<Self> {
        if database {
            Some(Self::Database)
        } else if let Some((name, attached)) = handoff {
            Some(Self::Handoff(name, attached))
        } else if offline {
            Some(Self::Offline)
        } else if working {
            Some(Self::Working)
        } else if status == "paused" {
            Some(Self::Paused)
        } else if !human && matches!(status, "notstarted" | "pending") {
            Some(Self::NotStarted)
        } else {
            None
        }
    }

    fn render(
        &self,
        held: Option<&(String, String)>,
        compact: bool,
        p: Palette,
        cx: &Context<Desktop>,
    ) -> Stateful<Div> {
        let dark = p.stage == theme::DARK.stage;
        let (bg, border, dot, ink) = match self {
            Self::Working | Self::Handoff(..) => {
                if dark && compact {
                    (0x1c1c1e, p.rail, p.muted, p.quiet)
                } else if dark {
                    (0x202023, p.rail, p.muted, p.quiet)
                } else {
                    (0xf9fafb, p.line, p.muted, 0x4a5565)
                }
            }
            Self::Offline => {
                if dark && compact {
                    (0x281316, 0x52181c, 0xfb2c36, 0xff6467)
                } else if dark {
                    (0x301b1e, 0x592225, 0xfb2c36, 0xff6467)
                } else {
                    (0xfef2f2, 0xffc9c9, 0xfb2c36, 0xc10007)
                }
            }
            _ => {
                if dark && compact {
                    (0x271d11, 0x52360e, 0xffb900, 0xffb900)
                } else if dark {
                    (0x2f2518, 0x583c13, 0xffb900, 0xffb900)
                } else {
                    (0xfffbeb, 0xfee685, 0xffb900, 0xbb4d00)
                }
            }
        };
        let held = held.filter(|_| *self == Self::Offline);
        let message = match self {
            Self::Database => Error::DatabaseAway.to_string(),
            Self::Handoff(name,true) => format!(
                "Send hands this task to {name}, which starts it over and reads the thread."
            ),
            Self::Handoff(name,false) => format!(
                "Send starts {name} and hands it this task, which it starts over, reading the thread."
            ),
            Self::Offline => held.map_or_else(
                || "Agent Offline. Messages cannot be delivered.".to_string(),
                |(_,name)| format!("Agent Offline. {name} waits to be confirmed."),
            ),
            Self::Working => concat!(
                "The agent is working. Messages are queued here and sent one at a time, ",
                "each editable until its turn to go. Press stop to interrupt it."
            ).into(),
            Self::Paused => "Paused, since the person it was from left. An admin of the account can start it again.".into(),
            Self::NotStarted => "Task must be started before messaging.".into(),
        };
        let pulse = matches!(self, Self::Offline | Self::Working);
        row()
            .id("composer-notice")
            .debug_selector(|| "composer-notice".into())
            .role(Role::Status)
            .aria_label(message.clone())
            .w_full()
            .mt(px(8.))
            .min_h(px(33.))
            .py(px(8.))
            .px(px(12.))
            .gap(px(12.))
            .border_1()
            .border_color(rgb(border))
            .rounded(px(4.))
            .bg(rgb(bg))
            .child(div().flex_none().size(px(10.)).rounded_full().when_else(
                pulse,
                |d| d.child(ui::motion::pulse_dot(10., dot)),
                |d| d.bg(rgb(dot)),
            ))
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .gap(px(4.))
                    .font_weight(FontWeight::BOLD)
                    .child(
                        text(message, 10., 15., ink)
                            .max_w_full()
                            .debug_selector(|| "composer-notice-text".into()),
                    )
                    .when_some(held, |d, (id, _)| {
                        let path = format!("/machines/{id}");
                        d.child(
                            button(
                                "confirm-machine",
                                "Confirm the machine",
                                p,
                                cx,
                                move |t, _, _| t.visit(path.clone()),
                            )
                            .child(text("Confirm the machine", 10., 15., ink).underline()),
                        )
                    }),
            )
    }
}

#[test]
fn composer_notice_prioritizes_recovery_then_what_send_does() {
    use Notice::*;
    let staged = Some(("Agent", true));
    assert_eq!(
        Notice::choose(true, staged, true, true, false, "paused"),
        Some(Database)
    );
    assert_eq!(
        Notice::choose(false, staged, true, true, false, "paused"),
        Some(Handoff("Agent", true))
    );
    assert_eq!(
        Notice::choose(false, None, true, true, false, "paused"),
        Some(Offline)
    );
    assert_eq!(
        Notice::choose(false, None, false, true, false, "paused"),
        Some(Working)
    );
    assert_eq!(
        Notice::choose(false, None, false, false, true, "paused"),
        Some(Paused)
    );
    for status in ["pending", "notstarted"] {
        assert_eq!(
            Notice::choose(false, None, false, false, false, status),
            Some(NotStarted)
        );
        assert_eq!(
            Notice::choose(false, None, false, false, true, status),
            None
        );
    }
    assert_eq!(
        Notice::choose(false, None, false, false, false, "ongoing"),
        None
    );
}

impl Desktop {
    pub(super) fn composer(
        &self,
        field: Entity<Editor>,
        p: Palette,
        layout: TaskLayout,
        cx: &Context<Self>,
    ) -> Div {
        let narrow = layout.small;

        let key = Key::from_path(&self.path).expect("a reply box is on a task's page");
        let task = self.board.task(&key);
        let staged = self.threads.get(&key).and_then(|t| t.staged.as_ref());
        let agent = staged
            .map(|p| p.agent.as_str())
            .or_else(|| task.map(|t| t.chosen.as_str()))
            .unwrap_or_default();
        use crate::agent_picker::{self, Purpose};
        let live = self.picker_agent(&key.space, agent, Purpose::Reply);
        let name = live
            .map(|a| agent_picker::display_name(a, staged.is_some()).to_owned())
            .unwrap_or_else(|| {
                if staged.is_some() {
                    crate::conversation::agent_name(None, &self.registry, agent)
                } else {
                    "Agent".into()
                }
            });
        let pending = self.threads.get(&key).and_then(|t| t.pending_pick.as_ref());
        let waiting = live.and_then(|a| pending.and_then(|pending| pending.shown(a)));
        let sending = pending.is_some_and(|p| p.sending) || self.work.terminal_sending();
        let selection = staged
            .cloned()
            .or_else(|| waiting.clone())
            .or_else(|| live.map(crate::agent_picker::reported))
            .unwrap_or_default();
        let label = if let Some(a) = live {
            agent_picker::title(a, &selection, staged.is_some())
        } else if staged.is_some() {
            agent_picker::title(&Agent::default(), &selection, true)
        } else {
            String::new()
        };
        let (chip_label, tip) = if label.is_empty() {
            (name.clone(), name.clone())
        } else {
            let tip = format!("{name} · {label}");
            (label, tip)
        };
        let yolo = task.is_some_and(|t| t.yolo);
        let human = task.is_some_and(|t| t.human);
        let replies = self.board.replies(&key, staged.is_some());
        let field_files_empty = field.read(cx).attachments.is_empty();
        let missing = staged.is_none()
            && task.is_some_and(|t| {
                !t.human && matches!(t.status.as_str(), "notstarted" | "ongoing" | "blocked")
            })
            && !agent.is_empty()
            && self
                .board
                .space(&key.space)
                .is_some_and(|s| s.current(agent).is_none());
        let start_key = key.clone();
        let working = self.threads[&key].chat.queue.working;
        let empty = field.read(cx).value().is_empty();
        let chip = if self.dark { 0x323236 } else { 0xf3f4f6 };
        let ink = if yolo { 0xffffff } else { p.muted };
        let attach = button("attach", "Attach files", p, cx, |t, _, cx| t.attach(cx))
            .tooltip(ui::tooltip::title("Attach files"))
            .size(px(24.))
            .justify_center()
            .child(icon(CLIP, 14., p.quiet));
        #[cfg(feature = "voice")]
        let mic = self.microphone(&field, &key.space, false, narrow, replies.read_only, p, cx);
        #[cfg(feature = "voice")]
        let voice_status = self.voice_status(&field, &key.space, p, cx);
        let smile = SMILE;
        let emoji = emoji_trigger("emoji", "Emoji", p, cx, |t, at| {
            t.popup = Some(Popup::Emoji(at))
        })
        .opener(
            matches!(self.popup, Some(Popup::Emoji(_))),
            cx.listener(Desktop::close_menu),
        )
        .hint("Emoji", Side::Top, p)
        .size(px(24.))
        .justify_center()
        .child(icon(smile, 14., p.quiet));
        let hint = if yolo {
            "YOLO Active: Agent will execute all commands without approval"
        } else {
            "YOLO Mode: Skip approval for sensitive commands"
        };
        let usage = self.threads[&key].chat.usage.as_ref();
        let held = self.threads[&key].chat.held_machine.as_ref();
        let approval = button("yolo", hint, p, cx, move |t, _, _| {
            if t.demo {
                if let Some(row) = t.board.tasks.iter_mut().find(|v| v.key == key) {
                    row.yolo = !yolo
                }
            } else {
                t.dispatch(Command::Yolo(key.clone(), !yolo))
            }
        })
        .hint(hint, Side::Top, p)
        .border_1()
        .border_color(gpui::transparent_black())
        .h(px(24.))
        .rounded(px(4.))
        .px(px(8.))
        .gap(px(4.))
        .bg(rgb(if yolo { 0x4b5563 } else { chip }))
        .aria_toggled(if yolo {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .child(icon(icons::FLAME, 12., ink))
        .child(text("YOLO", 9., 14., ink).font_weight(FontWeight::BOLD));
        let avatar = ui::agent_logo(
            &format!("{} {name}", live.map_or(agent, |a| a.id.as_str())),
            14.,
            p,
            false,
            false,
            chip,
        );
        let picking = self.popup == Some(Popup::Agent);
        let anchor = self.agent_anchor.clone();
        let picker = button(
            "pick-agent",
            format!("Agent: {tip}"),
            p,
            cx,
            move |t, _, cx| {
                if !sending {
                    t.pick_agent(p, cx)
                }
            },
        )
        .debug_selector(|| "agent-chip".into())
        .opener(picking, cx.listener(Desktop::close_menu))
        .when(sending, |d| d.opacity(0.4))
        .when(!picking, |d| d.tooltip(ui::tooltip::title(tip.clone())))
        .rounded(px(4.))
        .h(px(24.))
        .pl(px(if layout.phone { 5. } else { 6. }))
        .pr(px(if layout.phone { 5. } else { 4. }))
        .gap(px(6.))
        .bg(rgb(if picking {
            if self.dark { 0x3f3f46 } else { 0xe5e7eb }
        } else {
            chip
        }))
        .child(
            div()
                .on_children_prepainted(move |children, _, _| {
                    if let Some(b) = children.first() {
                        anchor.set((b.left(), b.top()))
                    }
                })
                .child(avatar),
        )
        .when(waiting.is_some(), |d| {
            d.child(
                text("…", 10., 15., p.muted)
                    .id("agent-pending")
                    .aria_label("waiting for the agent"),
            )
        })
        .when(!layout.phone, |d| {
            let color = if picking {
                p.ink
            } else if self.dark {
                0xd4d4d8
            } else {
                0x4a5565
            };
            d.child(
                text(chip_label, 10., 15., color)
                    .font_weight(FontWeight::SEMIBOLD)
                    .max_w(px(130.))
                    .truncate(),
            )
            .child(icon(
                if picking {
                    r#"<path stroke-width="2.5" d="M5 15l7-7 7 7"/>"#
                } else {
                    r#"<path stroke-width="2.5" d="M19 9l-7 7-7-7"/>"#
                },
                12.,
                p.muted,
            ))
        });
        let controls = row()
            .absolute()
            .bottom(px(9.))
            .left(px(13.))
            .gap(px(8.))
            .when_else(
                replies.read_only,
                |d| {
                    d.child(
                        row()
                            .size(px(24.))
                            .justify_center()
                            .opacity(0.5)
                            .child(icon(CLIP, 14., p.quiet)),
                    )
                    .child(
                        row()
                            .size(px(24.))
                            .justify_center()
                            .opacity(0.5)
                            .child(icon(smile, 14., p.quiet)),
                    )
                },
                |d| {
                    let d = d.child(attach);
                    #[cfg(feature = "voice")]
                    let d = d.child(mic);
                    d.child(emoji)
                },
            )
            .child(approval)
            .when(!human, |d| d.child(picker))
            .when_some(usage, |d, report| d.child(usage::Gauge(report.clone(), p)));
        let stoppable =
            working && !self.connection.offline && self.board.replies(&start_key, false).can_send;
        let inner = div()
            .debug_selector(|| "task-composer".into())
            .child(self.measure_agent_box())
            .relative()
            .rounded(px(4.))
            .bg(rgb(if self.dark { p.line } else { p.stage }))
            .shadow(ui::theme::shadow_sm())
            .when(picking, |d| {
                d.shadow(ui::theme::ring((p.ink << 8) | 255, 1.))
            })
            .child(field)
            .when(empty, |d| {
                d.child(
                    text(
                        if self.connection.offline {
                            "Offline — reconnect to reply".to_owned()
                        } else if working && staged.is_none() {
                            "The agent is working — your message will be queued until it finishes"
                                .to_owned()
                        } else if replies.read_only {
                            "Waiting for agent...".to_owned()
                        } else if staged.is_some() {
                            format!("Hand this task to {name}…")
                        } else {
                            shortcut_hint!("Type instructions… (", enter, " to send)").to_owned()
                        },
                        13.,
                        20.,
                        if self.dark { 0x89898d } else { 0x8d96a4 },
                    )
                    .font_weight(FontWeight::MEDIUM)
                    .when(replies.read_only, |d| d.opacity(0.5))
                    .absolute()
                    .top(px(13.))
                    .left(px(15.))
                    .right(px(15.))
                    .truncate(),
                )
            })
            .child(controls)
            .when(stoppable, |d| {
                let k = start_key.clone();
                let label = "Stop the agent working on this task";
                d.child(
                    button("stop-turn", label, p, cx, move |t, _, _| t.stop_turn(&k))
                        .hint(label, Side::Top, p)
                        .absolute()
                        .bottom(px(8.))
                        .right(px(44.))
                        .size(px(24.))
                        .rounded_full()
                        .justify_center()
                        .bg(rgb(chip))
                        .child(div().size(px(8.)).rounded(px(1.)).bg(rgb(if self.dark {
                            0xff6467
                        } else {
                            0xfb2c36
                        }))),
                )
            })
            .on_key_down(cx.listener(|t, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                let cmd = k.modifiers.control || k.modifiers.platform;
                if k.key == "enter"
                    && cmd
                    && let Some(key) = Key::from_path(&t.path)
                {
                    t.send(&key, cx)
                }
                if cmd && k.key == "enter" {
                    cx.stop_propagation()
                }
            }));
        // The translucent footer is over a darker surface in a compact frame.
        // Keep the page margin outside its background.
        let compact = layout.inset > 0. && !layout.split;
        let margin = layout.composer_margin();
        let area = div()
            .flex_none()
            .when(self.dark && compact, |d| d.bg(rgb(0x101013)))
            .mb(px(margin))
            .mx(px(layout.inset))
            .pt(px(if narrow { 8. } else { 16. }))
            .px(px(if narrow { 4. } else { 16. }))
            .pb(px(layout.composer_bottom() - margin))
            .border_t_1()
            .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }));
        #[cfg(feature = "voice")]
        let area = area.children(voice_status);
        area.when(!field_files_empty, |d| {
            d.child(text(
                "Files will be uploaded with your next message",
                11.,
                17.,
                p.quiet,
            ))
        })
        .when(missing && !self.connection.offline, |d| {
            d.child(self.waiting_agent(
                &start_key,
                agent,
                &crate::conversation::agent_name(
                    self.board.space(&start_key.space),
                    &self.registry,
                    agent,
                ),
                p,
                cx,
            ))
        })
        .child(inner)
        .children(
            Notice::choose(
                self.threads[&start_key].database_away,
                staged.map(|_| (name.as_str(), live.is_some())),
                replies.offline,
                working,
                human,
                task.map_or("", |t| t.status.as_str()),
            )
            .map(|notice| notice.render(held, compact, p, cx)),
        )
    }
    pub(super) fn attach(&mut self, cx: &mut Context<Self>) {
        let Some(key) = Key::from_path(&self.path) else {
            return;
        };
        let select = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        let profile = self.profile.clone();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(files))) = select.await {
                let _ = this.update(cx, |t, cx| {
                    if t.profile == profile {
                        t.add_files(&key, files.into_iter().map(Upload::File).collect(), cx)
                    }
                });
            }
        })
        .detach()
    }
    pub(super) fn add_files(&mut self, key: &Key, files: Vec<Upload>, cx: &mut Context<Self>) {
        if self
            .board
            .replies(
                key,
                self.threads.get(key).is_some_and(|t| t.staged.is_some()),
            )
            .read_only
        {
            return;
        }
        if let Some(thread) = self.threads.get_mut(key)
            && !thread.sending
            && let Some(field) = &thread.editor
        {
            thread.uploads.extend(files);
            field.update(cx, |e, cx| {
                e.attachments = thread.uploads.iter().map(Upload::name).collect();
                cx.notify()
            });
            cx.notify();
        }
    }
    pub(crate) fn queue_reply(
        &mut self,
        key: &Key,
        text: String,
        files: Vec<Upload>,
        cx: &mut Context<Self>,
    ) {
        if !self.connection.offline && self.board.replies(key, false).can_send {
            self.dispatch_reply(key, text, files, cx);
            cx.notify();
        }
    }

    pub(crate) fn enqueue(&mut self, key: &Key, text: String, files: Vec<Upload>) {
        let Some(t) = self.threads.get_mut(key) else {
            return;
        };
        if self.demo && !t.chat.queue.working {
            t.append(Message {
                text,
                mine: true,
                ..Default::default()
            });
            t.chat.fold(&t.messages);
        } else {
            let direct = !t.chat.queue.working;
            t.chat
                .queue
                .items
                .push(crate::conversation::Pending::new(text, files, direct));
            // One ahead that could not be delivered goes first, with this try.
            self.drain_reply(key);
            self.keep_queue(key);
        }
    }
    /// Write down what has still to reach the server, so that it outlives the
    /// app. A message counting down is kept behind the queue.
    pub(crate) fn keep_queue(&mut self, key: &Key) {
        let Some(t) = self.threads.get(key) else {
            return;
        };
        let queued = t.chat.queue.visible().iter().map(|p| Saved {
            key: p.key.clone(),
            text: p.text.clone(),
            files: p.files.clone(),
            held: p.held,
        });
        let delayed = t.chat.delayed.iter().map(|d| Saved {
            key: String::new(),
            text: d.text.clone(),
            files: d.files.clone(),
            held: false,
        });
        self.connection
            .drafts
            .write_queue(key, queued.chain(delayed).collect());
        self.watch_queues();
    }
    /// Stop the agent's turn, keeping back what was queued for it.
    pub(crate) fn stop_turn(&mut self, key: &Key) {
        if let Some(t) = self.threads.get_mut(key) {
            if std::mem::replace(&mut t.chat.stopping, true) {
                return;
            }
            t.chat.queue.hold();
        }
        self.keep_queue(key);
        self.dispatch(Command::Change(key.clone(), Change::Stop))
    }
    /// A Stop, or the end of a turn for Send Now, was answered.
    fn stop_answered(&mut self, key: &Key, stop: bool, result: Result<()>) {
        let Some(t) = self.threads.get_mut(key) else {
            return;
        };
        if stop {
            t.chat.stopping = false;
        }
        // Only a refusal says that nothing was stopped. With the answer lost,
        // the queue stays as it is, for the person to send.
        let refused =
            matches!(&result, Err(Error::Http(s, _)) if (400..500).contains(s) && *s != 408);
        if stop {
            t.chat.queue.stopped(refused);
        }
        if let Err(e) = result {
            let idle = matches!(&e, Error::Http(409, body) if body["error"] == NOTHING_TO_STOP);
            if idle {
                t.chat.idle = Some(t.turn());
                t.chat.queue.working = false;
            }
            self.toast = Some(if idle {
                "The agent had already stopped.".into()
            } else {
                format!("Failed to stop the task: {e}")
            });
        }
        self.keep_queue(key);
        if refused {
            self.drain_reply(key);
        }
    }
    /// Copy the conversation up to `message` into a new task, once.
    pub(crate) fn fork_task(&mut self, key: &Key, message: &str) {
        let forking = self.threads.get_mut(key).map(|t| &mut t.chat.forking);
        if forking.is_some_and(|f| std::mem::replace(f, true)) {
            return;
        }
        self.dispatch(Command::Change(key.clone(), Change::Fork(message.into())))
    }
    pub(crate) fn change_answered(&mut self, key: &Key, change: Change, result: Result<()>) {
        match change {
            Change::Stop => self.stop_answered(key, true, result),
            Change::EndTurn => self.stop_answered(key, false, result),
            Change::Rename(title) => match result {
                Ok(()) => self.title_unsaved = None,
                Err(e) => {
                    self.title_unsaved = Some((key.clone(), title));
                    self.toast = Some(format!(
                        "Not renamed: {e}. What you typed is there when you rename it again."
                    ))
                }
            },
            _ => {
                if let Some(t) = self.threads.get_mut(key) {
                    t.chat.forking = false;
                }
                if let Err(e) = result {
                    self.toast = Some(e.to_string())
                }
            }
        }
    }
    pub(crate) fn drain_reply(&mut self, key: &Key) {
        if self.board.replies(key, false).can_send {
            self.send_head(key);
        }
    }
    /// Send the next queued message, whether or not the agent can take it now.
    pub(crate) fn send_head(&mut self, key: &Key) {
        if self.board.archived.contains(&key.space) {
            return;
        }
        if let Some((text, files, id)) = self.threads.get_mut(key).and_then(|t| t.chat.queue.next())
        {
            self.dispatch(Command::Queued(key.clone(), text, files, id));
        }
    }
    pub(super) fn outgoing(
        &self,
        key: &Key,
        index: usize,
        layout: TaskLayout,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let chat = &self.threads[key].chat;
        let q = &chat.queue;
        let pending = chat.delayed.as_ref().filter(|_| index == q.posted.len());
        let mut actions = row()
            .flex_wrap()
            .gap(px(8.))
            .justify_end()
            .mt(px(12.))
            .pt(px(12.))
            .border_t_1()
            .border_dashed()
            .border_color(rgb(p.rail));
        let (id, label, body, files, editor, sending) = if let Some(held) = pending {
            for label in ["Cancel", "Send Now"] {
                let k = key.clone();
                let send = label == "Send Now";
                actions = actions.child(
                    ui::forms::chat_button(
                        if send { "send-delay" } else { "cancel-delay" },
                        label,
                        None,
                        send,
                        p,
                        cx.listener(move |d, _, _, cx| {
                            if send {
                                d.flush_delayed(&k)
                            } else {
                                d.take_back(&k, cx)
                            }
                            cx.notify()
                        }),
                    )
                    .debug_selector(move || label.to_owned()),
                );
            }
            (
                format!("delay-{}", held.seconds.entity_id().as_u64()),
                div().child(held.seconds.clone()),
                &held.text,
                &held.files,
                None,
                false,
            )
        } else {
            let posted = q.posted.get(index);
            // A head already shown in the feed still occupies its slot until POST returns.
            let i = index.saturating_sub(q.posted.len() + usize::from(chat.delayed.is_some()))
                + usize::from(q.echoed);
            let item = posted.or_else(|| q.items.get(i))?;
            let sending = posted.is_some() || (i == 0 && q.sending);
            let label = if sending {
                "Sending…"
            } else if self.board.archived.contains(&key.space) {
                "Not delivered · Workspace archived"
            } else if item.held {
                "Not delivered · Send Now sends it"
            } else if q.items[..i].iter().all(|p| p.held) {
                "Queued · sends when the agent finishes"
            } else {
                "Queued · sends after the one before it"
            };
            if !sending {
                let can_send = !self.connection.offline && self.board.replies(key, false).can_send;

                let labels: &[&'static str] = if item.editor.is_some() {
                    &["Cancel", "Save"]
                } else if !can_send {
                    &["Delete", "Edit"]
                } else {
                    &["Delete", "Edit", "Send Now"]
                };
                for &label in labels {
                    let k = key.clone();
                    let drawing = match label {
                        "Delete" => Some(
                            r#"<path stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16"/>"#,
                        ),
                        "Edit" => Some(
                            r#"<path stroke-width="2" d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z"/>"#,
                        ),
                        _ => None,
                    };
                    let primary = matches!(label, "Send Now" | "Save");
                    // The queue moves on by itself: go by the message, not
                    // by the place it had when the button was drawn.
                    let id = item.key.clone();
                    let name = if id.is_empty() {
                        i.to_string()
                    } else {
                        id.clone()
                    };
                    let act = move |t: &mut Desktop, w: &mut Window, cx: &mut Context<Desktop>| {
                        let Some(thread) = t.threads.get_mut(&k) else {
                            return;
                        };
                        let q = &mut thread.chat.queue;
                        let at = q.items.iter().position(|p| p.key == id);
                        let Some(i) = (if id.is_empty() { Some(i) } else { at }) else {
                            return;
                        };
                        if (i == 0 && q.sending) || i >= q.items.len() {
                            return;
                        }
                        match label {
                            "Delete" => {
                                q.items.remove(i);
                            }
                            "Edit" => {
                                let editor = cx.new(|cx| {
                                    let mut e =
                                        Editor::new(Mode::TextArea(3), "Queued message", p, cx);
                                    e.set_value(&q.items[i].text, cx);
                                    e
                                });
                                w.focus(&editor.focus_handle(cx), cx);
                                q.items[i].editor = Some(editor);
                                return;
                            }
                            "Cancel" => q.items[i].editor = None,
                            "Save" => {
                                if let Some(e) = &q.items[i].editor {
                                    let value = e.read(cx).value().to_owned();
                                    if value.trim().is_empty() && q.items[i].files.is_empty() {
                                        return;
                                    }
                                    q.items[i].rewrite(value);
                                }
                            }
                            _ => {
                                q.promote(i);
                                if q.working {
                                    t.keep_queue(&k);
                                    // Not a Stop: that would hold it back.
                                    t.dispatch(Command::Change(k.clone(), Change::EndTurn));
                                    return;
                                }
                            }
                        }
                        t.keep_queue(&k);
                        t.drain_reply(&k);
                    };
                    actions = actions.child(
                        ui::forms::chat_button(
                            format!("queue-{label}-{name}"),
                            label,
                            drawing,
                            primary,
                            p,
                            cx.listener(move |t, _, w, cx| {
                                act(t, w, cx);
                                cx.notify()
                            }),
                        )
                        .debug_selector(move || label.to_owned())
                        .when(drawing.is_some(), |d| d.hint(label, Side::Top, p))
                        .when(label == "Send Now", |d| {
                            d.tooltip(ui::tooltip::title("Stop the agent and send this next"))
                        }),
                    );
                }
            }
            (
                item.key.clone(),
                div().child(label),
                &item.text,
                &item.files,
                item.editor.as_ref(),
                sending,
            )
        };
        let edge = if self.dark { 0x52525b } else { 0xd1d5dc };
        let mut bubble = column()
            .relative()
            .min_w_0()
            .rounded(px(16.))
            .rounded_br(px(6.))
            .px(px(15.))
            .py(px(11.))
            .bg(rgb(if self.dark { 0x19191c } else { 0xf9fafb }))
            .child(ui::rows::dashed_corners(edge, 16., 6.))
            .child(
                row()
                    .gap(px(6.))
                    .mb(px(6.))
                    .justify_between()
                    .child(
                        div()
                            .flex_none()
                            .size(px(6.))
                            .rounded_full()
                            .bg(rgb(if pending.is_some() { p.ink } else { p.muted })),
                    )
                    .child(
                        label
                            .flex_1()
                            .min_w_0()
                            .text_size(px(9.))
                            .line_height(px(13.5))
                            .text_color(rgb(p.quiet))
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(icon(ui::icons::PERSON, 12., p.muted)),
            );
        let desktop = cx.weak_entity();
        let state = w.use_keyed_state(format!("outgoing-{id}"), cx, |_, cx| {
            let view = View::new(
                p,
                std::rc::Rc::new(move |action, w, cx| {
                    if let Action::Link(url) = action {
                        let _ = desktop.update(cx, |d, cx| d.message_link(url, w, cx));
                    }
                }),
                cx,
            );
            (content::Document::parse(body), view, false)
        });
        let (doc, mut view, raw) = state.read(cx).clone();
        let thread = &self.threads[key];
        let row_index = thread.messages.len() + index;
        let doc = if let Some(f) = &self.find {
            view.find = f.highlights(row_index, thread);
            f.outgoing(row_index, &id).unwrap_or(&doc)
        } else {
            &doc
        };
        view.conversation = true;
        view.container_width = Some(layout.inner);
        view.palette = p;
        view.palette.ink = if self.dark { 0xe4e4e7 } else { 0x1e2939 };
        bubble = if let Some(field) = editor {
            bubble
                .when(!layout.small, |d| d.min_w(px(370.)))
                .child(field.clone())
        } else if raw && view.find.hits.is_empty() {
            bubble.child(view.plain("body", body, p.ink))
        } else {
            bubble.child(doc.view(&view))
        };
        if !sending {
            bubble = bubble.child(actions);
        }
        if !files.is_empty() {
            bubble = bubble.child(
                row()
                    .flex_wrap()
                    .gap(px(8.))
                    .mt(px(12.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(rgb(edge))
                    .justify_end()
                    .children(files.iter().enumerate().map(|(n, file)| {
                        let k = key.clone();
                        let upload = file.clone();
                        button(
                            format!("outgoing-file-{id}-{n}"),
                            file.name(),
                            p,
                            cx,
                            move |d, _, cx| {
                                let file = upload.clone();
                                d.request += 1;
                                d.local_preview(
                                    k.clone(),
                                    d.request,
                                    move || preview_upload(file),
                                    cx,
                                );
                            },
                        )
                        .tooltip(ui::tooltip::title(file.name()))
                        .gap(px(6.))
                        .px(px(10.))
                        .py(px(6.))
                        .border_1()
                        .border_color(rgb(edge))
                        .rounded(px(4.))
                        .bg(rgb(if self.dark { 0x3f3f46 } else { 0xf3f4f6 }))
                        .child(icon(CLIP, 12., p.quiet))
                        .child(
                            text(file.name(), 9., 13.5, p.button)
                                .font_weight(FontWeight::SEMIBOLD)
                                .max_w(px(140.))
                                .truncate(),
                        )
                    })),
            );
        }
        let mode = button(
            format!("mode-{id}"),
            "Toggle Markdown",
            p,
            cx,
            move |_, _, cx| {
                state.update(cx, |s, _| s.2 = !s.2);
            },
        )
        .child(
            text(if raw { "TXT" } else { "MD" }, 9., 14., p.button).font_weight(FontWeight::BOLD),
        );
        Some(
            column()
                .child(
                    div()
                        .absolute()
                        .id(format!("outgoing-{id}"))
                        .role(Role::ListItem)
                        .aria_label(body.clone()),
                )
                .max_w(layout.bubble_width())
                .opacity(0.8)
                .child(bubble.debug_selector(move || format!("outgoing-{index}")))
                .child(
                    row()
                        .justify_end()
                        .h(px(36.))
                        .gap(px(8.))
                        .when(!layout.small, |d| {
                            d.opacity(0.).group_hover("reply", |d| d.opacity(1.))
                        })
                        .child(mode)
                        .child(
                            ui::copy::button("copy", "Copy raw text", body.clone(), p)
                                .ink(p.muted)
                                .size(px(18.)),
                        ),
                ),
        )
    }

    pub(super) fn send(&mut self, key: &Key, cx: &mut Context<Self>) {
        self.cancel_voice();
        if Key::from_path(&self.path).as_ref() != Some(key) {
            return;
        }
        let Some(thread) = self.threads.get_mut(key) else {
            return;
        };
        let Some(field) = thread.editor.clone() else {
            return;
        };
        if self.connection.offline
            || thread.sending
            || !self.board.replies(key, thread.staged.is_some()).can_send
        {
            return;
        }
        let text = field.read(cx).value().to_owned();
        if thread.staged.is_none() && text.trim().is_empty() && thread.uploads.is_empty() {
            return;
        }
        let delayed = self
            .board
            .space(&key.space)
            .is_some_and(|s| s.send_delay > 0);
        // Even an immediate reply needs a durable key before it leaves the editor.
        if thread.staged.is_none()
            && (!self.demo
                || delayed
                || thread.chat.queue.working
                || thread.chat.delayed.is_some()
                || !thread.chat.queue.items.is_empty())
        {
            let files = std::mem::take(&mut thread.uploads);
            thread.empty = true;
            field.update(cx, |e, cx| {
                e.attachments.clear();
                e.set_value("", cx);
            });
            self.connection.drafts.write(key, "");
            self.queue_reply(key, text, files, cx);
            return;
        }
        if !self.demo
            && let Some(pick) = thread.staged.clone()
        {
            thread.sending = true;
            field.update(cx, |e, cx| {
                e.disabled = true;
                cx.notify()
            });
            let stopped = self
                .board
                .space(&key.space)
                .is_some_and(|s| s.current(&pick.agent).is_none());
            let cmd = Command::Handoff(key.clone(), pick, text, stopped);
            self.dispatch(cmd);
            return;
        }
        let files = std::mem::take(&mut thread.uploads)
            .into_iter()
            .map(|file| Attachment {
                url: None,
                filename: file.name(),
                id: file.name(),
                mime: String::new(),
                selected: match file {
                    Upload::File(p) => Some(p),
                    _ => None,
                },
            })
            .collect();
        thread.empty = true;
        thread.append(Message {
            mine: true,
            text,
            files,
            ..Default::default()
        });
        thread.chat.fold(&thread.messages);
        field.update(cx, |f, cx| {
            f.attachments.clear();
            f.set_value("", cx)
        });
        cx.notify()
    }
}

#[gpui::test]
fn composer_notices_fill_the_box_and_clear_the_floating_menu(cx: &mut gpui::TestAppContext) {
    let (app, win) =
        cx.add_window_view(|_, _| Desktop::new("/workspaces/w0/tasks/t0".into(), true, false));
    for width in [420., 1280.] {
        win.simulate_resize(gpui::size(px(width), px(800.)));
        for status in ["paused", "notstarted"] {
            win.update(|w, cx| {
                app.update(cx, |d, cx| {
                    d.board.tasks[0].status = status.into();
                    cx.notify()
                });
                w.draw(cx).clear(cx);
                w.draw(cx).clear(cx);
            });
            let notice = win.debug_bounds("composer-notice").unwrap();
            let composer = win.debug_bounds("task-composer").unwrap();
            assert_eq!(notice.size.width, composer.size.width);
            assert_eq!(notice.top() - composer.bottom(), px(8.));
            if width == 420. {
                let text = win.debug_bounds("composer-notice-text").unwrap();
                let menu = win.debug_bounds("floating-menu").unwrap();
                assert!(text.bottom() <= menu.top(), "{text:?} {menu:?}");
            }
        }
    }
}

#[gpui::test]
fn outgoing_replies_share_the_sent_column_until_the_feed_takes_over(cx: &mut gpui::TestAppContext) {
    use crate::worker::Update;
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    for (width, panel, working) in [
        (1440., false, false),
        (1056., true, true),
        (420., false, true),
    ] {
        let (app, view) = cx.add_window_view(|_, _| {
            let mut d = Desktop::new(path.into(), true, false);
            if !working {
                d.board.tasks[0].status = "completed".into();
            }
            d.panel = panel;
            d.board.spaces[0].send_delay = 2;
            let mut t = Thread::default();
            t.append(Message {
                mine: true,
                text: "Earlier".into(),
                id: "earlier".into(),
                ..Default::default()
            });
            t.chat.queue.working = working;
            d.threads.insert(key.clone(), t);
            d
        });
        view.simulate_resize(gpui::size(px(width), px(1080.)));
        view.update(|w, cx| {
            cx.set_reduce_motion(true);
            w.activate_window();
        });
        let send = |view: &mut gpui::VisualTestContext| {
            app.update(view, |d, cx| {
                d.dispatch_reply(&key, "Check the **export**".into(), vec![], cx);
                cx.notify();
            });
            view.run_until_parked();
        };
        let check = |view: &mut gpui::VisualTestContext, selector, i| {
            let sent = view.debug_bounds("message-1").unwrap();
            let bubble = view.debug_bounds(selector).unwrap();
            assert_eq!(bubble.right(), sent.right());
            view.update(|_, cx| {
                let list = &app.read(cx).threads[&key].list;
                let row = list.bounds_for_item(i).unwrap();
                assert!(row.contains(&bubble.center()), "{row:?} {bubble:?}");
                assert!(list.viewport_bounds().contains(&bubble.center()));
            });
            bubble
        };
        send(view);
        let first = check(view, "outgoing-0", 2);
        if working {
            send(view);
            assert!(check(view, "outgoing-1", 3).top() > check(view, "outgoing-0", 2).bottom());
            // Identical text, distinct keys. Even a lost POST result must not
            // requeue the one already echoed or consume its successor.
            app.update(view, |d, cx| {
                let q = &mut d.threads.get_mut(&key).unwrap().chat.queue;
                q.working = false;
                let (text, _, id) = q.next().unwrap();
                let m = crate::records::message(client::routes::Message {
                    id: Some("new".into()),
                    text: Some(text),
                    client_key: Some(id),
                    ..Default::default()
                });
                d.stream_update(Update::Feed(key.clone(), 2, vec![m], vec![]), cx);
            });
            view.run_until_parked();
            check(view, "message-2", 2);
            check(view, "outgoing-0", 3);
            assert!(view.debug_bounds("outgoing-1").is_none());
            app.update(view, |d, cx| {
                d.stream_update(Update::QueueResult(key.clone(), Some("timeout".into())), cx)
            });
            view.run_until_parked();
            check(view, "outgoing-0", 3);
            // POST first this time. Its row stays until the feed catches up.
            let id = app.update(view, |d, cx| {
                let q = &mut d.threads.get_mut(&key).unwrap().chat.queue;
                q.working = false;
                let (_, _, id) = q.next().unwrap();
                d.stream_update(Update::QueueResult(key.clone(), None), cx);
                id
            });
            view.run_until_parked();
            let posted = check(view, "outgoing-0", 3);
            app.update(view, |d, cx| {
                let m = Message {
                    mine: true,
                    id: "last".into(),
                    client_key: id,
                    text: "Check the **export**".into(),
                    ..Default::default()
                };
                d.stream_update(Update::Feed(key.clone(), 3, vec![m], vec![]), cx);
            });
            view.run_until_parked();
            assert_eq!(posted.top(), check(view, "message-3", 3).top());
            assert!(view.debug_bounds("outgoing-0").is_none());
        } else {
            for _ in 0..3 {
                view.update(|w, cx| w.draw(cx).clear(cx));
            }
            view.run_until_parked();
            REPLY_DRAWS.set(0);
            let tick = |v: &mut gpui::VisualTestContext| {
                v.executor()
                    .advance_clock(std::time::Duration::from_secs(1));
                v.run_until_parked();
            };
            tick(view);
            assert_eq!(first, view.debug_bounds("outgoing-0").unwrap());
            assert_eq!(REPLY_DRAWS.get(), 0);
            tick(view);
            assert!(view.debug_bounds("outgoing-0").is_none());
            assert_eq!(first.top(), check(view, "message-2", 2).top());
        }
    }
}

#[gpui::test]
fn submitting_follows_the_tail_but_ticking_does_not_move_a_reader(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let (app, view) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new(path.into(), true, false);
        d.board.spaces[0].send_delay = 5;
        let mut t = Thread::default();
        for i in 0..40 {
            t.append(Message {
                id: i.to_string(),
                text: "Earlier".into(),
                ..Default::default()
            });
        }
        d.threads.insert(key.clone(), t);
        d
    });
    view.simulate_resize(gpui::size(px(420.), px(800.)));
    let read = |view: &mut gpui::VisualTestContext| {
        app.update(view, |d, cx| {
            let t = d.threads.get_mut(&key).unwrap();
            t.chat.map.jump(&t.list, 5, true);
            cx.notify();
        });
        view.run_until_parked();
    };
    read(view);
    app.update(view, |d, cx| {
        d.queue_reply(
            &key,
            "A **draft**".into(),
            vec![Upload::Stored {
                name: "results.csv".into(),
                mime: "text/csv".into(),
                data: "YSxiCjEsMgo=".into(),
            }],
            cx,
        );
    });
    view.run_until_parked();
    assert!(view.debug_bounds("outgoing-0").is_some());
    read(view);
    view.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    view.run_until_parked();
    app.update(view, |d, cx| {
        let t = d.threads.get_mut(&key).unwrap();
        assert_eq!(t.list.logical_scroll_top().item_ix, 5);
        t.chat.map.pause(&t.list, false);
        cx.notify();
    });
    let click = |view: &mut gpui::VisualTestContext, label| {
        view.run_until_parked();
        let center = view.debug_bounds(label).unwrap().center();
        view.simulate_click(center, Default::default());
    };
    click(view, "Cancel");
    app.update(view, |d, cx| {
        let t = d.threads.get_mut(&key).unwrap();
        assert_eq!(t.editor.as_ref().unwrap().read(cx).value(), "A **draft**");
        assert_eq!(t.uploads[0].name(), "results.csv");
        t.chat.queue.working = true;
        d.send(&key, cx);
    });
    click(view, "results.csv");
    view.run_until_parked();
    app.update(view, |d, cx| {
        assert!(d.preview.take().is_some());
        cx.notify();
    });
    click(view, "Edit");
    view.simulate_input("changed");
    click(view, "Save");
    app.update(view, |d, _| {
        let item = &d.threads[&key].chat.queue.items[0];
        assert!(item.text.contains("changed"));
        assert_eq!(item.files[0].name(), "results.csv");
        assert!(item.editor.is_none());
    });
}
