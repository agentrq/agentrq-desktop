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

const INLINE_COPY: &str = r#"<g stroke-width="2"><rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/></g>"#;
const INLINE_COPIED: &str = r#"<path stroke-width="2" d="M18 6 7 17l-5-5M22 10l-7.5 7.5L13 16"/>"#;
const COPIED: &str = r#"<path stroke-width="2" d="m1 12 5 5L17 6m-6 8 3 3 9-11"/>"#;

/// Put plain text on the system clipboard.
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
    inline: Option<(f32, Pixels)>,
    markdown: bool,
    hover: u32,
    glyph: Option<f32>,
    then: Option<Box<dyn Fn(&mut App)>>,
}

impl Styled for CopyButton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

/// Create a copy action with temporary success feedback.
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
        inline: None,
        markdown: false,
        hover: p.hover,
        glyph: None,
        then: None,
    }
}
/// Side of the inline hit target, independent of the painted icon.
pub fn inline_size(em: f32) -> Pixels {
    px(1.15 * em)
}

impl CopyButton {
    /// Show a label beside the copy icon.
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
    /// Override the icon color.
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
    /// Match the clipboard inside Markdown links and fenced code blocks.
    pub fn markdown(mut self) -> Self {
        self.markdown = true;
        self
    }
    /// Fit the copy control into a line. `middle` is the x-height center from the button top.
    pub fn inline(mut self, em: f32, dark: bool, middle: Pixels) -> Self {
        self.inline = Some((if dark { 0.12 } else { 0.06 }, middle));
        self.hover = if dark { 0xffffff } else { 0 };
        self.markdown().icon_size(0.95 * em).size(inline_size(em))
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
            .debug_selector(move || {
                if self.inline.is_some() {
                    "inline-copy-button".into()
                } else {
                    "copy-button".into()
                }
            })
            .aria_label(label.clone())
            .tooltip(crate::tooltip::title(label.clone()))
            .child(crate::motion::feedback(
                self.hover,
                self.inline.map_or(1., |(alpha, _)| alpha),
                4.,
            ))
            .focus_visible(move |s| {
                let s = rows::focus_ring(s.opacity(1.));
                if let Some((a, _)) = self.inline {
                    s.bg(rgb(self.hover).alpha(a))
                } else {
                    s
                }
            })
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
                let glyph = self.glyph.unwrap_or(12.);
                b.child(
                    icon(
                        match (self.markdown, copied) {
                            (true, true) => INLINE_COPIED,
                            (true, false) => INLINE_COPY,
                            (false, true) => COPIED,
                            (false, false) => COPY,
                        },
                        glyph,
                        self.color,
                    )
                    .when_some(self.inline, |svg, (_, middle)| {
                        // Copy spans y=3..20 in a 24-unit viewBox. Center its ink,
                        // leaving the button and its hover and focus rings untouched.
                        let side = w.pixel_snap(px(glyph));
                        let center = if copied { 11.75 } else { 11.5 };
                        svg.absolute()
                            .top(w.pixel_snap(middle - side * (center / 24.)))
                            .debug_selector(|| "inline-copy-icon".into())
                    }),
                )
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
        let faded = self.inline.is_some() && !copied;
        crate::motion::Hover(self.id, move |t: f32| {
            button.when(faded, |b| b.opacity(0.4 + t * 0.6))
        })
    }
}

/// A pasted picture as the web hands it over. Mac apps copy TIFF and Windows
/// ones BMP, which a browser turns into PNG: no page shows a TIFF.
pub fn pasted(image: &gpui::Image) -> gpui::Image {
    use gpui::ImageFormat::{Bmp, Png, Tiff};
    let format = match image.format {
        Tiff => image::ImageFormat::Tiff,
        Bmp => image::ImageFormat::Bmp,
        _ => return image.clone(),
    };
    let mut png = std::io::Cursor::new(vec![]);
    match image::load_from_memory_with_format(&image.bytes, format)
        .and_then(|picture| picture.write_to(&mut png, image::ImageFormat::Png))
    {
        Ok(()) => gpui::Image::from_bytes(Png, png.into_inner()),
        Err(_) => image.clone(),
    }
}

#[cfg(test)]
#[std::prelude::v1::test]
fn a_pasted_tiff_becomes_a_png() {
    use gpui::{Image, ImageFormat};
    let dot = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        2,
        1,
        image::Rgba([1, 2, 3, 255]),
    ));
    for (format, from) in [
        (ImageFormat::Tiff, image::ImageFormat::Tiff),
        (ImageFormat::Bmp, image::ImageFormat::Bmp),
    ] {
        let mut bytes = std::io::Cursor::new(vec![]);
        dot.write_to(&mut bytes, from).unwrap();
        let png = pasted(&Image::from_bytes(format, bytes.into_inner()));
        assert_eq!(png.format, ImageFormat::Png);
        let read = image::load_from_memory(&png.bytes).unwrap().to_rgba8();
        assert_eq!(read.as_raw(), dot.to_rgba8().as_raw());
    }
    for kept in [ImageFormat::Gif, ImageFormat::Tiff] {
        let other = Image::from_bytes(kept, vec![1]);
        assert_eq!(pasted(&other).format, kept);
    }
}
