// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Shared Inter styles from the pinned views, ModalShell and formStyles.
use crate::scale::px;
use crate::{
    rows::tracked,
    theme::{DARK, Palette},
};
use gpui::{Div, FontWeight, SharedString, div, prelude::*, rgb};

#[derive(Clone, Copy)]
pub enum Style {
    Page { compact: bool, tight: bool },
    Dialog,
    Label,
    Help,
    Button,
    Task,
    Workspace,
    Login,
    Brand,
    Headline,
    Eyebrow,
    Footer,
}

impl Style {
    /// Apply the selected text style and palette to a label.
    pub fn text(self, label: impl Into<SharedString>, p: Palette) -> Div {
        use Style::*;
        let dark = p.stage == DARK.stage;
        let heading = if dark { 0xe4e4e7 } else { p.button };
        // Role        size  weight  line   spacing (px)  color
        let (size, weight, line, spacing, color) = match self {
            Page { compact, tight } => {
                let size = if compact { 18. } else { 24. };
                (
                    size,
                    900.,
                    size * 1.25,
                    if tight { -0.025 * size } else { 0. },
                    heading,
                )
            }
            Dialog => (20., 700., 32., -0.5, p.ink),
            Label => (12., 700., 16., 0., heading),
            Help => (11., 500., 16.5, 0., p.quiet),
            Button => (11., 900., 20., 1.1, p.stage),
            Task => (13., 500., 20., 0., if dark { 0xe4e4e7 } else { 0x364153 }),
            Workspace => (10., 500., 15., -0.25, p.quiet),
            Login => (26., 700., 32.5, -0.65, p.ink),
            Brand => (30., 900., 36., -0.75, p.ink),
            Headline => (40., 700., 42., -1., 0xfafafa),
            Eyebrow => (10., 800., 15., 1.8, 0x9f9fa9),
            Footer => (11., 700., 16.5, 0., if dark { p.muted } else { p.quiet }),
        };
        let label = label.into();
        let heading = matches!(self, Page { .. } | Dialog | Login | Headline).then(|| {
            div()
                .id(format!("heading-{label}"))
                .absolute()
                .inset_0()
                .role(gpui::Role::Heading)
                .aria_level(if matches!(self, Dialog) { 2 } else { 1 })
                .aria_label(label.clone())
        });
        let body = if spacing == 0. {
            div()
                .text_size(px(size))
                .font_weight(FontWeight(weight))
                .line_height(px(line))
                .text_color(rgb(color))
                .child(label)
        } else {
            tracked(&label, size, spacing, color, FontWeight(weight))
                .line_height(px(line))
                // Descenders reach below a line this tight.
                .when(line < size * 1.2, |mut d| {
                    d.style().overflow = Default::default();
                    d
                })
        };
        body.children(heading)
    }
}

/// Render a page heading with the chosen density and line height.
pub fn page_title(label: impl Into<SharedString>, compact: bool, tight: bool, p: Palette) -> Div {
    Style::Page { compact, tight }
        .text(label, p)
        .debug_selector(|| "page-heading".into())
}

#[cfg(test)]
#[std::prelude::v1::test]
fn a_tight_headline_keeps_its_descenders() {
    use crate::theme::LIGHT;
    let clips = |style: Style| style.text("agents", LIGHT).style().overflow.y.is_some();
    assert!(!clips(Style::Headline));
    assert!(clips(Style::Login));
}
