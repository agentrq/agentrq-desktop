// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Timeline entries are snapshots. Only the owning screen changes their status.
use crate::{Action, Document, View};
use gpui::{prelude::*, *};
use ui::scale::px;

/// A response the host can send for an activity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Decision {
    Allow,
    Deny,
    Approve,
    RequestChanges,
    Open,
}
/// Delivery state of an answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Waiting,
    Sending,
    Answered(Decision),
}
/// Execution state shown beside a tool call.
#[derive(Debug, Clone, Copy)]
pub enum ToolState {
    Running,
    Failed,
    Complete,
}
/// A snapshot of one tool invocation and its output.
pub struct Tool {
    pub created_ms: i64,
    pub id: String,
    pub name: String,
    pub input: String,
    pub result: Option<String>,
    pub state: ToolState,
    pub elapsed_ms: Option<u64>,
}
/// Token counts reported for a conversation.
pub struct Usage {
    pub text: String,
    pub tokens: Option<u64>,
    pub capacity: Option<u64>,
    pub cost: Option<(f64, String)>,
    pub ended: bool,
}
/// An item in the conversation timeline.
pub enum Activity {
    Tool(Tool),
    Trajectory(Vec<Tool>),
    Permission {
        id: String,
        tool: String,
        input: String,
        complete: bool,
        reason: String,
        state: State,
    },
    Review {
        id: String,
        title: String,
        body: Document,
        state: State,
    },
    Usage(Usage),
}
impl Usage {
    /// Format usage for the compact timeline label.
    pub fn summary(&self) -> String {
        let mut fields = vec![];
        if !self.text.trim().is_empty() {
            fields.push(self.text.clone())
        }
        if !self.ended
            && let Some(n) = self.tokens
        {
            fields.push(match self.capacity {
                Some(total) if total > 0 => format!(
                    "Context {n} / {total} tokens ({}%)",
                    (n as f64 * 100. / total as f64).min(100.).round()
                ),
                _ => format!("Context {n} tokens"),
            })
        }
        if let Some((x, unit)) = &self.cost {
            let digits = if *x != 0. && x.abs() < 0.01 { 4 } else { 2 };
            fields.push(format!("Session cost {x:.digits$} {unit}").trim().into())
        }
        fields.join(" · ")
    }
}
fn first_path(input: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(input).ok()?;
    [
        "file_path",
        "filePath",
        "path",
        "notebook_path",
        "TargetFile",
        "AbsolutePath",
    ]
    .into_iter()
    .find_map(|key| v[key].as_str().filter(|s| !s.is_empty()).map(str::to_owned))
}
#[std::prelude::v1::test]
fn tool_tip_uses_the_first_nonempty_input_path() {
    assert_eq!(
        first_path(r#"{"file_path":"","path":"/a","AbsolutePath":"/b"}"#).as_deref(),
        Some("/a")
    );
    assert_eq!(first_path(r#"{"filePath":5,"path":""}"#), None);
    assert!(first_path("work in progress").is_none());
}
impl Tool {
    fn draw(&self, v: &View, expanded: bool) -> Div {
        let p = v.palette;
        let send = v.send.clone();
        let id = self.id.clone();
        let status = match self.state {
            ToolState::Running => "Running",
            ToolState::Complete => "Completed",
            ToolState::Failed => "Failed",
        };
        let time = self
            .elapsed_ms
            .map(|n| format!(" · {n} ms"))
            .unwrap_or_default();
        let mut d = div()
            .border_l(px(2.))
            .border_color(rgb(p.line))
            .pl(px(8.))
            .child(
                v.button(
                    SharedString::from(format!("tool-{id}")),
                    format!("{} · {status}{time}", self.name),
                    move |w, cx| send(Action::Inspect(id.clone()), w, cx),
                )
                .when_some(first_path(&self.input), |d, path| {
                    d.tooltip(ui::tooltip::title(path.clone()))
                }),
            );
        if expanded {
            d = d.child(literal(&self.input, v));
            if let Some(output) = &self.result {
                d = d.child(literal(output, v))
            }
        }
        d
    }
}
fn literal(text: &str, v: &View) -> Div {
    div()
        .bg(rgb(v.palette.hover))
        .font_family(ui::fonts::system_mono())
        .rounded(px(5.))
        .p(px(8.))
        .child(text.to_owned())
}
fn decisions(whole: bool, review: bool) -> [Decision; 2] {
    if review {
        [Decision::RequestChanges, Decision::Approve]
    } else {
        [
            Decision::Deny,
            if whole {
                Decision::Allow
            } else {
                Decision::Open
            },
        ]
    }
}
impl Decision {
    fn label(self) -> &'static str {
        match self {
            Self::Allow => "Allow Once",
            Self::Deny => "Deny",
            Self::Open => "Open to review",
            Self::RequestChanges => "Request changes",
            Self::Approve => "Approve",
        }
    }
}
impl Activity {
    /// Render the activity with its normal controls.
    pub fn view(&self, v: &View) -> Div {
        self.view_with_preview(v, None, false)
    }
    /// Render with an optional excerpt and explicit read-only state.
    pub fn view_with_preview(&self, v: &View, excerpt: Option<&str>, readonly: bool) -> Div {
        let p = v.palette;
        let mut d = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .text_color(rgb(p.ink))
            .text_size(px(12.))
            .line_height(px(18.));
        let (id, state, actions) = match self {
            Self::Usage(u) => return d.text_color(rgb(p.quiet)).child(u.summary()),
            Self::Tool(tool) => return d.child(tool.draw(v, true)),
            Self::Trajectory(steps) => {
                return d.children(steps.iter().map(|step| step.draw(v, false)));
            }
            Self::Permission {
                id,
                tool,
                input,
                complete,
                reason,
                state,
            } => {
                let whole = *complete && !input.trim().is_empty();
                d = d
                    .child("Authorization Required")
                    .child("Action")
                    .child(literal(tool, v))
                    .when(!input.is_empty(), |d| {
                        d.child("Arguments")
                            .child(literal(excerpt.unwrap_or(input), v))
                    })
                    .when(!reason.is_empty(), |d| {
                        d.child(format!("The agent's own words: {reason}"))
                    });
                if !whole {
                    d = d.child(
                        div()
                            .text_color(rgb(p.pending))
                            .child(if input.is_empty() {"The agent did not send what it will do."} else {"The agent sent only a part of this. What it will do may be more than what is shown."}),
                    )
                }
                (id, state, decisions(whole, false))
            }
            Self::Review {
                id,
                title,
                body,
                state,
            } => {
                d = d.child(title.clone()).child(body.view(v));
                (id, state, decisions(true, true))
            }
        };
        if readonly && *state == State::Waiting {
            return d;
        }
        let mut row = div().flex().gap(px(8.)).justify_end();
        match state {
            State::Waiting => {
                for answer in actions {
                    let id = id.clone();
                    let send = v.send.clone();
                    row = row.child(
                        v.answer(
                            SharedString::from(format!("{id}-{answer:?}")),
                            answer.label(),
                            move |w, cx| {
                                send(
                                    Action::Decide {
                                        id: id.clone(),
                                        answer,
                                    },
                                    w,
                                    cx,
                                )
                            },
                        )
                        .border_1()
                        .border_color(rgb(p.line)),
                    )
                }
            }
            State::Sending => row = row.child("Sending…"),
            State::Answered(a) => row = row.child(format!("✓ {}", a.label())),
        }
        d.border_1()
            .rounded(px(10.))
            .border_color(rgb(p.line))
            .p(px(12.))
            .child(row)
    }
}
#[::core::prelude::v1::test]
fn permission_visibility() {
    assert!(!decisions(false, false).contains(&Decision::Allow));
    assert!(decisions(true, false).contains(&Decision::Allow));
    assert!(decisions(true, true).contains(&Decision::Approve))
}
#[::core::prelude::v1::test]
fn usage_summary() {
    let mut u = Usage {
        text: String::new(),
        tokens: Some(3),
        capacity: Some(4),
        cost: Some((0.0023, "USD".into())),
        ended: false,
    };
    assert_eq!(
        u.summary(),
        "Context 3 / 4 tokens (75%) · Session cost 0.0023 USD"
    );
    u.ended = true;
    u.cost = None;
    assert!(u.summary().is_empty())
}
