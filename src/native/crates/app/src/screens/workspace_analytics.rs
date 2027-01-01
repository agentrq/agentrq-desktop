// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V031 · One workspace, with the same date windows as account analytics.
use super::*;
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    let id = segment(&t.path, "workspaces");
    let header = workspace_settings::header(t, &id, "Analytics", p, small, cx).mb(px(32.));
    analytics::report(
        t,
        p,
        small,
        cx,
        header,
        false,
        false,
        move |api, range| async move {
            let mut stats = r::get_workspaces_id_stats(&id);
            let mut latency =
                r::get_workspaces_id_stats_latency(&id).query("aggregate", range.aggregate());
            for (k, v) in range.params() {
                stats = stats.query(k, &v);
                latency = latency.query(k, &v)
            }
            let mut data = json!(stats.send(&api).await?);
            match latency.send(&api).await {
                Ok(report) => data["latency"] = json!(report),
                Err(error) => data["latencyError"] = json!(failure(error)),
            }
            Ok(data)
        },
    )
}
#[test]
fn workspace_report_scope() {
    assert_eq!(
        segment("/workspaces/f/analytics?range=week", "workspaces"),
        "f"
    )
}
