// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV002 · Creation may require an existing organization to subscribe first.
use super::account::*;
use gpui::FontWeight;
use ui::forms::Action;

pub(super) const PLAN_NOTE: &str =
    "If it needs a plan before anything can run in it, choosing one comes next.";

pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let Some(data) = p.accounts(cx) else {
        return p.wait(cx);
    };
    let mut heading = col()
        .gap(px(8.))
        .child(line("Create an organization", 18., 28., p.p.ink).font_weight(FontWeight::BOLD));
    let mut body = col().gap(px(20.));
    let mut actions = row().when(p.tight, |d| d.flex_col().items_start());
    if data["unsubscribed"].is_object() {
        body = body.child(heading).child(
            line(
                format!(
                    "Choose a plan for {} before creating another organization.",
                    s(&data["unsubscribed"]["name"])
                ),
                14.,
                20.,
                p.p.quiet,
            )
            .whitespace_normal(),
        );
        actions = actions.child(p.link("Go to its Billing", "/billing", cx));
    } else if data["canCreate"] == false {
        body = body
            .child(heading)
            .child(p.help("Creating another organization is unavailable for this account."));
    } else {
        let color = if p.dark { 0xd4d4d8 } else { 0x4a5565 };
        let paragraph = |message: &'static str| line(message, 14., 20., color).whitespace_normal();
        heading = heading.child(paragraph(
            "You are its admin and move to it. It starts empty, and you keep the organizations you are in.",
        ));
        if has(&p.data["user"], "stripe") {
            heading = heading.child(paragraph(PLAN_NOTE));
        }
        body = body
            .child(heading)
            .child(p.submit_field("name", "Name", "", cx, create));
        p.fields["name"].update(cx, |e, _| e.limit_input(60));
        let empty = p.fields["name"].read(cx).value().trim().is_empty();
        actions = actions.child(p.action(
            Action::Primary,
            empty,
            "Create organization",
            cx,
            |p, _, cx| create(p, cx),
        ));
    }
    let cancel = p.action(Action::Secondary, false, "Cancel", cx, |p, _, cx| {
        p.go("/", cx)
    });
    p.center(body.child(actions.child(cancel)))
}

fn create(p: &mut Page, cx: &mut Ctx<Page>) {
    let name = p.value("name", cx);
    if name.trim().is_empty() {
        return;
    }
    let body = r::CreateRequest {
        name: Some(name),
        ..Default::default()
    };
    p.run_then(
        request!(r::post_organization(&body)),
        Page::switched,
        Page::switch,
        cx,
    );
}
