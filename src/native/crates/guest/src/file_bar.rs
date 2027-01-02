// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The same footer for native documents and the system attachment viewer.
use super::*;
use ui::{icons::icon, scale::px};

const DOWNLOAD: &str = r#"<path stroke-width="2" d="M4 16v1a2 2 0 002 2h12a2 2 0 002-2v-1m-4-4l-4 4m0 0l-4-4m4 4V4"/>"#;
const OPEN: &str = r#"<path stroke-width="2" d="M10 6H6a2 2 0 00-2 2v10a2 2 0 002 2h10a2 2 0 002-2v-4M14 4h6m0 0v6m0-6L10 14"/>"#;
const CLOSE: &str = r#"<path stroke-width="2" d="M6 18L18 6M6 6l12 12"/>"#;

/// Borrowed metadata for the native and embedded file viewers.
pub struct FileBar<'a> {
    /// Original file name.
    pub name: &'a str,
    /// Display type of the original file.
    pub mime: &'a str,
    /// Optional public URL.
    pub link: Option<&'a str>,
    /// Only offer Save once the original bytes are available.
    pub available: bool,
    /// Whether the download is in progress.
    pub downloading: bool,
}
impl FileBar<'_> {
    /// Build the responsive footer with the owning viewer’s actions.
    pub fn render(
        &self,
        width: f32,
        focus: Option<&FocusHandle>,
        download: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Div {
        let labels = width >= 896.;
        let wide = width >= 640.;
        let padding = px(if labels {
            16.
        } else if width < 360. {
            8.
        } else {
            12.
        });
        let action = |id: &'static str, title: &'static str, svg: &'static str, primary: bool| {
            let ink = if primary { 0 } else { 0xffffff };
            ui::scale::target(div(), id)
                .role(Role::Button)
                .aria_label(title)
                .focusable()
                .tab_stop(true)
                .debug_selector(|| title.to_owned())
                .tooltip(ui::tooltip::title(if id == "close-file" {
                    "Close (Esc)"
                } else {
                    title
                }))
                .focus_visible(ui::rows::focus_ring)
                .cursor_pointer()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .px(padding)
                .py(px(8.))
                .rounded(px(4.))
                .text_color(rgb(ink))
                .when_else(
                    primary,
                    |d| {
                        d.bg(rgb(0xffffff))
                            .hover(|s| s.bg(rgb(0xf3f4f6)))
                            .when(labels, |d| d.min_w(px(136.)))
                    },
                    |d| {
                        d.border_1()
                            .border_color(rgb(0x3f3f46))
                            .hover(|s| s.bg(rgb(0x27272a)))
                    },
                )
                .when_else(
                    primary && self.downloading,
                    |d| d.child(ui::motion::spinner(ink)),
                    |d| d.child(icon(svg, 16., ink)),
                )
                .when(labels, |d| d.child(title))
        };
        let label = if self.downloading {
            "Downloading…"
        } else {
            "Download"
        };
        div()
            .flex()
            .flex_none()
            .w_full()
            .items_center()
            .justify_center()
            .gap(px(if wide { 16. } else { 12. }))
            .py(px(12.))
            .px(px(if wide { 24. } else { 16. }))
            .bg(rgb(0x18181b))
            .border_t_1()
            .border_color(rgb(0x27272a))
            .text_size(px(10.))
            .line_height(px(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(0xffffff))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .when(wide, |d| d.max_w(px(250.)))
                    .child(
                        div()
                            .id("attachment-name")
                            .tooltip(ui::tooltip::title(self.name.to_owned()))
                            .truncate()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .child(self.name.to_owned()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(rgb(0x9f9fa9))
                            .text_size(px(9.))
                            .line_height(px(13.5))
                            .child(self.mime.to_owned()),
                    ),
            )
            .child(div().flex_none().w(px(1.)).h(px(32.)).bg(rgb(0x3f3f46)))
            .when(self.available, |d| {
                d.child(action("download-file", label, DOWNLOAD, true).on_click(download))
            })
            .when_some(self.link, |d, url| {
                let open = url.to_owned();
                let copy = ui::copy::button(
                    "copy-attachment",
                    "Copy link",
                    url.into(),
                    ui::theme::palette(true),
                )
                .icon_size(16.)
                .ink(0xffffff)
                .px(padding)
                .py(px(8.))
                .gap(px(8.))
                .border_1()
                .border_color(rgb(0x3f3f46));
                d.when(policy::web(url), |d| {
                    d.child(
                        action("open-attachment", "Open in browser", OPEN, false)
                            .on_click(move |_, _, cx| system::open::url(cx, &open)),
                    )
                })
                .child(if labels {
                    copy.min_w(px(120.)).caption("Copy link")
                } else {
                    copy
                })
            })
            .child(
                action("close-file", "Close", CLOSE, false)
                    .when_some(focus, |d, h| d.track_focus(h))
                    .on_click(close),
            )
    }
}
