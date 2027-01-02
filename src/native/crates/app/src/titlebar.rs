// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The macOS overlay. Other platforms keep their native window frame.
use super::*;
use gpui::MouseButton;

#[derive(Default)]
pub(super) struct TitleBar {
    pub mac: bool,
    pub backdrop: Option<gpui::Rgba>,
    pub lights: Option<gpui::Pixels>,
}

const LIGHT_INSET: f32 = 16.;

/// Centre the 14 pt window buttons in the bar, which grows with the zoom
/// while AppKit keeps the buttons' size.
pub(crate) fn traffic_lights(bar: gpui::Pixels) -> gpui::Point<gpui::Pixels> {
    gpui::point(gpui::px(LIGHT_INSET), (bar - gpui::px(14.)) / 2.)
}

fn page_title(path: &str) -> String {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let mut parts = path.trim_matches('/').split('/');
    if path.starts_with("/teams/") {
        parts.nth(1);
    }
    match parts.next().unwrap_or_default() {
        "login" => "Login",
        "signup" => "Sign up",
        "kanban" => "Kanban",
        "events" => "Events",
        "workflows" => "Workflows",
        "analytics" => "Analytics",
        "machines" => "Machines",
        "pano" => "Pano",
        "skills" => "Skills",
        "sessions" => "Terminal",
        "settings" => "Settings",
        "workspaces" if parts.next() == Some("new") => "New workspace",
        "tasks" => {
            let mut filter = parts.next().unwrap_or("all").chars();
            if let Some(first) = filter.next() {
                return format!("{}{} Tasks", first.to_uppercase(), filter.as_str());
            }
            "All Tasks"
        }
        _ => "AgentRQ",
    }
    .into()
}

// GPUI focuses a button on mouse down and marks the event handled before
// it reaches the drag region. Gaps and text leave the default action intact.
fn control(button: Stateful<Div>, label: String) -> Stateful<Div> {
    button.flex_none().tooltip(ui::tooltip::title(label))
}

impl Desktop {
    fn window_title(&self, route: &router::Route) -> String {
        if !self.demo && !self.connection.signed {
            return self.login_title().to_owned();
        }
        if route.main == "V026" || route.chat == Some("V026") {
            return Key::from_path(&self.path)
                .and_then(|key| self.search_tasks().iter().find(|t| t.key == key))
                .map(|task| task.title.trim())
                .filter(|title| !title.is_empty())
                .unwrap_or("Task")
                .to_owned();
        }
        if let Some(id) = &route.workspace
            && route.pattern.contains("/workspaces/:id")
        {
            let spaces = if self.demo || self.team().is_empty() {
                &self.board.spaces
            } else {
                &self.connection.team_spaces
            };
            let name = self
                .work
                .workspace_name(&self.path)
                .or_else(|| spaces.iter().find(|s| s.id == *id).map(|s| s.name.as_str()))
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or("Workspace");
            if route.main == "V027" {
                let action = if route.pattern.ends_with("/edit") {
                    "Edit"
                } else {
                    "New"
                };
                return format!("{action} Task | {name}");
            }
            return name.to_owned();
        }
        page_title(&self.path)
    }

