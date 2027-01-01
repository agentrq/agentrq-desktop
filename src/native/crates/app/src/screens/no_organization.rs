// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV003 · Account recovery without an active organization.
use super::{account::*, account_delete, invitation};
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    if p.mode == "delete" {
        let body = account_delete::render(p, None, cx);
        p.question.set(Some(("Delete your account?", body)));
    }
    let Some(data) = invitation::incoming(p, cx) else {
        return p.wait(cx);
    };
    let user = &p.data["user"];
    let mut body = col()
        .gap(px(16.))
        .child(p.title("You are not in an organization"))
        .child(p.help(format!(
            "Signed in as {} · {}",
            s(&user["name"]),
            s(&user["email"])
        )))
        .child(p.button("Sign out", cx, |p, _, cx| p.sign_out(cx)));
    for i in list(&data["invitations"]) {
        body = body.child(invitation::invitation(p, i, cx))
    }
    p.center(body.child(p.help("You can make an organization of your own, and invite others to it."))
 .child(p.link("Create an organization","/new-organization",cx))
 .child(p.help("If you were removed from one, what is yours there is kept, closed, and yours again if you are invited and join once more."))
 .child(row().child(p.export(None,cx)).child(p.choose("Delete my account","delete",cx))))
}
