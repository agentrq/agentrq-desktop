// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! GitHub installation callback.
use super::account::*;
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let (code, state) = (p.query("code"), p.query("state"));
    let reason = if p.query("setup_action") == "request" {
        "GitHub sent your request to the organization's owners. Connect again once one of them has approved it."
    } else if code.is_empty() || state.is_empty() {
        "GitHub did not send back what AgentRQ needs. Ask your administrator to turn on \"Request user authorization (OAuth) during installation\" in the GitHub App, then choose Connect GitHub beside a skill import to start again."
    } else {
        ""
    };
    p.callback(
        "GitHub",
        "/settings?tab=connections",
        reason,
        request!(
            r::post_github_installations(&Default::default())
                .json(&json!({"code":code,"state":state}))
        ),
        cx,
    )
}
