// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! GitLab installation callback.
use super::account::*;
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let (code, state) = (p.query("code"), p.query("state"));
    let reason = if p.query("error") == "access_denied" {
        "You did not allow AgentRQ to read your GitLab projects. Choose Connect GitLab beside a skill import to try again."
    } else if code.is_empty() || state.is_empty() {
        "GitLab did not send back what AgentRQ needs. Choose Connect GitLab beside a skill import to start again."
    } else {
        ""
    };
    p.callback(
        "GitLab",
        "/settings?tab=connections",
        reason,
        request!(
            r::post_gitlab_connection(&Default::default())
                .json(&json!({"code":code,"state":state}))
        ),
        cx,
    )
}