    pub(super) fn title_bar(
        &mut self,
        route: &router::Route,
        public: bool,
        p: Palette,
        _w: &Window,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let covered = self.titlebar.backdrop.is_some();
        let p = if covered { theme::palette(true) } else { p };
        let height = px(40.).max(gpui::px(36.));
        if self.titlebar.lights != Some(height) {
            self.titlebar.lights = Some(height);
            #[cfg(target_os = "macos")]
            _w.set_traffic_light_position(traffic_lights(height));
        }
        // Mirror the inset before the red button. Offscreen windows have
        // no AppKit controls, so use the standard 60 pt group there.
        #[cfg(target_os = "macos")]
        let edge = system::traffic_light_edge(_w);
        #[cfg(not(target_os = "macos"))]
        let edge = None;
        let left = edge.unwrap_or(gpui::px(LIGHT_INSET + 60.)) + gpui::px(LIGHT_INSET);
        let title = self.window_title(route);
        let middle = text(
            title.clone(),
            12.,
            16.,
            if self.dark || covered {
                0xd4d4d8
            } else {
                0x4a5565
            },
        )
        .id("window-title")
        .debug_selector(|| "window-title".into())
        .tooltip(ui::tooltip::title(title))
        .flex_1()
        .min_w_0()
        .font_weight(FontWeight::SEMIBOLD)
        .truncate();
        let round = |b: Stateful<Div>, label: String| {
            control(b, label)
                .size(px(28.))
                .rounded_full()
                .justify_center()
        };
        row()
            .id("desktop-title-bar")
            .when_some(self.titlebar.backdrop, |d, color| d.bg(color))
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(height)
            .pl(left)
            .pr(px(12.))
            .gap(px(12.))
            .occlude()
            .on_mouse_down(MouseButton::Left, |event, w, _| {
                if !w.default_prevented() && !w.is_fullscreen() {
                    if event.click_count == 2 {
                        w.titlebar_double_click();
                    } else if event.click_count == 1 {
                        w.start_window_move();
                    }
                }
            })
            .child(middle)
            .when(!public, |bar| {
                bar.child(
                    round(
                        button("title-account", self.account.clone(), p, cx, |t, _, _| {
                            t.popup = Some(Popup::ProfileCard)
                        })
                        .opener(
                            self.popup == Some(Popup::ProfileCard),
                            cx.listener(Desktop::close_menu),
                        ),
                        self.account.clone(),
                    )
                    .child(
                        self.title_avatar(28., p)
                            .when(covered, |d| d.text_color(rgb(p.ink))),
                    ),
                )
            })
            .child(
                round(
                    button("title-side-panel", "Side panel", p, cx, |t, _, _| {
                        t.panel = !t.panel
                    })
                    .aria_selected(self.panel),
                    "Side panel (⌘\\)".into(),
                )
                .child(icon(PANEL, 16., p.quiet)),
            )
            .child(
                round(
                    button("title-more", "More", p, cx, |t, _, _| {
                        t.popup = Some(Popup::WindowMenu)
                    })
                    .opener(
                        self.popup == Some(Popup::WindowMenu),
                        cx.listener(Desktop::close_menu),
                    ),
                    "More".into(),
                )
                .child(icon(MORE, 16., p.quiet)),
            )
    }
}

const PANEL: &str = r#"<path stroke-width="1.75" d="M4 5h16a1 1 0 011 1v12a1 1 0 01-1 1H4a1 1 0 01-1-1V6a1 1 0 011-1zm11 0v14"/>"#;
const MORE: &str = r#"<path stroke-width="3.5" d="M12 5h.01M12 12h.01M12 19h.01"/>"#;
const INFO: &str = r#"<g stroke-width="1.75"><path stroke-linecap="round" stroke-linejoin="round" d="M11.25 11.25l.041-.02a.75.75 0 011.063.852l-.708 2.836a.75.75 0 001.063.853l.041-.021M21 12a9 9 0 11-18 0 9 9 0 0118 0zm-9-3.75h.008v.008H12V8.25z" /></g>"#;
const ZOOM: &str = r#"<g stroke-width="1.75"><path stroke-linecap="round" stroke-linejoin="round" d="M21 21l-5.197-5.197m0 0A7.5 7.5 0 105.196 5.196a7.5 7.5 0 0010.607 10.607zM10.5 7.5v6m3-3h-6" /></g>"#;
const MINUS: &str = r#"<g stroke-width="2"><path stroke-linecap="round" d="M5 12h14" /></g>"#;
const FULL: &str = r#"<g stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" /></g>"#;
const PRINT: &str = r#"<g stroke-width="1.75"><path stroke-linecap="round" stroke-linejoin="round" d="M6.72 13.829c-.24.03-.48.062-.72.096m.72-.096a42.415 42.415 0 0110.56 0m-10.56 0L6.34 18m10.94-4.171c.24.03.48.062.72.096m-.72-.096L17.66 18m0 0l.229 2.523a1.125 1.125 0 01-1.12 1.227H7.231c-.662 0-1.18-.568-1.12-1.227L6.34 18m11.318 0h1.091A2.25 2.25 0 0021 15.75V9.456c0-1.081-.768-2.015-1.837-2.175a48.055 48.055 0 00-1.913-.247M6.34 18H5.25A2.25 2.25 0 013 15.75V9.456c0-1.081.768-2.015 1.837-2.175a48.041 48.041 0 011.913-.247m10.5 0a48.536 48.536 0 00-10.5 0m10.5 0V3.375c0-.621-.504-1.125-1.125-1.125h-8.25c-.621 0-1.125.504-1.125 1.125v3.659M18 10.5h.008v.008H18V10.5zm-3 0h.008v.008H15V10.5z" /></g>"#;
const UPDATE: &str = r#"<g stroke-width="1.75"><path stroke-linecap="round" stroke-linejoin="round" d="M16.023 9.348h4.992v-.001M2.985 19.644v-4.992m0 0h4.992m-4.993 0l3.181 3.183a8.25 8.25 0 0013.803-3.7M4.031 9.865a8.25 8.25 0 0113.803-3.7l3.181 3.182m0-4.991v4.99" /></g>"#;

