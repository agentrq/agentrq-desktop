// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! One native clipboard action for inline, toolbar and labelled buttons.
use crate::{
    icons::{COPY, icon},
    rows,
    scale::px,
    theme::Palette,
};
use gpui::{prelude::*, *};
use std::time::Duration;

const COPIED: &str = r#"<path stroke-width="2" d="m1 12 5 5L17 6m-6 8 3 3 9-11"/>"#;

pub fn write(text: String, cx: &App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
}

#[derive(IntoElement)]
pub struct CopyButton {
    base: Stateful<Div>,
    id: ElementId,
    title: String,
    value: String,
    caption: Option<String>,
    form: Option<Palette>,
    color: u32,
    inline: bool,
    hover: u32,
    glyph: Option<f32>,
    then: Option<Box<dyn Fn(&mut App)>>,
}

impl Styled for CopyButton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

pub fn button(
    id: impl Into<ElementId>,
    title: impl Into<String>,
    value: String,
    p: Palette,
) -> CopyButton {
    let id = id.into();
    let base = crate::scale::target(div(), id.clone())
        .role(Role::Button)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(5.))
        .rounded(px(4.));
    CopyButton {
        base,
        id,
        title: title.into(),
        value,
        caption: None,
        form: None,
        color: p.quiet,
        inline: false,
        hover: p.hover,
        glyph: None,
        then: None,
    }
}
impl CopyButton {
    pub fn caption(mut self, label: impl Into<String>) -> Self {
        self.caption = Some(label.into());
        self
    }
    /// A labelled form action shows the check only during copy feedback.
    pub fn form(mut self, p: Palette) -> Self {
        self.form = Some(p);
        self.hover = p.accent;
        self.color = p.stage;
        self.bg(rgb(p.accent))
            .min_w(px(104.))
            .h(px(38.))
            .px(px(21.))
    }
    pub fn ink(mut self, color: u32) -> Self {
        self.color = color;
        self
    }
    /// The icon's own size, where a toolbar draws it larger.
    pub fn icon_size(mut self, size: f32) -> Self {
        self.glyph = Some(size);
        self
    }
    /// What else happens once the text is on the clipboard.
    pub fn then(mut self, then: impl Fn(&mut App) + 'static) -> Self {
        self.then = Some(Box::new(then));
        self
    }
    pub fn inline(mut self) -> Self {
        self.inline = true;
        self.size(px(17.))
    }
}

impl RenderOnce for CopyButton {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = w.with_id(self.id.clone(), |w| {
            w.use_keyed_state("copy-feedback", cx, |_, _| None::<Task<()>>)
        });
        let copied = state.read(cx).is_some();
        let label = if copied {
            "Copied".to_owned()
        } else {
            self.title
        };
        let mut button = self
            .base
            .debug_selector(|| "copy-button".into())
            .aria_label(label.clone())
            .tooltip(crate::tooltip::title(label.clone()))
            .child(crate::motion::feedback(self.hover, 1., 4.))
            .focus_visible(|s| rows::focus_ring(s.opacity(1.)))
            .on_mouse_down(MouseButton::Left, |_, w, cx| {
                // Do not start a document selection or activate the link behind this button.
                w.prevent_default();
                cx.stop_propagation();
            })
            .on_click(move |_, _, cx| {
                write(self.value.clone(), cx);
                if let Some(then) = &self.then {
                    then(cx)
                }
                state.update(cx, |timer, cx| {
                    let delay = cx.background_executor().timer(Duration::from_millis(1500));
                    *timer = Some(cx.spawn(async move |weak, cx| {
                        delay.await;
                        let _ = weak.update(cx, |timer, cx| {
                            *timer = None;
                            cx.notify()
                        });
                    }));
                    cx.notify();
                });
                cx.stop_propagation();
            })
            .when(self.form.is_none() || copied, |b| {
                b.child(icon(
                    if copied { COPIED } else { COPY },
                    self.glyph.unwrap_or(if self.inline { 13. } else { 12. }),
                    self.color,
                ))
            });
        if let Some(p) = self.form {
            button = button.child(
                crate::typography::Style::Button
                    .text(label.to_uppercase(), p)
                    .text_color(rgb(p.stage)),
            );
        } else if let Some(label) = self.caption {
            button = button.child(label)
        }
        if copied {
            button = button.child(rows::status_message("copied", "Copied", false))
        }
        let faded = self.inline && !copied;
        crate::motion::Hover(self.id, move |t: f32| {
            button.when(faded, |b| b.opacity(0.4 + t * 0.6))
        })
    }
}
