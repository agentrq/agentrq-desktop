// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Shared toolbar controls for the side panel and task search.
use crate::{icons::icon, scale::px, theme::Palette};
use gpui::{prelude::*, *};
pub const CLOSE: &str = r#"<path stroke-width="2" d="M6 18L18 6M6 6l12 12"/>"#;
pub const FIND_NEXT: &str = r#"<path stroke-width="2" d="M19 9l-7 7-7-7"/>"#;
pub const FIND_PREVIOUS: &str = r#"<path stroke-width="2" d="M5 15l7-7 7 7"/>"#;
pub fn button<T: 'static>(
    label: &'static str,
    svg: &'static str,
    enabled: bool,
    p: Palette,
    cx: &mut Context<T>,
    action: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    div()
        .flex()
        .items_center()
        .id(label)
        .role(Role::Button)
        .aria_label(label)
        .tooltip(crate::tooltip::title(if label == "Close" {
            "Close (Esc)"
        } else {
            label
        }))
        .flex_shrink_0()
        .size(px(28.))
        .justify_center()
        .rounded(px(6.))
        .group("panel-icon")
        .when(!enabled, |el| {
            el.opacity(0.4)
                .aria_description("Disabled")
                .a11y_synthetic_children(crate::rows::disabled)
        })
        .when(enabled, |el| {
            el.focusable()
                .tab_stop(true)
                .focus_visible(move |s| s.bg(rgb(p.line)).border_2().border_color(rgb(p.ink)))
                .cursor_pointer()
                .hover(|el| el)
                .child(crate::motion::control(
                    p.on(crate::theme::Interaction::Menu),
                    6.,
                ))
                .on_click(cx.listener(move |this, _, w, cx| {
                    action(this, w, cx);
                    cx.notify()
                }))
        })
        .child(icon(svg, 16., p.quiet).when(enabled, |i| {
            i.group_hover("panel-icon", move |s| {
                s.text_color(rgb(if p.stage == crate::theme::DARK.stage {
                    0xffffff
                } else {
                    p.ink
                }))
            })
        }))
}