impl Desktop {
    pub(super) fn window_menu(&self, p: Palette, w: &Window, cx: &Context<Self>) -> Div {
        use system::{ActionId::*, Command as Cmd};
        let host = url::Url::parse(self.profile_server())
            .ok()
            .map(|url| url[url::Position::BeforeHost..url::Position::AfterPort].to_owned())
            .unwrap_or_default();
        let rule = || {
            div()
                .my(px(6.))
                .h(px(1.))
                .bg(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
        };
        let item = |label: &'static str, svg, cmd| {
            button(
                label,
                label,
                p.on(theme::Interaction::Row),
                cx,
                move |t, w, cx| {
                    t.dismiss();
                    match cmd {
                        Cmd::CopyUrl | Cmd::OpenInBrowser => t.page_command(cmd, cx),
                        _ => w.on_next_frame(move |_, cx| {
                            if let Some(events) = cx.try_global::<system::Events>() {
                                events.send(system::Event::Menu(cmd));
                            }
                        }),
                    }
                },
            )
            .h(px(32.))
            .gap(px(12.))
            .px(px(12.))
            .rounded_none()
            .child(icon(svg, 16., p.muted))
            .child(label)
        };
        let p = p.on(theme::Interaction::Menu);
        let zoom = |name: &'static str, svg, action| {
            button(name, name, p, cx, move |t, w, _| {
                if action == ToggleFullScreen {
                    w.toggle_fullscreen();
                } else {
                    t.zoom.apply(action);
                }
            })
            .rounded_full()
            .size(px(28.))
            .justify_center()
            .child(icon(svg, 14., p.button))
            .tooltip(ui::tooltip::title(name))
        };
        let mut menu = column()
            .flex_none()
            .py(px(6.))
            .text_color(rgb(if self.dark { 0xe4e4e7 } else { 0x364153 }))
            .child(
                row()
                    .gap(px(12.))
                    .px(px(12.))
                    .h(px(32.))
                    .child(icon(INFO, 16., p.muted))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!(
                                "{} v{}",
                                system::PRODUCT,
                                env!("CARGO_PKG_VERSION")
                            )),
                    )
                    .child(
                        fill()
                            .text_right()
                            .text_color(rgb(p.muted))
                            .truncate()
                            .id("window-host")
                            .when(!host.is_empty(), |d| {
                                d.tooltip(ui::tooltip::title(self.profile_server().to_owned()))
                            })
                            .child(host.clone()),
                    ),
            );
        if !host.is_empty() {
            menu = menu.child(rule());
            for (label, cmd) in [
                ("Copy URL", Cmd::CopyUrl),
                ("Open in browser", Cmd::OpenInBrowser),
            ] {
                menu = menu.child(item(label, page_url::icon_for(cmd).unwrap(), cmd));
            }
        }
        menu = menu
            .child(rule())
            .child(
                row()
                    .gap(px(12.))
                    .px(px(12.))
                    .h(px(36.))
                    .child(icon(ZOOM, 16., p.muted))
                    .child(fill().child("Zoom"))
                    .child(
                        row()
                            .gap(px(4.))
                            .child(zoom("Zoom out", MINUS, ZoomOut))
                            .child(
                                button("title-reset", "Reset zoom", p, cx, |t, _, _| {
                                    t.zoom.apply(ResetZoom)
                                })
                                .tooltip(ui::tooltip::title("Reset zoom"))
                                .w(px(48.))
                                .h(px(24.))
                                .justify_center()
                                .child(format!("{:.0}%", self.zoom.factor() * 100.)),
                            )
                            .child(zoom("Zoom in", PLUS, ZoomIn))
                            .child(div().h(px(20.)).w(px(1.)).mx(px(4.)).bg(rgb(p.line)))
                            .child(zoom(
                                if w.is_fullscreen() {
                                    "Exit full screen"
                                } else {
                                    "Full screen"
                                },
                                FULL,
                                ToggleFullScreen,
                            )),
                    ),
            )
            .child(rule())
            .child(item("Print…", PRINT, Cmd::Print));
        if cx
            .try_global::<system::updates::Settings>()
            .is_some_and(|s| s.enabled)
        {
            menu = menu.child(item(
                "Check for updates…",
                UPDATE,
                Cmd::Action(CheckForUpdates),
            ));
        }
        menu
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_and_title_follow_the_matched_record() {
        for path in [
            "/workspaces/a/settings/skills/b",
            "/teams/sky/workspaces/a/tasks/b",
            "/tasks/active/a/b/instances",
            "/pano/d/chat/a/b?x#y",
            "/kanban/chat/a/b",
        ] {
            assert_eq!(
                router::resolve(path).workspace.as_deref(),
                Some("a"),
                "{path}"
            );
        }
        for (path, title) in [
            ("/workspaces/new", "New workspace"),
            ("/tasks/active", "Active Tasks"),
            ("/teams/sky/tasks/pending?q", "Pending Tasks"),
            ("/machines/a", "Machines"),
            ("/login", "Login"),
            ("/signup", "Sign up"),
            ("/settings", "Settings"),
            ("/analytics", "Analytics"),
            ("/events/hooks", "Events"),
            ("/pano/a", "Pano"),
            ("/kanban", "Kanban"),
            ("/teams/t/skills", "Skills"),
            ("/workflows/w", "Workflows"),
            ("/sessions/a", "Terminal"),
            ("/", "AgentRQ"),
        ] {
            assert!(router::resolve(path).workspace.is_none());
            assert_eq!(page_title(path), title);
        }
    }

    #[test]
    fn workspace_and_task_titles_follow_the_current_record() {
        for (path, expected) in [
            ("/workspaces/w0", "Observatory"),
            ("/workspaces/w2?filter=all", "Observatory-east"),
            ("/workspaces/w0/tasks/new", "New Task | Observatory"),
            (
                "/workspaces/w2/tasks/t2/edit",
                "Edit Task | Observatory-east",
            ),
            ("/workspaces/w2/tasks/t2", "Review the catalogue"),
            ("/tasks/active/w3/t3?x#y", "Verify timestamps"),
            ("/teams/sky/tasks/active/w3/t3", "Verify timestamps"),
            ("/kanban/chat/w3/t3", "Verify timestamps"),
            (
                "/workspaces/w0/board/chat/t0",
                "Compare nightly observations",
            ),
            ("/tasks/active", "Active Tasks"),
            ("/workspaces/unknown", "Workspace"),
            ("/tasks/active/w0/t3", "Task"),
        ] {
            let d = Desktop::new(path.into(), true, false);
            assert_eq!(d.window_title(&router::resolve(path)), expected, "{path}");
        }
    }

    #[test]
    fn team_titles_update_without_using_personal_records() {
        let path = "/teams/sky/workspaces/w0/tasks/t0";
        let mut d = Desktop::new(path.into(), false, false);
        d.connection.signed = true;
        d.board = Board::demo();
        let route = router::resolve(path);
        assert_eq!(d.window_title(&route), "Task");
        let mut task = d.board.tasks[0].clone();
        task.title = "Team review".into();
        d.connection.team_tasks.push(task);
        assert_eq!(d.window_title(&route), "Team review");
        d.path = "/teams/sky/workspaces/w0".into();
        let mut space = d.board.spaces[0].clone();
        space.name = "Shared observations".into();
        d.connection.team_spaces.push(space);
        assert_eq!(
            d.window_title(&router::resolve(&d.path)),
            "Shared observations"
        );
    }

    #[test]
    fn window_buttons_stay_centred_in_a_zoomed_bar() {
        for bar in [36., 40., 50., 80.] {
            let at = traffic_lights(gpui::px(bar));
            assert_eq!(at.x, gpui::px(16.));
            assert_eq!(at.y + gpui::px(7.), gpui::px(bar / 2.));
        }
    }

    #[gpui::test]
    fn long_titles_leave_room_for_window_controls(cx: &mut gpui::TestAppContext) {
        let (app, cx) = cx.add_window_view(|_, _| {
            let mut t = Desktop::new("/tasks/active/w1/t1".into(), true, false);
            t.titlebar.mac = true;
            t
        });
        for width in [420., 360.] {
            cx.simulate_resize(gpui::size(px(width), px(680.)));
            cx.update(|w, cx| w.draw(cx).clear(cx));
            let title = cx.debug_bounds("window-title").unwrap();
            assert_eq!(title.left(), gpui::px(92.));
            assert_eq!(title.right(), px(width - 132.));
        }
        cx.simulate_resize(gpui::size(px(1050.), px(720.)));
        cx.update(|w, cx| w.draw(cx).clear(cx));
        for (x, popup) in [(944., Popup::ProfileCard), (1024., Popup::WindowMenu)] {
            cx.simulate_click(gpui::point(px(x), px(20.)), Default::default());
            cx.update(|w, cx| {
                assert!(app.read(cx).popup == Some(popup));
                w.draw(cx).clear(cx);
            });
            cx.simulate_keystrokes("escape");
            cx.update(|w, cx| {
                assert!(app.read(cx).popup.is_none());
                w.draw(cx).clear(cx);
            });
        }
        cx.simulate_click(gpui::point(px(984.), px(20.)), Default::default());
        cx.update(|_, cx| assert!(app.read(cx).panel));
        cx.update(|w, cx| {
            app.update(cx, |d, cx| {
                d.zoom.apply(system::ActionId::ZoomIn);
                d.zoom.apply(system::ActionId::ZoomIn);
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        let title = cx.debug_bounds("window-title").unwrap();
        assert_eq!(title.left(), gpui::px(92.));
        assert_eq!(title.right(), gpui::px(1050. - 132. * 1.25));
        ui::scale::configure(1., 1.);
    }
}

// The native menu occupies frame space in a live desktop window. The
// offscreen renderer has no OS frame or application command dispatcher.
pub(super) fn menu_height() -> gpui::Pixels {
    gpui::px(24.)
}

fn group_left(groups: &[system::Submenu], index: usize) -> gpui::Pixels {
    gpui::px(
        groups
            .iter()
            .take(index)
            .map(|g| group_width(&g.label))
            .sum(),
    )
}
fn group_width(label: &str) -> f32 {
    18. + label.len() as f32 * 7.
}

impl Desktop {
    pub(super) fn show_menus(&self, w: &Window, cx: &Context<Self>) -> bool {
        !self.titlebar.mac && !w.is_fullscreen() && cx.has_global::<system::Events>()
    }
    pub(super) fn menu_key(&mut self, k: &gpui::Keystroke, w: &Window, cx: &Context<Self>) -> bool {
        if !self.show_menus(w, cx)
            || k.modifiers.control
            || k.modifiers.platform
            || k.modifiers.shift
        {
            return false;
        }
        let target = if k.modifiers.alt
            && matches!(self.popup, None | Some(Popup::Application(_)))
            && self.preview.is_none()
        {
            system::menu_groups(false)
                .iter()
                .position(|g| g.label.to_ascii_lowercase().starts_with(&k.key) && k.key.len() == 1)
        } else if let Some(Popup::Application(index)) = self.popup {
            let count = system::menu_groups(false).len();
            match k.key.as_str() {
                "left" => Some((index + count - 1) % count),
                "right" => Some((index + 1) % count),
                _ => None,
            }
        } else {
            None
        };
        if let Some(index) = target {
            self.popup = Some(Popup::Application(index));
            true
        } else {
            false
        }
    }

    pub(super) fn application_bar(&self, p: Palette, cx: &Context<Self>) -> Stateful<Div> {
        let p = if self.titlebar.backdrop.is_some() {
            theme::palette(true)
        } else {
            p
        };
        let mut bar = row()
            .id("app-menu")
            .role(Role::MenuBar)
            .aria_label("Application menu")
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(menu_height())
            .occlude()
            .bg(self.titlebar.backdrop.unwrap_or(rgb(p.stage)))
            .when(self.titlebar.backdrop.is_none(), |d| {
                d.border_b_1().border_color(rgb(p.line))
            })
            .text_color(rgb(p.button))
            .text_size(gpui::px(12.));
        for (i, group) in system::menu_groups(false).into_iter().enumerate() {
            let open = self.popup == Some(Popup::Application(i));
            bar = bar.child(
                button(
                    ("app-menu", i),
                    group.label.clone(),
                    p,
                    cx,
                    move |t, _, _| {
                        t.popup = if open {
                            None
                        } else {
                            Some(Popup::Application(i))
                        };
                    },
                )
                .opener(open, cx.listener(Desktop::close_menu))
                .role(Role::MenuItem)
                .rounded_none()
                .justify_center()
                .w(gpui::px(group_width(&group.label)))
                .h_full()
                .when(open, |d| d.bg(rgb(p.line)))
                .child(group.label),
            );
        }
        bar
    }
    pub(super) fn application_dropdown(
        &self,
        index: usize,
        panel: Stateful<Div>,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let groups = system::menu_groups(
            cx.try_global::<system::updates::Settings>()
                .is_some_and(|s| s.enabled),
        );
        let left = group_left(&groups, index);
        let mut panel = panel
            .role(Role::Menu)
            .w(gpui::px(236.))
            .gap_0()
            .p(gpui::px(4.))
            .rounded(gpui::px(5.))
            .text_size(gpui::px(12.))
            .line_height(gpui::px(16.));
        let Some(group) = groups.into_iter().nth(index) else {
            return div();
        };
        let p = p.on(theme::Interaction::Row);
        panel = panel.aria_label(group.label);
        for (i, item) in group.items.into_iter().enumerate() {
            use system::{Command as Cmd, MenuItem};
            let (label, cmd, accelerator) = match item {
                MenuItem::Separator => {
                    panel = panel.child(
                        div()
                            .flex_none()
                            .h(gpui::px(1.))
                            .my(gpui::px(4.))
                            .bg(rgb(p.line)),
                    );
                    continue;
                }
                MenuItem::Action(a) => (
                    a.label.to_owned(),
                    a.enabled.then_some(Cmd::Action(a.id)),
                    a.accelerator,
                ),
                MenuItem::Role { role, label } => (label, Some(Cmd::Standard(role)), None),
                MenuItem::Submenu(_) => continue,
            };
            let line = row()
                .h(gpui::px(25.))
                .flex_none()
                .px(gpui::px(8.))
                .child(fill().child(label.clone()))
                .when_some(accelerator, |d, key| {
                    d.child(
                        div()
                            .text_color(rgb(p.control_text()))
                            .child(key.replace("CmdOrCtrl", "Ctrl")),
                    )
                });
            if let Some(command) = cmd {
                panel = panel.child(
                    button(("menu-command", i), label, p, cx, move |t, w, _| {
                        t.popup = None;
                        // Restore the editor before dispatching Edit commands.
                        w.on_next_frame(move |_, cx| {
                            if let Some(events) = cx.try_global::<system::Events>() {
                                events.send(system::Event::Menu(command));
                            }
                        });
                    })
                    .role(Role::MenuItem)
                    .flex_none()
                    .child(line.w_full()),
                );
            } else {
                panel = panel.child(line.opacity(0.5));
            }
        }
        column()
            .absolute()
            .inset_0()
            .pt(menu_height())
            .pl(left)
            .child(ui::overlay::menu(panel, gpui::px(236.)))
    }
}

#[gpui::test]
fn frame_menu_accepts_mouse_mnemonics_and_arrow_keys(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    let (events, _inbox) = system::channel();
    cx.simulate_resize(gpui::size(px(1050.), px(720.)));
    cx.update(|w, cx| {
        cx.set_global(events);
        w.draw(cx).clear(cx);
    });
    cx.simulate_click(gpui::point(px(18.), px(12.)), Default::default());
    cx.update(|w, cx| {
        assert!(app.read(cx).popup == Some(Popup::Application(0)));
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("right");
    cx.update(|w, cx| {
        assert!(app.read(cx).popup == Some(Popup::Application(1)));
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("escape");
    cx.update(|w, cx| {
        assert!(app.read(cx).popup.is_none());
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("alt-v");
    cx.update(|_, cx| {
        assert!(
            app.read(cx).popup
                == Some(Popup::Application(if cfg!(target_os = "macos") {
                    3
                } else {
                    2
                }))
        );
    });
}

#[cfg(not(target_os = "macos"))]
#[gpui::test]
fn help_focuses_the_licences_menu_item_for_keyboard_and_screen_reader(
    cx: &mut gpui::TestAppContext,
) {
    let (events, _inbox) = system::channel();
    cx.update(|cx| cx.set_global(events));
    let (app, win) = cx.add_window_view(|_, _| Desktop::new("/login".into(), true, false));
    win.simulate_accessibility_activation();
    win.simulate_resize(gpui::size(px(1050.), px(720.)));
    win.update(|w, cx| w.draw(cx).clear(cx));
    win.simulate_keystrokes("alt-h");
    win.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.simulate_next_frame(cx);
        w.draw(cx).clear(cx);
        let tree: serde_json::Value =
            serde_json::from_str(&w.debug_a11y_tree_json().unwrap()).unwrap();
        let focused = &tree["nodes"][tree["gpui_focus"].as_str().unwrap()]["aria"];
        assert_eq!(focused["role"], "MenuItem");
        assert_eq!(focused["label"], "Open source licences");
    });
    let keystroke = gpui::Keystroke::parse("enter").unwrap();
    win.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    win.simulate_event(gpui::KeyUpEvent { keystroke });
    win.update(|_, cx| assert!(app.read(cx).popup.is_none()));
}

#[gpui::test]
fn backdrop_reaches_the_top_and_leaves_with_its_owner(cx: &mut gpui::TestAppContext) {
    let (events, _inbox) = system::channel();
    cx.update(|cx| cx.set_global(events));
    for (mac, dark) in [(true, false), (true, true), (false, false), (false, true)] {
        let (app, view) = cx.add_window_view(|_, _| {
            let mut d = Desktop::new("/workspaces/w0".into(), true, dark);
            d.titlebar.mac = mac;
            d
        });
        view.simulate_resize(gpui::size(px(1050.), px(720.)));
        // Composite the actual painted backgrounds in an empty column. Check
        // both edges of the bar and its middle.
        let pixels = |view: &mut gpui::VisualTestContext| {
            view.update(|w, cx| {
                cx.set_reduce_motion(true);
                w.draw(cx).clear(cx);
                let mut quads = w.painted_quads();
                quads.sort_by_key(|q| q.order);
                let at = |x, y| {
                    let point = gpui::point(gpui::px(x), gpui::px(y)).scale(w.scale_factor());
                    quads
                        .iter()
                        .filter(|q| {
                            q.bounds.contains(&point) && q.content_mask.bounds.contains(&point)
                        })
                        .filter_map(|q| q.background.as_solid())
                        .fold(gpui::transparent_black(), |under, over| under.blend(over))
                };
                let h = f32::from(app.read(cx).content_top(w, cx));
                [at(870., 0.5), at(870., h - 0.5), at(290., 19.)]
            })
        };
        let normal = pixels(view);
        for file in ["note.txt", "photo.png", "page.html"] {
            view.update(|_, cx| {
                app.update(cx, |d, cx| {
                    d.present_file(crate::attachment::open(file.into(), "", b"test".to_vec()));
                    cx.notify();
                })
            });
            assert_eq!(pixels(view), [gpui::Hsla::from(rgb(0)); 3], "{file}");
            match file {
                "note.txt" => view.simulate_keystrokes("escape"),
                "photo.png" => {
                    let close = view.debug_bounds("Close").unwrap().center();
                    view.simulate_click(close, Default::default());
                }
                _ => view.update(|_, cx| {
                    app.update(cx, |d, cx| {
                        d.visit("/tasks/active".into());
                        cx.notify();
                    })
                }),
            }
            assert_eq!(pixels(view)[..2], normal[..2], "{file}");
        }
        for key in ["f1", "f10"] {
            view.simulate_keystrokes(key);
            let dim = pixels(view);
            assert!(
                dim[..2] != normal[..2] && dim[0].l < 0.6 && dim[1].l < 0.6,
                "{key}: {dim:?}"
            );
            view.simulate_keystrokes("escape");
            assert_eq!(pixels(view)[..2], normal[..2], "{key}");
        }
        view.simulate_resize(gpui::size(px(420.), px(720.)));
        view.update(|_, cx| {
            app.update(cx, |d, cx| {
                d.menu = true;
                cx.notify()
            })
        });
        assert!(pixels(view)[2].l < 0.4);
        view.simulate_keystrokes("escape");
        assert_eq!(pixels(view)[2], normal[2]);
    }
}
