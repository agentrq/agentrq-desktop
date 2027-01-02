// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The form only owns a manual request. Creation hands an untitled task to
//! the session worker before any navigation or agent startup.
use super::*;
use crate::worker::titles;
use title::Event;

pub(super) fn created(inbox: Option<titles::Inbox>, space: &str, payload: &Value, result: &Value) {
    let task = &payload["task"];
    let id = string(&result["task"], "id");
    let body = string(task, "body");
    if let Some(inbox) = inbox
        && string(task, "title").trim().is_empty()
        && !id.is_empty()
        && title::eligible(body)
    {
        let _ = inbox.try_send((
            Key {
                space: space.into(),
                id: id.into(),
            },
            body.to_owned(),
        ));
    }
}

#[derive(Default)]
pub(in super::super) struct Generation {
    id: Rc<()>,
    progress: Option<u8>,
    overridden: bool,
}

pub(super) fn placeholder(t: &Desktop, editing: bool) -> String {
    match &t.work.title_request {
        Some(req) => req.progress.map_or_else(
            || "Generating title...".into(),
            |n| format!("Loading AI Model… {n}%"),
        ),
        None if editing => "Task Title (Click sparkle to auto-generate)".into(),
        None => "Task Title (optional)".into(),
    }
}

const LABEL: &str = "Generate title from description using local AI";
const SPARKLE: &str = r#"<path stroke-width="2" d="M9.813 15.904L9 21l-.813-5.096L3 15l5.188-.813L9 9l.813 5.187L15 15l-5.187.813zM19.071 4.929l-.571 3.571-3.571.571 3.571.571.571 3.571.571-3.571 3.571-.571-3.571-.571-.571-3.571z"/>"#;
const LOADING: &str = r#"<circle opacity=".25" cx="12" cy="12" r="10" stroke-width="4"/><path opacity=".75" fill="black" stroke-width="2" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z"/>"#;

pub(super) fn control(
    t: &Desktop,
    space: &str,
    title: &Entity<Editor>,
    body: &Entity<Editor>,
    p: Palette,
    cx: &Cx,
) -> Option<Stateful<Div>> {
    if !title::eligible(body.read(cx).value()) {
        return None;
    }
    let busy = t.work.title_request.is_some();
    let tip = t
        .work
        .title_request
        .as_ref()
        .and_then(|r| r.progress)
        .map_or_else(|| LABEL.to_owned(), |n| format!("Loading Model… {n}%"));
    let color = if t.dark { 0x71717b } else { 0x99a1af };
    let (space, title, body) = (space.to_owned(), title.clone(), body.clone());
    Some(
        button("generate-title", tip.clone(), p, cx, move |t, _, cx| {
            let text = body.read(cx).value();
            if t.work.title_request.is_some() || !title::eligible(text) {
                return;
            }
            let events = title::generate(titles::CACHE, text);
            if !t.demo {
                let workspace = space.clone();
                boards::run(
                    t.profile.clone(),
                    cx,
                    move |api| async move { titles::count(&api, workspace).await },
                    |_, _, _| {},
                );
            }
            listen(t, title.clone(), events, cx);
        })
        .size(px(22.))
        .flex_none()
        .justify_center()
        .hint(tip, Side::Top, p)
        .when(busy, |d| {
            d.a11y_synthetic_children(ui::rows::disabled)
                .child(ui::motion::spin(icon(LOADING, 14., color)))
                .child(ui::rows::status_message(
                    "title-progress",
                    placeholder(t, false),
                    false,
                ))
        })
        .when(!busy, |d| {
            d.child(icon(SPARKLE, 14., color).hover(move |s| s.text_color(rgb(p.accent))))
        }),
    )
}

