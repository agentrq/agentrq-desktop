// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV010 · Invitations received by the signed-in person.
use super::account::*;
pub(super) fn joined(page: &mut Page, team: Value, cx: &mut Ctx<Page>) {
    if let Some(id) = team["id"].as_str() {
        page.refresh_teams(cx);
        page.go(&format!("/teams/{id}/tasks/active?joined=1"), cx)
    }
}
pub(super) fn example() -> Value {
    json!({"id":"invite","teamName":"Design","invitedByName":"Sam Lee","emailMatches":true,"expiresAt":"2027-01-07T00:00:00Z"})
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let Some(data) = p.read(
        "invitations",
        json!({"invitations":[example()]}),
        request!(r::get_invitations()),
        cx,
    ) else {
        return p.wait(cx);
    };
    let items = list(&data["invitations"]);
    let mut body = col().max_w(px(640.)).gap(px(12.));
    if items.is_empty() {
        body = body.child(
            p.help("You have no invitations.")
                .p(px(16.))
                .border_1()
                .border_dashed()
                .border_color(gpui::rgb(p.p.line))
                .rounded(px(12.)),
        )
    }
    for i in items {
        let id = s(&i["id"]).to_owned();
        let accept = id.clone();
        let text = format!(
            "{} invited you to {}",
            i["invitedByName"].as_str().unwrap_or("Someone"),
            s(&i["teamName"])
        );
        body = body.child(
            p.card()
                .p(px(16.))
                .rounded(px(12.))
                .child(p.heading(text))
                .child(p.help(format!(
                    "Expires {}",
                    s(&i["expiresAt"]).split('T').next().unwrap_or_default()
                )))
                .when(i["imported"].is_object(), |d| {
                    d.child(p.help(format!("Includes work by {}", s(&i["imported"]["name"]))))
                })
                .child(
                    row()
                        .child(p.button("Decline", cx, move |p, _, cx| {
                            p.run(
                                request!(r::post_invitations_invitation_id_decline(&id)),
                                Page::saved,
                                cx,
                            )
                        }))
                        .child(p.button("Accept", cx, move |p, _, cx| {
                            p.run(
                                request!(r::post_invitations_invitation_id_accept(&accept)),
                                joined,
                                cx,
                            )
                        })),
                ),
        );
    }
    p.layout(
        "Invitations",
        "Teams that invited you. Joining one lets you see what its members share, and share yours.",
        body,
    )
}
