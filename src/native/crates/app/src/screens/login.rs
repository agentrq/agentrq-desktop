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

// Provider login can also create an account on a single-region server.
fn may_create(signup: bool, regional: bool, shut: bool) -> bool {
    signup || (!regional && !shut)
}

#[test]
fn only_account_creation_offers_team_emails() {
    for regional in [false, true] {
        for shut in [false, true] {
            assert_eq!(may_create(false, regional, shut), !regional && !shut);
            // The closed sign-up screen hides providers until an invitation is used.
            assert!(may_create(true, regional, shut));
        }
    }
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
#[derive(Default, Debug, PartialEq)]
pub(super) enum RegionStep {
    #[default]
    Initial,
    Picking(String),
    Missing,
    Confirmed,
}
impl RegionStep {
    fn choosing(&self, signup: bool) -> bool {
        match self {
            Self::Initial => signup,
            Self::Picking(_) | Self::Missing => true,
            Self::Confirmed => false,
        }
    }
}

#[test]
fn only_signup_asks_before_showing_providers() {
    for signup in [false, true] {
        assert_eq!(RegionStep::default().choosing(signup), signup);
        assert!(RegionStep::Picking("eu".into()).choosing(signup));
        assert!(!RegionStep::Confirmed.choosing(signup));
    }
}

impl Desktop {
    fn continue_region(&mut self, cx: &mut Context<Self>) {
        let c = &mut self.connection;
        if c.busy || c.locked {
            return;
        }
        let Some(config) = &c.config else { return };
        let selected = config.regions.iter().flatten().find(|region| {
            let RegionStep::Picking(id) = &c.region_step else {
                return false;
            };
            !id.is_empty() && region.id.as_ref() == Some(id)
        });
        let Some(region) = selected else {
            c.region_step = RegionStep::Missing;
            return;
        };
        self.toast = None;
        if region.id == config.region {
            c.region_step = RegionStep::Confirmed;
            return;
        }
        let Some(url) = region
            .app_url
            .as_deref()
            .filter(|url| url.starts_with("https://"))
        else {
            return;
        };
        let Some(addr) = &c.address else { return };
        addr.update(cx, |e, cx| e.set_value(url, cx));
        c.region_step = RegionStep::Confirmed;
        c.invited = false;
        c.config = None;
        c.secret = None;
        self.probe_server(cx);
    }
}
#[cfg(test)]
#[gpui::test]
fn changing_region_requires_a_choice_and_an_unlocked_server(cx: &mut gpui::TestAppContext) {
    let app = cx.new(|_| Desktop::new("/login".into(), false, false));
    app.update(cx, |t, cx| {
        let addr = cx.new(|cx| Editor::new(Mode::Field, "Server", ui::theme::LIGHT, cx));
        t.connection.address = Some(addr.clone());
        let config = serde_json::json!({
            "region":"eu",
            "regions":[
                {"id":"eu"},
                {"id":"us","appUrl":"https://us.invalid"},
                {"id":"bad","appUrl":"http://bad.invalid"}
            ]
        });
        t.connection.config = Some(serde_json::from_value(config).unwrap());
        t.continue_region(cx);
        assert_eq!(t.connection.region_step, RegionStep::Missing);
        t.connection.region_step = RegionStep::Picking("eu".into());
        t.continue_region(cx);
        assert_eq!(t.connection.region_step, RegionStep::Confirmed);
        assert!(t.toast.is_none());
        t.connection.region_step = RegionStep::Picking("bad".into());
        t.continue_region(cx);
        t.connection.locked = true;
        t.connection.region_step = RegionStep::Picking("us".into());
        t.continue_region(cx);
        t.connection.locked = false;
        t.connection.busy = true;
        t.continue_region(cx);
        assert!(addr.read(cx).value().is_empty());
        t.connection.busy = false;
        t.continue_region(cx);
        assert_eq!(addr.read(cx).value(), "https://us.invalid");
        assert!(t.connection.config.is_none());
        t.continue_region(cx);
    });
}

impl Desktop {
    fn token_field(
        &mut self,
        p: Palette,
        wide: bool,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let secret = self
            .connection
            .secret
            .get_or_insert_with(|| {
                cx.new(|cx| {
                    let mut field = Editor::secret("Root access token", p, cx);
                    field.placeholder = Some("Paste access token...");
                    field.centered = true;
                    field.inline = Some(ui::editor::Inline {
                        size: 16.,
                        weight: FontWeight::NORMAL,
                        line: 24.,
                        height: 24.,
                    });
                    field
                })
            })
            .clone();
        secret.update(cx, |e, _| {
            e.disabled = self.connection.busy;
            e.palette = p;
            e.error = self.toast.clone();
        });
        let focus = secret.focus_handle(cx);
        let dark = self.dark;
        ui::scale::target(row(), "token")
            .justify_center()
            .bg(rgb(if dark {
                if wide { 0x18181b } else { 0x202023 }
            } else {
                0xf9fafb
            }))
            .w_full()
            .h(px(58.))
            .px(px(16.))
            .rounded(px(16.))
            .border_1()
            .border_color(rgb(if dark {
                if wide { 0x27272b } else { 0x2f2f34 }
            } else {
                0xf3f4f6
            }))
            .when(focus.is_focused(w), |s| {
                s.border_color(rgb(p.accent))
                    .shadow(theme::ring(if dark { 0xffffff1a } else { 0x0000000d }, 4.))
            })
            .on_click(cx.listener(move |_, _, w, cx| w.focus(&focus, cx)))
            .on_key_down(cx.listener(|t, e: &KeyDownEvent, _, cx| {
                if t.connection.busy {
                    return;
                }
                match e.keystroke.key.as_str() {
                    "escape" => t.connection.secret = None,
                    "enter" => t.login(None, cx),
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(secret)
    }

    pub(crate) fn sign_in(
        &mut self,
        p: Palette,
        wide: bool,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let password = self.token_field(p, wide, w, cx);
        let dark = self.dark;
        let divider = if dark { 0x27272a } else { 0xf3f4f6 };
        let fallback;
        let config = if let Some(config) = &self.connection.config {
            config
        } else {
            fallback = client::routes::GetAuthConfigReply {
                root_login_enabled: Some(true),
                github_login_enabled: Some(true),
                google_login_enabled: Some(true),
                ..Default::default()
            };
            &fallback
        };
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
                            t.connection.secret = None;
                            t.connection.region_step = RegionStep::Confirmed;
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
        let choosing = others
            && (!shut || !signup)
            && !no_account
            && self.connection.region_step.choosing(signup);
        if choosing {
            let missing = self.connection.region_step == RegionStep::Missing;
            let legend = if signup {
                "Choose your region"
            } else {
                "Choose your account's region"
            };
            let mut choices = column().gap(px(8.)).child(
                text(legend, 12., 16., p.ink)
                    .font_weight(FontWeight::BOLD)
                    .mb(px(-2.)),
            );
            for region in config.regions.iter().flatten() {
                let Some(id) = region.id.clone().filter(|id| !id.is_empty()) else {
                    continue;
                };
                if region.id != config.region
                    && !region
                        .app_url
                        .as_deref()
                        .is_some_and(|url| url.starts_with("https://"))
                {
                    continue;
                }
                let selected =
                    matches!(&self.connection.region_step,RegionStep::Picking(value) if value==&id);
                let name = region.name.clone().unwrap_or_else(|| id.clone());
                choices = choices.child(
                    button(
                        format!("region-{id}"),
                        name.clone(),
                        p,
                        cx,
                        move |t, _, _| {
                            if !t.connection.busy {
                                t.connection.region_step = RegionStep::Picking(id.clone());
                                t.toast = None;
                            }
                        },
                    )
                    .role(Role::RadioButton)
                    .aria_toggled(if selected {
                        gpui::Toggled::True
                    } else {
                        gpui::Toggled::False
                    })
                    .border_1()
                    .rounded(px(8.))
                    .border_color(rgb(if selected {
                        p.ink
                    } else if missing {
                        0xfb2c36
                    } else if dark {
                        0x3f3f46
                    } else {
                        0xe5e7eb
                    }))
                    .when(selected, |d| {
                        d.bg(rgb(if dark { 0x212124 } else { 0xf9fafb }))
                    })
                    .gap(px(12.))
                    .p(px(12.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(13.))
                            .rounded_full()
                            .border_1()
                            .border_color(rgb(if selected { p.ink } else { 0x767676 }))
                            .when(dark, |d| d.bg(rgb(0x3b3b3b)))
                            .p(px(2.))
                            .when(selected, |d| {
                                d.child(div().size_full().rounded_full().bg(rgb(p.ink)))
                            }),
                    )
                    .child(
                        text(name, 14., 20., p.ink)
                            .font_weight(FontWeight::BOLD)
                            .truncate(),
                    ),
                );
            }
            if missing {
                let error = "Choose a region to continue.";
                let red = if dark { 0xff6467 } else { 0xe7000b };
                let alert = r#"<path fill="black" stroke="none" fill-rule="evenodd" d="M12 2a10 10 0 100 20 10 10 0 000-20zM11 6h2v7h-2zM11 15h2v2h-2z"/>"#;
                choices = choices.child(
                    row()
                        .id("region-error")
                        .role(Role::Alert)
                        .aria_label(error)
                        .a11y_synthetic_children(ui::rows::alert)
                        .gap(px(4.))
                        .mt(px(-2.))
                        .child(icon(alert, 14., red))
                        .child(text(error, 11., 16.5, red).font_weight(FontWeight::BOLD)),
                );
            }
            let help = if signup {
                "Your account and its data stay in the region you choose. You can't move them to another one later."
            } else {
                "Your account is in the region you signed up in."
            };
            let next = button("continue-region", "Continue", p, cx, |t, _, cx| {
                t.continue_region(cx)
            })
            .justify_center()
            .h(px(56.))
            .bg(rgb(if dark { 0x27272a } else { 0x101828 }))
            .rounded(px(16.))
            .shadow(ui::theme::shadow_sm())
            .child(
                text("Continue", 16., 24., if dark { 0xe4e4e7 } else { 0xffffff })
                    .font_weight(FontWeight::BOLD),
            );
            form = form
                .child(choices)
                .child(
                    text(help, 11., 16.5, p.quiet)
                        .font_weight(FontWeight::MEDIUM)
                        .whitespace_normal(),
                )
                .child(next);
        } else if let Some(region) = current
            && others
            && !closed
        {
            let name = region.name.clone().unwrap_or_default();
            form = form.child(
                row()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        row()
                            .min_w_0()
                            .child(text("Region: ", 14., 20., p.quiet))
                            .child(
                                text(name, 14., 20., p.ink)
                                    .font_weight(FontWeight::BOLD)
                                    .truncate(),
                            ),
                    )
                    .child(
                        button("change-region", "Change region", p, cx, |t, _, _| {
                            if !t.connection.busy {
                                t.connection.region_step = RegionStep::Picking(String::new());
                                t.connection.secret = None;
                                t.toast = None;
                            }
                        })
                        .child(
                            text("Change", 14., 20., p.ink)
                                .font_weight(FontWeight::BOLD)
                                .underline(),
                        ),
                    ),
            );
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
        for item in config.oauth2_providers.iter().flatten() {
            if let Some(id) = &item.id {
                providers.push((
                    format!("oauth2/{id}"),
                    item.name.as_ref().unwrap_or(id).clone(),
                ))
            }
        }
        let any = !providers.is_empty();
        if signup && shut {
            let mut notice = column()
                .border_1()
                .border_color(rgb(divider))
                .rounded(px(16.))
                .p(px(16.))
                .gap(px(4.))
                .child(text(
                    "This server takes no new accounts.",
                    14.,
                    20.,
                    p.quiet,
                ));
            if let Some(url) = config
                .sign_up_url
                .clone()
                .filter(|s| s.starts_with("https://"))
            {
                let label = format!("Sign up at {url}");
                notice = notice.child(
                    button("signup-site", label.clone(), p, cx, move |_, _, cx| {
                        system::open::url(cx, &url)
                    })
                    .child(text(label, 14., 20., p.ink).underline()),
                );
            }
            let message =
                "If you were invited before, continue with the address the invitation was sent to.";
            let body = div()
                .min_w_0()
                .w_full()
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(rgb(p.quiet))
                .whitespace_normal();
            if closed {
                let start = "If you were invited before, ".len();
                let label = gpui::StyledText::new(message).with_highlights([(
                    start..start + "continue".len(),
                    gpui::HighlightStyle {
                        color: Some(rgb(p.ink).into()),
                        font_weight: Some(FontWeight::BOLD),
                        underline: Some(gpui::UnderlineStyle {
                            thickness: px(1.),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                )]);
                notice = notice.child(
                    button("invited", "Continue", p, cx, |t, _, _| {
                        if !t.connection.busy {
                            t.connection.invited = true;
                            t.connection.secret = None;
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
                    .w_full()
                    .min_w_0()
                    .child(body.child(label)),
                );
            } else {
                notice = notice.child(body.child(message));
            }
            if others {
                for region in config.regions.iter().flatten() {
                    let Some(id) = region.id.clone().filter(|id| !id.is_empty()) else {
                        continue;
                    };
                    if region.id == config.region
                        || !region
                            .app_url
                            .as_deref()
                            .is_some_and(|s| s.starts_with("https://"))
                    {
                        continue;
                    }
                    let label = format!("Sign up in {}", region.name.as_deref().unwrap_or(&id));
                    notice = notice.child(
                        button(
                            format!("signup-region-{id}"),
                            label.clone(),
                            p,
                            cx,
                            move |t, _, cx| {
                                if !t.connection.busy && !t.connection.locked {
                                    t.connection.region_step = RegionStep::Picking(id.clone());
                                    t.continue_region(cx)
                                }
                            },
                        )
                        .border_1()
                        .border_color(rgb(divider))
                        .rounded(px(8.))
                        .px(px(12.))
                        .py(px(10.))
                        .child(
                            text(label, 14., 20., p.ink)
                                .font_weight(FontWeight::BOLD)
                                .truncate(),
                        ),
                    );
                }
            }
            form = form.child(notice);
        }
        if !closed && !choosing {
            if let Some(notice) = sign_in_notice(config, any) {
                form = form.child(
                    text(notice, 14., 20., p.quiet)
                        .p(px(16.))
                        .border_1()
                        .border_color(rgb(if dark { p.rail } else { p.line }))
                        .rounded(px(16.))
                        .text_center()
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
            if any
                && let Some(terms) = config
                    .terms_url
                    .clone()
                    .filter(|s| s.starts_with("https://"))
            {
                let mut links = row().justify_center().flex_wrap().child(
                    button("agree-terms", "Terms of Service", p, cx, move |_, _, cx| {
                        system::open::url(cx, &terms)
                    })
                    .underline()
                    .child("Terms of Service"),
                );
                if let Some(privacy) = config
                    .privacy_url
                    .clone()
                    .filter(|s| s.starts_with("https://"))
                {
                    links = links.child(" and the ").child(
                        button("agree-privacy", "Privacy Policy", p, cx, move |_, _, cx| {
                            system::open::url(cx, &privacy)
                        })
                        .underline()
                        .child("Privacy Policy"),
                    );
                }
                form = form.child(
                    row()
                        .justify_center()
                        .flex_wrap()
                        .text_size(px(11.))
                        .line_height(px(16.5))
                        .text_color(rgb(p.quiet))
                        .child("By continuing, you agree to the ")
                        .child(links.child(".")),
                );
            }
            if !self.demo && any && may_create(signup, current.is_some(), shut) {
                form = form.child(crate::screens::signup_note::SignUpNote {
                    server: self.invitation_server(cx),
                    dark,
                });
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
        if !choosing && !signup && any && shut {
            let mut notice = column().gap(px(4.)).items_center().child(
                text(
                    "New to AgentRQ? This server takes no new accounts.",
                    14.,
                    20.,
                    p.quiet,
                )
                .text_center(),
            );
            if let Some(url) = config
                .sign_up_url
                .as_ref()
                .filter(|s| s.starts_with("https://"))
                .cloned()
            {
                let label = format!("Sign up at {url}");
                notice = notice.child(
                    button("signup-site", label.clone(), p, cx, move |_, _, cx| {
                        system::open::url(cx, &url)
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
                    t.connection.secret = None;
                    t.connection.invited = false;
                    t.connection.region_step = RegionStep::Initial;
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
        for (label, url) in legal_links(config.terms_url.clone(), config.privacy_url.clone()) {
            if let Some(url) = url.filter(|s| s.starts_with("https://")) {
                links = links.child(
                    button(label, label, p, cx, move |_, _, cx| {
                        system::open::url(cx, &url)
                    })
                    .child(label),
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
                    t.connection.secret = None;
                    t.connection.region_step = RegionStep::Initial;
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
        form = form.child(footer.child(div().opacity(0.4).child("© 2027 AgentRQ")));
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
            .child(text("Self-learning, with distributed memory, shared skills\nand built-in project management.",15.,24.375,0x9f9fa9).max_w(px(432.))))
            .child(text("you → task → agent → you",12.,16.,0x71717b).font_family(ui::fonts::system_mono()))))
        .child(ui::scale::scroll(column().id("sign-in-page"), self.scrolls.entry("sign-in".into()).or_default()).overflow_y_scroll().flex_1().min_w_0().when(wide,|d|d.p(px(16.))).items_center().child(form))
    }
}
