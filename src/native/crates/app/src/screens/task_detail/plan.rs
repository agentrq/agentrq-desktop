// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use crate::conversation::plan::{Block, quote};

const PLAN: &str = r#"<path stroke-width="2" d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2m-3 7h3m-3 4h3m-6-4h.01M9 16h.01"/>"#;
const HINT: &str = "Comment on this step — the agent gets it as a message";

impl Desktop {
    fn start_comment(
        &mut self,
        key: &Key,
        step: String,
        mut p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dark {
            p.stage = 0x09090b;
        }
        let editor = cx.new(|cx| {
            let mut e = Editor::new(Mode::TextArea(2), HINT, p, cx);
            e.inline = Some(ui::editor::Inline {
                size: 12.,
                line: 18.,
                height: 36.,
                weight: FontWeight::NORMAL,
            });
            e
        });
        cx.subscribe(&editor, |_, _, event, cx| {
            if matches!(event, EditorEvent::Changed) {
                cx.notify()
            }
        })
        .detach();
        w.focus(&editor.focus_handle(cx), cx);
        self.threads.get_mut(key).unwrap().chat.comment = Some((step, editor));
    }

    fn finish_comment(&mut self, key: &Key, send: bool, cx: &mut Context<Self>) {
        let Some(thread) = self.threads.get_mut(key) else {
            return;
        };
        if send {
            let Some((step, editor)) = &thread.chat.comment else {
                return;
            };
            let value = editor.read(cx).value();
            if value.trim().is_empty()
                || !self.connection.team_id.is_empty()
                || !self.board.replies(key, false).can_send
                || !thread
                    .chat
                    .plan
                    .as_ref()
                    .is_some_and(|plan| plan.comments.contains_key(step))
            {
                return;
            }
            let message = quote(step, value);
            thread.chat.comment = None;
            self.dispatch_reply(key, message, vec![], cx);
        } else {
            thread.chat.comment = None;
        }
        cx.notify();
    }

