// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V019 · Missing address or disabled add-on.
use super::account::*;
use gpui::{Context, Div, FontWeight, prelude::*, px, rgb};

pub(super) fn render(page: &mut Page, cx: &mut Context<Page>) -> Div {
    let p = page.p;
    col()
        .size_full()
        .p(px(16.))
        .when(page.small, |d| d.pb(px(48.)))
        .child(
            col()
                .flex_1()
                .items_center()
                .justify_center()
                .p(px(32.))
                .text_center()
                .bg(rgb(if page.dark { 0x111113 } else { p.hover }))
                .border_1()
                .border_dashed()
                .border_color(rgb(p.line))
                .rounded(px(4.))
                .child(
                    line("This page does not exist", 18., 28., p.button)
                        .font_weight(FontWeight::BOLD),
                )
                .child(
                    line(
                        "Check the address, or start again from your workspaces.",
                        14.,
                        22.75,
                        p.quiet,
                    )
                    .max_w(px(420.))
                    .mt(px(8.))
                    .mb(px(20.)),
                )
                .child(page.link("Go to Tasks", "/", cx)),
        )
}
