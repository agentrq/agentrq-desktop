// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

#[cfg(test)]
use crate::bind_navigation;
use crate::{Next, Previous, controls};
#[cfg(test)]
use gpui::size;
use gpui::{Context, Role, Toggled, Window, div, prelude::*, px, rgb};
pub mod foundations;

pub enum Specimen {
    Controls(gpui::Entity<controls::Controls>),
    Foundations(foundations::Sheet),
    Switch,
    Divider {
        vertical: bool,
    },
    Field {
        size: String,
        label: String,
        value: String,
        description: String,
    },
}

pub struct Gallery {
    pub specimen: Specimen,
    pub root: gpui::FocusHandle,
    pub dark: bool,
    pub checked: bool,
}

impl Gallery {
    fn palette(&self) -> (u32, u32, u32, u32) {
        // Stage, track, edge and knob. Tailwind v4 sRGB values at the desktop pin.
        match (self.dark, self.checked) {
            (false, false) => (0xffffff, 0xe5e7eb, 0xd1d5dc, 0xffffff),
            (false, true) => (0xffffff, 0x101828, 0x101828, 0xffffff),
            // Chromium resolves Tailwind zinc-700 one blue level above WebKit.
            (true, false) => (
                0x18181b,
                if cfg!(windows) { 0x3f3f47 } else { 0x3f3f46 },
                0x52525c,
                0x9f9fa9,
            ),
            (true, true) => (0x18181b, 0xffffff, 0xffffff, 0x18181b),
        }
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (background, track, border, knob) = self.palette();
        let stage = div()
            .track_focus(&self.root)
            .on_action(cx.listener(|_, _: &Next, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &Previous, window, cx| window.focus_prev(cx)))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(background));
        match &self.specimen {
            Specimen::Controls(view) => stage.child(view.clone()),
            Specimen::Foundations(sheet) => stage.child(sheet.render(self.dark, window)),
            Specimen::Divider { vertical } => {
                let scale = window.scale_factor();
                let rule = div().id("A009").role(Role::Splitter).bg(rgb(if self.dark {
                    0x27272a
                } else {
                    0xe5e7eb
                }));
                let rule = if *vertical {
                    rule.w(px(scale.round() / scale)).h(px(48.))
                } else {
                    // A CSS border snaps down to whole device pixels.
                    rule.w_full().h(px(scale.floor() / scale)).mt(px(4.))
                };
                stage.child(
                    div()
                        .flex()
                        .items_start()
                        .w(px(144.))
                        .h(px(48.))
                        .child(rule),
                )
            }
            Specimen::Field {
                size,
                label,
                value,
                description,
            } => {
                let dark = self.dark;
                let (height, radius, padding, font, line) = match size.as_str() {
                    "compact" => (36., 4., 12., 12., 18.),
                    "chat" => (32., 4., 8., 13., 18.),
                    _ => (42., 8., 12., 14., 20.),
                };
                let scale = window.scale_factor();
                let border = scale.floor() / scale;
                let outer_height = height - 2. + border * 2.;
                // Label and help line boxes plus two 6px gaps. Snap the top
                // edge after centering the complete form, including the half line.
                let total = 16. + 16.5 + 12. + outer_height;
                let top = ((96. - total) * 0.5 * scale).round() / scale;
                let fill = match (dark, size.as_str()) {
                    (true, "readonly") => 0x18181b,
                    (false, "readonly") => 0xf9fafb,
                    (true, _) => 0x09090b,
                    (false, _) => 0xffffff,
                };
                stage.items_start().child(
                    div()
                        .mt(px(top))
                        .font_family(crate::fonts::SANS)
                        .flex()
                        .flex_col()
                        .w(px(160.))
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_family(crate::fonts::SANS)
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(rgb(if dark { 0xe4e4e7 } else { 0x1e2939 }))
                                .child(label.clone()),
                        )
                        .child(
                            div()
                                .id("SL010")
                                .role(Role::TextInput)
                                .aria_label(label.clone())
                                .flex()
                                .items_center()
                                .h(px(outer_height))
                                .px(px(padding))
                                .rounded(px(radius))
                                .border(px(border))
                                .bg(rgb(fill))
                                .border_color(rgb(if dark { track } else { 0xd1d5dc }))
                                .text_size(px(font))
                                .line_height(px(line))
                                .text_color(rgb(if dark { 0xf4f4f5 } else { 0x101828 }))
                                .child(value.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .line_height(px(16.5))
                                .font_family(crate::fonts::SANS)
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgb(if dark { 0x9f9fa9 } else { 0x6a7282 }))
                                .child(description.clone()),
                        ),
                )
            }
            Specimen::Switch => stage.child(
                div()
                    .id("F020")
                    .focusable()
                    .tab_stop(true)
                    .role(Role::Switch)
                    .aria_label("Notifications")
                    .aria_toggled(if self.checked {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .relative()
                    .w(px(44.))
                    .h(px(24.))
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(border))
                    .bg(rgb(track))
                    .child(
                        div()
                            .id("F021")
                            .absolute()
                            .top(px(3.))
                            .left(px(if self.checked { 23. } else { 3. }))
                            .size(px(16.))
                            .rounded_full()
                            .bg(rgb(knob)),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.checked = !this.checked;
                        cx.notify();
                    })),
            ),
        }
    }
}

#[cfg(test)]
mod tests;
