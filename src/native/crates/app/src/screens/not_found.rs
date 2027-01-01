// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V019 · Missing address or disabled add-on.
use super::account::*;
use gpui::{Context, Div, FontWeight, rgb};

pub(super) fn render(page: &mut Page, cx: &mut Context<Page>) -> Div {
    let p = page.p;
    col()
        .size_full()
        .px(px(if page.small { 24. } else { 16. }))
        .pt(px(if page.small { 32. } else { 24. }))
        .pb(px(if page.small { 72. } else { 32. }))
        .child(
            col()
                .flex_1()
                .items_center()
                .justify_center()
                .p(px(33.))
                .text_center()
                .bg(rgb(if page.dark { 0x111113 } else { p.hover }))
                .relative()
                .child(ui::rows::dashed_outline(p.line, 4.))
                .rounded(px(4.))
                .child(
                    ui::rows::tracked(
                        "This page does not exist",
                        18.,
                        -0.45,
                        if page.dark { 0xe4e4e7 } else { p.button },
                        FontWeight::BOLD,
                    )
                    .line_height(px(28.)),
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
