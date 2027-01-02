// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Window layout, navigation chrome and focus restoration.
use super::*;

impl Render for Desktop {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A manual reload remounts account and operations pages whose
        // requests are tied to the lifetime of window-keyed state.
        w.with_id(("page", self.page_generation), |w| self.render_frame(w, cx))
    }
}

impl Desktop {
    fn render_frame(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        #[cfg(test)]
        toasts::view::SHELL_DRAWS.set(toasts::view::SHELL_DRAWS.get() + 1);
        ui::scale::configure(
            self.zoom.factor(),
            self.text_scale.max(cx.text_scale_factor()),
        );
        w.set_rem_size(px(16.));
        theme::set_high_contrast(self.contrast);
        let p = theme::palette(self.dark);
        let width = ui::scale::units(w.viewport_size().width);
        if !self.sidebar_initialized {
            self.collapsed = width < 1024.;
            self.sidebar_initialized = true;
        }
        if matches!(self.popup, Some(Popup::Projects | Popup::ProTeam))
            && self.pro_size != w.viewport_size()
        {
            self.popup = None;
        }
        // Reserve the full work area for a narrow native browser panel.
        let compact = width < 768. || (width < 1024. && self.guest.is_some());
        if !compact {
            self.menu = false;
        }
        if self.demo || self.connection.signed {
            self.sync_guest(w, cx);
        }
        let attachment = self
            .guest
            .as_ref()
            .is_some_and(|panel| panel.read(cx).attachment());
        // Dialogs already paint over the whole window. Only these layers
        // start below the bar, keeping its controls and drag region live.
        let drawer = rgba(0x000000b3);
        self.titlebar.backdrop = if attachment || self.preview.is_some() {
            Some(rgb(0))
        } else if self.menu {
            Some(drawer)
        } else {
            None
        };
        let sidebar = !attachment && (!compact || self.menu);
        let sidebar_width = if !sidebar {
            0.
        } else if !compact && self.collapsed {
            64.
        } else {
            256.
        };
        let narrow = width - sidebar_width - if compact { 0. } else { 34. } < 768.;
        let focus = self
            .focus
            .get_or_insert_with(|| {
                let f = cx.focus_handle();
                w.focus(&f, cx);
                f
            })
            .clone();
        if w.focused(cx).is_none() {
            w.focus(&focus, cx)
        }
        let route = if self.team_page_enabled() {
            router::resolve(&self.path)
        } else {
            router::resolve("/missing")
        };
        system::panic_route(if !self.demo && !self.connection.signed {
            if self.connection.config.is_none() {
                "/connection"
            } else {
                "/login"
            }
        } else {
            route.pattern
        });
        if (compact && self.menu) || self.guest.as_ref().is_some_and(|g| g.read(cx).full) {
            self.cancel_voice();
        }
        let surface = if self.dark && compact {
            0x09090b
        } else {
            p.stage
        };
        let root = div()
            .children(self.announcements.iter().map(|(id, label, urgent)| {
                ui::rows::status_message(format!("announcement-{id}"), label.clone(), *urgent)
            }))
            .relative()
            .flex()
            .size_full()
            .overflow_hidden()
            .track_focus(&focus)
            .capture_key_down(cx.listener(Self::find_key))
            .on_key_down(cx.listener(Self::key))
            .on_scroll(cx.listener(|this, _, _, cx| {
                if matches!(
                    this.popup,
                    Some(
                        Popup::Workspace | Popup::TaskContext(_) | Popup::Projects | Popup::ProTeam
                    )
                ) {
                    this.popup = None;
                    cx.notify()
                }
            }))
            .font_family(ui::fonts::SANS)
            .text_size(px(12.))
            .line_height(px(16.))
            .bg(rgb(if self.dark { 0x09090b } else { 0xf4f4f5 }))
            .text_color(rgb(if self.dark { 0xe4e4e7 } else { p.button }));
        let public = (!self.demo && !self.connection.signed)
            || matches!(
                route.main,
                "V002" | "V015" | "V016" | "AV001" | "AV002" | "AV003" | "AV009"
            );
        let bar = self
            .titlebar
            .mac
            .then(|| self.title_bar(&route, public, p, w, cx));
        let menus = self.show_menus(w, cx).then(|| self.application_bar(p, cx));
        let height = self.content_top(w, cx);
        let mut frame = div().relative().flex().size_full();
        let mut inline_error = false;
        let body = if !self.demo && !self.connection.signed {
            if let Some(login) = self.connection.login.take() {
                let panel = cx.new(|cx| guest::Panel::sign_in(login, self.dark, w, cx));
                cx.subscribe(&panel, |this, source, _: &guest::Closed, cx| {
                    if this.guest.as_ref() == Some(&source) {
                        this.guest = None;
                        cx.notify();
                    }
                })
                .detach();
                self.guest = Some(panel);
            }
            if let Some(panel) = &self.guest {
                Some(div().size_full().child(panel.clone()))
            } else if route.main == "AV001"
                && self.path.contains('#')
                && !self.invitation_server(cx).is_empty()
                && let Outlet::Account(draw) = screens::renderer(route.main)
            {
                Some(screens::account::mount(
                    &self.reads,
                    draw,
                    &self.path,
                    &self.profile,
                    false,
                    self.dark,
                    w,
                    cx,
                ))
            } else if self.connection.config.is_none() {
                inline_error = true;
                Some(self.server_form(p, w, cx))
            } else {
                inline_error = true;
                Some(self.sign_in(p, !compact, w, cx))
            }
        } else if self.demo && route.main == "V002" {
            Some(self.server_form(p, w, cx))
        } else if self.demo && route.main == "V016" {
            Some(self.sign_in(p, !compact, w, cx))
        } else if public && let Outlet::Account(draw) = screens::renderer(route.main) {
            Some(div().size_full().child(screens::account::mount(
                &self.reads,
                draw,
                &self.path,
                &self.profile,
                self.demo,
                self.dark,
                w,
                cx,
            )))
        } else {
            None
        };
        if let Some(body) = body {
            frame = frame.child(body);
        } else {
            // A breakpoint change is a new layout, not a request to open the
            // menu. Do not leave offscreen navigation in the tab order.
            let inset = if attachment || compact {
                if sidebar { 280. } else { 0. }
            } else {
                ui::motion::transition("sidebar-motion", sidebar_width, ui::motion::SIDEBAR, w, cx)
            };
            if sidebar {
                // The phone menu takes input across its full width at once.
                let content = self.sidebar(p, w, cx);
                frame = frame.child(if compact {
                    content
                } else {
                    div()
                        .debug_selector(|| "sidebar".into())
                        .flex_none()
                        .h_full()
                        .overflow_hidden()
                        .w(px(inset))
                        .child(content)
                });
            }
            let mut panel_inset = inset;
            let card = guest::CardInsets::new(compact, self.titlebar.mac);
            if (!compact || !self.menu) && !self.guest.as_ref().is_some_and(|g| g.read(cx).full) {
                let mut page = div()
                    .debug_selector(|| "content-card".into())
                    .flex()
                    .size_full()
                    .overflow_hidden()
                    .bg(rgb(surface))
                    .when(!compact, |d| {
                        d.rounded(px(4.)).border_1().border_color(rgb(p.line))
                    });
                for id in [Some(route.main), route.chat.filter(|_| compact)]
                    .into_iter()
                    .flatten()
                {
                    if self.connection.resolving.is_some() {
                        page = page.child(ui::loading::pending(&self.path, p));
                        break;
                    }
                    let body = match screens::renderer(id) {
                        _ if id == "V034" && screens::webhooks::selected(&self.path) => {
                            let panel = screens::account::mount(
                                &self.reads,
                                screens::webhooks::render,
                                &self.path,
                                &self.profile,
                                self.demo,
                                self.dark,
                                w,
                                cx,
                            );
                            self.webhook_settings(p, width, panel, cx)
                        }
                        Outlet::Account(draw) => screens::account::mount(
                            &self.reads,
                            draw,
                            &self.path,
                            &self.profile,
                            self.demo,
                            self.dark,
                            w,
                            cx,
                        ),
                        Outlet::Operations(key) => screens::operations::page(
                            &self.reads,
                            key,
                            self.new_hook_url.take(),
                            None,
                            &self.path,
                            &self.profile,
                            self.demo,
                            p,
                            narrow,
                            w,
                            cx,
                        ),
                        Outlet::Workspace => self.workspace_page(
                            id,
                            p,
                            width,
                            ui::scale::units(w.viewport_size().height - height),
                            w,
                            cx,
                        ),
                        Outlet::Boards => self.board_page(id, p, compact, w, cx),
                        Outlet::Connect | Outlet::Login => self.tasks(p, narrow, cx),
                        Outlet::Tasks => self.tasks(
                            p,
                            width - sidebar_width - if compact { 0. } else { 18. } < 768.,
                            cx,
                        ),
                        Outlet::Conversation => {
                            let panel = self
                                .guest
                                .as_ref()
                                .map_or(0., |panel| panel.read(cx).layout_width(width - inset));
                            let gap = if compact && self.guest.is_none() {
                                0.
                            } else {
                                16.
                            };
                            let borders = if compact { 0. } else { 2. };
                            self.conversation(p, width - inset - panel - gap - borders, w, cx)
                        }
                        Outlet::Page(render) => render(&Screen {
                            client: &self.client,
                            path: &self.path,
                            compact,
                        }),
                    };
                    page = page.child(body)
                }
                if !self.banners.grace.is_empty() || self.banners.show_closed(&self.path) {
                    page = column()
                        .size_full()
                        .overflow_hidden()
                        .bg(rgb(surface))
                        .when(!compact, |d| {
                            d.border_1().border_color(rgb(p.line)).rounded(px(4.))
                        })
                        .when(!self.banners.grace.is_empty(), |d| {
                            d.child(self.account_status(false, p, cx))
                        })
                        .when(self.banners.show_closed(&self.path), |d| {
                            d.child(self.account_status(true, p, cx))
                        })
                        .child(page.flex_1().min_h_0().border_0());
                }
                if let Some(reason) = cx
                    .try_global::<terminal::SessionClient>()
                    .and_then(|s| s.0.account_refusal())
                {
                    let lost = reason == client::api::AccountRefusal::NotAllowed;
                    let message = if lost {
                        "You can no longer work in this account."
                    } else {
                        "This tab still shows another account."
                    };
                    let ink = if self.dark { 0xfee685 } else { 0x973c00 };
                    let banner = row()
                        .id("account-refusal")
                        .role(Role::Alert)
                        .aria_label(message)
                        .flex_none()
                        .flex_wrap()
                        .justify_center()
                        .gap(px(8.))
                        .px(px(16.))
                        .py(px(6.))
                        .bg(rgb(if self.dark { 0x302519 } else { 0xfffbeb }))
                        .child(text(message, 12., 16., ink))
                        .child(
                            button("reload-account", "Reload", p, cx, |t, _, _| {
                                t.reload_account()
                            })
                            .child(
                                text("Reload", 12., 16., ink)
                                    .underline()
                                    .font_weight(FontWeight::SEMIBOLD),
                            ),
                        )
                        .when(lost, |d| {
                            d.child(
                                button(
                                    "own-account",
                                    "Go to your own account",
                                    p,
                                    cx,
                                    |t, _, cx| {
                                        boards::run(
                                            t.profile.clone(),
                                            cx,
                                            |api| async move {
                                                client::routes::post_auth_refresh_account(
                                                    &client::routes::PostAuthRefreshAccountBody {
                                                        account_id: Some(String::new()),
                                                        ..Default::default()
                                                    },
                                                )
                                                .send(&api)
                                                .await
                                            },
                                            |t, _, _| t.reload_account(),
                                        );
                                    },
                                )
                                .child(
                                    text("Go to your own account", 12., 16., ink)
                                        .underline()
                                        .font_weight(FontWeight::SEMIBOLD),
                                ),
                            )
                        });
                    page = column()
                        .size_full()
                        .child(banner)
                        .child(page.flex_1().min_h_0());
                }
                if !compact && route.chat.is_some() {
                    // Only the board and the browser share the remaining width.
                    let chat_width = self.chat_width(width);
                    panel_inset += chat_width;
                    page = self.with_board_chat(page, chat_width, card, p, w, cx);
                }
                if !self.team().is_empty() && self.team_page_enabled() {
                    let top = width < 768.;
                    let bar = self.team_bar(p, top, cx);
                    page = column()
                        .size_full()
                        .overflow_hidden()
                        .bg(rgb(surface))
                        .when(!compact, |d| {
                            d.rounded(px(4.)).border_1().border_color(rgb(p.line))
                        })
                        .when(top, |d| d.flex_col_reverse())
                        .child(page.border_0().flex_1().min_h_0())
                        .child(bar);
                }
                frame = frame.child(
                    fill()
                        .h_full()
                        .pt(px(card.top))
                        .pb(px(card.bottom))
                        .when(!compact || self.guest.is_some(), |d| {
                            d.pr(px(guest::CARD_GAP))
                        })
                        .child(page),
                )
            }
            if let Some(panel) = &self.guest {
                let panel_width = panel.read(cx).layout_width((width - panel_inset).max(0.));
                panel.update(cx, |panel, cx| {
                    panel.layout(
                        panel_inset,
                        card,
                        self.popup.is_some()
                            || self.maintenance.is_some()
                            || self.menu
                            || self.commands.is_some()
                            || self.preview.is_some(),
                        cx,
                    );
                });
                // Let the guest measure its real slot. Never clip an embedded
                // OS window with a GPUI mask or retain it after dismissal.
                frame = frame.child(
                    div()
                        .flex()
                        .h_full()
                        .flex_none()
                        .w(px(panel_width))
                        .child(panel.clone()),
                );
            }
            if compact && self.menu && !attachment {
                frame = frame.child(div().flex_1().h_full().bg(drawer).on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.menu = false;
                        cx.notify();
                    }),
                ));
            } else if compact && !attachment {
                // Keep the floating button clear of both the native guest and
                // composer controls. Center under the conversation when it fits.
                let mut room = width;
                if let Some(panel) = &self.guest {
                    frame = frame.pb(px(41.));
                    let pane = width - panel.read(cx).layout_width(width);
                    if pane >= 96. {
                        room = pane;
                    }
                }
                frame = frame.child(
                    row()
                        .absolute()
                        .bottom(px(12.))
                        .left_0()
                        .w(px(room))
                        .justify_center()
                        .child(
                            button("menu", "Menu", p, cx, move |this, _, _| {
                                this.menu = !this.menu
                            })
                            .debug_selector(|| "floating-menu".into())
                            .aria_label(if self.menu { "Close menu" } else { "Menu" })
                            .aria_expanded(self.menu)
                            .occlude()
                            .gap(px(8.))
                            .px(px(16.))
                            .h(px(29.))
                            .rounded_full()
                            .bg(rgb(if self.dark { 0xcecece } else { 0x333333 }))
                            .text_color(rgb(p.stage))
                            .text_size(px(10.))
                            .line_height(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon(
                                r#"<path stroke-width="2" d="M4 6h16M4 12h16m-7 6h7"/>"#,
                                14.,
                                p.stage,
                            ))
                            .child(if self.menu { "Close" } else { "Menu" })
                            .when_some(
                                self.menu_organization(cx),
                                |d, name| {
                                    d.child(div().w(px(1.)).h(px(12.)).bg(rgba(if self.dark {
                                        0x00000033
                                    } else {
                                        0xffffff40
                                    })))
                                    .child(
                                        div()
                                            .max_w(px(160.))
                                            .truncate()
                                            .font_weight(FontWeight::NORMAL)
                                            .text_color(rgba(if self.dark {
                                                0x00000099
                                            } else {
                                                0xffffffb3
                                            }))
                                            .child(name.to_owned()),
                                    )
                                },
                            ),
                        ),
                )
            }
        }
        let mut frame = root.pt(height).children(bar).children(menus).child(frame);
        let update = cx.try_global::<system::updates::Notice>().cloned();
        let closing = ui::motion::leaving("update-exit", update.clone(), ui::motion::UPDATE, w, cx);
        if let Some(notice) = update {
            let banner = Self::update_banner(notice, height, p, w, cx);
            frame = frame.child(banner.with_animation(
                "update-enter",
                ui::motion::UPDATE.animation(),
                move |d, t| d.opacity(t).top(height - ui::motion::slide(44., t)),
            ));
        } else if let Some((notice, t)) = closing {
            frame = frame.child(
                Self::update_banner(notice, height, p, w, cx)
                    .opacity(t)
                    .top(height - ui::motion::slide(44., t))
                    .child(div().absolute().inset_0().occlude()),
            );
        }
        if self.crash_log.is_some() {
            frame = frame.child(Self::crash_notice(height, width, p, cx));
        }
        if self.popup != Some(Popup::Help) {
            self.help_scroll.set_offset(Default::default());
        }
        if let Some(popup) = self.popup {
            self.picker(popup, p, w, cx)
        }
        let work_confirmation = self.work.confirmation.take();
        let scope = self.navigation.layer(
            self.popup,
            self.preview.is_some() || work_confirmation.is_some(),
            w,
            cx,
        );
        if let (Some(card), Some(focus)) = (work_confirmation, scope.as_ref()) {
            frame = frame.child(
                ui::Layer::Confirmation.wrap(ui::overlay::fade(
                    column()
                        .id("work-confirmation-layer")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .track_focus(focus)
                        .items_center()
                        .justify_center()
                        .p(px(16.))
                        .bg(rgba(0x10182899))
                        .on_key_down(cx.listener(|t, e: &KeyDownEvent, _, cx| {
                            if e.keystroke.key == "escape" {
                                t.cancel_work_confirmation();
                                cx.notify()
                            }
                            cx.stop_propagation()
                        }))
                        .on_click(cx.listener(|t, _, _, cx| {
                            t.cancel_work_confirmation();
                            cx.stop_propagation();
                            cx.notify()
                        }))
                        .child(card),
                )),
            );
        }
        frame = self.show_preview(frame, scope.as_ref(), width, height, p, cx);
        let account = ui::motion::leaving(
            "account-exit",
            scope.clone().filter(|_| self.popup == Some(Popup::Profile)),
            ui::motion::ACCOUNT_OUT,
            w,
            cx,
        );
        let machines = ui::motion::leaving(
            "machines-exit",
            scope
                .clone()
                .filter(|_| self.popup == Some(Popup::Machines)),
            ui::motion::PALETTE,
            w,
            cx,
        );
        if let (Some(popup), Some(scope)) = (self.popup, scope) {
            let layer = self.overlay(popup, height, &scope, p, w, cx);
            frame = if popup == Popup::Machines {
                frame.child(ui::Layer::Dialog.wrap(layer.with_animation(
                    "machines-in",
                    ui::motion::PALETTE.animation(),
                    |d, t| d.opacity(t),
                )))
            } else if matches!(
                popup,
                Popup::RemoveProfile
                    | Popup::Logout(..)
                    | Popup::Merge
                    | Popup::Fork
                    | Popup::Report
                    | Popup::Help
                    | Popup::Delete
                    | Popup::Rename
                    | Popup::GiveSkill
                    | Popup::CloneTask
                    | Popup::Move
            ) {
                let surface = if matches!(
                    popup,
                    Popup::RemoveProfile | Popup::Logout(..) | Popup::Merge | Popup::Delete
                ) {
                    ui::Layer::Confirmation
                } else {
                    ui::Layer::Dialog
                };
                frame.child(surface.wrap(ui::overlay::fade(layer)))
            } else {
                frame.child(ui::Layer::Popup.wrap(layer))
            }
        } else if self.commands.is_none() && self.preview.is_none() && !attachment {
            if let Some((scope, opacity)) = account {
                frame = frame.child(ui::Layer::Popup.wrap(self.profile_popover(
                    &scope,
                    p,
                    w,
                    cx,
                    Some(opacity),
                )));
            } else if let Some((scope, opacity)) = machines {
                frame = frame.child(
                    ui::Layer::Dialog.wrap(
                        self.machine_switcher(&scope, p, w, cx)
                            .opacity(opacity)
                            .child(div().absolute().inset_0().occlude()),
                    ),
                );
            }
        }
        if let Some((path, _)) = &self.saved {
            frame = frame.child(Self::download_notice(path, height, p, cx));
        }
        self.sync_toasts(inline_error, cx);
        self.show_dialogs(frame, narrow, p, w, cx)
            .child(ui::Layer::watch_backdrop(
                self.titlebar.backdrop.is_some() || self.work.signing_in.is_some(),
                system::shade_caption,
            ))
    }
}

