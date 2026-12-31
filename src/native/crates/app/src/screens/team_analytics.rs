// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV012 · Team reports have a workspace scope and no personal latency.
use super::*;
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    let team = segment(&t.path, "teams");
    let ws = decode(query(&t.path, "workspace"));
    let suffix = if ws.is_empty() {
        String::new()
    } else {
        format!("?workspace={}", encode(&ws))
    };
    let mut header = column().mb(px(32.)).gap(px(4.)).child(heading(
        if ws.is_empty() {
            "Analytics".into()
        } else {
            format!("{ws} / Analytics")
        },
        small,
        p,
    ));
    let mut links = actions()
        .child(link(
            "Tasks",
            format!("/teams/{team}/tasks/active{suffix}"),
            p,
            cx,
        ))
        .child(link(
            "Skills",
            format!("/teams/{team}/skills{suffix}"),
            p,
            cx,
        ))
        .child(link(
            "All workspaces",
            format!("/teams/{team}/analytics"),
            p,
            cx,
        ));
    if let Some(data) = &t.work.data {
        let mut shown = HashSet::new();
        for w in list(data, "choices") {
            let name = w["sharedName"].as_str().unwrap_or(string(w, "name"));
            if !name.is_empty() && shown.insert(name) {
                links = links.child(link(
                    name,
                    format!("/teams/{team}/analytics?workspace={}", encode(name)),
                    p,
                    cx,
                ))
            }
        }
    }
    header = header.child(links);
    analytics::report(
        t,
        p,
        small,
        cx,
        header,
        false,
        true,
        move |api, range| async move {
            let mut stats = r::get_teams_team_id_analytics(&team);
            if !ws.is_empty() {
                stats = stats.query("workspace", ws)
            }
            for (k, v) in range.params() {
                stats = stats.query(k, v)
            }
            let mut data = json!(stats.send(&api).await?);
            data["choices"] = json!(
                r::get_teams_team_id_workspaces(&team)
                    .send(&api)
                    .await
                    .ok()
                    .and_then(|v| v.workspaces)
            );
            Ok(data)
        },
    )
}
#[test]
fn team_workspace_scope() {
    let path = "/teams/t/analytics?workspace=north";
    assert_eq!(segment(path, "teams"), "t");
    assert_eq!(query(path, "workspace"), "north")
}
