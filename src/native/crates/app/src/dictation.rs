// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The session belongs to the visible editor, including a conversation in a split view.
use super::*;
use gpui::{TimedTransformation, Transformation};
use std::time::Duration;
use ui::editor::Editor;
use ui::tooltip::{Hint, Side};
use voice::{Event, Model, SIZE_MB, Session};

const MIC: &str = r#"<path stroke-width="2" d="M19 11a7 7 0 01-7 7m0 0a7 7 0 01-7-7m7 7v4m0 0H8m4 0h4M12 15a3 3 0 003-3V5a3 3 0 00-6 0v7a3 3 0 003 3z"/>"#;
const SPINNER: &str = r#"<path stroke-width="2.5" d="M4 12a8 8 0 018-8v8H4z"/>"#;

pub(super) enum State {
    Consent,
    Active {
        session: Session,
        event: Event,
        editor: Entity<Editor>,
    },
    Failed(String),
}

pub(super) fn model() -> Result<Model, String> {
    #[cfg(test)]
    let app = "agentrq-test-voice-consent";
    #[cfg(not(test))]
    let app = if cfg!(feature = "preview") {
        "agentrq-preview"
    } else {
        "agentrq-native"
    };
    Model::cached(app).map_err(|e| e.to_string())
}

fn voice_hint(event: Option<&Event>, form: bool) -> String {
    match event {
        Some(Event::Recording(_)) => "Stop recording".into(),
        Some(Event::Downloading(percent)) if form => format!("Loading STT model… {percent}%"),
        Some(Event::Downloading(percent)) => format!("Loading model… {percent}%"),
        Some(_) => "Transcribing...".into(),
        None => "Voice input".into(),
    }
}

#[test]
fn voice_hint_follows_the_active_control() {
    assert_eq!(voice_hint(None, false), "Voice input");
    assert_eq!(
        voice_hint(Some(&Event::Recording(1)), true),
        "Stop recording"
    );
    let loading = Event::Downloading(37);
    assert_eq!(voice_hint(Some(&loading), false), "Loading model… 37%");
    assert_eq!(voice_hint(Some(&loading), true), "Loading STT model… 37%");
    assert_eq!(
        voice_hint(Some(&Event::Transcribing), false),
        "Transcribing..."
    );
}

