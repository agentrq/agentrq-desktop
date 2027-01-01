// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V025 · Return to the originating workspace after Slack authorization.
use super::account::*;
fn destination(id: &str) -> String {
    if !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        format!("/workspaces/{id}/settings?tab=slack")
    } else {
        "/".into()
    }
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let workspace = p.query("workspace");
    let back = destination(&workspace);
    let (code, state) = (p.query("code"), p.query("state"));
    let reason = if back == "/" || code.is_empty() || state.is_empty() {
        match p.query("error").as_str() {
            "cancelled" => {
                "You cancelled at Slack, so nothing changed. Choose Add to Slack to start again."
            }
            "expired" => {
                "This Slack link has expired or is not valid. Choose Add to Slack to start again."
            }
            _ => "Slack did not finish the connection. Choose Add to Slack to try again.",
        }
    } else {
        ""
    };
    p.callback(
        "Slack",
        &back,
        reason,
        request!(r::post_workspaces_id_slack(
            &workspace,
            &r::PostWorkspacesIdSlackBody {
                code: Some(code),
                state: Some(state),
                ..Default::default()
            }
        )),
        cx,
    )
}
#[test]
fn safe_workspace() {
    for id in ["", "../wrong", "//host", "one?tab=two"] {
        assert_eq!(destination(id), "/")
    }
    assert_eq!(destination("ws_1"), "/workspaces/ws_1/settings?tab=slack")
}
