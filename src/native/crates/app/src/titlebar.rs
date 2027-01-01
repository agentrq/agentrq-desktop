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
    pub active: Option<(String, usize, gpui::Pixels)>,
    pub scroll: ScrollHandle,
    pub lights: Option<gpui::Pixels>,
}

/// Centre the 14 pt window buttons in the bar, which grows with the zoom
/// while AppKit keeps the buttons' size.
pub(crate) fn traffic_lights(bar: gpui::Pixels) -> gpui::Point<gpui::Pixels> {
    gpui::point(gpui::px(16.), (bar - gpui::px(14.)) / 2.)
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

#[derive(Debug)]
struct Tab {
    id: String,
    label: String,
    title: String,
    fork: bool,
    tone: Tone,
    online: bool,
    path: String,
}

fn tabs(spaces: &[Space], tasks: &[Task], current: &str, team: &str) -> Vec<Tab> {
    let family = sidebar::family(spaces, current);
    let Some(&parent) = family.first() else {
        return vec![];
    };
    family
        .into_iter()
        .map(|s| {
            let label = if s.id == parent.id {
                sidebar::sidebar_name(&s.name)
            } else {
                sidebar::short_name(s, parent)
            };
            let (task, activity) = if let Some(o) = &s.overview {
                (o.current.as_ref(), o.activity)
            } else {
                let current = ["ongoing", "blocked"].into_iter().find_map(|status| {
                    tasks
                        .iter()
                        .find(|t| t.key.space == s.id && t.status == status)
                });
                (current, current.map(Task::tone))
            };
            let (tone, status) = match activity {
                _ if s.asking => (Tone::Pending, "Waiting for you in its terminal"),
                Some(Tone::Ongoing) if !s.connected => (Tone::Stalled, "Task ongoing"),
                Some(tone) => (tone, tone.label()),
                None if s.connected => (Tone::Idle, "Agent Online"),
                None => (Tone::Idle, "Agent Offline"),
            };
            let fork = !s.parent.is_empty();
            let mut path = format!("{team}/workspaces/{}", s.id);
            if fork && let Some(task) = task {
                path.push_str(&format!("/tasks/{}", task.key.id));
            }
            Tab {
                id: s.id.clone(),
                label,
                title: format!("{} · {status}", s.name),
                fork,
                tone,
                online: s.connected,
                path,
            }
        })
        .collect()
}

fn dot(tab: &Tab, p: Palette) -> gpui::AnyElement {
    let (color, glow) = match tab.tone {
        Tone::Idle if tab.online => (
            if p.stage == theme::DARK.stage {
                0x05df72
            } else {
                0x00c950
            },
            0x22c55e66,
        ),
        Tone::Idle => (
            if p.stage == theme::DARK.stage {
                0x52525c
            } else {
                0xd1d5dc
            },
            0,
        ),
        Tone::Pending => (0xfdc700, 0xfacc1566),
        Tone::Blocked | Tone::Stalled => (0xfb2c36, 0xef444466),
        _ => (tab.tone.color(p), 0x22c55e66),
    };
    let mark = div()
        .flex_none()
        .rounded_full()
        .size(px(6.))
        .when(!matches!(tab.tone, Tone::Ongoing | Tone::Stalled), |d| {
            d.bg(rgb(color))
        })
        .when(glow != 0, |d| {
            d.shadow(vec![
                gpui::BoxShadow::new(px(0.), px(0.), rgba(glow).into())
                    .blur_radius(px(if tab.tone == Tone::Idle { 3. } else { 4. })),
            ])
        });
    if matches!(tab.tone, Tone::Ongoing | Tone::Stalled) {
        mark.child(ui::motion::pulse_dot(6., color))
            .into_any_element()
    } else {
        mark.into_any_element()
    }
}

// GPUI focuses a button on mouse down and marks the event handled before
// it reaches the drag region. Gaps and text leave the default action intact.
fn control(button: Stateful<Div>, label: String) -> Stateful<Div> {
    button.flex_none().tooltip(ui::tooltip::title(label))
}

impl Desktop {
    /// The open tab runs into the card below it. The card is painted after the
    /// bar, which reading order needs, so its top border would cut the tab off:
    /// paint that one row again between the tab's own side borders.
    pub(super) fn tab_seam(
        &self,
        surface: u32,
        bar: gpui::Pixels,
    ) -> Option<impl IntoElement + use<>> {
        let index = self.titlebar.active.as_ref()?.1;
        let scroll = self.titlebar.scroll.clone();
        Some(
            gpui::canvas(
                |_, _, _| (),
                move |_, _, w, _| {
                    let Some(tab) = scroll.bounds_for_item(index) else {
                        return;
                    };
                    let strip = scroll.bounds();
                    let left = (tab.left() + scroll.offset().x + px(1.)).max(strip.left());
                    let right = (tab.right() + scroll.offset().x - px(1.)).min(strip.right());
                    if left < right {
                        w.paint_quad(gpui::fill(
                            gpui::Bounds::from_corners(
                                gpui::point(left, bar),
                                gpui::point(right, bar + px(1.)),
                            ),
                            rgb(surface),
                        ));
                    }
                },
            )
            .absolute()
            .size_full(),
        )
    }

    pub(super) fn title_bar(
        &mut self,
        route: &router::Route,
        public: bool,
        surface: u32,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let covered = self.titlebar.backdrop.is_some();
        let p = if covered { theme::palette(true) } else { p };
        let current = route.workspace.as_deref().filter(|_| !public);
        let family = current
            .map(|id| {
                if self.team().is_empty() || self.demo {
                    tabs(&self.board.spaces, &self.board.tasks, id, self.team())
                } else {
                    tabs(
                        &self.connection.team_spaces,
                        &self.connection.team_tasks,
                        id,
                        self.team(),
                    )
                }
            })
            .unwrap_or_default();
        let height = px(40.).max(gpui::px(36.));
        if self.titlebar.lights != Some(height) {
            self.titlebar.lights = Some(height);
            #[cfg(target_os = "macos")]
            w.set_traffic_light_position(traffic_lights(height));
        }
        let width = w.viewport_size().width;
        let expanded = width >= px(1024.) && !self.collapsed;
        let mut left = px(80.).max(gpui::px(80.));
        let middle = if let Some(parent) = family.first() {
            if expanded {
                left = left.max(px(264.));
            }
            let active = family
                .iter()
                .position(|t| Some(t.id.as_str()) == current)
                .unwrap();
            // Keep the 80 pt traffic-light inset fixed while scrolling. The
            // other end reserves three 28 pt controls, their gaps and padding.
            let strip_width = (width - left - px(3. * (28. + 12.) + 12.)).max(px(0.));
            let key = (family[active].id.clone(), active, strip_width);
            if self.titlebar.active.as_ref() != Some(&key) {
                self.titlebar.scroll.scroll_to_item(active);
                self.titlebar.active = Some(key);
            }
            let parent = (self.team().is_empty() && !parent.fork).then(|| {
                (
                    parent.id.clone(),
                    format!("Fork {}", self.board.space(&parent.id).unwrap().name),
                )
            });
            let mut nav = row()
                .id("workspace-tabs")
                .role(Role::TabList)
                .aria_label("Workspace and its forks")
                .min_w_0()
                .overflow_x_scroll()
                .overflow_y_hidden()
                .track_scroll(&self.titlebar.scroll)
                .gap(px(4.))
                .items_end()
                .pt(px(8.))
                .mb(px(-1.));
            let count = family.len();
            for (index, tab) in family.into_iter().enumerate() {
                let selected = index == active;
                let ink = if selected {
                    if self.dark { 0xffffff } else { p.ink }
                } else if covered {
                    0xd4d4d8
                } else {
                    p.quiet
                };
                let mark = dot(&tab, p);
                let target = tab.path;
                let scroll = self.titlebar.scroll.clone();
                let item = button(
                    format!("workspace-tab-{}", tab.id),
                    tab.title.clone(),
                    // A wash on the open tab would part it from the card.
                    p.selectable(selected, theme::Interaction::Button),
                    cx,
                    move |t, _, _| {
                        if !selected {
                            t.visit(target.clone());
                        }
                    },
                )
                .role(Role::Tab)
                .on_key_down(ui::rows::tab_arrows(index, count))
                .aria_selected(selected)
                .on_action(move |_: &ui::scale::Reveal, w, _| {
                    scroll.scroll_to_item(index);
                    w.refresh();
                })
                .max_w(px(192.).min(strip_width))
                .px(px(12.))
                .gap(px(6.))
                .text_color(rgb(ink))
                .when(selected && !covered, |d| {
                    d.h(px(32.))
                        .rounded_b_none()
                        .border_1()
                        .border_b_0()
                        .border_color(rgb(p.line))
                        .bg(rgb(surface))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!selected || covered, |d| d.h(px(28.)).mb(px(2.)))
                .when(selected && covered, |d| d.font_weight(FontWeight::SEMIBOLD))
                .child(mark)
                .when(tab.fork, |d| {
                    d.child(div().ml(px(-2.)).flex_none().opacity(0.7).child(icon(
                        icons::FORK,
                        12.,
                        ink,
                    )))
                })
                .child(div().min_w_0().truncate().child(tab.label));
                nav = nav.child(control(item, tab.title));
            }
            if let Some((id, label)) = parent {
                let index = count;
                let scroll = self.titlebar.scroll.clone();
                let plus = button("fork-tab", label.clone(), p, cx, move |t, _, cx| {
                    t.fork_from_tab(&id, cx)
                })
                .on_action(move |_: &ui::scale::Reveal, w, _| {
                    scroll.scroll_to_item(index);
                    w.refresh();
                })
                .size(px(28.))
                .ml(px(2.))
                .mb(px(2.))
                .justify_center()
                .child(icon(PLUS, 14., p.muted));
                nav = nav.child(control(plus, label));
            }
            fill()
                .flex()
                .h_full()
                .items_end()
                .child(nav)
                .into_any_element()
        } else {
            self.titlebar.active = None;
            let title = if !self.demo && !self.connection.signed {
                self.login_title().to_owned()
            } else {
                page_title(&self.path)
            };
            text(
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
            .tooltip(ui::tooltip::title(title))
            .flex_1()
            .min_w_0()
            .font_weight(FontWeight::SEMIBOLD)
            .truncate()
            .into_any_element()
        };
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
                p.on(theme::Interaction::Menu),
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
    fn family_is_ordered_by_name_and_only_current_fork_tasks_are_opened() {
        let mut b = Board::demo();
        assert!(tabs(&b.spaces, &b.tasks, "none", "").is_empty());
        b.spaces[2].name = "Observatory-2".into();
        b.spaces[1].name = "Observatory-10".into();
        b.spaces[3].name = "Other".into();
        b.spaces[1].overview = Some(Overview {
            activity: Some(Tone::Pending),
            next: Some(b.tasks[1].clone()),
            ..Default::default()
        });
        let items = tabs(&b.spaces, &b.tasks, "w2", "/teams/red");
        assert_eq!(
            items.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(),
            ["observatory", "2", "10", "south", "other"]
        );
        assert_eq!(items[0].path, "/teams/red/workspaces/w0");
        assert_eq!(items[1].path, "/teams/red/workspaces/w2/tasks/t2");
        assert_eq!(items[1].tone, Tone::Stalled);
        assert_eq!(items[2].path, "/teams/red/workspaces/w1");
        assert_eq!(items[2].tone, Tone::Pending);
        assert!(items[3].title.ends_with("Agent Online"));
        assert!(items[4].title.ends_with("Waiting for you in its terminal"));
        b.spaces.remove(0);
        let lone = tabs(&b.spaces, &[], "w2", "");
        assert_eq!(lone.len(), 1);
        assert!(lone[0].fork && lone[0].title.ends_with("Agent Offline"));
        assert_eq!(lone[0].label, "observatory-2");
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
    fn narrow_tabs_keep_the_open_fork_between_window_controls(cx: &mut gpui::TestAppContext) {
        let (app, cx) = cx.add_window_view(|_, _| {
            let mut t = Desktop::new("/tasks/active/w3/t3".into(), true, false);
            t.titlebar.mac = true;
            t.board
                .spaces
                .iter_mut()
                .find(|s| s.id == "w3")
                .unwrap()
                .name = "Observatory-West-with-a-very-long-workspace-name".into();
            t
        });
        for width in [420., 360., 420.] {
            cx.simulate_resize(gpui::size(px(width), px(680.)));
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                let bar = &app.read(cx).titlebar;
                let scroll = &bar.scroll;
                let strip = scroll.bounds();
                let active = scroll
                    .bounds_for_item(bar.active.as_ref().unwrap().1)
                    .unwrap();
                assert!(strip.left() >= gpui::px(80.));
                assert!(strip.right() <= px(width - 132.));
                assert!(active.left() + scroll.offset().x >= strip.left());
                assert!(active.right() + scroll.offset().x <= strip.right());
            });
        }
    }

    #[gpui::test]
    fn overlay_controls_work_and_the_selected_fork_scrolls_into_view(
        cx: &mut gpui::TestAppContext,
    ) {
        let (app, cx) = cx.add_window_view(|_, _| {
            let mut t = Desktop::new("/tasks/active/w3/t3".into(), true, false);
            t.titlebar.mac = true;
            t
        });
        cx.simulate_resize(gpui::size(px(420.), px(680.)));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(app.read(cx).titlebar.scroll.offset().x < px(0.));
        });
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
        cx.simulate_click(gpui::point(px(288.), px(23.)), Default::default());
        cx.update(|w, cx| {
            assert_eq!(app.read(cx).path, "/workspaces/w0");
            w.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes("tab");
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_keystrokes("enter");
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("enter").unwrap(),
        });
        cx.update(|_, cx| assert_eq!(app.read(cx).path, "/workspaces/w2/tasks/t2"));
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
                            .text_color(rgb(p.quiet))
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

#[gpui::test]
fn backdrop_reaches_the_top_and_leaves_with_its_owner(cx: &mut gpui::TestAppContext) {
    let (events, _inbox) = system::channel();
    cx.update(|cx| cx.set_global(events));
    for mac in [true, false] {
        let (app, view) = cx.add_window_view(|_, _| {
            let mut d = Desktop::new("/workspaces/w0".into(), true, false);
            d.titlebar.mac = mac;
            d
        });
        view.simulate_resize(gpui::size(px(1050.), px(720.)));
        // Composite the actual painted backgrounds in an empty column. Check
        // both edges of the bar and the row through the selected tab.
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
            assert!(dim[0].l < 0.6 && dim[1].l < 0.6, "{key}: {dim:?}");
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
        assert!(pixels(view)[2].l > 0.9);
    }
}
