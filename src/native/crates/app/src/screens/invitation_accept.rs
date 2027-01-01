// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV009 · Preview the token in the link fragment before joining.
use super::{account::*, invitations};
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let panel=col().gap(px(16.)).child(row().child(ui::icons::icon(r#"<path stroke-width="2" d="M3 7L12 2L21 7V17L12 22L3 17ZM8 15L12 7L16 15M10 12H14"/>"#,28.,p.p.ink)).child(p.heading("AgentRQ")));
    if let Some(reason) = p.data.get("refusal") {
        let mut text = s(&reason["message"]).to_owned();
        if reason["title"] == "Invitation not valid" && reason["status"] != 410 {
            text = invalid(&p.data["preview"]);
        }
        if reason["title"] == ORG_LIMIT {
            text.push_str(" You can accept the invitation once there is a place.")
        }
        return p.center(
            panel
                .child(p.title(s(&reason["title"]).to_owned()))
                .child(p.help(text))
                .when(reason["title"] == ORG_LIMIT, |d| {
                    d.child(p.button("Try again", cx, |p, _, _| {
                        p.refresh();
                        p.message.clear()
                    }))
                })
                .when(reason["title"] == TEAM_LIMIT, |d| {
                    let url = pro_mail(s(&reason["message"]));
                    d.child(
                        p.button("Switch to Pro for more limits", cx, move |_, _, cx| {
                            cx.open_url(&url)
                        }),
                    )
                })
                .child(p.link("Go to AgentRQ", "/", cx)),
        );
    }
    let token = p.path.split_once('#').map_or("", |(_, token)| token);
    if token.is_empty() && !p.demo {
        return p.center(
            panel
                .child(p.title("Invitation not valid"))
                .child(p.help(invalid(&Value::Null)))
                .child(p.link("Go to AgentRQ", "/", cx)),
        );
    }
    let body = r::TeamInvitationTokenRequest {
        token: Some(token.into()),
        ..Default::default()
    };
    let Some(preview) = p.read(
        "preview",
        invitations::example(),
        request!(r::post_invitations_preview(&body)),
        cx,
    ) else {
        if p.error.is_empty() {
            return p.center(panel.child(p.help("Reading the invitation…")));
        }
        return p.center(panel.child(p.button("Try again", cx, |p, _, _| p.error.clear())));
    };

    if preview["emailMatches"] == false {
        return p.center(
            panel
                .child(p.title("This invitation is for another account"))
                .child(p.help(format!(
                    "This invitation is for {}. Sign in with that account.",
                    preview["email"].as_str().filter(|v|!v.is_empty()).unwrap_or("another email")
                )))
                .child(p.link("Go to AgentRQ", "/", cx)),
        );
    }
    let mut panel=panel.child(p.title(format!("{} invited you to {}",preview["invitedByName"].as_str().unwrap_or("Someone"),s(&preview["teamName"]))))
        .child(line("You will see what its members share with it, read-only, and choose what of yours to share.",14.,20.,p.p.quiet));
    if let Some(imported) = preview["imported"].as_object() {
        let name = imported
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("one of its members");
        let work = imported
            .get("work")
            .and_then(Value::as_str)
            .unwrap_or_default();
        panel=panel.child(p.help(format!("The imported file identifies you as {name}. If you join, you take ownership of the work attributed to that person ({work}). Decline if this is someone else.")));
    }
    if has(&p.data["user"], "limits") {
        panel=panel.child(p.help(if has(&p.data["user"],"projects"){"This team and all its projects count toward your organization’s limits, whoever made them."}else{"This team counts toward your organization’s team limit."}));
    }
    p.center(
        panel.child(row().child(p.link("Not now", "/", cx)).child(p.button(
            if p.busy { "Joining…" } else { "Accept" },
            cx,
            move |p, _, cx| {
                p.run(
                    request!(r::post_invitations_accept(&body)),
                    invitations::joined,
                    cx,
                )
            },
        ))),
    )
}
fn invalid(preview: &Value) -> String {
    let who = preview["invitedByName"]
        .as_str()
        .filter(|v| !v.is_empty())
        .unwrap_or("whoever invited you");
    format!("This invitation is no longer valid. Ask {who} for a new one.")
}
fn pro_mail(message: &str) -> String {
    let body = format!(
        "Hi AgentRQ team,\n\nOur server limits how many teams one account may be in, and we would like more. Please tell us about AgentRQ Pro.\n\n{message}\n\nThanks!"
    );
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("subject", "AgentRQ Pro: more teams per account")
        .append_pair("body", &body)
        .finish()
        .replace('+', "%20");
    format!("mailto:license@agentrq.com?{query}")
}
const TEAM_LIMIT: &str = "You are in as many teams as this server allows";
const ORG_LIMIT: &str = "You have no place for one more team";
pub(super) fn refusal(status: u16, body: &Value) -> Option<&'static str> {
    match body["reason"]
        .as_str()
        .or_else(|| body["error"]["reason"].as_str())
    {
        Some("teamLimit") => Some(TEAM_LIMIT),
        Some("organizationLimit") => Some(ORG_LIMIT),
        _ => match status {
            403 => Some("This invitation is for another account"),
            404 | 410 => Some("Invitation not valid"),
            _ => None,
        },
    }
}
#[test]
fn invitation_limits_and_expired_links() {
    assert!(invalid(&Value::Null).contains("whoever invited you"));
    assert!(invalid(&json!({"invitedByName":"Kai"})).contains("Ask Kai"));
    let url = pro_mail("A & B");
    assert!(url.starts_with("mailto:license@agentrq.com?"));
    assert!(url.contains("A%20%26%20B"));
    assert_eq!(
        refusal(403, &json!({"reason":"organizationLimit"})),
        Some(ORG_LIMIT)
    );
    assert!(
        refusal(409, &json!({"error":{"reason":"teamLimit"}}))
            .unwrap()
            .contains("server allows")
    );
    assert!(
        refusal(403, &Value::Null)
            .unwrap()
            .contains("another account")
    );
    for status in [404, 410] {
        assert_eq!(refusal(status, &Value::Null), Some("Invitation not valid"))
    }
    assert_eq!(refusal(503, &Value::Null), None);
}