impl Desktop {
    fn begin_voice(
        &mut self,
        editor: Entity<Editor>,
        workspace: &str,
        consent: bool,
        cx: &mut Context<Self>,
    ) {
        let model = match model() {
            Ok(model) if consent || model.installed() => model,
            Ok(_) => {
                self.voice = Some(State::Consent);
                return;
            }
            Err(error) => {
                self.voice = Some(State::Failed(error));
                return;
            }
        };
        let lang = self
            .voice_languages
            .get(workspace)
            .cloned()
            .unwrap_or_default();
        let event = if consent {
            Event::Downloading(0)
        } else {
            Event::Opening
        };
        let session = match Session::start(model, consent, lang) {
            Ok(s) => s,
            Err(e) => {
                self.voice = Some(State::Failed(e.to_string()));
                return;
            }
        };
        let events = session.events();
        self.voice = Some(State::Active {
            session,
            event,
            editor,
        });
        cx.spawn(async move |weak, cx| {
            while let Ok(next) = events.recv().await {
                let keep = weak.update(cx, |t, cx| {
                    let Some(State::Active {
                        session,
                        event,
                        editor,
                    }) = &mut t.voice
                    else {
                        return false;
                    };
                    // A cancelled worker can have a final event already queued.
                    if !events.same_channel(&session.events()) {
                        return false;
                    }
                    cx.notify();
                    match next {
                        Event::Text(text) => {
                            editor.update(cx, |e, cx| e.insert_phrase(&text, cx));
                            t.voice = None;
                        }
                        Event::Error(error) => t.voice = Some(State::Failed(error)),
                        other => {
                            *event = other;
                            return true;
                        }
                    }
                    false
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn microphone(
        &self,
        field: &Entity<Editor>,
        workspace: &str,
        form: bool,
        small: bool,
        unavailable: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let recording = matches!(
            &self.voice,
            Some(State::Active {
                event: Event::Recording(_),
                ..
            })
        );
        let busy = !recording && matches!(self.voice, Some(State::Active { .. }));
        let disabled = busy || !recording && (unavailable || field.read(cx).disabled);
        let label = if recording {
            "Stop recording"
        } else if busy {
            "Processing voice input"
        } else {
            "Voice input"
        };
        let editor = field.clone();
        let id = workspace.to_owned();
        let color = if form { p.quiet } else { p.muted };
        let size = if form { 14. } else { 12. };
        let control = if disabled {
            row()
                .id("voice")
                .role(Role::Button)
                .aria_label(label)
                .aria_description("Disabled")
                .a11y_synthetic_children(ui::rows::disabled)
                .opacity(0.3)
        } else {
            button(
                "voice",
                label,
                if recording {
                    Palette {
                        line: 0xe7000b,
                        ..p
                    }
                } else {
                    p
                },
                cx,
                move |t, w, cx| {
                    if let Some(State::Active {
                        session,
                        event: Event::Recording(_),
                        ..
                    }) = &t.voice
                    {
                        session.stop();
                    } else {
                        w.focus(&editor.focus_handle(cx), cx);
                        t.begin_voice(editor.clone(), &id, false, cx);
                    }
                },
            )
        };
        let event = match &self.voice {
            Some(State::Active { event, .. }) => Some(event),
            _ => None,
        };
        control
            .flex_none()
            .justify_center()
            .hint(voice_hint(event, form), Side::Top, p)
            .w(px(if form && !small { 28. } else { 24. }))
            .h(px(if form { 28. } else { 24. }))
            .rounded(px(if form { 6. } else { 4. }))
            .when(!form, |b| {
                b.bg(if self.dark {
                    rgba(0x3f3f4680)
                } else {
                    rgb(0xf3f4f6)
                })
            })
            .when(recording, |b| {
                b.bg(rgb(0xfb2c36))
                    .child(div().size(px(8.)).rounded_full().bg(rgb(0xffffff)))
            })
            .when(busy, |b| {
                b.child(icon(SPINNER, size, color).with_timed_transformation(
                    TimedTransformation::rotation(
                        Duration::from_secs(1),
                        Transformation::default(),
                    ),
                ))
            })
            .when(!recording && !busy, |b| b.child(icon(MIC, size, color)))
    }

    pub(super) fn voice_status(
        &self,
        field: &Entity<Editor>,
        workspace: &str,
        p: Palette,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let state = self.voice.as_ref()?;
        let message = match state {
            State::Consent => format!(
                "Download Whisper Base ({SIZE_MB} MB) for voice input? Audio stays on this computer."
            ),
            State::Active { event, .. } => match event {
                Event::Downloading(percent) => format!("Downloading Whisper Base · {percent}%"),
                Event::Opening => "Preparing microphone…".into(),
                Event::Recording(_) => "Recording".into(),
                _ => "Transcribing…".into(),
            },
            State::Failed(error) => error.clone(),
        };
        let mut status = row()
            .flex_wrap()
            .gap(px(8.))
            .p(px(8.))
            .bg(rgb(p.hover))
            .child(text(message, 12., 18., p.ink).flex_1().min_w(px(150.)));
        if matches!(state, State::Consent) {
            let field = field.clone();
            let workspace = workspace.to_owned();
            status = status.child(
                button(
                    "download-voice",
                    "Download and record",
                    Palette {
                        line: p.button,
                        ..p
                    },
                    cx,
                    move |t, w, cx| {
                        w.focus(&field.focus_handle(cx), cx);
                        t.begin_voice(field.clone(), &workspace, true, cx)
                    },
                )
                .px(px(10.))
                .h(px(28.))
                .bg(rgb(p.ink))
                .child(text("Download and record", 12., 16., p.stage)),
            );
        }
        if let State::Active {
            event: Event::Recording(level),
            ..
        } = state
        {
            status = status.child(
                div()
                    .w(px(72.))
                    .h(px(6.))
                    .rounded_full()
                    .bg(rgb(p.line))
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .w(px(*level as f32 * 0.72))
                            .bg(rgb(0xfb2c36)),
                    ),
            );
        }
        let cancel = if matches!(state, State::Failed(_)) {
            "Dismiss"
        } else {
            "Cancel"
        };
        Some(
            status.child(
                button("cancel-voice", cancel, p, cx, |t, _, _| t.voice = None)
                    .h(px(28.))
                    .px(px(8.))
                    .child(text(cancel, 12., 16., p.ink)),
            ),
        )
    }
}

#[gpui::test]
fn both_editors_require_consent_and_close_on_navigation(cx: &mut gpui::TestAppContext) {
    use gpui::{point, size};
    let (app, cx) =
        cx.add_window_view(|_, _| Desktop::new("/tasks/active/w1/t1".into(), true, false));
    cx.simulate_resize(size(px(1050.), px(720.)));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_click(point(px(330.), px(666.)), Default::default());
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(matches!(app.read(cx).voice, Some(State::Consent)));
        app.update(cx, |d, cx| {
            d.visit("/workspaces/w0/tasks/new".into());
            assert!(d.voice.is_none());
            cx.notify();
        });
    });
    cx.simulate_resize(size(px(420.), px(680.)));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_click(point(px(63.), px(384.)), Default::default());
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(matches!(app.read(cx).voice, Some(State::Consent)));
        app.update(cx, |d, _| {
            d.cancel_voice();
            assert!(d.voice.is_none());
        });
    });
}
