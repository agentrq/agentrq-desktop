// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! One confirmation surface. Callers own the request, focus scope and dismissal.
use crate::{
    forms::Action,
    icons::icon,
    rows::{button, text},
    scale::px,
    theme::{DARK, Palette},
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Danger,
    Warning,
    Neutral,
}

impl Variant {
    /// Choose the confirm button style for this variant.
    pub fn action(self) -> Action {
        match self {
            Self::Danger => Action::Danger,
            Self::Neutral | Self::Warning => Action::Primary,
        }
    }
    fn tile(self, p: Palette) -> (u32, u32, u32, &'static str) {
        let dark = p.stage == DARK.stage;
        match self {
            Self::Danger => (
                if dark { 0x341c20 } else { 0xfef2f2 },
                if dark { 0x4a2226 } else { 0xffe2e2 },
                if dark { 0xff6467 } else { 0xe7000b },
                r#"<path d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16"/>"#,
            ),
            Self::Warning => (
                if dark { 0x372913 } else { 0xfffbeb },
                if dark { 0x523a17 } else { 0xfef3c6 },
                if dark { 0xffb900 } else { 0xbb4d00 },
                r#"<path d="M12 9v4m0 4h.01M10.3 4a2 2 0 013.4 0l8 14a2 2 0 01-1.7 3H4a2 2 0 01-1.7-3z"/>"#,
            ),
            Self::Neutral => (
                p.hover,
                p.line,
                p.button,
                r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v5m0-9h.01"/>"#,
            ),
        }
    }
}

pub struct Confirmation {
    pub variant: Variant,
    title: Div,
    p: Palette,
    narrow: bool,
    icon: Option<AnyElement>,
}

impl Confirmation {
    /// Prepare a confirmation with a responsive footer and an optional icon.
    pub fn new(variant: Variant, title: impl Into<SharedString>, p: Palette, narrow: bool) -> Self {
        Self {
            variant,
            title: text(title, 20., 32., p.ink)
                .font_weight(FontWeight::BOLD)
                .whitespace_normal(),
            p,
            narrow,
            icon: None,
        }
    }
    /// Supply a styled heading while retaining the close button's clearance.
    pub fn heading(mut self, heading: Div) -> Self {
        self.title = heading;
        self
    }
    /// Replace the default illustration with a caller-supplied element.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
    /// Create the action area, stacking buttons in reverse order on narrow screens.
    pub fn footer(&self) -> Div {
        let p = self.p;
        let dark = p.stage == DARK.stage;
        div()
            .flex()
            .flex_none()
            .border_t_1()
            .border_color(rgb(if dark { p.line } else { 0xf3f4f6 }))
            .bg(rgb(if dark { 0x121215 } else { 0xfbfcfd }))
            .py(px(12.))
            .px(px(if self.narrow { 16. } else { 20. }))
            .when_else(
                self.narrow,
                |d| d.flex_col_reverse().gap(px(8.)),
                |d| d.items_center().justify_end().gap(px(12.)),
            )
    }
    /// The footer accepts extra actions and the body accepts rich content or a typed guard.
    pub fn render(
        self,
        body: impl IntoElement,
        footer: Div,
        close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Div {
        let p = self.p;
        let narrow = self.narrow;
        let dismiss = button("close-confirmation", "Close", p, close)
            .absolute()
            .right(px(if narrow { 16. } else { 20. }))
            .top(px(if narrow { 30. } else { 34. }))
            .p(px(6.))
            .child(icon(r#"<path d="M6 6l12 12m0-12L6 18"/>"#, 16., p.muted));
        self.surface(body, footer, Some(dismiss))
    }

    /// Inline ownership checks must stay visible until the server clears them.
    pub fn persistent(self, body: impl IntoElement, footer: Div) -> Div {
        self.surface(body, footer, None)
    }
    fn surface(self, body: impl IntoElement, footer: Div, dismiss: Option<Stateful<Div>>) -> Div {
        let Self {
            variant,
            title,
            p,
            narrow,
            icon: custom,
        } = self;
        let (fill, edge, ink, path) = variant.tile(p);
        let tile = div()
            .flex()
            .items_center()
            .size(px(40.))
            .flex_none()
            .justify_center()
            .rounded(px(8.))
            .bg(rgb(fill))
            .border_1()
            .border_color(rgb(edge))
            .child(custom.unwrap_or_else(|| icon(path, 20., ink).into_any_element()));
        let content = div()
            .flex()
            .relative()
            .flex_none()
            .gap(px(16.))
            .px(px(if narrow { 24. } else { 32. }))
            .pt(px(if narrow { 28. } else { 32. }))
            .pb(px(if narrow { 24. } else { 28. }))
            .when(narrow, |d| d.flex_col())
            .child(tile)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .when(!narrow, |d| d.flex_1())
                    .gap(px(8.))
                    .child(title.pr(px(24.)))
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(22.75))
                            .text_color(rgb(p.quiet))
                            .font_weight(FontWeight::MEDIUM)
                            .whitespace_normal()
                            .child(body),
                    ),
            )
            .children(dismiss);
        div()
            .w_full()
            .flex()
            .flex_col()
            .flex_none()
            .child(content)
            .child(footer)
    }

    /// Show a confirmation with the supplied body and action callbacks.
    pub fn prompt<T: 'static>(
        self,
        body: impl IntoElement,
        label: &str,
        busy: bool,
        cx: &Context<T>,
        dismiss: impl Fn(&mut T, &mut Context<T>) + 'static,
        submit: impl Fn(&mut T, &mut Context<T>) + 'static,
    ) -> Div {
        let dismiss = std::rc::Rc::new(dismiss);
        let cancel = dismiss.clone();
        let actions = self
            .footer()
            .child(Action::Cancel.render(
                "cancel",
                "Cancel",
                self.p,
                busy,
                cx.listener(move |t, _, _, cx| {
                    cancel(t, cx);
                    cx.notify()
                }),
            ))
            .child(
                self.variant
                    .action()
                    .render(
                        "submit-form",
                        label,
                        self.p,
                        busy,
                        cx.listener(move |t, _, _, cx| {
                            cx.stop_propagation();
                            submit(t, cx);
                            cx.notify()
                        }),
                    )
                    .debug_selector(|| "confirmation-submit".into()),
            );
        self.render(
            body,
            actions,
            cx.listener(move |t, _, _, cx| {
                if !busy {
                    dismiss(t, cx);
                    cx.notify()
                }
            }),
        )
    }
}

#[::core::prelude::v1::test]
fn warning_and_neutral_never_imply_deletion() {
    use Variant::*;
    assert!(Danger.action() == Action::Danger);
    for variant in [Warning, Neutral] {
        assert!(variant.action() == Action::Primary);
        for p in [crate::theme::LIGHT, DARK] {
            assert_ne!(variant.tile(p).2, Danger.tile(p).2);
            assert_ne!(Warning.tile(p).3, Neutral.tile(p).3);
        }
    }
}