    /// A message on its way out: queued while the agent works, otherwise held
    /// for the workspace's send delay. Replies, reactions and plan comments
    /// all go through here.
    pub(crate) fn dispatch_reply(
        &mut self,
        key: &Key,
        text: String,
        files: Vec<Upload>,
        cx: &mut Context<Self>,
    ) {
        self.flush_delayed(key);
        let seconds = self.board.space(&key.space).map_or(0, |s| s.send_delay);
        let Some(queue) = self.threads.get(key).map(|t| &t.chat.queue) else {
            return;
        };
        if seconds == 0 || queue.working || queue.items.iter().any(|p| !p.held) {
            self.enqueue(key, text, files);
            return;
        }
        let k = key.clone();
        let timer = cx.spawn(async move |app, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
                let ticking = app.update(cx, |d, cx| {
                    let Some(held) = d.threads.get_mut(&k).and_then(|t| t.chat.delayed.as_mut())
                    else {
                        return false;
                    };
                    held.seconds -= 1;
                    cx.notify();
                    if held.seconds == 0 {
                        d.flush_delayed(&k);
                        return false;
                    }
                    true
                });
                if !matches!(ticking, Ok(true)) {
                    return;
                }
            }
        });
        self.threads.get_mut(key).unwrap().chat.delayed = Some(crate::conversation::Delayed {
            text,
            files,
            seconds,
            _timer: timer,
        });
        self.keep_queue(key);
    }

    pub(crate) fn flush_delayed(&mut self, key: &Key) {
        if let Some(held) = self
            .threads
            .get_mut(key)
            .and_then(|t| t.chat.delayed.take())
        {
            self.enqueue(key, held.text, held.files);
            // Asked for while the agent could take it, it goes as the web
            // sends it: the server keeps it for an agent gone since.
            if !self.board.replies(key, false).can_send {
                self.send_head(key);
            }
        }
    }

    fn take_back(&mut self, key: &Key, cx: &mut Context<Self>) {
        let Some(t) = self.threads.get_mut(key) else {
            return;
        };
        if let Some(editor) = &t.editor
            && let Some(held) = t.chat.delayed.take()
        {
            let mut text = editor.read(cx).value().to_owned();
            if !text.is_empty() {
                text.push_str("\n\n");
            }
            text.push_str(&held.text);
            editor.update(cx, |e, cx| e.set_value(&text, cx));
            // Setting a value tells nobody, so the draft is written here.
            self.connection.drafts.write(key, &text);
            t.empty = false;
            t.uploads.extend(held.files);
            let names = t.uploads.iter().map(Upload::name).collect();
            editor.update(cx, |e, cx| {
                e.attachments = names;
                cx.notify()
            });
        }
        self.keep_queue(key);
    }

    pub(super) fn countdown(
        &self,
        key: &Key,
        held: &crate::conversation::Delayed,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let k = key.clone();
        let send = key.clone();
        column().mx(px(16.)).mb(px(6.)).items_end().child(
            column()
                .relative()
                .max_w(gpui::relative(0.9))
                .px(px(14.))
                .py(px(10.))
                .gap(px(6.))
                .child(ui::rows::dashed_outline(p.rail, 12.))
                .child(
                    row()
                        .gap(px(6.))
                        .child(div().size(px(6.)).rounded_full().bg(rgb(p.ink)))
                        .child(
                            text(format!("Sending in {}s…", held.seconds), 9., 13.5, p.quiet)
                                .font_weight(FontWeight::SEMIBOLD),
                        ),
                )
                .child(text(held.text.clone(), 13., 21.125, p.button))
                .children(held.files.iter().map(|f| text(f.name(), 11., 16., p.quiet)))
                .child(
                    row()
                        .mt(px(6.))
                        .pt(px(12.))
                        .border_t_1()
                        .border_color(rgb(p.rail))
                        .gap(px(8.))
                        .justify_end()
                        .child(
                            button("cancel-delay", "Cancel", p, cx, move |d, _, cx| {
                                d.take_back(&k, cx)
                            })
                            .px(px(10.))
                            .py(px(4.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(p.rail))
                            .child(ui::rows::tracked(
                                "CANCEL",
                                10.,
                                1.,
                                p.ink,
                                FontWeight::BOLD,
                            )),
                        )
                        .child(
                            button("send-delay", "Send Now", p, cx, move |d, _, _| {
                                d.flush_delayed(&send)
                            })
                            .px(px(10.))
                            .py(px(4.))
                            .rounded(px(4.))
                            .bg(rgb(p.accent))
                            .child(ui::rows::tracked(
                                "SEND NOW",
                                10.,
                                1.,
                                p.stage,
                                FontWeight::BOLD,
                            )),
                        ),
                ),
        )
    }

    fn comment_form(
        &self,
        key: &Key,
        editor: &Entity<Editor>,
        disabled: bool,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let k = key.clone();
        let field = editor.read(cx);
        let empty = field.value().is_empty();
        let disabled = disabled || field.value().trim().is_empty();
        let input = div()
            .id("step-comment")
            .relative()
            .border_1()
            .rounded(px(4.))
            .px(px(8.))
            .py(px(6.))
            .bg(rgb(field.palette.stage))
            .border_color(rgb(if field.focus_handle(cx).is_focused(w) {
                p.muted
            } else {
                edge(p)
            }))
            .capture_key_down(cx.listener(move |this, e: &KeyDownEvent, _, cx| {
                match e.keystroke.key.as_str() {
                    "enter" if e.keystroke.modifiers == gpui::Modifiers::default() => {
                        this.finish_comment(&k, true, cx)
                    }
                    "escape" => this.finish_comment(&k, false, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(editor.clone())
            .when(empty, |d| {
                d.child(
                    text(HINT, 12., 18., p.muted)
                        .absolute()
                        .left(px(8.))
                        .top(px(6.))
                        .right(px(8.))
                        .max_h(px(36.))
                        .overflow_hidden(),
                )
            });
        let mut actions = row().gap(px(8.)).justify_end();
        for (label, send) in [("Cancel", false), ("Send", true)] {
            let k = key.clone();
            let off = send && disabled;
            actions = actions.child(
                pressable(("plan", usize::from(send)), label, p)
                    .when(!off, |b| {
                        b.on_click(cx.listener(move |d, _, _, cx| d.finish_comment(&k, send, cx)))
                    })
                    .when(off, |b| {
                        b.cursor_default()
                            .tab_stop(false)
                            .a11y_synthetic_children(ui::rows::disabled)
                    })
                    .border_1()
                    .border_color(rgb(if send { p.accent } else { p.rail }))
                    .bg(rgb(if send { p.accent } else { p.stage }))
                    .rounded(px(4.))
                    .py(px(4.))
                    .px(px(10.))
                    .child(
                        ui::rows::tracked(
                            &label.to_uppercase(),
                            10.,
                            1.,
                            if send { p.stage } else { p.ink },
                            FontWeight::BOLD,
                        )
                        .line_height(px(15.)),
                    ),
            );
        }
        column()
            .ml(px(20.))
            .mt(px(6.))
            .gap(px(6.))
            .child(input)
            .child(actions)
    }

    pub(super) fn plan_panel(
        &self,
        key: &Key,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let chat = &self.threads[key].chat;
        let plan = chat.plan.as_ref()?;
        let open = chat.plan_open;
        let k = key.clone();
        let toggle = button("plan-toggle", "Plan", bar_palette(p), cx, move |d, _, _| {
            let chat = &mut d.threads.get_mut(&k).unwrap().chat;
            chat.plan_open = !chat.plan_open;
        });
        let mut panel = panel(p)
            .debug_selector(|| "plan-bar".into())
            .child(bar_title(
                toggle,
                PLAN,
                "Plan",
                plan.progress.clone(),
                &plan.summary,
                open,
                false,
                plan.count,
                p,
            ));
        let amount = ui::motion::transition("plan-open", f32::from(open), ui::motion::FADE, w, cx);
        if !open && amount == 0. {
            return Some(panel);
        }
        let disabled = !self.team().is_empty() || !self.board.replies(key, false).can_send;
        let mut body = column()
            .id("task-plan-body")
            .max_h(ui::motion::height(w.viewport_size().height * 0.45, amount))
            .opacity(amount)
            .overflow_y_scroll()
            .px(px(12.))
            .py(px(12. * amount))
            .gap(px(6.));
        let comment = |value: &str| {
            text(value.to_owned(), 11., 16.5, secondary(p))
                .border_l_2()
                .border_color(rgb(edge(p)))
                .pl(px(8.))
        };
        for (i, block) in plan.blocks.iter().enumerate() {
            match block {
                Block::Markdown(doc) => {
                    let mut view = View::new(
                        p,
                        std::rc::Rc::new(cx.processor(|t, a, w, cx| {
                            if let Action::Link(url) = a {
                                t.message_link(url, w, cx)
                            }
                        })),
                        cx,
                    );
                    view.palette.ink = secondary(p);
                    view.conversation = true;
                    view.markdown_size = Some(12.);
                    body = body.child(
                        doc.view(&view)
                            .flex_none()
                            .text_size(px(12.))
                            .line_height(px(19.8)),
                    );
                }
                Block::Step { text: step, done } => {
                    let current = !done && step == &plan.summary;
                    let ink = if self.dark { 0xffffff } else { p.ink };
                    let check = row()
                        .flex_none()
                        .justify_center()
                        .mt(px(3.))
                        .size(px(12.))
                        .rounded(px(3.))
                        .border_1()
                        .border_color(rgb(if *done || current {
                            ink
                        } else if self.dark {
                            p.idle
                        } else {
                            p.rail
                        }))
                        .when(*done, |d| {
                            d.bg(rgb(ink)).child(icon(
                                r#"<path stroke-width="4" d="M5 13l4 4L19 7"/>"#,
                                8.,
                                if self.dark { 0 } else { 0xffffff },
                            ))
                        })
                        .when(current, |d| d.child(ui::motion::pulse_dot(6., ink)));
                    let k = key.clone();
                    let s = step.clone();
                    let list = &plan.comments[step];
                    let tip = format!("Comment on: {step}");
                    let reply = pressable(("comment", i), tip.clone(), p)
                        .tooltip(ui::tooltip::title(tip.clone()))
                        .when(!disabled, |b| {
                            b.on_click(cx.listener(move |d, _, w, cx| {
                                d.start_comment(&k, s.clone(), p, w, cx);
                                cx.notify()
                            }))
                        })
                        .when(disabled, |b| {
                            b.opacity(0.4)
                                .cursor_default()
                                .tab_stop(false)
                                .a11y_synthetic_children(ui::rows::disabled)
                        })
                        .when(!disabled && list.is_empty(), |b| {
                            b.opacity(0.6).group_hover("step", |s| s.opacity(1.))
                        })
                        .px(px(4.))
                        .flex_none()
                        .gap(px(4.))
                        .child(comment_icon(p))
                        .when(!list.is_empty(), |b| {
                            b.child(
                                text(list.len().to_string(), 9., 13.5, p.muted)
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                        });
                    let mut item = column().flex_none().min_w_0().child(
                        div()
                            .flex()
                            .group("step")
                            .items_start()
                            .gap(px(8.))
                            .child(check)
                            .child(
                                text(
                                    step.clone(),
                                    11.,
                                    if i % 2 == 0 { 16. } else { 17. },
                                    if *done {
                                        p.muted
                                    } else if current {
                                        p.ink
                                    } else {
                                        secondary(p)
                                    },
                                )
                                .flex_1()
                                .min_w_0()
                                .when(*done, |d| d.line_through())
                                .when(current, |d| d.font_weight(FontWeight::SEMIBOLD)),
                            )
                            .child(reply),
                    );
                    for c in list {
                        item = item.child(comment(c).mt(px(4.)).ml(px(20.)));
                    }
                    if let Some((s, editor)) = &chat.comment
                        && step == s
                    {
                        item = item.child(self.comment_form(key, editor, disabled, p, w, cx));
                    }
                    body = body.child(item);
                }
            }
        }
        if !plan.earlier.is_empty() {
            let mut earlier = column()
                .flex_none()
                .mt(px(8.))
                .pt(px(8.))
                .border_t_1()
                .border_color(rgb(p.line))
                .child(group_title("Earlier steps", p));
            for (step, c) in &plan.earlier {
                earlier = earlier
                    .child(
                        text(step.clone(), 11., 16.5, p.muted)
                            .line_through()
                            .mt(px(6.)),
                    )
                    .child(comment(c));
            }
            body = body.child(earlier);
        }
        panel = panel.child(body);
        Some(panel)
    }
}

#[gpui::test]
fn plan_editor_preserves_composer_and_queues_a_quote(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.simulate_resize(gpui::size(px(1050.), px(720.)));
    let start = |w: &mut Window, cx: &mut gpui::App| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            let t = d.threads.get_mut(&key).unwrap();
            t.editor
                .clone()
                .unwrap()
                .update(cx, |e, cx| e.set_value("draft", cx));
            t.chat.plan = Some(crate::conversation::plan::Plan::parse("- [ ] Review"));
            t.chat.plan_open = true;
            t.chat.queue.working = true;
            d.start_comment(&key, "Review".into(), theme::LIGHT, w, cx);
            cx.notify();
        });
        w.draw(cx).clear(cx);
    };
    cx.update(start);
    cx.simulate_keystrokes("enter x escape");
    cx.update(|w, cx| {
        let chat = &app.read(cx).threads[&key].chat;
        assert!(chat.comment.is_none() && chat.queue.items.is_empty());
        start(w, cx);
    });
    cx.simulate_keystrokes("a shift-enter b enter");
    cx.update(|_, cx| {
        let t = &app.read(cx).threads[&key];
        assert_eq!(t.editor.as_ref().unwrap().read(cx).value(), "draft");
        assert!(t.chat.comment.is_none());
        assert_eq!(t.chat.queue.items[0].text, "> Plan step: Review\n\na\nb");
    });
}

#[gpui::test]
fn plan_countdown_delivers_once_to_its_original_task(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            d.dispatch_reply(&key, "immediate".into(), vec![], cx);
            assert_eq!(d.threads[&key].messages.last().unwrap().text, "immediate");
            d.board.spaces[0].send_delay = 2;
            d.dispatch_reply(&key, "first".into(), vec![], cx);
            d.dispatch_reply(&key, "second".into(), vec![], cx);
            assert_eq!(d.threads[&key].messages.last().unwrap().text, "first");
        });
        w.draw(cx).clear(cx);
    });
    let tick = |cx: &gpui::VisualTestContext| {
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
    };
    tick(cx);
    cx.update(|_, cx| {
        assert_eq!(
            app.read(cx).threads[&key]
                .chat
                .delayed
                .as_ref()
                .unwrap()
                .seconds,
            1
        );
    });
    tick(cx);
    cx.update(|_, cx| {
        app.update(cx, |d, cx| {
            assert!(d.threads[&key].chat.delayed.is_none());
            assert_eq!(d.threads[&key].messages.last().unwrap().text, "second");
            d.dispatch_reply(&key, "take back".into(), vec![], cx);
            d.take_back(&key, cx);
            assert_eq!(
                d.threads[&key].editor.as_ref().unwrap().read(cx).value(),
                "take back"
            );
            d.dispatch_reply(&key, "more".into(), vec![], cx);
            d.take_back(&key, cx);
            assert_eq!(
                d.threads[&key].editor.as_ref().unwrap().read(cx).value(),
                "take back\n\nmore"
            );
            d.dispatch_reply(&key, "old task".into(), vec![], cx);
            d.visit("/tasks/active/w3/t3".into());
            assert_eq!(d.threads[&key].messages.last().unwrap().text, "old task");
        })
    });
    tick(cx);
    tick(cx);
    cx.update(|_, cx| {
        app.update(cx, |d, cx| {
            assert_eq!(
                d.threads[&key]
                    .messages
                    .iter()
                    .filter(|m| m.text == "old task")
                    .count(),
                1
            );
            assert!(d.threads[&key].chat.delayed.is_none());
            d.visit(path.into());
            d.dispatch_reply(&key, "mid turn".into(), vec![], cx);
            d.threads.get_mut(&key).unwrap().chat.queue.working = true;
            d.flush_delayed(&key);
            assert_eq!(d.threads[&key].chat.queue.items[0].text, "mid turn");
            assert!(d.threads[&key].chat.delayed.is_none());
        })
    });
}

