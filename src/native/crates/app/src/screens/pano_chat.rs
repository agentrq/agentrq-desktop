// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Supervisor messages and the task created from a note.
use super::*;

impl Desktop {
    pub(super) fn send_note_chat(&mut self, cx: &mut Cx) {
        let notes = &mut self.pages.notes;
        let input = notes.value("board", "Message supervisor", cx);
        let msg = input.trim();
        if notes.busy || msg.is_empty() {
            return;
        }
        if self.demo {
            self.visit("/pano/chat/w0/t0".into());
            return;
        }
        let Some(ws) = self
            .board
            .spaces
            .iter()
            .find(|s| s.name == "supervisor" && s.parent.is_empty() && s.connected)
        else {
            self.toast = Some("Supervisor offline".into());
            return;
        };
        let workspace = ws.id.clone();
        let tag = notes.tag.clone();
        let doc = tag.as_deref().map(|id| {
            (
                id,
                notes
                    .docs
                    .iter()
                    .find(|d| d.id == tag)
                    .and_then(|d| d.title.as_deref())
                    .unwrap_or_default(),
            )
        });
        let (title, body) = chat_task(msg, doc);
        let files = notes.uploads.clone();
        let Some(mut payload) = self.pano_payload(&workspace, ws.allow_all, &title, &body, cx)
        else {
            return;
        };
        payload["task"]["attachments"] = json!(files);
        if let Some(id) = tag {
            payload["panoDocId"] = json!(id)
        }
        self.pages.notes.busy = true;
        run(
            self.profile.clone(),
            cx,
            move |api| async move { send_payload(&api, &workspace, payload, &files).await },
            move |t, res, cx| {
                let notes = &mut t.pages.notes;
                notes.busy = false;
                match res {
                    Ok((k, scheduled)) => {
                        if notes.value("board", "Message supervisor", cx) == input {
                            notes.set("board", "Message supervisor", "", cx);
                        }
                        notes.tag = None;
                        notes.uploads.clear();
                        t.reset_pano_options();
                        if scheduled {
                            t.toast = Some("Task scheduled".into())
                        } else if base(&t.path) == "/pano" {
                            t.visit(k.path("/pano/chat"))
                        }
                    }
                    Err(e) => t.toast = Some(failure(&e)),
                }
            },
        )
    }
    pub(super) fn note_chat(&mut self, p: Palette, size: f32, w: &Window, cx: &mut Cx) -> Div {
        let notes = &mut self.pages.notes;
        let field = notes.field("board", "Message supervisor", "", Mode::Composer, p, cx);
        let mut area = column()
            .flex_none()
            .px(px(16.))
            .pt(px(12.))
            .pb(px(16.))
            .gap(px(8.));
        let ws = self
            .board
            .spaces
            .iter()
            .find(|s| s.name == "supervisor" && s.parent.is_empty());
        let live = self.demo || ws.is_some_and(|s| s.connected);
        let disabled = !live || notes.busy;
        if field.read(cx).disabled != disabled {
            field.update(cx, |e, cx| {
                e.disabled = disabled;
                cx.notify()
            });
        }
        if !live {
            let path = ws
                .map(|s| format!("/workspaces/{}", s.id))
                .unwrap_or_else(|| "/workspaces/new".into());
            let dark = self.dark;
            return area.child(column().relative()
                .child(field)
                .when(notes.value("board","Message supervisor",cx).is_empty(), |d| d.child(
                    text("Connect your supervisor agent to start chatting",14.,20.,p.muted)
                    .absolute().top(px(12.)).left(px(14.)))))
                .child(row().gap(px(12.)).h(px(34.)).px(px(12.)).rounded(px(6.)).border_1()
                    .border_color(rgb(if dark {0x82181a} else {0xffc9c9}))
                    .bg(rgb(if dark {0x361014} else {0xfef2f2}))
                    .child(swatch(0xfb2c36,10.))
                    .child(text("Supervisor offline. Connect your supervisor agent to start chatting.",11.,16.5,if dark {0xffa2a2}else{0xc10007}).font_weight(FontWeight::BOLD))
                    .child(fill())
                    .when(ws.is_some(),|d|d.child(button("connect","Connect",p,cx,move|t,_,_|t.visit(path.clone())).child(text("Connect",11.,16.5,if dark {0xffa2a2}else{0xc10007}).underline().font_weight(FontWeight::BOLD)))));
        }
        let input = field.read(cx).value().to_string();
        let docs = notes
            .docs
            .iter()
            .filter_map(|d| Some((d.id.clone()?, d.title.clone()?)))
            .collect::<Vec<_>>();
        if field.read(cx).documents != docs {
            field.update(cx, |e, cx| {
                e.documents = docs;
                cx.notify()
            });
        }
        if let Some(tag) = &notes.tag {
            // One deleted meanwhile is refused, so it has to be there to take off.
            let doc = notes.docs.iter().find(|d| d.id.as_ref() == Some(tag));
            let title = doc.map_or("deleted note", |d| d.title.as_deref().unwrap_or_default());
            let note = format!("The task is linked to {title}");
            area = area.child(
                chip("untag", format!("#{title} ×"), p, cx, |t, _, _| {
                    t.pages.notes.tag = None
                })
                .aria_label("Untag the doc")
                .aria_description(note.clone())
                .tooltip(ui::tooltip::title(note.clone())),
            )
        }
        for (i, f) in notes.uploads.iter().enumerate() {
            area = area.child(chip(
                ("upload", i),
                format!("{} ×", f.filename.as_deref().unwrap_or_default()),
                p,
                cx,
                move |t, _, _| {
                    let notes = &mut t.pages.notes;
                    if !notes.busy && i < notes.uploads.len() {
                        notes.uploads.remove(i);
                    }
                },
            ))
        }
        let scope = notes
            .chat_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        let busy = notes.busy;
        let id = ws.map_or_else(|| "supervisor".to_owned(), |s| s.id.clone());
        let allow = ws.is_some_and(|s| s.allow_all);
        let controls = self.pano_options(
            id.clone(),
            allow,
            size < 672.,
            busy,
            &field,
            |t, _, cx| {
                if !t.pages.notes.busy {
                    t.pages.notes.busy = true;
                    pick(t, cx, finish_attachments)
                }
            },
            p,
            cx,
        );
        #[cfg(feature = "voice")]
        {
            area = area.children(self.voice_status(&field, &id, p, cx));
        }
        area.child(column().relative().rounded(px(4.)).shadow_sm().child(self.measure_agent_box())
            .track_focus(&scope).border_1().border_color(rgb(ui::editor::card_edge(p, scope.contains_focused(w,cx))))
            .bg(rgb(if self.dark {p.line} else {p.stage}))
            .on_key_down(cx.listener(|t, e: &gpui::KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" && t.close_pano_options() {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(field)
            .when(input.is_empty(),|d|d.child(text("Ask supervisor about the Pano, # to tag a doc... (Cmd ⌘ + Enter to send)",13.,20.,p.muted).absolute().top(px(12.)).left(px(14.)).right(px(14.))))
            .child(controls.absolute().bottom(px(8.)).left(px(13.)).right(px(48.))))
    }
}
fn chat_task(msg: &str, doc: Option<(&str, &str)>) -> (String, String) {
    let msg = msg.trim();
    let first = msg.lines().next().unwrap_or_default().trim();
    let title = if first.encode_utf16().count() > 80 {
        let mut end = 0;
        let short = first
            .chars()
            .take_while(|c| {
                end += c.len_utf16();
                end <= 79
            })
            .collect::<String>();
        format!("{}…", short.trim_end())
    } else {
        first.to_owned()
    };
    let about = doc.map_or_else(String::new, |(id, title)| {
        format!("It is about the Pano doc `{id}` (\"{title}\"): read it with the pano tool first. ")
    });
    let body = format!(
        "{msg}\n\n---\nSent from the Pano chat: the person is looking at the Pano board, the account's shared docs. {about}They may want a doc posted or changed, or to talk about one: read the board with the pano tool when it helps. Reply in this task."
    );
    (title, body)
}

#[std::prelude::v1::test]
fn chat_task_keeps_the_doc_and_bounds_the_first_line() {
    let (title, body) = chat_task(" First line  \n Second ", Some(("d0", "Field notes")));
    assert_eq!(title, "First line");
    assert!(body.starts_with("First line  \n Second\n\n---\nSent from the Pano chat:"));
    assert!(body.contains("doc `d0` (\"Field notes\")"));
    assert!(body.ends_with("Reply in this task."));
    let (title, body) = chat_task(&"😀".repeat(41), None);
    assert_eq!(title, format!("{}…", "😀".repeat(39)));
    assert!(!body.contains("It is about"));
    assert_eq!(
        chat_task(&format!("{}    abc", "a".repeat(77)), None).0,
        format!("{}…", "a".repeat(77))
    );
}
