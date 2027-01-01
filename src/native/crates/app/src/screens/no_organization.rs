// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV003 · Account recovery without an active organization.
use super::{account::*, account_delete, invitation, new_organization};
use gpui::{FontWeight, HighlightStyle, StyledText, div, rgb};
use ui::forms::Action;

pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    if p.mode == "delete" {
        let body = account_delete::render(p, None, cx);
        p.question.set(Some(("Delete your account?", body)));
    }
    let Some(data) = invitation::incoming(p, cx) else {
        return p.wait(cx);
    };
    let user = &p.data["user"];
    let identity = [s(&user["name"]), s(&user["email"])]
        .into_iter()
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let prefix = "Signed in as ";
    let signed = StyledText::new(format!("{prefix}{identity}")).with_highlights([(
        prefix.len()..prefix.len() + identity.len(),
        HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            ..Default::default()
        },
    )]);
    let color = if p.dark { 0xd4d4d8 } else { 0x4a5565 };
    let rule = rgb(if p.dark { 0x27272a } else { 0xf3f4f6 });
    let sign_out = ui::rows::pressable("sign-out", "Sign out", p.p)
        .self_start()
        .h(px(24.))
        .child(ui::rows::tracked(
            "SIGN OUT",
            10.,
            1.,
            p.p.quiet,
            FontWeight::BOLD,
        ))
        .on_click(cx.listener(|p, _, _, cx| {
            if !p.busy {
                p.sign_out(cx)
            }
        }));
    let mut body = col().gap(px(20.)).child(
        col()
            .gap(px(4.))
            .child(
                line("You are not in an organization", 18., 28., p.p.ink)
                    .font_weight(FontWeight::BOLD)
                    .whitespace_normal(),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(rgb(color))
                    .child(signed),
            )
            .child(sign_out),
    );
    let incoming = list(&data["invitations"]);
    if !incoming.is_empty() {
        body = body.child(
            col()
                .border_b_1()
                .border_color(rule)
                .children(incoming.iter().map(|i| {
                    invitation::invitation(p, i, cx)
                        .border_t_1()
                        .border_color(rule)
                })),
        );
    }
    let paragraph = |message: &'static str| line(message, 14., 20., color).whitespace_normal();
    body=body.child(col().gap(px(8.))
        .child(paragraph("You can make an organization of your own, and invite others to it."))
        .when(has(user,"stripe"),|d|d.child(paragraph(new_organization::PLAN_NOTE)))
        .child(p.action(if incoming.is_empty(){Action::Primary}else{Action::Secondary},false,"Create an organization",cx,|p,_,cx|p.go("/new-organization",cx)))
        .child(line("If you were removed from one, what is yours there is kept, closed, and yours again if you are invited and join once more.",11.,16.5,p.p.quiet).font_weight(FontWeight::MEDIUM).whitespace_normal()));
    p.center(
        body.child(
            row()
                .when(p.tight, |d| d.flex_col().items_start())
                .pt(px(20.))
                .border_t_1()
                .border_color(rule)
                .child(p.export(None, cx))
                .child(p.choose("Delete my account", "delete", cx)),
        ),
    )
}
