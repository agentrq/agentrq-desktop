// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV010 · Invitations received by the signed-in person.
use super::account::*;
use gpui::{FontWeight, HighlightStyle, StyledText, rgb};

fn expires(at: &str, now_ms: i64) -> String {
    let minutes = chrono::DateTime::parse_from_rfc3339(at)
        .map(|date| (date.timestamp_millis() - now_ms + 59_999) / 60_000)
        .unwrap_or_default();
    super::team_settings::expires(minutes)
}

pub(super) fn imported(person: &Value) -> String {
    let name = person["name"]
        .as_str()
        .filter(|v| !v.is_empty())
        .unwrap_or("one of its members");
    let work = s(&person["work"]);
    format!(
        "A file imported into this team says you are {name} there. What it says you did becomes yours when you join: {work}. Decline if that is not you."
    )
}

#[test]
fn relative_expiry_and_imported_identity() {
    let at = "1970-01-02T00:00:00Z";
    for (remaining, label) in [
        (0, "expired"),
        (1, "in 1 minute"),
        (60_001, "in 2 minutes"),
        (3_599_999, "in 1 hour"),
        (86_400_000, "in 1 day"),
    ] {
        assert_eq!(expires(at, 86_400_000 - remaining), label);
    }
    assert_eq!(expires("", 0), "expired");
    assert!(
        imported(&json!({"name":"Ada","work":"3 tasks"}))
            .contains("Ada there. What it says you did becomes yours when you join: 3 tasks.")
    );
    assert!(imported(&json!({"name":""})).contains("one of its members"));
}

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
            line(
                "You have no invitations.",
                11.,
                16.5,
                if p.dark { p.p.muted } else { p.p.quiet },
            )
            .font_weight(FontWeight::MEDIUM)
            .px(px(16.))
            .py(px(24.))
            .border_1()
            .border_dashed()
            .border_color(gpui::rgb(p.p.line))
            .rounded(px(12.)),
        )
    }
    for i in items {
        let id = s(&i["id"]).to_owned();
        let accept = id.clone();
        let who = i["invitedByName"]
            .as_str()
            .filter(|name| !name.is_empty())
            .unwrap_or("Someone");
        let team = s(&i["teamName"]);
        let declined = format!("Declined {team}");
        let title = format!("{who} invited you to {team}");
        let end = title.len();
        let mut details = col()
            .min_w_0()
            .when(!p.tight, |d| d.flex_1())
            .child(
                gpui::div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(rgb(if p.dark { 0xe4e4e7 } else { 0x364153 }))
                    .child(StyledText::new(title).with_highlights([
                        (
                            0..who.len(),
                            HighlightStyle {
                                font_weight: Some(FontWeight::SEMIBOLD),
                                ..Default::default()
                            },
                        ),
                        (
                            end - team.len()..end,
                            HighlightStyle {
                                font_weight: Some(FontWeight::BOLD),
                                color: Some(rgb(if p.dark { 0xffffff } else { p.p.ink }).into()),
                                ..Default::default()
                            },
                        ),
                    ])),
            )
            .child(
                line(
                    format!(
                        "Expires {}",
                        expires(s(&i["expiresAt"]), chrono::Utc::now().timestamp_millis())
                    ),
                    11.,
                    16.5,
                    p.p.quiet,
                )
                .mt(px(2.)),
            );
        if i["imported"].is_object() {
            details =
                details.child(line(imported(&i["imported"]), 11., 16.5, p.p.quiet).mt(px(4.)));
        }
        body = body.child(
            gpui::div()
                .flex()
                .gap(px(12.))
                .p(px(16.))
                .rounded(px(12.))
                .bg(rgb(p.p.stage))
                .border_1()
                .border_color(rgb(if p.dark { p.p.line } else { 0xf3f4f6 }))
                .when_else(p.tight, |d| d.flex_col(), |d| d.items_center())
                .child(details)
                .child(
                    row()
                        .flex_none()
                        .child(p.action(
                            ui::forms::Action::Secondary,
                            false,
                            "Decline",
                            cx,
                            move |p, _, cx| {
                                let declined = declined.clone();
                                p.run(
                                    request!(r::post_invitations_invitation_id_decline(&id)),
                                    move |p, _, cx| {
                                        p.refresh();
                                        p.notify(declined.clone(), cx)
                                    },
                                    cx,
                                )
                            },
                        ))
                        .child(p.button("Accept", cx, move |p, _, cx| {
                            p.run_then(
                                request!(r::post_invitations_invitation_id_accept(&accept)),
                                Page::teams_changed,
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
