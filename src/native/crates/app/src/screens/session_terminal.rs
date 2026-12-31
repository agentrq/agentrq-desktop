// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V024 · Session Terminal
use super::Screen;
use gpui::{Div, Focusable};

pub(super) fn render(screen: &Screen) -> Div {
    screen.heading("Session Terminal")
}

use gpui::{App, FontWeight, Window, div, prelude::*, px, rgb};
pub(crate) fn session(
    screen: &Screen,
    dark: bool,
    demo: bool,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let id = screen
        .path
        .split(['?', '#'])
        .next()
        .unwrap()
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap()
        .to_owned();
    let view = window.use_keyed_state(screen.path.to_owned(), cx, |window, cx| {
        terminal::register_font(cx);
        let view = terminal::Terminal::session(id.clone(), dark, demo, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    view.update(cx, |term, cx| term.set_dark(dark, cx));
    let target = view.clone();
    let compact = screen.compact;
    div()
        .size_full()
        .flex()
        .flex_col()
        .px(px(if compact { 8. } else { 16. }))
        .pt(px(if compact { 24. } else { 8. }))
        .pb(px(if compact { 48. } else { 16. }))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .mb(px(12.))
                .when(compact, |el| el.px(px(16.)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .font_weight(FontWeight::BLACK)
                        .child(
                            div()
                                .text_size(px(11.))
                                .line_height(px(16.5))
                                .text_color(rgb(if dark { 0x71717a } else { 0x9ca3af }))
                                .child("← MACHINE"),
                        )
                        .child(
                            div()
                                .text_size(px(if compact { 18. } else { 20. }))
                                .line_height(px(28.))
                                .child("Terminal"),
                        ),
                )
                .when(view.read(cx).status() == terminal::Status::Live, |el| {
                    el.child(
                        div()
                            .id("stop-session")
                            .cursor_pointer()
                            .size(px(38.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(if dark { 0x522323 } else { 0xffc9c9 }))
                            .bg(rgb(if dark { 0x18181b } else { 0xffffff }))
                            .flex()
                            .justify_center()
                            .items_center()
                            .child(div().size(px(10.)).rounded(px(1.)).bg(rgb(if dark {
                                0xff6467
                            } else {
                                0xe7000b
                            })))
                            .on_click(move |_, window, cx| {
                                let confirmation = window.prompt(
                                    gpui::PromptLevel::Warning,
                                    "Stop this session?",
                                    None,
                                    &["Stop", "Cancel"],
                                    cx,
                                );
                                let target = target.clone();
                                let id = id.clone();
                                cx.spawn(async move |cx| {
                                    if confirmation.await == Ok(0) {
                                        let _ = cx.update(|cx| target.read(cx).stop(id, demo, cx));
                                    }
                                })
                                .detach()
                            }),
                    )
                }),
        )
        .child(view)
}
