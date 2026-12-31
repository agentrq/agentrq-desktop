// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV002 · Creation may require an existing organization to subscribe first.
use super::account::*;
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let Some(data) = p.accounts(cx) else {
        return p.wait(cx);
    };
    let mut body = col().gap(px(20.)).child(p.title("Create an organization"));
    if data["unsubscribed"].is_object() {
        body = body
            .child(p.help(format!(
                "Choose a plan for {} before creating another organization.",
                s(&data["unsubscribed"]["name"])
            )))
            .child(p.link("Go to its Billing", "/billing", cx));
    } else if data["canCreate"] == false {
        body = body.child(p.help("Creating another organization is unavailable for this account."));
    } else {
        body=body.child(line("You are its admin and move to it. It starts empty, and you keep the organizations you are in.",14.,20.,p.p.quiet))
     .child(p.field("name","Organization name","",cx))
     .child(p.button("Create",cx,|p,_,cx|{
        if let Some(name)=p.required("name",cx){
            p.run(request!(r::post_organization(&r::CreateRequest{name:Some(name),..Default::default()})),Page::switch,cx)
        }
     }));
    }
    p.center(body.child(p.link("Cancel", "/", cx)))
}
