// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use std::time::Duration;

#[derive(Default)]
pub(in crate::shell) struct TerminalText {
    target: Option<(String, bool)>,
    poll: Option<gpui::Task<()>>,
    pub(super) session: Option<String>,
    screen: String,
    when: String,
    expanded: bool,
}

/// The session whose terminal the task header offers, as the web's does.
#[derive(Default)]
pub(in crate::shell) struct OfferedTerminal {
    /// The workspace asked about, and whether its agent was connected then.
    asked: Option<(String, bool)>,
    request: Option<gpui::Task<()>>,
    session: Option<String>,
    starting: bool,
}

impl OfferedTerminal {
    /// Records a question, and says whether it is a new one. Another
    /// workspace's session is dropped at once.
    fn ask(&mut self, space: &str, connected: bool) -> bool {
        let key = (space.to_owned(), connected);
        if self.asked.as_ref() == Some(&key) {
            return false;
        }
        if self.asked.as_ref().is_none_or(|(old, _)| old != space) {
            self.session = None;
        }
        self.asked = Some(key);
        self.request = None;
        true
    }
    fn answer(&mut self, session: Option<r::SessionView>) {
        self.starting = session
            .as_ref()
            .is_some_and(|s| s.status.as_deref() == Some("starting"));
        self.session = session.and_then(|s| s.id).filter(|id| !id.is_empty());
    }
    /// Where the button goes, and what it says when nothing is waiting.
    pub(super) fn offer(&self) -> Option<(String, &'static str)> {
        let label = if self.starting {
            "Agent terminal (starting)"
        } else {
            "Agent terminal"
        };
        self.session.clone().map(|id| (id, label))
    }
}

#[test]
fn the_header_offers_the_session_of_the_workspace_being_read() {
    let mut offered = OfferedTerminal::default();
    assert!(offered.ask("w", false));
    assert!(!offered.ask("w", false));
    let session = |id: &str, status: &str| {
        serde_json::from_value::<r::SessionView>(serde_json::json!({"id":id,"status":status})).ok()
    };
    offered.answer(session("s", "starting"));
    assert_eq!(
        offered.offer(),
        Some(("s".into(), "Agent terminal (starting)"))
    );
    assert!(offered.ask("w", true));
    assert!(offered.offer().is_some());
    offered.answer(session("s", "running"));
    assert_eq!(offered.offer(), Some(("s".into(), "Agent terminal")));
    assert!(offered.ask("other", true));
    assert_eq!(offered.offer(), None);
    offered.answer(session("", "running"));
    assert_eq!(offered.offer(), None);
}

fn destination(text: &r::TerminalText, fallback: Option<String>) -> Option<String> {
    text.question
        .as_deref()
        .filter(|q| !q.is_empty())
        .and(text.question_session_id.clone())
        .filter(|s| !s.is_empty())
        .or(fallback)
        .filter(|s| !s.is_empty())
}

impl TerminalText {
    pub(super) fn asking(&self, id: &str) -> bool {
        self.target
            .as_ref()
            .is_some_and(|(space, asking)| space == id && *asking)
    }
    fn receive(
        &mut self,
        result: ApiResult<r::TerminalText>,
        fallback: Option<String>,
        asking: bool,
        retry: Option<u64>,
    ) -> Option<u64> {
        let text = match result {
            Ok(text) => text,
            Err(client::api::Error::Http(400..=499, _) | client::api::Error::Expired) => {
                Default::default()
            }
            Err(_) => {
                if self.session.is_none() {
                    self.session = fallback;
                }
                return Some(if asking { 10 } else { 30 });
            }
        };
        self.session = destination(&text, fallback);
        self.screen = text.screen.unwrap_or_default();
        self.when = text.screen_at.unwrap_or_default();
        if self.screen.is_empty() {
            self.expanded = false;
        }
        if asking {
            Some(10)
        } else if !self.screen.is_empty() {
            Some(30)
        } else {
            retry
        }
    }
}

impl Desktop {
    // The two panes can show different forks. Drop a pane's poll on navigation
    // or a change of state, including any in-flight reply to the old question.
    pub(in crate::shell) fn watch_terminal(
        &mut self,
        id: &str,
        task: bool,
        asking: bool,
        stopped: bool,
        cx: &mut Cx,
    ) {
        let slot = usize::from(task);
        let state = &mut self.work.terminals[slot];
        let target = (asking || stopped).then(|| (id.to_owned(), asking));
        if state.target == target {
            return;
        }
        *state = TerminalText {
            target,
            ..Default::default()
        };
        if state.target.is_none() {
            return;
        }
        if self.demo {
            if asking {
                state.session = Some("demo".into());
            }
            return;
        }
        let Some(api) = cx
            .try_global::<terminal::SessionClient>()
            .map(|a| a.0.clone())
        else {
            return;
        };
        let id = id.to_owned();
        state.poll = Some(cx.spawn(async move |this, cx| {
            let mut retries = [3, 10, 30].into_iter();
            loop {
                let api = api.clone();
                let id = id.clone();
                let answer = cx
                    .background_executor()
                    .spawn(async move {
                        let rt = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .ok()?;
                        Some(rt.block_on(async {
                            let text = r::get_workspaces_id_terminal_text(&id).send(&api).await;
                            let fallback = if asking {
                                r::get_workspaces_id_session(&id)
                                    .send(&api)
                                    .await
                                    .ok()
                                    .and_then(|s| s.session?.id)
                            } else {
                                None
                            };
                            (text, fallback)
                        }))
                    })
                    .await;
                let Some((result, session)) = answer else {
                    break;
                };
                let Ok(Some(wait)) = this.update(cx, |t, cx| {
                    let wait =
                        t.work.terminals[slot].receive(result, session, asking, retries.next());
                    cx.notify();
                    wait
                }) else {
                    break;
                };
                cx.background_executor()
                    .timer(Duration::from_secs(wait))
                    .await;
            }
        }));
    }

