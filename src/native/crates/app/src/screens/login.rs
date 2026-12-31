// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V016 · Only configured identity providers leave the native form.
use super::*;
impl Desktop {
    pub(crate) fn sign_in(&mut self, p: Palette, wide: bool, cx: &mut Context<Self>) -> Div {
        let secret = self
            .connection
            .secret
            .get_or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone();
        let focus = secret.clone();
        let password = row()
            .id("token")
            .role(Role::TextInput)
            .aria_label("Root access token")
            .w_full()
            .track_focus(&secret)
            .tab_stop(true)
            .h(px(58.))
            .px(px(12.))
            .rounded(px(16.))
            .border_1()
            .border_color(rgb(p.rail))
            .focus(move |s| s.border_color(rgb(p.accent)))
            .on_click(cx.listener(move |_, _, w, cx| w.focus(&focus, cx)))
            .on_key_down(cx.listener(|t, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                match k.key.as_str() {
                    "backspace" => {
                        t.connection.password.pop();
                    }
                    "escape" | "delete" => t.connection.password.clear(),
                    "enter" => t.login(None, cx),
                    "v" if k.modifiers.control || k.modifiers.platform => {
                        if let Some(s) = cx.read_from_clipboard().and_then(|i| i.text()) {
                            t.connection.password = s.trim().into()
                        }
                    }
                    _ if k.modifiers.control || k.modifiers.platform => return,
                    _ => {
                        if let Some(s) = &k.key_char {
                            t.connection.password.push_str(s)
                        } else {
                            return;
                        }
                    }
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(if self.connection.password.is_empty() {
                text("Paste access token...", 14., 18., p.muted)
            } else {
                text(
                    "•".repeat(self.connection.password.len().min(32)),
                    13.,
                    18.,
                    p.ink,
                )
            });
        let config =
            self.connection
                .config
                .clone()
                .unwrap_or_else(|| client::routes::GetAuthConfigReply {
                    root_login_enabled: Some(true),
                    github_login_enabled: Some(true),
                    google_login_enabled: Some(true),
                    ..Default::default()
                });
        let signup = if self.demo {
            self.path.starts_with("/signup")
        } else {
            self.connection.signup
        };
        let closed = signup && config.sign_ups_off == Some(true);
        let title = if closed {
            "Sign-ups are closed"
        } else if signup {
            "Create your account"
        } else {
            "Sign in"
        };
        let mut form = column()
            .flex_shrink_0()
            .w_full()
            .max_w(px(if wide { 384. } else { 448. }))
            .gap(px(16.))
            .my_auto()
            .when(!wide, |d| {
                d.bg(rgb(p.stage))
                    .border_1()
                    .border_color(rgb(p.line))
                    .p(px(32.))
                    .rounded(px(24.))
                    .shadow_lg()
                    .child(
                        server::brand(p, "Task manager and orchestrator for AI agents").mb(px(24.)),
                    )
            })
            .when(wide || signup, |d| {
                d.child(text(title, 26., 32.5, p.ink).font_weight(FontWeight::BOLD))
            })
            .when(wide && !closed, |d| {
                d.child(
                    text(
                        if signup {
                            "Set up your workspaces and agents."
                        } else {
                            "Continue to your workspaces and agents."
                        },
                        14.,
                        20.,
                        p.quiet,
                    )
                    .mb(px(16.)),
                )
            });
        if let Some(message) = &self.toast {
            form = form.child(text(message.clone(), 14., 20., 0xef4444))
        }
        if let Some(regions) = &config.regions {
            for region in regions {
                let Some(url) = region.app_url.clone().filter(|s| s.starts_with("https://")) else {
                    continue;
                };
                let current = region.id == config.region;
                let name = region.name.clone().unwrap_or_default();
                if current {
                    form = form.child(text(format!("Region · {name}"), 14., 20., p.ink))
                } else if !self.connection.locked {
                    form = form.child(
                        button(
                            format!("region-{name}"),
                            name.clone(),
                            p,
                            cx,
                            move |t, _, cx| {
                                if let Some(addr) = &t.connection.address {
                                    addr.update(cx, |e, cx| e.set_value(&url, cx))
                                }
                                t.connection.config = None;
                                t.connection.password.clear();
                                t.probe_server(cx)
                            },
                        )
                        .child(format!("Switch to {name}")),
                    )
                }
            }
        }
        let mut providers = Vec::new();
        if config.google_login_enabled == Some(true) {
            providers.push(("google".to_owned(), "Google".to_owned()))
        }
        if config.github_login_enabled == Some(true) {
            providers.push(("github".to_owned(), "GitHub".to_owned()))
        }
        for item in config.oauth2_providers.unwrap_or_default() {
            if let Some(id) = item.id {
                providers.push((format!("oauth2/{id}"), item.name.unwrap_or(id)))
            }
        }
        let any = !providers.is_empty();
        if !closed {
            for (key, name) in providers {
                let label = format!("Continue with {name}");
                let region = if signup {
                    config.region.clone().unwrap_or_default()
                } else {
                    String::new()
                };
                form = form.child(
                    button(
                        format!("provider-{key}"),
                        label.clone(),
                        p,
                        cx,
                        move |t, _, cx| t.login(Some(&format!("{key}?{region}")), cx),
                    )
                    .justify_center()
                    .border_1()
                    .border_color(rgb(p.line))
                    .h(px(56.))
                    .rounded(px(16.))
                    .child(text(label, 14., 20., p.ink).font_weight(FontWeight::BOLD)),
                );
            }
            if config.root_login_closed == Some(true) {
                form=form.child(text("Root sign-in is closed until this server's operator sets AGENTRQ_AUTH_ROOT_ACCESS_TOKEN.",14.,20.,p.quiet))
            } else if config.root_login_enabled == Some(true) {
                if any {
                    form = form.child(text("or use token", 12., 16., p.quiet).text_center())
                }
                form = form.child(password).child(
                    button("sign-in", "Access Pipeline", p, cx, |t, _, cx| {
                        t.login(None, cx)
                    })
                    .h(px(56.))
                    .rounded(px(16.))
                    .justify_center()
                    .bg(rgb(p.ink))
                    .child(
                        text(
                            if self.connection.busy {
                                "Verifying..."
                            } else {
                                "Access Pipeline"
                            },
                            16.,
                            24.,
                            p.stage,
                        )
                        .font_weight(FontWeight::BOLD),
                    ),
                );
            } else if !any {
                form = form.child(text(
                    "Signing in is unavailable on this server.",
                    14.,
                    20.,
                    p.quiet,
                ))
            }
        } else if let Some(url) = config.sign_up_url.filter(|s| s.starts_with("https://")) {
            form = form.child(
                button("signup-site", "Sign up", p, cx, move |_, _, cx| {
                    cx.open_url(&url)
                })
                .child("Sign up"),
            )
        }
        if signup
            || (any
                && (config.sign_ups_off == Some(true)
                    || config.region.as_ref().is_some_and(|s| !s.is_empty())
                    || self.demo))
        {
            let label = if signup {
                "Sign in"
            } else {
                "Create an account"
            };
            form = form.child(
                button("signup", label, p, cx, move |t, _, _| {
                    t.connection.password.clear();
                    t.connection.signup = !signup;
                    if t.demo {
                        t.visit(if signup { "/login" } else { "/signup" }.into())
                    }
                })
                .justify_center()
                .child(label),
            )
        }
        let mut footer = row()
            .justify_between()
            .mt(px(16.))
            .pt(px(24.))
            .border_t_1()
            .border_color(rgb(p.line));
        for (label, url) in [("Terms", config.terms_url), ("Privacy", config.privacy_url)] {
            if let Some(url) = url.filter(|s| s.starts_with("https://")) {
                footer = footer.child(
                    button(label, label, p, cx, move |_, _, cx| cx.open_url(&url)).child(label),
                )
            }
        }
        if !self.connection.locked {
            footer = footer.child(
                button("server", "Change server", p, cx, |t, _, _| {
                    t.connection.password.clear();
                    t.connection.config = None;
                    t.toast = None;
                    if t.demo {
                        t.visit("/connection".into())
                    }
                })
                .child("Change server"),
            )
        }
        form = form.child(footer);
        let background = if self.dark { 0x09090b } else { 0xffffff };
        div().flex().size_full().bg(rgb(background)).when(wide,|d|d.child(column().w(gpui::relative(0.54)).flex_shrink_0().p(px(48.)).justify_between().bg(rgb(0x09090b))
 .child(row().gap(px(10.)).child(row().size(px(28.)).rounded(px(6.)).justify_center().bg(rgb(0xffffff)).child(icon(server::MARK,20.,0))).child(text("AgentRQ",14.,20.,0xfafafa).font_weight(FontWeight::BOLD)))
 .child(column().child(text("Claude Code · ACP · MCP",10.,15.,0x9f9fa9).font_weight(FontWeight::BOLD))
 .child(text("Task manager and orchestrator for AI agents.",40.,42.,0xfafafa).max_w(px(352.)).font_weight(FontWeight::BOLD).mt(px(14.)).mb(px(16.)))
 .child(text("Self-learning, with distributed memory, shared skills and built-in project management.",15.,24.,0x9f9fa9).max_w(px(432.))))
 .child(text("you → task → agent → you",12.,16.,0x71717b))))
 .child(column().id("sign-in-page").overflow_y_scroll().flex_1().min_w_0().p(px(16.)).items_center().child(form))
    }
}
