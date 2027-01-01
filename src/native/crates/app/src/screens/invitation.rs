// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV001 · Organization invitations, including a private fragment link.
use super::account::*;
pub(super) fn incoming(p: &mut Page, cx: &mut Ctx<Page>) -> Option<Value> {
    p.read("incoming",json!({"invitations":[{"id":"1","invitedByName":"Sam Lee","organizationName":"Design","role":"member","email":"kai@example.org","expiresAt":"2027-01-07"}]}),request!(r::get_incoming_organization_invitations()),cx)
}
pub(super) fn invitation(p: &Page, i: &Value, cx: &Ctx<Page>) -> View {
    let id = s(&i["id"]).to_owned();
    let decline = id.clone();
    col()
        .gap(px(8.))
        .child(
            p.heading(format!(
                "{} invites you to join {}",
                s(&i["invitedByName"]),
                s(&i["organizationName"])
            ))
            .id(format!("inviting-organization-{id}"))
            .tooltip(ui::tooltip::title(s(&i["organizationName"]).to_owned())),
        )
        .child(p.help(format!(
            "{} · {} · Expires {}",
            s(&i["email"]),
            s(&i["role"]),
            s(&i["expiresAt"])
        )))
        .child(
            row()
                .child(p.button("Join", cx, move |p, _, cx| {
                    p.run(
                        request!(r::post_organization_invitations_id_accept(&id)),
                        Page::switch,
                        cx,
                    )
                }))
                .child(p.button("No, thanks", cx, move |p, _, cx| {
                    p.run(
                        request!(r::post_organization_invitations_id_decline(&decline)),
                        |p, _, cx| {
                            if p.path.contains('#') {
                                p.go("/", cx)
                            } else {
                                p.refresh()
                            }
                        },
                        cx,
                    )
                })),
        )
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let mut body = col().gap(px(16.));
    if let Some((_, token)) = p.path.split_once('#').filter(|(_, v)| !v.is_empty()) {
        let token = r::TokenRequest {
            token: Some(token.into()),
            ..Default::default()
        };
        let Some(data)=p.read("invitation",json!({"invitation":{"id":"demo","organizationName":"Design","invitedByName":"Sam Lee","email":"kai@example.org","role":"member"},"emailMatches":true}),request!(r::post_organization_invitations_open(&token)),cx)else{return p.wait(cx)};
        if data["emailMatches"] == false {
            body = body
                .child(p.title("This invitation is for another account"))
                .child(p.help(format!(
                    "Sign in as {} to join.",
                    s(&data["invitation"]["email"])
                )))
                .child(p.button("Sign in with another account", cx, |p, _, cx| {
                    p.sign_out(cx)
                }))
                .child(p.link("Go to AgentRQ", "/", cx));
        } else {
            body = body.child(invitation(p, &data["invitation"], cx))
        }
    } else {
        let Some(data) = incoming(p, cx) else {
            return p.wait(cx);
        };
        let invites = list(&data["invitations"]);
        body = body.child(p.title(if invites.is_empty() {
            "No invitations"
        } else {
            "You are invited"
        }));
        for i in invites {
            body = body.child(invitation(p, i, cx))
        }
        body = body.child(if p.path.contains("?ask") {
            p.button("Later", cx, |p, _, cx| {
                p.run(
                    request!(r::post_organization_invitations_later()),
                    |p, _, cx| p.go("/", cx),
                    cx,
                )
            })
        } else {
            p.link("Not now", "/", cx)
        });
    }
    p.center(body)
}
pub(super) fn day(at: &Value) -> String {
    chrono::DateTime::parse_from_rfc3339(s(at))
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%b %-d, %Y")
                .to_string()
        })
        .unwrap_or_else(|_| {
            chrono::NaiveDate::parse_from_str(s(at), "%Y-%m-%d")
                .map(|d| d.format("%b %-d, %Y").to_string())
                .unwrap_or_default()
        })
}
pub(super) fn summary(p: &Page, i: &Value) -> View {
    let name = s(&i["organizationName"]);
    let by = s(&i["invitedByName"]);
    let role = if i["role"] == "admin" {
        "an admin"
    } else {
        "a member"
    };
    let from = if by.is_empty() || by == name {
        format!("As {role}")
    } else {
        format!("{by} · as {role}")
    };
    col()
        .min_w_0()
        .child(p.heading(name.to_owned()).truncate())
        .child(p.help(format!("{from} · until {}", day(&i["expiresAt"]))))
}
