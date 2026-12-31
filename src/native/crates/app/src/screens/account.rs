// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Route-local account state, dropped on navigation or profile switch.
use crate::shell::Desktop;
use gpui::{Context, Div, FontWeight, Role, WeakEntity, Window, div, prelude::*, px, rgb};
use ui::theme::{self, Palette};

pub(crate) type Draw = fn(&mut Page, &mut Context<Page>) -> Div;
pub(crate) struct Page {
    desktop: WeakEntity<Desktop>,
    draw: Draw,
    pub p: Palette,
    pub dark: bool,
    pub small: bool,
}
pub(crate) fn mount(
    draw: Draw,
    path: &str,
    profile: &str,
    dark: bool,
    window: &mut Window,
    cx: &mut Context<Desktop>,
) -> Div {
    let desktop = cx.weak_entity();
    let view = window.use_keyed_state(format!("account-{profile}-{path}"), cx, |_, _| Page {
        desktop,
        draw,
        p: theme::LIGHT,
        dark,
        small: false,
    });
    view.update(cx, |page, _| {
        page.dark = dark;
        page.p = if dark { theme::DARK } else { theme::LIGHT };
        page.small = window.viewport_size().width < px(768.);
    });
    div().size_full().child(view)
}
impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        (self.draw)(self, cx)
    }
}
pub(super) fn col() -> Div {
    div().flex().flex_col()
}
pub(super) fn line(s: impl Into<gpui::SharedString>, size: f32, height: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(height))
        .text_color(rgb(color))
        .child(s.into())
}
impl Page {
    pub fn go(&self, path: &str, cx: &mut Context<Self>) {
        let _ = self.desktop.update(cx, |d, cx| {
            d.visit(path.into());
            cx.notify()
        });
    }
    pub fn button(
        &self,
        label: &str,
        cx: &Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Div {
        div().flex_shrink_0().child(
            div()
                .id(label.to_owned())
                .role(Role::Button)
                .aria_label(label.to_owned())
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .h(px(38.))
                .px(px(21.))
                .rounded(px(4.))
                .bg(rgb(self.p.accent))
                .text_color(rgb(if self.dark { 0x18181b } else { 0xffffff }))
                .text_size(px(11.))
                .line_height(px(20.))
                .font_weight(FontWeight::BLACK)
                .hover(|d| d.opacity(0.9))
                .focus_visible(|d| d.border_2().border_color(rgb(0x51a2ff)))
                .child(label.to_uppercase())
                .on_click(cx.listener(move |this, _, w, cx| {
                    act(this, w, cx);
                    cx.notify()
                })),
        )
    }
    pub fn link(&self, label: &str, path: impl Into<String>, cx: &Context<Self>) -> Div {
        let path = path.into();
        self.button(label, cx, move |this, _, cx| this.go(&path, cx))
    }
}
