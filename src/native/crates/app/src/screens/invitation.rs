// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV001 · Organization invitations, including a private fragment link.
use super::account::*;
pub(super) fn incoming(p: &mut Page, cx: &mut Ctx<Page>) -> Option<Value> {
    p.read("incoming",json!({"invitations":[{"id":"1","invitedByName":"Sam Lee","organizationName":"Design","role":"member","email":"kai@example.org","expiresAt":"2027-01-07"}]}),request!(r::get_incoming_organization_invitations()),cx)
}
use gpui::{FontWeight, div, rgb};
use ui::forms::Action;
fn query_has(p: &str, key: &str) -> bool {
    p.split('#')
        .next()
        .unwrap_or_default()
        .split_once('?')
        .is_some_and(|(_, q)| client::form_urlencoded::parse(q.as_bytes()).any(|(k, _)| k == key))
}
fn link_token(path: &str) -> &str {
    if query_has(path, "ask") || query_has(path, "list") {
        return "";
    }
    path.split_once('#').map(|(_, t)| t).unwrap_or_default()
}
fn destination(p: &Page) -> String {
    let dest = p.query("redirect_url");
    if dest.starts_with('/')
        && !dest.starts_with("//")
        && !dest.contains('\\')
        && crate::router::resolve(&dest).main != "AV001"
    {
        dest
    } else {
        "/".into()
    }
}
fn onward(p: &Page, cx: &mut Ctx<Page>) {
    p.go(&destination(p), cx)
}
fn title(p: &Page, label: impl Into<gpui::SharedString>) -> View {
    line(label, 18., 28., if p.dark { 0xfafafa } else { 0x101828 }).font_weight(FontWeight::BOLD)
}
fn paragraph(p: &Page, label: impl Into<gpui::SharedString>) -> View {
    line(label, 14., 20., if p.dark { 0xd4d4d8 } else { 0x4a5565 })
}
fn card(p: &Page, body: View) -> View {
    div().size_full().child(
        col()
            .size_full()
            .id("invitation-scroll")
            .overflow_y_scroll()
            .p(px(16.))
            .items_center()
            .bg(rgb(if p.dark { 0x09090b } else { 0xf9fafb }))
            .child(
                p.card()
                    .my_auto()
                    .rounded(px(12.))
                    .max_w(px(448.))
                    .p(px(32.))
                    .child(body),
            ),
    )
}
fn answer(p: &mut Page, id: String, accept: bool, cx: &mut Ctx<Page>) {
    p.data["problem"] = Value::Null;
    p.data["answered"] = json!(true);
    let single = !link_token(&p.path).is_empty();
    let key = id.clone();
    p.run_then(
        move |api, _| async move {
            let result = if accept {
                r::post_organization_invitations_id_accept(&key)
                    .send(&api)
                    .await
                    .map(|v| json!(v))
            } else {
                r::post_organization_invitations_id_decline(&key)
                    .send(&api)
                    .await
                    .map(|_| json!({}))
            };
            match result {
                Ok(v) => Ok(v),
                Err(Error::Http(410 | 404, _)) if single => Ok(json!({"gone":true})),
                Err(error) => {
                    let mut reply = json!({"problem":super::account::explain(error)});
                    if !single
                        && let Ok(fresh) = r::get_incoming_organization_invitations()
                            .send(&api)
                            .await
                            .inspect_err(|_| eprintln!("Cannot refresh invitations"))
                    {
                        reply["incoming"] = json!(fresh)
                    }
                    Ok(reply)
                }
            }
        },
        move |d, v, cx| {
            if accept {
                Page::switched(d, v, cx)
            }
        },
        move |p, mut v, cx| {
            if v["gone"] == true {
                p.mode = "gone".into()
            } else if v["problem"].is_string() {
                if crate::router::resolve(&p.path).main == "AV003" {
                    // No organization shares these actions but has no invitation card.
                    p.error = s(&v["problem"]).to_owned();
                } else {
                    p.data["problem"] = v["problem"].take();
                }
                if v["incoming"].is_object() {
                    p.data["incoming"] = v["incoming"].take();
                    if list(&p.data["incoming"]["invitations"]).is_empty() {
                        p.mode = "gone".into()
                    }
                }
            } else if accept {
                Page::switch(p, v, cx)
            } else if single {
                p.mode = "declined".into()
            } else if let Some(list) = p.data["incoming"]["invitations"].as_array_mut() {
                list.retain(|i| i["id"] != id);
                if list.is_empty() {
                    onward(p, cx)
                }
            }
        },
        cx,
    )
}
fn actions(p: &Page, i: &Value, cx: &Ctx<Page>) -> View {
    let id = s(&i["id"]).to_owned();
    let decline = id.clone();
    row()
        .child(p.button("Join", cx, move |p, _, cx| answer(p, id.clone(), true, cx)))
        .child(p.action(
            Action::Secondary,
            false,
            "No, thanks",
            cx,
            move |p, _, cx| answer(p, decline.clone(), false, cx),
        ))
}
pub(super) fn invitation(p: &Page, i: &Value, cx: &Ctx<Page>) -> View {
    col()
        .gap(px(8.))
        .py(px(12.))
        .child(summary(p, i))
        .child(actions(p, i, cx))
}
fn later(p: &mut Page, check: bool, cx: &mut Ctx<Page>) {
    p.run(
        move |api, _| async move {
            let defer = !check
                || r::get_incoming_organization_invitations()
                    .send(&api)
                    .await
                    .inspect_err(|_| eprintln!("Cannot check remaining invitations"))
                    .is_ok_and(|v| v.invitations.is_some_and(|a| a.is_empty()));
            if defer
                && r::post_organization_invitations_later()
                    .send(&api)
                    .await
                    .is_err()
            {
                eprintln!("Cannot defer invitations");
            }
            Ok(Value::Null)
        },
        |p, _, cx| onward(p, cx),
        cx,
    )
}
fn invited_title(i: &Value, declined: bool) -> String {
    let org = s(&i["organizationName"]);
    let by = s(&i["invitedByName"]);
    if declined {
        return format!(
            "You did not join {org}{}",
            if org == by { "’s organization" } else { "" }
        );
    }
    let who = if by.is_empty() {
        "You are invited".into()
    } else {
        format!("{by} invites you")
    };
    format!(
        "{who} to join {}",
        if by == org { "their organization" } else { org }
    )
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let token = link_token(&p.path).to_owned();
    let public = p.data["public"] == true;
    let mut body = col().gap(px(20.));
    let go = |p: &Page, cx: &Ctx<Page>, label: &str| {
        p.action(Action::Secondary, false, label, cx, |p, _, cx| {
            onward(p, cx)
        })
    };
    if p.mode == "gone" {
        return card(p,body.child(title(p,"This invitation is no longer valid")).child(paragraph(p,"It expired, was taken back or was already answered. Ask whoever invited you for a new one.")).child(go(p,cx,"Go to AgentRQ")));
    }
    if p.mode == "load-error" {
        return card(
            p,
            body.child(title(p, "The invitation could not be loaded"))
                .child(
                    row()
                        .child(
                            p.action(Action::Secondary, false, "Try again", cx, |p, _, _| {
                                p.mode.clear()
                            }),
                        )
                        .when(!public, |d| d.child(go(p, cx, "Go to AgentRQ"))),
                ),
        );
    }
    let problem=if query_has(&p.path,"wait")&&p.data["answered"]!=true{"You can’t join right now: ask the person who invited you whether there is a free seat. Your invitation stays open."}else{s(&p.data["problem"])}.to_owned();
    if token.is_empty() {
        if public {
            p.go("/login", cx);
            return div();
        }
        let Some(v) = incoming(p, cx) else {
            return p.wait(cx);
        };
        let mine = list(&v["invitations"]);
        if mine.is_empty() {
            let page = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = page.update(cx, |p, cx| onward(p, cx));
            });
            return div();
        }
        body = body.child(title(p, "You are invited"));
        if !problem.is_empty() {
            body = body.child(
                line(problem.clone(), 14., 20., 0xe7000b)
                    .id("answer-error")
                    .role(gpui::Role::Alert)
                    .aria_label(problem),
            )
        }
        let mut rows = col();
        for (index, i) in mine.iter().enumerate() {
            rows = rows.child(
                invitation(p, i, cx)
                    .when(index > 0, |d| d.border_t_1().border_color(rgb(p.p.line))),
            )
        }
        let ask = query_has(&p.path, "ask");
        let label = if ask { "Later" } else { "Not now" };
        return card(
            p,
            body.child(rows).child(
                div().flex().pt(px(8.)).child(
                    ui::rows::button(
                        "later",
                        label,
                        p.p,
                        cx.listener(move |p, _, _, cx| {
                            if !p.busy {
                                if ask {
                                    later(p, false, cx)
                                } else {
                                    onward(p, cx)
                                }
                            }
                        }),
                    )
                    .child(
                        line(label.to_uppercase(), 10., 15., p.p.quiet)
                            .font_weight(FontWeight::BOLD),
                    ),
                ),
            ),
        );
    }
    let request = r::TokenRequest {
        token: Some(token.clone()),
        ..Default::default()
    };
    let req = if public {
        r::post_auth_invitation(&request)
    } else {
        r::post_organization_invitations_open(&request)
    };
    let Some(v)=p.read("invitation",json!({"invitation":{"id":"demo","organizationName":"Design","invitedByName":"Sam Lee","email":"kai@example.org","role":"member","expiresAt":"2027-01-07"},"emailMatches":true}),request!(req),cx)else{return p.wait(cx)};
    let i = &v["invitation"];
    let declined = p.mode == "declined";
    body = body.child(title(p, invited_title(i, declined)));
    if declined {
        return card(p, body.child(go(p, cx, "Continue")));
    }
    let email = s(&i["email"]);
    let role = if i["role"] == "admin" {
        "as an admin"
    } else {
        "as a member"
    };
    let until = day(&i["expiresAt"]);
    if public {
        let Some(cfg) = p.read("config", json!({}), request!(r::get_auth_config()), cx) else {
            return p.wait(cx);
        };
        body=body.child(paragraph(p,format!("You would join {role}, by signing in as {email}. If you already have an account, you keep it, and switch between the two in the profile menu. The invitation holds until {until}.")));
        let mut names = vec![];
        if cfg["googleLoginEnabled"] == true {
            names.push("Google")
        }
        if cfg["githubLoginEnabled"] == true {
            names.push("GitHub")
        }
        names.extend(list(&cfg["oauth2Providers"]).iter().map(|v| s(&v["name"])));
        if names.is_empty() {
            body = body.child(paragraph(
                p,
                "Signing in with a provider is not available on this server. Ask whoever runs it.",
            ))
        } else {
            let mut buttons = col().gap(px(8.)).child(p.heading("Join by signing in"));
            for name in names {
                let t = token.clone();
                buttons = buttons.child(
                    p.action(
                        Action::Secondary,
                        false,
                        &format!("Continue with {name}"),
                        cx,
                        move |p, _, cx| p.invitation_login(&t, cx),
                    )
                    .flex_col(),
                )
            }
            if let Some(terms) = cfg["termsUrl"]
                .as_str()
                .filter(|t| t.starts_with("https://"))
            {
                let link = |label: &'static str, url: &str| {
                    let url = url.to_owned();
                    line(label, 11., 16.5, p.p.quiet)
                        .underline()
                        .id(label)
                        .focusable()
                        .tab_stop(true)
                        .cursor_pointer()
                        .on_click(cx.listener(move |_, _, _, cx| system::open::url(cx, &url)))
                };
                let mut links = row()
                    .justify_center()
                    .gap_x(px(3.))
                    .gap_y(px(0.))
                    .child(link("Terms of Service", terms));
                if let Some(privacy) = cfg["privacyUrl"]
                    .as_str()
                    .filter(|t| t.starts_with("https://"))
                {
                    links = links
                        .child(line("and the", 11., 16.5, p.p.quiet))
                        .child(link("Privacy Policy", privacy))
                }
                buttons = buttons.child(
                    row()
                        .justify_center()
                        .gap_x(px(3.))
                        .gap_y(px(0.))
                        .child(line(
                            "By continuing, you agree to the",
                            11.,
                            16.5,
                            p.p.quiet,
                        ))
                        .child(links.child(line(".", 11., 16.5, p.p.quiet).ml(px(-3.)))),
                )
            }
            if let Some(server) = p.invitation_server(cx).filter(|s| !s.is_empty()) {
                buttons = buttons.child(super::signup_note::SignUpNote {
                    server,
                    dark: p.dark,
                });
            }
            body = body.child(buttons)
        }
    } else if v["emailMatches"] != true {
        body = body
            .child(paragraph(
                p,
                format!(
                    "This invitation is for {email}, and you are signed in as {}.",
                    s(&p.data["user"]["email"])
                ),
            ))
            .child(
                row()
                    .child(p.action(
                        Action::Secondary,
                        false,
                        "Sign in with another account",
                        cx,
                        |p, _, cx| p.sign_out(cx),
                    ))
                    .child(
                        p.action(Action::Secondary, false, "Go to AgentRQ", cx, |p, _, cx| {
                            later(p, true, cx)
                        }),
                    ),
            )
    } else {
        body = body
            .child(paragraph(
                p,
                format!("You would join {role}. The invitation holds until {until}."),
            ))
            .child(actions(p, i, cx));
        if !problem.is_empty() {
            body = body
                .child(go(p, cx, "Not now"))
                .child(line(problem, 14., 20., 0xe7000b))
        }
    }
    card(p, body)
}
#[test]
fn private_links_and_lists() {
    assert_eq!(link_token("/organization-invitation?list#abc"), "");
    assert_eq!(link_token("/organization-invitation?wait#abc"), "abc");
    assert_eq!(link_token("/organization-invitation?ask=1#abc"), "");
    let i = json!({"organizationName":"Ana","invitedByName":"Ana"});
    assert_eq!(
        invited_title(&i, false),
        "Ana invites you to join their organization"
    );
    assert_eq!(
        invited_title(&i, true),
        "You did not join Ana’s organization"
    );
    assert_eq!(day(&json!("2027-01-07")), "Jan 7, 2027")
}
pub(super) fn day(at: &Value) -> String {
    chrono::DateTime::parse_from_rfc3339(s(at))
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%b %-d, %Y")
                .to_string()
        })
        .unwrap_or_else(|_| {
            chrono::NaiveDate::parse_from_str(s(at), "%Y-%m-%d")
                .map(|d| d.format("%b %-d, %Y").to_string())
                .unwrap_or_default()
        })
}
pub(super) fn summary(p: &Page, i: &Value) -> View {
    let name = s(&i["organizationName"]);
    let by = s(&i["invitedByName"]);
    let role = if i["role"] == "admin" {
        "an admin"
    } else {
        "a member"
    };
    let from = if by.is_empty() || by == name {
        format!("As {role}")
    } else {
        format!("{by} · as {role}")
    };
    col()
        .min_w_0()
        .child(
            p.heading(name.to_owned())
                .truncate()
                .id(format!("inviting-organization-{}", s(&i["id"])))
                .tooltip(ui::tooltip::title(name.to_owned())),
        )
        .child(line(
            format!("{from} · until {}", day(&i["expiresAt"])),
            11.,
            16.5,
            p.p.quiet,
        ))
}