#[gpui::test]
fn the_composer_and_reactions_wait_out_the_send_delay(cx: &mut gpui::TestAppContext) {
    let path = "/tasks/active/w0/t0";
    let key = Key::from_path(path).unwrap();
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |d, cx| {
            d.board.spaces[0].send_delay = 5;
            let before = d.threads[&key].messages.len();
            let editor = d.threads[&key].editor.clone().unwrap();
            editor.update(cx, |e, cx| e.set_value("with a file", cx));
            d.add_files(&key, vec![Upload::File("/tmp/notes.txt".into())], cx);
            d.send(&key, cx);
            let held = d.threads[&key].chat.delayed.as_ref().unwrap();
            assert_eq!((&*held.text, held.files.len()), ("with a file", 1));
            assert_eq!(d.threads[&key].messages.len(), before);
            assert!(editor.read(cx).value().is_empty());
            assert!(d.threads[&key].uploads.is_empty());
            d.take_back(&key, cx);
            assert_eq!(editor.read(cx).value(), "with a file");
            assert_eq!(editor.read(cx).attachments, ["notes.txt"]);
            assert_eq!(d.threads[&key].uploads.len(), 1);
            d.queue_reply(&key, "👍".into(), vec![], cx);
            assert_eq!(d.threads[&key].chat.delayed.as_ref().unwrap().text, "👍");
            assert_eq!(d.threads[&key].messages.len(), before);
        });
        w.draw(cx).clear(cx);
    });
}
