// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V016 · Only configured identity providers leave the native form.
use super::*;
use ui::typography::Style;
const KEY: &str = r#"<path stroke-width="1.5" d="M15.75 5.25a3 3 0 013 3m3 0a6 6 0 01-7.029 5.912c-.563-.097-1.159.026-1.563.43L10.5 17.25H8.25v2.25H6v2.25H2.25v-2.818c0-.597.237-1.17.659-1.591l6.499-6.499c.404-.404.527-1 .43-1.563A6 6 0 1121.75 8.25z"/>"#;

// LoginView.vue provider artwork. GPUI tints each SVG as a single mask.
fn provider_icon(key: &str, color: u32) -> Div {
    let mark = div().flex_none().relative().size(px(20.));
    match key {
        "google" => mark.children([
            (r#"<path stroke="none" fill="black" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z"/>"#, 0x4285F4),
            (r#"<path stroke="none" fill="black" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z"/>"#, 0x34A853),
            (r#"<path stroke="none" fill="black" d="M5.84 14.1c-.22-.66-.35-1.36-.35-2.1s.13-1.44.35-2.1V7.06H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.94l3.66-2.84z"/>"#, 0xFBBC05),
            (r#"<path stroke="none" fill="black" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.06l3.66 2.84c.87-2.6 3.3-4.53 6.16-4.53z"/>"#, 0xEA4335),
        ].map(|(path, tint)| icon(path, 20., tint).absolute().inset_0())),
        "github" => mark.child(icon(r#"<path stroke="none" fill="black" d="M12 2C6.477 2 2 6.484 2 12.017c0 4.425 2.865 8.18 6.839 9.504.5.092.682-.217.682-.483 0-.237-.008-.868-.013-1.703-2.782.605-3.369-1.343-3.369-1.343-.454-1.158-1.11-1.466-1.11-1.466-.908-.62.069-.608.069-.608 1.003.07 1.531 1.032 1.531 1.032.892 1.53 2.341 1.088 2.91.832.092-.647.35-1.088.636-1.338-2.22-.253-4.555-1.113-4.555-4.951 0-1.093.39-1.988 1.029-2.688-.103-.253-.446-1.272.098-2.65 0 0 .84-.27 2.75 1.026A9.564 9.564 0 0112 6.844c.85.004 1.705.115 2.504.337 1.909-1.296 2.747-1.027 2.747-1.027.546 1.379.202 2.398.1 2.651.64.7 1.028 1.595 1.028 2.688 0 3.848-2.339 4.695-4.566 4.943.359.309.678.92.678 1.855 0 1.338-.012 2.419-.012 2.747 0 .268.18.58.688.482A10.019 10.019 0 0022 12.017C22 6.484 17.522 2 12 2z"/>"#, 20., color)),
        _ => mark.child(icon(KEY, 20., color)),
    }
}

fn legal_links(
    terms: Option<String>,
    privacy: Option<String>,
) -> [(&'static str, Option<String>); 2] {
    if terms.as_deref().is_none_or(str::is_empty) {
        [
            ("Terms", Some("https://agentrq.com/tos".into())),
            ("Privacy", Some("https://agentrq.com/privacy".into())),
        ]
    } else {
        [("Terms", terms), ("Privacy", privacy)]
    }
}
#[test]
fn links_follow_server_policy() {
    assert_eq!(
        legal_links(Some(String::new()), None)[1].1.as_deref(),
        Some("https://agentrq.com/privacy")
    );
    assert_eq!(
        legal_links(Some("https://tenant.test".into()), None)[1].1,
        None
    );
}

fn sign_in_notice(c: &client::routes::GetAuthConfigReply, providers: bool) -> Option<&'static str> {
    let closed = c.root_login_closed == Some(true);
    if c.add_on_sign_in_off == Some(true) && !closed {
        Some(
            "Only root can sign in right now: the add-on that signs people in is on, but it isn't running. Ask this server's admin to check it.",
        )
    } else if !providers && !closed && c.root_login_enabled != Some(true) {
        Some(
            "No way to sign in is set up on this server yet. Its admin sets one up on the Config page.",
        )
    } else if !providers && c.provider_sign_in_unavailable == Some(true) {
        Some("Signing in with a provider is not available on this server. Ask whoever runs it.")
    } else {
        None
    }
}
#[std::prelude::v1::test]
fn sign_in_explanations() {
    let mut config = client::routes::GetAuthConfigReply::default();
    assert!(
        sign_in_notice(&config, false)
            .unwrap()
            .starts_with("No way")
    );
    config.root_login_enabled = Some(true);
    config.provider_sign_in_unavailable = Some(true);
    assert!(
        sign_in_notice(&config, false)
            .unwrap()
            .starts_with("Signing in")
    );
    assert!(sign_in_notice(&config, true).is_none());
    config.add_on_sign_in_off = Some(true);
    assert!(
        sign_in_notice(&config, false)
            .unwrap()
            .starts_with("Only root")
    );
    config.root_login_closed = Some(true);
    assert!(sign_in_notice(&config, true).is_none());
}
impl Desktop {
    pub(crate) fn sign_in(&mut self, p: Palette, wide: bool, cx: &mut Context<Self>) -> Div {
        let secret = self
            .connection
            .secret
            .get_or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone();
        let focus = secret.clone();
        let dark = self.dark;
        let divider = if dark { 0x27272a } else { 0xf3f4f6 };
        let password = ui::scale::target(row(), "token")
            .justify_center()
            .bg(rgb(if dark {
                if wide { 0x18181b } else { 0x202023 }
            } else {
                0xf9fafb
            }))
            .role(Role::PasswordInput)
            .aria_label("Root access token")
            .when_some(self.toast.clone(), |d, message| {
                d.aria_description(message)
                    .a11y_synthetic_children(ui::rows::invalid)
            })
            .w_full()
            .track_focus(&secret)
            .tab_stop(true)
            .h(px(58.))
            .px(px(16.))
            .rounded(px(16.))
            .border_1()
            .border_color(rgb(if dark {
                if wide { 0x27272b } else { 0x2f2f34 }
            } else {
                0xf3f4f6
            }))
            .focus(move |s| {
                s.border_color(rgb(p.accent))
                    .shadow(theme::ring(if dark { 0xffffff1a } else { 0x0000000d }, 4.))
            })
            .on_click(cx.listener(move |_, _, w, cx| w.focus(&focus, cx)))
            .on_key_down(cx.listener(|t, e: &KeyDownEvent, _, cx| {
                if t.connection.busy {
                    return;
                }
                let k = &e.keystroke;
                match k.key.as_str() {
                    "tab" => return,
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
                text("Paste access token...", 16., 24., 0x6a7282)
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
        let shut = config.sign_ups_off == Some(true);
        let closed = signup && shut && !self.connection.invited;
        let current = config
            .regions
            .iter()
            .flatten()
            .find(|r| r.id.is_some() && r.id == config.region);
        let others = !self.connection.locked
            && current.is_some()
            && config.regions.iter().flatten().any(|r| {
                r.id != config.region
                    && r.app_url
                        .as_deref()
                        .is_some_and(|s| s.starts_with("https://"))
            });
        let no_account =
            !signup && current.is_some() && self.toast.as_deref() == Some(guest::NO_ACCOUNT);
        let title = if closed {
            "Sign-ups are closed"
        } else if signup {
            "Create your account"
        } else {
            "Sign in"
        };
        let mut form = column()
            .id("login-form")
            .role(Role::Form)
            .aria_label(title)
            .flex_shrink_0()
            .w_full()
            .max_w(px(if wide { 384. } else { 448. }))
            .gap(px(16.))
            .my_auto()
            .when(!wide, |d| {
                d.bg(rgb(p.stage))
                    .border_1()
                    .border_color(rgb(divider))
                    .p(px(32.))
                    .rounded(px(24.))
                    .shadow(ui::theme::shadow_2xl())
                    .child(
                        server::brand(p, "Task manager and orchestrator for AI agents").mb(px(24.)),
                    )
            })
            .when(wide || signup, |d| {
                if wide {
                    d.child(
                        Style::Login
                            .text(title, p)
                            .mb(px(if closed { 16. } else { -8. })),
                    )
                } else {
                    d.child(
                        text(title, 18., 28., p.ink)
                            .text_center()
                            .font_weight(FontWeight::BOLD)
                            .mb(px(8.)),
                    )
                }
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
        if no_account {
            let region = current.and_then(|v| v.name.clone()).unwrap_or_default();
            let label = format!("Create an account in {region}");
            form = form
                .child(
                    text(format!("No account in {region}"), 14., 20., p.ink)
                        .font_weight(FontWeight::BOLD),
                )
                .child(text(
                    if others {
                        "Create one here, or sign in to the region your account is in."
                    } else {
                        "Create one, or sign in with another account."
                    },
                    14.,
                    20.,
                    p.quiet,
                ))
                .child(
                    button("create-here", label.clone(), p, cx, |t, _, _| {
                        if !t.connection.busy {
                            t.toast = None;
                            t.connection.password.clear();
                            t.connection.signup = true;
                        }
                    })
                    .child(label),
                );
        } else if let Some(message) = &self.toast {
            form = form.child(
                text(message.clone(), 14., 20., 0xef4444)
                    .id("sign-in-error")
                    .role(Role::Alert)
                    .aria_label(message.clone())
                    .a11y_synthetic_children(ui::rows::alert),
            )
        }
        if current.is_some()
            && let Some(regions) = &config.regions
        {
            for region in regions {
                let Some(url) = region.app_url.clone().filter(|s| s.starts_with("https://")) else {
                    continue;
                };
                let current = region.id == config.region;
                let name = region.name.clone().unwrap_or_default();
                if current {
                    form = form.child(text(format!("Region: {name}"), 14., 20., p.ink))
                } else if !self.connection.locked {
                    form = form.child(
                        button(
                            format!("region-{name}"),
                            name.clone(),
                            p,
                            cx,
                            move |t, _, cx| {
                                if t.connection.busy {
                                    return;
                                }
                                if let Some(addr) = &t.connection.address {
                                    addr.update(cx, |e, cx| e.set_value(&url, cx))
                                }
                                t.connection.invited = false;
                                t.connection.config = None;
                                t.connection.password.clear();
                                t.probe_server(cx)
                            },
                        )
                        .child(format!(
                            "{} {name}",
                            if signup { "Sign up in" } else { "Sign in to" }
                        )),
                    )
                }
            }
        }
        let mut providers = Vec::new();
        if config
            .google_login_enabled
            .unwrap_or(config.root_login_enabled != Some(true))
        {
            providers.push(("google".to_owned(), "Google".to_owned()))
        }
        if config.github_login_enabled == Some(true) {
            providers.push(("github".to_owned(), "GitHub".to_owned()))
        }
        for item in config.oauth2_providers.clone().unwrap_or_default() {
            if let Some(id) = item.id {
                providers.push((format!("oauth2/{id}"), item.name.unwrap_or(id)))
            }
        }
        let any = !providers.is_empty();
        if signup && shut {
            form = form.child(text(
                "If you were invited before, continue with the address the invitation was sent to.",
                14.,
                20.,
                p.quiet,
            ));
            if closed {
                form = form.child(
                    button("invited", "Continue", p, cx, move |t, _, _| {
                        if !t.connection.busy {
                            t.connection.invited = true;
                            t.connection.password.clear();
                            t.toast = None;
                            if t.connection
                                .config
                                .as_ref()
                                .is_none_or(|c| c.region.is_none())
                            {
                                t.connection.signup = false
                            }
                        }
                    })
                    .child("Continue"),
                )
            }
        }
        if !closed {
            if let Some(notice) = sign_in_notice(&config, any) {
                form = form.child(
                    text(notice, 14., 20., p.quiet)
                        .id("provider-notice")
                        .role(Role::Alert),
                )
            }
            for (key, name) in providers {
                let label = format!("Continue with {name}");
                let logo = provider_icon(&key, if dark { 0xf4f4f5 } else { p.ink });
                let region = if signup {
                    config.region.clone().unwrap_or_default()
                } else {
                    String::new()
                };
                form = form.child(
                    button(
                        format!("provider-{key}"),
                        label.clone(),
                        Palette {
                            hover: if dark { p.rail } else { p.hover },
                            ..p
                        },
                        cx,
                        move |t, _, cx| t.login(Some(&format!("{key}?{region}")), cx),
                    )
                    .justify_center()
                    .border_1()
                    .border_color(rgb(if dark { 0x3f3f46 } else { 0xe5e7eb }))
                    .bg(rgb(if dark { 0x27272a } else { 0xffffff }))
                    .shadow(ui::theme::shadow_sm())
                    .gap(px(12.))
                    .min_h(px(58.))
                    .px(px(24.))
                    .py(px(16.))
                    .text_center()
                    .active(|s| s.opacity(0.85))
                    .when(self.connection.busy, |d| d.opacity(0.5))
                    .rounded(px(16.))
                    .child(logo)
                    .child(
                        text(label, 16., 24., if dark { 0xe4e4e7 } else { 0x364153 })
                            .font_weight(FontWeight::BOLD),
                    ),
                );
            }
            if config.root_login_closed == Some(true) {
                form=form.child(text(if any{"Root sign-in is closed until this server's operator sets AGENTRQ_AUTH_ROOT_ACCESS_TOKEN to a value of their own, such as one made with openssl rand -hex 24."}else{"Nobody can sign in: AGENTRQ_AUTH_ROOT_ACCESS_TOKEN is not set, or is a public example. Set it to a secret (openssl rand -hex 24) and restart."},14.,20.,p.quiet))
            } else if config.root_login_enabled == Some(true) {
                if any {
                    let rule = || div().flex_1().h(px(1.)).bg(rgb(divider));
                    form = form.child(
                        row()
                            .py(px(16.))
                            .gap(px(8.))
                            .child(rule())
                            .child(
                                text("or use token", 12., 16., 0x6a7282)
                                    .font_weight(FontWeight::BOLD),
                            )
                            .child(rule()),
                    )
                }
                form = form.child(password).child(
                    button(
                        "sign-in",
                        "Access Pipeline",
                        Palette {
                            hover: if dark { p.rail } else { 0 },
                            ..p
                        },
                        cx,
                        |t, _, cx| t.login(None, cx),
                    )
                    .h(px(56.))
                    .active(|s| s.opacity(0.85))
                    .when(self.connection.busy, |d| d.opacity(0.5))
                    .rounded(px(16.))
                    .justify_center()
                    .bg(rgb(if dark { 0x27272a } else { 0x101828 }))
                    .shadow(ui::theme::shadow_sm())
                    .child(
                        text(
                            if self.connection.busy {
                                "Verifying..."
                            } else {
                                "Access Pipeline"
                            },
                            16.,
                            24.,
                            if dark { 0xe4e4e7 } else { 0xffffff },
                        )
                        .font_weight(FontWeight::BOLD),
                    ),
                );
            }
        }
        if any
            && !closed
            && let Some(terms) = config
                .terms_url
                .clone()
                .filter(|s| s.starts_with("https://"))
        {
            let mut line = row()
                .justify_center()
                .flex_wrap()
                .text_size(px(11.))
                .line_height(px(16.5))
                .text_color(rgb(p.quiet))
                .child("By continuing, you agree to the ")
                .child(
                    button("agree-terms", "Terms of Service", p, cx, move |_, _, cx| {
                        cx.open_url(&terms)
                    })
                    .underline()
                    .child("Terms of Service"),
                );
            if let Some(privacy) = config
                .privacy_url
                .clone()
                .filter(|s| s.starts_with("https://"))
            {
                line = line.child(" and the ").child(
                    button("agree-privacy", "Privacy Policy", p, cx, move |_, _, cx| {
                        cx.open_url(&privacy)
                    })
                    .underline()
                    .child("Privacy Policy"),
                );
            }
            form = form.child(line.child("."));
        }
        if closed || (!signup && any && config.sign_ups_off == Some(true)) {
            let mut notice = column().gap(px(4.)).items_center().child(
                text(
                    if closed {
                        "This server takes no new accounts."
                    } else {
                        "New to AgentRQ? This server takes no new accounts."
                    },
                    14.,
                    20.,
                    p.quiet,
                )
                .text_center(),
            );
            if let Some(url) = config.sign_up_url.filter(|s| s.starts_with("https://")) {
                let label = format!("Sign up at {url}");
                notice = notice.child(
                    button("signup-site", label.clone(), p, cx, move |_, _, cx| {
                        cx.open_url(&url)
                    })
                    .child(text(label, 14., 20., p.ink).underline().text_center()),
                );
            }
            form = form.child(notice);
        }
        if signup || (any && !no_account && (!shut || others) && current.is_some()) {
            let label = if signup {
                "Sign in"
            } else if config.sign_ups_off == Some(true) {
                "Sign up in another region"
            } else {
                "Create an account"
            };
            form = form.child(
                button("signup", label, p, cx, move |t, _, _| {
                    if t.connection.busy {
                        return;
                    }
                    t.toast = None;
                    t.connection.password.clear();
                    t.connection.invited = false;
                    t.connection.signup = !signup;
                    if t.demo {
                        t.visit(if signup { "/login" } else { "/signup" }.into())
                    }
                })
                .justify_center()
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(rgb(p.quiet))
                .child(if signup {
                    "Already have an account? "
                } else {
                    "New to AgentRQ? "
                })
                .child(
                    text(label, 14., 20., p.ink)
                        .font_weight(FontWeight::BOLD)
                        .underline(),
                ),
            )
        }
        let mut footer = row()
            .flex_wrap()
            .gap_y(px(8.))
            .justify_between()
            .mt(px(16.))
            .pt(px(24.))
            .border_t_1()
            .border_color(rgb(divider))
            .font_weight(FontWeight::BOLD)
            .text_size(px(11.))
            .line_height(px(16.5))
            .text_color(rgb(if dark { 0x71717b } else { 0x6a7282 }));
        let mut links = row().gap(px(16.));
        for (label, url) in legal_links(config.terms_url, config.privacy_url) {
            if let Some(url) = url.filter(|s| s.starts_with("https://")) {
                links = links.child(
                    button(label, label, p, cx, move |_, _, cx| cx.open_url(&url)).child(label),
                );
            }
        }
        footer = footer.child(links);
        if self.connection.can_cancel {
            footer = footer.child(
                button("cancel-add", "Cancel", p, cx, |t, _, _| {
                    t.cancel_add();
                })
                .child(Style::Footer.text("Cancel", p)),
            );
        }
        if !self.connection.locked {
            footer = footer.child(
                button("server", "Change server", p, cx, |t, _, _| {
                    if t.connection.busy {
                        return;
                    }
                    t.connection.password.clear();
                    t.connection.signup = false;
                    t.connection.config = None;
                    t.toast = None;
                    if t.demo {
                        t.visit("/connection".into())
                    }
                })
                .child(Style::Footer.text("Change server", p)),
            );
        }
        form = form.child(footer.child(div().opacity(0.4).child("© 2026 AgentRQ")));
        let background = if dark {
            0x09090b
        } else if wide {
            0xffffff
        } else {
            0xf9fafb
        };
        div().flex().size_full().bg(rgb(background)).when(wide,|d|d.child(
            column().relative().w(gpui::relative(0.54)).flex_shrink_0().border_r_1().border_color(rgb(0x27272a)).p(px(48.)).justify_between().bg(rgb(0x09090b)).overflow_hidden()
            .child(gpui::canvas(|_,_,_|(),|bounds,_,window,_|{
                let mut x=bounds.left();
                while x<bounds.right(){
                    window.paint_quad(gpui::fill(gpui::Bounds::new(gpui::point(x,bounds.top()),gpui::size(px(1.),bounds.size.height)),rgba(0xffffff0d)));
                    x+=px(32.);
                }
                let mut y=bounds.top();
                while y<bounds.bottom(){
                    window.paint_quad(gpui::fill(gpui::Bounds::new(gpui::point(bounds.left(),y),gpui::size(bounds.size.width,px(1.))),rgba(0xffffff0d)));
                    y+=px(32.);
                }
            }).absolute().inset_0().size_full())
            .child(row().gap(px(10.)).child(row().size(px(28.)).rounded(px(6.)).justify_center().bg(rgb(0xffffff)).child(icon(server::MARK,20.,0))).child(text("AgentRQ",14.,20.,0xfafafa).font_weight(FontWeight::BOLD)))
            .child(column().child(Style::Eyebrow.text("CLAUDE CODE · ACP · MCP", p))
            .child(column().mt(px(14.)).mb(px(16.)).children(["Task manager and","orchestrator for","AI agents."].map(|s|Style::Headline.text(s,p))))
            .child(text("Self-learning, with distributed memory, shared skills and\nbuilt-in project management.",15.,24.375,0x9f9fa9).max_w(px(432.))))
            .child(text("you → task → agent → you",12.,16.,0x71717b).font_family(ui::fonts::system_mono()))))
        .child(ui::scale::scroll(column().id("sign-in-page"), self.scrolls.entry("sign-in".into()).or_default()).overflow_y_scroll().flex_1().min_w_0().when(wide,|d|d.p(px(16.))).items_center().child(form))
    }
}
