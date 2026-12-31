// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V026 • Only visible messages are laid out. Each task retains its editor and
//! list anchor when the user moves to another route.
use super::*;
use ui::controls::input::Field;
const CHAT: &str = r#"<path d="M4 17a9 8 0 1 1 4 2l-5 2zM8 12h.1M12 12h.1M16 12h.1"/>"#;
const TOOLS: &str = r#"<path d="M3 18L16 5l3 3L6 21zM6 5l14 14"/>"#;
const PANEL: &str = r#"<rect x="3" y="5" width="18" height="14" rx="1"/><path d="M14 5v14"/>"#;
const FILE: &str = r#"<path d="M6 3h7l6 6v12H6z"/>"#;
const CLIP: &str = r#"<path d="M20 12l-9 9a6 6 0 01-8-8L14 2a4 4 0 016 6l-9 9a2 2 0 01-3-3l8-8"/>"#;
const SEND: &str = r#"<path d="M12 20V4m-7 7 7-7 7 7"/>"#;
impl Desktop {
    pub(super) fn conversation(&mut self, p: Palette, narrow: bool, cx: &mut Context<Self>) -> Div {
        let Some(key) = Key::from_path(&self.path) else {
            return div().child("Task unavailable");
        };
        let thread = self.threads.entry(key.clone()).or_insert_with(|| {
            if self.demo {
                demo_thread(&key)
            } else {
                Thread::default()
            }
        });
        let field = thread
            .editor
            .get_or_insert_with(|| {
                let f = cx.new(|cx| {
                    Field::toolbar("Type instructions… (Cmd ⌘ + Enter to send)", self.dark, cx)
                });
                cx.observe(&f, |_, _, cx| cx.notify()).detach();
                f
            })
            .clone();
        let list_state = thread.list.clone();
        let task = self.board.task(&key);
        let title = task.map_or_else(|| key.id.clone(), |t| t.title.clone());
        let status = task.map_or("", |t| t.status.as_str());
        let color = task.map_or(p.muted, |t| t.tone().color(p));
        let pad = if narrow { 14. } else { 16. };
        let mut tabs = bar(p).h(px(29.)).rounded(px(8.));
        for (id, svg, tools) in [("Chat", CHAT, false), ("Trajectory", TOOLS, true)] {
            tabs = tabs.child(
                button(id, id, p, cx, move |t, _, _| t.trajectory = tools)
                    .w(px(35.))
                    .h(px(23.))
                    .justify_center()
                    .when(tools == self.trajectory, |d| {
                        d.bg(rgb(if self.dark { p.rail } else { p.stage }))
                            .shadow_sm()
                    })
                    .child(icon(
                        svg,
                        14.,
                        if tools == self.trajectory {
                            p.accent
                        } else {
                            p.quiet
                        },
                    )),
            )
        }
        let header = row()
            .flex_none()
            .px(px(pad))
            .pt(px(if narrow { 20. } else { 12. }))
            .pb(px(6.))
            .gap(px(6.))
            .child(
                button("back", "Back", p, cx, |t, _, _| t.back(false))
                    .w(px(20.))
                    .child(icon(BACK, 18., p.quiet)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::BLACK)
                    .text_size(px(if narrow { 18. } else { 20. }))
                    .line_height(px(25.))
                    .child(title),
            )
            .child(tabs)
            .child(
                button("panel", "Open side panel", p, cx, |t, _, _| {
                    t.panel = !t.panel
                })
                .size(px(29.))
                .justify_center()
                .bg(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                .child(icon(PANEL, 14., p.muted)),
            )
            .child(
                bar(p)
                    .h(px(29.))
                    .gap(px(6.))
                    .px(px(10.))
                    .child(div().size(px(6.)).rounded_full().bg(rgb(color)))
                    .when(!narrow, |d| {
                        d.child(
                            text(status.to_uppercase(), 10., 15., p.button)
                                .font_weight(FontWeight::BOLD),
                        )
                    })
                    .child(icon(r#"<path d="M5 9l7 7 7-7"/>"#, 10., p.muted)),
            );
        let feed = list(
            list_state,
            cx.processor(move |this, index, _, cx| {
                this.message(&key, index, p, narrow, cx).into_any_element()
            }),
        )
        .flex_1()
        .min_h_0()
        .w_full();
        let composer = self.composer(field, p, narrow, cx);
        column()
            .size_full()
            .min_w_0()
            .child(header)
            .child(feed)
            .child(composer)
    }
    fn message(
        &mut self,
        key: &Key,
        i: usize,
        p: Palette,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let thread = &self.threads[key];
        let mut body = column().px(px(if narrow { 14. } else { 16. })).w_full();
        let Some(m) = thread.messages.get(i) else {
            if self.board.task(key).is_some_and(|t| t.status == "ongoing") {
                body = body.child(
                    text(
                        if self.demo {
                            "•••   Agent is working · 0s"
                        } else {
                            "•••   Agent is working"
                        },
                        11.,
                        17.,
                        p.quiet,
                    )
                    .mt(px(4.))
                    .font_weight(FontWeight::MEDIUM),
                )
            }
            return body;
        };
        let mut block = column()
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
            .bg(rgb(if self.dark { 0x121214 } else { 0xfbfbfc }))
            .text_size(px(13.))
            .line_height(px(20.));
        if i == 0 {
            let key = key.clone();
            block=block.child(row().h(px(21.)).mb(px(7.)).border_b_1().border_color(rgb(if self.dark{p.line}else{0xf3f4f6})).gap(px(12.)).justify_end()
                .child(text("MD",9.,14.,p.button).font_weight(FontWeight::BOLD))
                .child(button("copy","Copy task",p,cx,move|this,_,cx|cx.write_to_clipboard(ClipboardItem::new_string(this.threads[&key].messages[0].text.clone()))).child(icon(r#"<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M6 14H4V4h10v2"/>"#,12.,p.muted)))
                .child(icon(r#"<path d="M6 15l6-6 6 6"/>"#,12.,p.muted)));
        } else {
            block = block.mt(px(10.)).child(
                text(if m.mine { "You" } else { "Agent" }, 11., 18., p.quiet)
                    .font_weight(FontWeight::SEMIBOLD),
            );
        }
        if self.trajectory {
            block = block.child(text(format!("Message {i}"), 10., 16., p.muted))
        }
        body = body.child(block.child(m.text.clone()));
        if !m.files.is_empty() {
            let mut chips =
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(12.))
                    .mt(px(if i == 0 { 32. } else { 8. }));
            for file in &m.files {
                let id = file.id.clone();
                let attachment = file.clone();
                chips = chips.child(
                    button(
                        format!("file-{i}-{id}"),
                        file.filename.clone(),
                        p,
                        cx,
                        move |t, _, cx| t.preview_file(attachment.clone(), cx),
                    )
                    .h(px(42.))
                    .px(px(17.))
                    .gap(px(16.))
                    .shadow_sm()
                    .bg(rgb(if self.dark { p.stage } else { p.hover }))
                    .border_1()
                    .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                    .rounded(px(12.))
                    .child(icon(FILE, 16., p.quiet))
                    .child(
                        text(file.filename.to_uppercase(), 10., 15., p.quiet)
                            .font_weight(FontWeight::BOLD),
                    ),
                )
            }
            body = body.child(chips)
        }
        body
    }
    fn composer(&self, field: Entity<Field>, p: Palette, narrow: bool, cx: &Context<Self>) -> Div {
        let empty = field.read(cx).text().trim().is_empty();
        let controls = row()
            .gap(px(8.))
            .h(px(24.))
            .child(
                button("attach", "Attach files", p, cx, |t, _, cx| t.attach(cx))
                    .size(px(24.))
                    .justify_center()
                    .child(icon(CLIP, 14., p.quiet)),
            )
            .child(icon(
                r#"<circle cx="12" cy="12" r="10"/><path d="M8 14q4 5 8 0M9 9h.1M15 9h.1"/>"#,
                14.,
                p.quiet,
            ))
            .child(
                bar(p)
                    .h(px(24.))
                    .px(px(8.))
                    .child(text("◎  YOLO", 9., 14., p.muted).font_weight(FontWeight::BOLD)),
            )
            .child(bar(p).h(px(24.)).px(px(6.)).child(text(
                if narrow { "A" } else { "A   Agent  ﹀" },
                10.,
                15.,
                p.button,
            )))
            .child(fill())
            .child(
                button("send", "Send", p, cx, |t, _, cx| t.send(cx))
                    .size(px(24.))
                    .justify_center()
                    .rounded_full()
                    .bg(rgb(p.accent))
                    .when(empty, |d| d.opacity(0.3))
                    .child(icon(SEND, 16., p.stage)),
            );
        let mut box_ = column()
            .bg(rgb(if self.dark { p.line } else { p.stage }))
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(if self.dark { p.rail } else { p.line }))
            .shadow_sm()
            .px(px(12.))
            .pb(px(8.));
        if let Some(key) = Key::from_path(&self.path) {
            for (i, path) in self.threads[&key].uploads.iter().enumerate() {
                let k = key.clone();
                box_ = box_.child(
                    button(("remove", i), "Remove", p, cx, move |t, _, _| {
                        t.threads.get_mut(&k).unwrap().uploads.remove(i);
                    })
                    .child(format!(
                        "{}  ×",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    )),
                )
            }
        }
        box_ = box_
            .child(row().h(px(50.)).child(field).on_key_down(cx.listener(
                |t, e: &KeyDownEvent, _, cx| {
                    let k = &e.keystroke;
                    if k.key == "enter" && (k.modifiers.control || k.modifiers.platform) {
                        t.send(cx);
                        cx.notify()
                    }
                    if k.key != "escape"
                        && !(k.key == "k" && (k.modifiers.control || k.modifiers.platform))
                    {
                        cx.stop_propagation()
                    }
                },
            )))
            .child(controls);
        div()
            .flex_none()
            .mx(px(if narrow { 8. } else { 0. }))
            .pt(px(if narrow { 8. } else { 16. }))
            .px(px(if narrow { 4. } else { 16. }))
            .pb(px(if narrow { 32. } else { 16. }))
            .border_t_1()
            .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
            .child(box_)
    }
    fn attach(&mut self, cx: &mut Context<Self>) {
        let Some(key) = Key::from_path(&self.path) else {
            return;
        };
        let select = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(files))) = select.await {
                let _ = this.update(cx, |t, cx| {
                    if let Some(thread) = t.threads.get_mut(&key) {
                        thread.uploads.extend(files);
                        cx.notify()
                    }
                });
            }
        })
        .detach();
    }
    fn send(&mut self, cx: &mut Context<Self>) {
        let Some(key) = Key::from_path(&self.path) else {
            return;
        };
        let Some(thread) = self.threads.get_mut(&key) else {
            return;
        };
        let Some(field) = thread.editor.clone() else {
            return;
        };
        let text = field.read(cx).text().to_owned();
        if text.trim().is_empty() && thread.uploads.is_empty() {
            return;
        }
        let files = std::mem::take(&mut thread.uploads)
            .into_iter()
            .map(|path| Attachment {
                selected: Some(path.clone()),
                id: path.to_string_lossy().into(),
                filename: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into(),
            })
            .collect();
        thread.append(Message {
            mine: true,
            text,
            files,
        });
        field.update(cx, |f, cx| f.set_text(String::new(), cx));
        cx.notify()
    }
}
