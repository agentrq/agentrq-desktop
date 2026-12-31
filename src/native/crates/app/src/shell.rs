// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The responsive desktop frame. Screen modules own the inside of the page.
use crate::{
    router,
    screens::{self, Screen},
};
use client::Client;
use gpui::{Context, Div, FontWeight, Window, div, prelude::*, px, rgb};
use ui::{
    icons::{self, icon},
    theme::{self, Palette},
};

const LOGO: &str = r#"<path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16zM12 7l-3.5 8M12 7l3.5 8M9.5 12h5"/>"#;
const PANO: &str = r#"<path stroke-width="1.5" transform="rotate(-5 12 12)" d="M5 4h14a1 1 0 0 1 1 1v10l-5 5H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM20 15h-4a1 1 0 0 0-1 1v4"/>"#;
const TASKS: &str = r#"<path stroke-width="1.5" d="M4 5a1 1 0 011-1h3a1 1 0 011 1v14a1 1 0 01-1 1H5a1 1 0 01-1-1V5zM15 5a1 1 0 011-1h3a1 1 0 011 1v9a1 1 0 01-1 1h-3a1 1 0 01-1-1V5z"/>"#;
const STATS: &str = r#"<path stroke-width="1.5" d="M4 20V10m5.33 10V4m5.34 16v-7M20 20V8"/>"#;

pub struct Desktop {
    path: String,
    client: Client,
    dark: bool,
    menu: bool,
    demo: bool,
}

fn row() -> Div {
    div().flex().items_center()
}

impl Desktop {
    pub fn new(path: String, demo: bool, dark: bool) -> Self {
        Self {
            path,
            client: if demo {
                Client::demo()
            } else {
                Client::default()
            },
            dark,
            menu: false,
            demo,
        }
    }

    fn sidebar(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let label = |name| {
            row()
                .h(px(28.))
                .pl(px(8.))
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .child(name)
        };
        let link = |title: gpui::SharedString, path: String, svg: &'static str| {
            row()
                .id(path.clone())
                .gap(px(10.))
                .px(px(8.))
                .h(px(theme::ROW_HEIGHT))
                .rounded(px(theme::RADIUS))
                .cursor_pointer()
                .when(self.path == path, |el| {
                    el.bg(rgb(p.line)).text_color(rgb(p.accent))
                })
                .hover(|el| el.bg(rgb(p.line)))
                .child(icon(
                    svg,
                    16.,
                    if self.path == path { p.accent } else { p.quiet },
                ))
                .child(title)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.path.clone_from(&path);
                    this.menu = false;
                    cx.notify();
                }))
        };
        let mut nav = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .mt(px(12.))
            .ml(px(16.))
            .mr(px(22.))
            .child(label("Overview").h(px(20.)))
            .child(link("Pano".into(), "/pano".into(), PANO).mt(px(8.)))
            .child(link("Tasks".into(), "/tasks/active".into(), TASKS))
            .child(link("Analytics".into(), "/analytics".into(), STATS))
            .child(label("Workspaces").mt(px(2.)));
        for workspace in &self.client.workspaces {
            nav = nav.child(link(
                workspace.name.to_lowercase().into(),
                format!("/workspaces/{}", workspace.id),
                icons::AGENT,
            ));
        }
        let brand = row()
            .px(px(16.))
            .h(px(40.))
            .gap(px(14.))
            .text_color(rgb(p.button))
            .child(icon(LOGO, 24., p.button))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::BOLD)
                    .child("AgentRQ"),
            );
        let account = row()
            .mx(px(16.))
            .mt(px(17.))
            .h(px(32.))
            .p(px(3.))
            .rounded(px(8.))
            .bg(rgb(p.line))
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(
                row()
                    .h_full()
                    .px(px(12.))
                    .rounded(px(6.))
                    .bg(rgb(p.stage))
                    .text_color(rgb(p.accent))
                    .child("Me"),
            )
            .when_some(self.client.team.as_ref(), |el, team| {
                el.child(div().ml(px(8.)).child(format!("Team: {team}")))
            });
        let events =
            r#"<circle cx="12" cy="12" r="3"/><path d="M6 6a9 9 0 000 12M18 6a9 9 0 010 12"/>"#;
        let nav = nav
            .child(label("Advanced"))
            .child(link("Events".into(), "/events".into(), events))
            .child(link("Machines".into(), "/machines".into(), icons::AGENT));
        let footer = div()
            .mx(px(16.))
            .pt(px(7.))
            .border_t_1()
            .border_color(rgb(p.line))
            .child(link("Settings".into(), "/settings".into(), icons::PERSON));
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(256.))
            .h_full()
            .py(px(16.))
            .overflow_hidden()
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(rgb(p.quiet))
            .child(brand)
            .child(account)
            .child(nav)
            .child(div().flex_1())
            .child(footer)
    }
}

impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = if self.dark { theme::DARK } else { theme::LIGHT };
        let compact =
            theme::metrics(window.viewport_size().width.into(), false, false, false).compact;
        let screen = Screen {
            client: &self.client,
            path: &self.path,
            compact,
        };
        let route = router::resolve(&self.path);
        let surface = if self.dark && compact {
            0x09090b
        } else {
            p.stage
        };
        let mut page = div()
            .flex()
            .size_full()
            .overflow_hidden()
            .bg(rgb(surface))
            .when(!compact, |el| {
                el.border_1().border_color(rgb(p.line)).rounded(px(4.))
            })
            .child(if route.main == "V024" {
                screens::session_terminal::session(&screen, self.dark, self.demo, window, cx)
            } else { screens::renderer(route.main)(&screen) });
        if let Some(chat) = route.chat {
            page = page.child(screens::renderer(chat)(&screen));
        }
        let mut frame = div()
            .relative()
            .flex()
            .size_full()
            .font_family("Inter")
            .bg(rgb(if self.dark { 0x09090b } else { 0xf4f4f5 }))
            .text_color(rgb(if self.dark { 0xe4e4e7 } else { p.button }));
        if !compact || self.menu {
            frame = frame.child(self.sidebar(p, cx));
        }
        if !compact || !self.menu {
            frame = frame.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .when(!compact, |el| el.py(px(16.)).pr(px(16.)))
                    .child(page),
            );
        }
        if compact {
            frame = frame.child(
                row()
                    .absolute()
                    .bottom(px(12.))
                    .w_full()
                    .justify_center()
                    .child(
                        row()
                            .id("menu")
                            .gap(px(8.))
                            .px(px(16.))
                            .h(px(29.))
                            .rounded_full()
                            .bg(rgb(if self.dark { 0xcecece } else { 0x333333 }))
                            .text_color(rgb(p.stage))
                            .text_size(px(10.))
                            .line_height(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .child(icon(r#"<path d="M4 8h16M4 14h16"/>"#, 14., p.stage))
                            .child(if self.menu { "Close" } else { "Menu" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.menu = !this.menu;
                                cx.notify();
                            })),
                    ),
            );
        }
        frame
    }
}

#[gpui::test]
fn navigation_survives_resize(cx: &mut gpui::TestAppContext) {
    use gpui::{point, size};
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/".into(), true, false));
    cx.simulate_resize(size(px(1050.), px(720.)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_click(point(px(65.), px(161.)), Default::default());
    cx.update(|_, cx| assert_eq!(app.read(cx).path, "/pano"));
    cx.simulate_resize(size(px(420.), px(680.)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_click(point(px(210.), px(653.)), Default::default());
    cx.update(|window, cx| {
        assert!(app.read(cx).menu);
        window.draw(cx).clear(cx);
    });
    cx.simulate_click(point(px(65.), px(191.)), Default::default());
    cx.update(|_, cx| {
        assert_eq!(app.read(cx).path, "/tasks/active");
        assert!(!app.read(cx).menu);
    });
}
