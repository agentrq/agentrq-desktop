// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV009 · Preview the token in the link fragment before joining.
use super::{account::*, invitations};
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let token = p.path.split_once('#').map_or("", |(_, token)| token);
    if token.is_empty() && !p.demo {
        return p.center(
            col()
                .gap(px(20.))
                .child(p.title("Invitation not valid"))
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
        return p.wait(cx);
    };
    let panel = col().gap(px(20.));
    if preview["emailMatches"] == false {
        return p.center(
            panel
                .child(p.title("This invitation is for another account"))
                .child(p.help(format!(
                    "This invitation is for {}. Sign in with that account.",
                    s(&preview["email"])
                )))
                .child(p.link("Go to AgentRQ", "/", cx)),
        );
    }
    p.center(panel.child(p.title(format!("{} invited you to {}",preview["invitedByName"].as_str().unwrap_or("Someone"),s(&preview["teamName"]))))
 .child(line("You will see what its members share with it, read-only, and choose what of yours to share.",14.,20.,p.p.quiet))
 .child(row().child(p.link("Not now","/",cx)).child(p.button("Accept",cx,move|p,_,cx|p.run(request!(r::post_invitations_accept(&body)),invitations::joined,cx)))))
}
