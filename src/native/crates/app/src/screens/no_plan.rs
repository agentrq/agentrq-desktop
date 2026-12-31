// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV008 · Members can still export their teams while the account is closed.
use super::account::*;
pub(super) fn exports(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let mut body = col().gap(px(16.)).max_w(px(448.));
    if !has(&p.data["user"], "teams") {
        return body;
    }
    let Some(data) = p.read(
        "teams",
        json!({"teams":[{"name":"Sky survey","id":"sky"}]}),
        |api, _| async move {
            match r::get_teams().send(&api).await {
                Ok(v) => Ok(serde_json::to_value(v)?),
                Err(Error::Http(403 | 404, _)) => Ok(json!({})),
                Err(e) => Err(e),
            }
        },
        cx,
    ) else {
        return p.wait(cx);
    };
    if !list(&data["teams"]).is_empty() {
        body = body.child(p.heading("Export your teams"))
    }
    for t in list(&data["teams"]) {
        body = body.child(
            row()
                .justify_between()
                .child(p.heading(s(&t["name"]).to_owned()))
                .child(p.export(Some(s(&t["id"])), cx)),
        )
    }
    body
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    if p.accounts(cx).is_none() {
        return p.wait(cx);
    }
    if !p.member() || (!p.demo && !p.data["user"]["closed"].is_object()) {
        let path = if p.member() { "/" } else { "/billing" };
        let page = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = page.update(cx, |p, cx| p.go(path, cx));
        });
        return p.wait(cx);
    }
    col()
        .size_full()
        .p(px(24.))
        .items_center()
        .justify_center()
        .child(
            line(
                "Your organization has no active plan. An admin can change that.",
                14.,
                24.,
                p.p.ink,
            )
            .max_w(px(448.))
            .text_center()
            .mb(px(32.)),
        )
        .child(exports(p, cx))
}