impl Desktop {
    fn show_preview(
        &self,
        mut frame: Div,
        scope: Option<&FocusHandle>,
        width: f32,
        height: gpui::Pixels,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(state) = &self.preview else {
            return frame;
        };
        let (bar, contents) = match state {
            FilePreview::Fetch { file, error, .. } => {
                let bar = guest::FileBar {
                    name: &file.filename,
                    mime: &file.mime,
                    link: None,
                    downloading: false,
                    available: false,
                };
                let center = column()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .gap(px(16.));
                let contents = if let Some(reason) = error {
                    center
                        .child(
                            text(*reason, 14., 20., 0xffffff)
                                .id("preview-error")
                                .font_weight(FontWeight::BOLD)
                                .role(Role::Alert),
                        )
                        .child(
                            button(
                                "retry-preview",
                                "Try again",
                                theme::LIGHT,
                                cx,
                                |t, _, cx| {
                                    if let Some(FilePreview::Fetch {
                                        key,
                                        file,
                                        error: Some(_),
                                        ..
                                    }) = &t.preview
                                    {
                                        t.file(key.clone(), file.clone(), cx);
                                    }
                                },
                            )
                            .bg(rgb(0xffffff))
                            .text_color(rgb(0))
                            .rounded(px(4.))
                            .px(px(16.))
                            .py(px(8.))
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Try again"),
                        )
                } else {
                    center
                        .debug_selector(|| "preview-loading".to_owned())
                        .child(ui::motion::spinner(0xffffff).size(px(32.)))
                        .child(
                            text("Loading…", 14., 20., 0xffffff)
                                .id("preview-status")
                                .role(Role::Status),
                        )
                };
                (bar, contents)
            }
            FilePreview::Ready(crate::attachment::Document {
                name,
                mime,
                preview,
                raw,
                downloading,
                public_link,
                ..
            }) => {
                let bar = guest::FileBar {
                    name,
                    mime,
                    link: public_link.as_deref(),
                    available: true,
                    downloading: *downloading,
                };
                let v = content::View::new(
                    p,
                    std::rc::Rc::new(cx.processor(|t, event, _, cx| {
                        if let content::Action::Source(raw) = event
                            && let Some(FilePreview::Ready(preview)) = &mut t.preview
                        {
                            preview.raw = raw;
                            cx.notify()
                        }
                    })),
                    cx,
                );
                let contents = match preview {
                    None | Some(content::preview::Preview::TooLarge) => {
                        let file_icon = r#"<path stroke-width="1" d="M7 21h10a2 2 0 002-2V9.4L12.6 3H7a2 2 0 00-2 2v14a2 2 0 002 2z"/>"#;
                        column()
                            .size_full()
                            .items_center()
                            .justify_center()
                            .gap(px(16.))
                            .p(px(32.))
                            .child(icon(file_icon, 96., 0x333333))
                            .child(
                                div()
                                    .text_center()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xffffff))
                                    .child(name.clone()),
                            )
                    }
                    Some(file) => file.view(*raw, &v, width),
                };

                (bar, contents)
            }
        };
        let footer = bar.render(
            width,
            None,
            cx.listener(|t, _, _, cx| {
                if let Some(FilePreview::Ready(doc)) = &mut t.preview
                    && !doc.downloading
                {
                    doc.downloading = true;
                    let (name, data) = (doc.name.clone(), doc.data.clone());
                    t.download_file(name, data, None, cx);
                    cx.notify();
                }
            }),
            cx.listener(|t, _, _, cx| {
                t.preview = None;
                cx.notify()
            }),
        );
        frame = frame.child(
            column()
                .id("preview-dialog")
                .role(Role::Dialog)
                .aria_label(bar.name.to_owned())
                .when_some(scope.filter(|_| self.popup.is_none()), |d, focus| {
                    d.track_focus(focus)
                })
                .absolute()
                .inset_0()
                .top(height)
                .occlude()
                .bg(rgb(0))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .child(contents),
                )
                .child(footer),
        );
        frame
    }

    fn show_dialogs(
        &mut self,
        mut frame: Div,
        narrow: bool,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if let Some((picker, consent)) = self.work.signing_in.clone() {
            let route = format!("/machines/{}?launch#new-session", picker.read(cx).machine);
            let view = screens::operations::page(
                &self.reads,
                "V017",
                None,
                Some((picker, consent)),
                &route,
                &self.profile,
                self.demo,
                p,
                narrow,
                w,
                cx,
            );
            frame = frame.child(
                column()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .items_center()
                    .justify_center()
                    .p(px(16.))
                    .bg(rgba(0x10182899))
                    .capture_key_down(cx.listener(|t, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "escape" {
                            t.close_workspace_login(cx);
                            cx.stop_propagation()
                        }
                    }))
                    .child(
                        column()
                            .id("workspace-login")
                            .role(Role::Dialog)
                            .aria_label("Sign in")
                            .bg(rgb(p.stage))
                            .rounded(px(4.))
                            .overflow_hidden()
                            .w(px(448.))
                            .max_w_full()
                            .shadow(ui::theme::shadow_lg())
                            .max_h_full()
                            .on_mouse_down_out(
                                cx.listener(|t, _, _, cx| t.close_workspace_login(cx)),
                            )
                            .child(view),
                    ),
            );
        }
        if let Some(layer) = self.spin_layer(p, w, cx) {
            frame = frame.child(ui::Layer::Dialog.wrap(layer))
        }
        let exiting = ui::motion::leaving(
            "palette-exit",
            self.commands.clone().filter(|c| c.read(cx).is_palette()),
            ui::motion::PALETTE,
            w,
            cx,
        );
        if let Some(commands) = &self.commands {
            frame = frame.child(commands.clone());
        } else if let Some((palette, opacity)) = exiting
            && self.popup.is_none()
            && self.preview.is_none()
            && self.guest.is_none()
        {
            palette.update(cx, |panel, _| panel.fade_out(opacity));
            frame = frame.child(palette);
        }
        if let Some(notice) = &self.maintenance {
            let (scope, _) = self
                .maintenance_focus
                .get_or_insert_with(|| (cx.focus_handle(), w.focused(cx)));
            if !scope.is_focused(w) {
                w.focus(scope, cx);
            }
            frame = frame.child(maintenance_page(notice, scope, p, cx));
        } else if let Some((_, Some(previous))) = self.maintenance_focus.take()
            && previous.is_rendered(w)
        {
            w.focus(&previous, cx);
        }
        frame
    }
}