fn listen(
    t: &mut Desktop,
    title: Entity<Editor>,
    events: async_channel::Receiver<Event>,
    cx: &mut Cx,
) {
    let req = Generation::default();
    let id = req.id.clone();
    t.work.title_request = Some(req);
    let watch = id.clone();
    let edits = cx.subscribe(&title, move |t, _, event, _| {
        if matches!(event, EditorEvent::Changed)
            && let Some(req) = &mut t.work.title_request
            && Rc::ptr_eq(&watch, &req.id)
        {
            req.overridden = true;
        }
    });
    cx.spawn(async move |this, cx| {
        let _edits = edits;
        loop {
            let event = events.recv().await.unwrap_or_else(|_| {
                Event::Finished(Err(
                    "The local title worker stopped. Please try again.".into()
                ))
            });
            if !this
                .update(cx, |t, cx| {
                    let Some(req) = &mut t.work.title_request else {
                        return false;
                    };
                    if !Rc::ptr_eq(&id, &req.id) {
                        return false;
                    }
                    cx.notify();
                    match event {
                        Event::Downloading(n) => req.progress = Some(n),
                        Event::Generating => req.progress = None,
                        Event::Finished(result) => {
                            match result {
                                Ok(value) if !req.overridden => {
                                    title.update(cx, |e, cx| e.set_value(&value, cx))
                                }
                                Err(reason) => t.toast = Some(reason),
                                _ => {}
                            }
                            t.work.title_request = None;
                            return false;
                        }
                    }
                    true
                })
                .unwrap_or(false)
            {
                break;
            }
        }
    })
    .detach();
}

#[gpui::test]
fn typing_even_then_erasing_wins_and_a_new_request_can_replace_a_title(
    cx: &mut gpui::TestAppContext,
) {
    let app = cx.new(|_| Desktop::new("/workspaces/w0/tasks/new".into(), true, false));
    let title = app.update(cx, |t, cx| {
        t.field("Task Title", "", 1, ui::theme::LIGHT, cx)
    });
    for manual in [true, false] {
        let (send, events) = async_channel::unbounded();
        app.update(cx, |t, cx| listen(t, title.clone(), events, cx));
        send.try_send(Event::Downloading(42)).unwrap();
        cx.run_until_parked();
        app.update(cx, |t, _| {
            assert_eq!(placeholder(t, false), "Loading AI Model… 42%")
        });
        if manual {
            title.update(cx, |e, cx| e.type_over(0..0, "mine", cx));
            title.update(cx, |e, cx| e.type_over(0..4, "", cx));
        }
        send.try_send(Event::Finished(Ok("generated".into())))
            .unwrap();
        cx.run_until_parked();
        app.update(cx, |t, cx| {
            assert!(t.work.title_request.is_none());
            assert_eq!(
                title.read(cx).value(),
                if manual { "" } else { "generated" }
            );
        });
    }
    let (send, events) = async_channel::unbounded();
    app.update(cx, |t, cx| listen(t, title.clone(), events, cx));
    send.try_send(Event::Finished(Err("Connection lost".into())))
        .unwrap();
    cx.run_until_parked();
    app.update(cx, |t, _| {
        assert_eq!(t.toast.as_deref(), Some("Connection lost"))
    });
}

#[gpui::test]
fn sparkle_is_drawn_only_for_enough_trimmed_text(cx: &mut gpui::TestAppContext) {
    let (app, cx) =
        cx.add_window_view(|_, _| Desktop::new("/workspaces/w0/tasks/new".into(), true, false));
    for (s, shown) in [(" test  ", false), (" hello ", true)] {
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            app.update(cx, |d, cx| {
                let field = d.work.fields[&d.work.key("Instructions")].clone();
                field.update(cx, |e, cx| e.set_value(s, cx));
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        assert_eq!(cx.debug_bounds(LABEL).is_some(), shown);
    }
}

#[test]
fn only_queue_untitled_creations_for_the_actual_destination() {
    let (tx, rx) = async_channel::unbounded();
    for (id, title, body) in [
        ("", "", "long enough"),
        ("id", "mine", "long enough"),
        ("id", "", "short"),
        ("id", "", "x"),
    ] {
        created(
            Some(tx.clone()),
            "fork",
            &json!({"task":{"title":title,"body":body}}),
            &json!({"task":{"id":id}}),
        );
    }
    let (key, body) = rx.try_recv().unwrap();
    assert_eq!(key.space, "fork");
    assert_eq!(key.id, "id");
    assert_eq!(body, "short");
    assert!(rx.is_empty());
}