    /// Asks which session runs in the workspace, again when its agent comes or
    /// goes. A session still starting has no agent yet, and is offered too.
    pub(in crate::shell) fn offer_terminal(&mut self, id: &str, connected: bool, cx: &mut Cx) {
        if !self.work.offered.ask(id, connected) || self.demo {
            return;
        }
        let Some(api) = cx
            .try_global::<terminal::SessionClient>()
            .map(|a| a.0.clone())
        else {
            return;
        };
        let id = id.to_owned();
        self.work.offered.request = Some(cx.spawn(async move |this, cx| {
            let session = cx
                .background_executor()
                .spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .ok()?;
                    let request = r::get_workspaces_id_session(&id);
                    rt.block_on(request.send(&api)).ok()?.session
                })
                .await;
            let _ = this.update(cx, |t, cx| {
                t.work.offered.answer(session);
                cx.notify();
            });
        }));
    }

    pub(in crate::shell) fn question_row(
        &self,
        agent: &str,
        elapsed: Option<gpui::AnyElement>,
        narrow: bool,
        p: Palette,
        cx: &Cx,
    ) -> Div {
        let task = elapsed.is_some();
        let session = self.work.terminals[usize::from(task)].session.clone();
        let mut label = format!("{agent} is waiting for you");
        if !narrow || session.is_none() {
            label.push_str(" in its terminal");
        }
        let ink = if self.dark {
            0xfdc700
        } else if task {
            0xd08700
        } else {
            0xa65f00
        };
        row()
            .gap(px(8.))
            .min_w_0()
            .font_weight(FontWeight::MEDIUM)
            .child(
                div()
                    .flex_none()
                    .size(px(6.))
                    .rounded_full()
                    .bg(rgb(if self.dark && task {
                        0xfdc700
                    } else {
                        0xf0b100
                    })),
            )
            .child(
                text(label.clone(), 11., 16.5, ink)
                    .min_w_0()
                    .truncate()
                    .id("question-status")
                    .role(Role::Status)
                    .aria_label(label),
            )
            .children(elapsed)
            .when_some(session, |d, s| {
                d.child(
                    button(
                        "question-terminal",
                        "Open terminal",
                        p,
                        cx,
                        move |t, _, _| t.visit(format!("/sessions/{s}")),
                    )
                    .flex_none()
                    .child(text("Open terminal", 11., 16.5, ink).underline()),
                )
            })
    }
}

pub(super) fn last_screen(t: &Desktop, p: Palette, cx: &Cx) -> Option<Div> {
    let state = &t.work.terminals[0];
    if state.screen.is_empty() {
        return None;
    }
    let mut label = "Last screen of the stopped agent".to_owned();
    if let Ok(at) = chrono::DateTime::parse_from_rfc3339(&state.when) {
        let fmt = AccountClock::current(cx).time_format();
        label.push_str(&format!(
            " · {}",
            at.with_timezone(&chrono::Local).format(fmt)
        ));
    }
    Some(
        column()
            .px(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                button("last-screen", label.clone(), p, cx, |t, _, _| {
                    let state = &mut t.work.terminals[0];
                    state.expanded = !state.expanded;
                })
                .child(text(
                    format!("{} {label}", if state.expanded { "▾" } else { "▸" }),
                    11.,
                    16.5,
                    p.quiet,
                )),
            )
            .when(state.expanded, |d| {
                d.child(
                    text(state.screen.clone(), 11., 15., p.ink)
                        .font_family(ui::fonts::system_mono())
                        .p(px(8.))
                        .mt(px(6.))
                        .max_h(px(256.))
                        .id("terminal-screen")
                        .overflow_y_scroll(),
                )
            }),
    )
}

#[test]
fn terminal_answers_expire_and_keep_only_authorized_plain_text() {
    let mut state = TerminalText::default();
    let mut text = r::TerminalText {
        question_session_id: Some("question".into()),
        ..Default::default()
    };
    assert_eq!(destination(&text, Some("other".into())).unwrap(), "other");
    text.question = Some("prompt".into());
    assert_eq!(
        state.receive(Ok(text), Some("other".into()), true, None),
        Some(10)
    );
    assert_eq!(state.session.as_deref(), Some("question"));
    assert_eq!(
        state.receive(Ok(Default::default()), None, false, Some(3)),
        Some(3)
    );
    assert!(state.session.is_none());
    let screen = r::TerminalText {
        screen: Some("<a>".into()),
        ..Default::default()
    };
    assert_eq!(state.receive(Ok(screen), None, false, None), Some(30));
    state.receive(Err(client::api::Error::Timeout), None, false, None);
    assert_eq!(state.screen, "<a>");
    assert_eq!(
        state.receive(
            Err(client::api::Error::Http(403, Value::Null)),
            None,
            false,
            None
        ),
        None
    );
    assert!(state.screen.is_empty());
}
