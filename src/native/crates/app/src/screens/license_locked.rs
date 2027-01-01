// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V015 · Recheck the license without abandoning the signed-in profile.
use super::account::*;
use gpui::FontWeight;

pub(super) fn render(page: &mut Page, cx: &mut Ctx<Page>) -> View {
    let Some(user) = page.read(
        "user",
        json!({"license":{"locked":true}}),
        request!(r::get_auth_user()),
        cx,
    ) else {
        return page.wait(cx);
    };
    let message = user["license"]["message"]
        .as_str()
        .unwrap_or("This server's license is not valid. Ask the server's admin.");
    let body=col().items_center().text_center()
    .child(line("This server is locked",18.,28.,page.p.ink).font_weight(FontWeight::BLACK))
    .child(line(message.to_owned(),14.,20.,if page.dark {0xd4d4d8} else {0x4a5565}).mt(px(8.)))
    .child(page.help("Your work is kept. Everything opens again once the admin saves a license key that holds.").mt(px(8.)))
    .when(page.mode=="checked",|d|d.child(line("Still locked.",12.,16.,0xb45309).mt(px(12.))))
    .child(page.button(if page.busy{"Checking…"}else{"Try again"},cx,|page,_,cx|{
        if page.demo{page.mode="checked".into();return}
        page.fetch(request!(r::get_auth_user()),|page,user,cx|{
            if user["license"]["locked"]==true{page.data["user"]=user;page.mode="checked".into()}else{page.go("/",cx)}
        },cx)
    }).mt(px(24.)));
    page.center(body.when(page.tight, |d| d.p(px(16.))))
}
