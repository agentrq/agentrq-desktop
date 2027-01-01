// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV016 · Team membership and versioned sharing controls.
use super::account::*;
use gpui::{Focusable, FontWeight, Role, div, rgb};
const TABS: &[(&str, &str)] = &[
    ("members", "Members"),
    ("invitations", "Invitations"),
    ("activity", "Activity"),
    ("workspaces", "Your workspaces"),
    ("data", "Export"),
    ("danger", "Danger Zone"),
];
fn send(p: &mut Page, mail: String, cx: &mut Ctx<Page>) {
    let team = p.segment(2);
    let version = p.data["team"]["version"].clone();
    p.run(
        request!(
            r::post_teams_team_id_invitations(&team, &Default::default())
                .json(&json!({"email":mail,"version":version}))
        ),
        move |p, v, cx| invitation_created(p, &mail, v, cx),
        cx,
    )
}

/// Revoke an invitation and send it again. One request for both: the person
/// may leave in between, and a revoked one alone is a dead link.
fn renew(p: &mut Page, id: String, mail: String, version: i64, cx: &mut Ctx<Page>) {
    let team = p.segment(2);
    let email = mail.clone();
    p.run(
        move |api, _| async move {
            let gone = r::delete_teams_team_id_invitations_invitation_id(&team, &id)
                .query("version", version)
                .send(&api)
                .await?;
            let version = json!(gone)["version"].clone();
            let sent = r::post_teams_team_id_invitations(&team, &Default::default())
                .json(&json!({"email":email,"version":version}))
                .send(&api)
                .await;
            Ok(match sent {
                Ok(sent) => json!(sent),
                // Revocation succeeded even if the replacement fails.
                Err(e) => json!({"version":version,
                    "error":format!("The old invitation is revoked, but no new one was sent to {email}. {}", explain(e))}),
            })
        },
        move |p, v, cx| {
            let Some(why) = v["error"].as_str().map(str::to_owned) else {
                invitation_created(p, &mail, v, cx);
                return;
            };
            p.data["team"]["version"] = v["version"].clone();
            if let Some(rows) = p.data["pending"]["invitations"].as_array_mut() {
                rows.retain(|row| row["email"] != mail);
            }
            p.invalidate("link");
            if let Some(field) = p.fields.get("email") {
                field.update(cx, |e, cx| {
                    if e.value().is_empty() {
                        e.set_value(&mail, cx)
                    }
                });
            }
            p.error = why;
        },
        cx,
    )
}

fn invitation_created(p: &mut Page, mail: &str, v: Value, cx: &mut Ctx<Page>) {
    // A resend or an edit made while the request was in flight must not
    // consume the next address. Only clear the address we actually sent.
    if p.value("email", cx) == mail {
        p.fields.remove("email");
    }
    if let Some(link) = v["link"].as_str().filter(|link| !link.is_empty()) {
        p.data["link"] = json!({"link":link,"email":mail,"sent":v["emailSent"]});
        p.mode = "invite-link".into();
    } else {
        p.reload_team();
    }
    p.notify(
        if v["emailSent"] == true {
            "Invitation sent"
        } else {
            "Invitation created"
        }
        .into(),
        cx,
    );
}

#[gpui::test]
fn invitation_link_and_resend_keep_the_next_address(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let page = cx.new(|_| {
        Page::new(
            gpui::WeakEntity::new_invalid(),
            render,
            "/teams/t/settings?tab=invitations",
            "test",
            false,
            false,
        )
    });
    page.update(cx, |p, cx| {
        p.field("email", "Invite by email", "next@example.org", cx);
        invitation_created(p, "prior@example.org", json!({"link":"private"}), cx);
        assert_eq!(p.mode, "invite-link");
        assert_eq!(p.data["link"]["email"], "prior@example.org");
        super::team_projects::dismiss(p, cx);
        assert!(p.mode.is_empty());
        assert!(p.data.get("link").is_none());
        assert_eq!(p.value("email", cx), "next@example.org");
        invitation_created(p, "prior@example.org", json!({"emailSent":true}), cx);
        assert_eq!(p.value("email", cx), "next@example.org");
        invitation_created(p, "next@example.org", json!({"link":""}), cx);
        assert!(p.mode.is_empty());
        assert!(p.value("email", cx).is_empty());
    });
}

fn invite_address(mail: &str) -> bool {
    mail.split_once('@').is_some_and(|(user, host)| {
        !user.is_empty()
            && !host.is_empty()
            && !host.contains('@')
            && !mail.chars().any(char::is_whitespace)
            && host.split('.').all(|value| {
                !value.is_empty()
                    && !value.starts_with('-')
                    && !value.ends_with('-')
                    && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            })
    })
}
#[test]
fn invitation_address_shape() {
    assert!(invite_address("a+b@example.org"));
    for value in [
        "",
        "a@",
        "@test",
        "a@@example.org",
        "a b@example.org",
        "a@.org",
        "a@bad-.example",
    ] {
        assert!(!invite_address(value));
    }
}
pub(super) fn normalize_key(value: &str) -> String {
    value
        .chars()
        .filter(char::is_ascii_alphabetic)
        .take(3)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}
#[test]
fn issue_key_edits() {
    assert_eq!(normalize_key("a2b-cd"), "ABC");
    assert_eq!(normalize_key("😀x"), "X");
}
fn invite(p: &mut Page, cx: &mut Ctx<Page>) {
    if let Some(mail) = p.required("email", cx) {
        if !invite_address(&mail) {
            p.error = "Enter a valid email address.".into();
            return;
        }
        send(p, mail, cx)
    }
}
fn rename(p: &mut Page, cx: &mut Ctx<Page>) {
    let name = p.value("name", cx);
    if name.is_empty() || p.data["team"]["name"] == name {
        p.set_mode("");
        return;
    }
    if name.chars().count() > 128 {
        p.error = "Use up to 128 characters for the team name.".into();
        return;
    }
    let version = p.data["team"]["version"].clone();
    p.run_then(
        request!(
            r::patch_teams_team_id(&p.segment(2), &Default::default())
                .json(&json!({"name":name,"version":version}))
        ),
        Page::teams_changed,
        |p, v, cx| {
            p.refresh_teams(cx);
            Page::saved(p, v, cx);
            p.notify("Team renamed".into(), cx)
        },
        cx,
    )
}
pub(super) fn suggest_key(name: &str) -> String {
    let upper = name.to_uppercase();
    let words = upper
        .split(|c: char| !c.is_ascii_uppercase())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    let initials = words.iter().map(|w| w.as_bytes()[0] as char);
    let rest = words.last().map_or("", |w| &w[1..]);
    initials
        .chain(rest.chars().filter(|c| !"AEIOU".contains(*c)))
        .chain(rest.chars().filter(|c| "AEIOU".contains(*c)))
        .chain("XXX".chars())
        .take(3)
        .collect()
}
pub(super) fn issue_key(p: &mut Page, cx: &Ctx<Page>) -> Option<String> {
    let key = p.value("issueKey", cx).to_ascii_uppercase();
    if key.len() != 3 || !key.chars().all(|c| c.is_ascii_uppercase()) {
        p.error = "Use three capital letters for the issue key.".into();
        return None;
    }
    Some(key)
}
fn set_key(p: &mut Page, cx: &mut Ctx<Page>) {
    let Some(key) = issue_key(p, cx) else { return };
    let team = p.segment(2);
    p.run(
        move |api, _| async move {
            let result = r::put_teams_team_issue_key(
                &team,
                &r::SetIssueKeyRequest {
                    issue_key: Some(key),
                    ..Default::default()
                },
            )
            .send(&api)
            .await;
            let current = match result {
                Err(Error::Http(409, _)) => r::get_teams_team_issue_key(&team).send(&api).await?,
                other => other?,
            };
            Ok(json!(current))
        },
        |p, v, _| p.data["issue-key"] = v,
        cx,
    )
}
fn header(p: &mut Page, name: &str, count: usize, cx: &mut Ctx<Page>) -> View {
    let mut head = col().gap(px(2.));
    if p.mode == "rename" {
        head = head.child(
            p.submit_field("name", "Team name", name, cx, rename)
                .on_key_down(cx.listener(|p, e: &gpui::KeyDownEvent, _, cx| {
                    if e.keystroke.key == "escape" && !p.busy {
                        p.set_mode("");
                        cx.stop_propagation();
                        cx.notify();
                    }
                })),
        );
    } else {
        let name = name.to_owned();
        head = head.child(
            div()
                .id("rename-team")
                .role(Role::Button)
                .aria_label(format!("Rename {name}"))
                .tooltip(ui::tooltip::title(format!("Rename {name}")))
                .tab_stop(true)
                .focusable()
                .cursor_pointer()
                .child(p.page_title(&name).truncate())
                .on_click(cx.listener(move |p, _, w, cx| {
                    if p.busy {
                        return;
                    }
                    p.mode = "rename".into();
                    p.submit_field("name", "Team name", &name, cx, rename);
                    let focus = p.fields["name"].focus_handle(cx);
                    let current = p.fields["name"].entity_id();
                    cx.on_blur(&focus, w, move |p, _, cx| {
                        if p.mode == "rename"
                            && !p.busy
                            && p.fields
                                .get("name")
                                .is_some_and(|f| f.entity_id() == current)
                        {
                            p.set_mode("");
                            cx.notify();
                        }
                    })
                    .detach();
                    w.focus(&focus, cx);
                    p.fields["name"].update(cx, |e, cx| e.select_all(cx));
                    cx.notify();
                })),
        );
    }
    head = head.child(p.help(format!(
        "Team settings · {count} member{}",
        if count == 1 { "" } else { "s" }
    )));
    if let Some(key) = p.data["issue-key"]["issueKey"].as_str() {
        if key.is_empty() {
            head = head.child(
                row()
                    .child(
                        p.submit_field("issueKey", "Issue key", &suggest_key(name), cx, set_key)
                            .w(px(90.)),
                    )
                    .child(p.action(
                        ui::forms::Action::Primary,
                        p.value("issueKey", cx).len() != 3,
                        "Set",
                        cx,
                        |p, _, cx| set_key(p, cx),
                    ))
                    .child(p.help("3 capital letters, as in ABC-1. It can never be changed.")),
            )
        } else {
            head = head.child(
                row()
                    .mt(px(10.))
                    .child(p.help("Issue key"))
                    .child(row().gap(px(4.)).flex_nowrap().h(px(24.)).px(px(8.))
                        .rounded(px(6.)).bg(rgb(if p.dark {0x27272a} else {0xf3f4f6}))
                        .child(ui::icons::icon(r#"<path stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M7.5 10.5V6.75a4.5 4.5 0 0 1 9 0v3.75M6.75 10.5h10.5a2.25 2.25 0 0 1 2.25 2.25v6.75a2.25 2.25 0 0 1-2.25 2.25H6.75a2.25 2.25 0 0 1-2.25-2.25v-6.75a2.25 2.25 0 0 1 2.25-2.25Z"/>"#,12.,p.p.muted))
                        .child(ui::rows::tracked(key,12.,1.8,if p.dark {0xf4f4f5} else {p.p.ink},FontWeight::SEMIBOLD)))
                    .child(p.help("· set once, can't be changed")),
            )
        }
    }
    head
}
fn person_name(person: &Value) -> &str {
    person["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(s(&person["email"]))
}
pub(super) fn expires(minutes: i64) -> String {
    if minutes <= 0 {
        return "expired".into();
    }
    let (n, unit) = if minutes >= 1440 {
        (minutes / 1440, "day")
    } else if minutes >= 60 {
        (minutes / 60, "hour")
    } else {
        (minutes, "minute")
    };
    format!("in {n} {unit}{}", if n == 1 { "" } else { "s" })
}
fn invitation_note(i: &Value, members: &[Value], now: i64) -> String {
    let by = i["invitedByName"]
        .as_str()
        .filter(|v| !v.is_empty())
        .or_else(|| {
            members
                .iter()
                .find(|person| person["userId"] == i["invitedBy"])
                .map(person_name)
        })
        .unwrap_or(s(&i["invitedBy"]));
    let mut note = if by.is_empty() {
        String::new()
    } else {
        format!("Sent by {by} · ")
    };
    if let Ok(date) = chrono::DateTime::parse_from_rfc3339(s(&i["expiresAt"])) {
        note.push_str(&format!(
            "expires {}",
            expires((date.timestamp() - now + 59) / 60)
        ))
    }
    note
}

// Invitation changes advance the team version without a team stream event.
// Check only the mounted settings page. Reuse the stream refresh path so an
// in-progress edit or confirmation can finish against its original version.
fn watch_team(p: &mut Page, cx: &mut Ctx<Page>) {
    if p.demo || p.watching_team {
        return;
    }
    p.watching_team = true;
    let team = p.segment(2);
    cx.spawn(async move |view, cx| {
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            let Ok(check) = view.update(cx, |p, cx| {
                if p.busy || p.team_changed || !p.mode.is_empty() || !p.error.is_empty() {
                    return None;
                }
                let api = cx.try_global::<terminal::SessionClient>()?.0.clone();
                let account = s(&p.data["user"]["accountId"]).to_owned();
                Some((api, account, p.data["team"]["version"].as_i64()?))
            }) else {
                break;
            };
            let Some((api, account, version)) = check else {
                continue;
            };
            let read = request!(r::get_teams_team_id(&team));
            let result: Result<Value, Error> = cx
                .background_executor()
                .spawn(async move {
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?
                        .block_on(read(api, account))
                })
                .await;
            let Ok(latest) = result else {
                eprintln!("Cannot refresh team version, will retry");
                continue;
            };
            if view
                .update(cx, |p, cx| {
                    if newer_team(&p.data["team"], version, &latest) {
                        p.team_changed = true;
                        cx.notify();
                    }
                })
                .is_err()
            {
                break;
            }
        }
    })
    .detach();
}

fn newer_team(current: &Value, requested: i64, latest: &Value) -> bool {
    current["version"] == requested && latest["version"].as_i64().is_some_and(|v| v > requested)
}

#[test]
fn team_version_check_ignores_stale_or_incomplete_reads() {
    let team = json!({"version":3});
    assert!(newer_team(&team, 3, &json!({"version":4})));
    assert!(!newer_team(&team, 3, &team));
    assert!(!newer_team(&team, 3, &json!({"version":2})));
    assert!(!newer_team(&team, 2, &team));
    assert!(!newer_team(&team, 3, &Value::Null));
    assert!(!newer_team(&Value::Null, 3, &json!({"version":4})));
}

fn help_text(p: &Page, text: impl Into<String>) -> View {
    line(text.into(), 11., 16.5, p.p.quiet).font_weight(FontWeight::MEDIUM)
}
fn danger_row(p: &Page, title: &str, note: &str, delete: bool, action: View) -> View {
    let (edge, fill) = match (p.dark, delete) {
        (true, true) => (0x561b22, 0x24191d),
        (true, false) => (0x3d1b20, 0x23191d),
        (false, true) => (0xffc9c9, 0xfef2f2),
        (false, false) => (0xffe2e2, 0xfffbfb),
    };
    row()
        .flex_nowrap()
        .gap(px(24.))
        .p(px(24.))
        .border_1()
        .border_color(rgb(edge))
        .rounded(px(4.))
        .bg(rgb(fill))
        .shadow(ui::theme::shadow_sm())
        .when(p.small, |d| d.flex_col().items_stretch())
        .child(
            col()
                .gap(px(4.))
                .when(!p.small, |d| d.flex_1().min_w_0())
                .child(p.heading(title.to_owned()).when(delete, |d| {
                    d.text_color(rgb(if p.dark { 0xfb2c36 } else { 0xe7000b }))
                }))
                .child(help_text(p, note)),
        )
        .child(action)
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    if p.mode == "invite-link"
        && let Some(link) = p.data["link"]["link"].as_str()
    {
        let email = s(&p.data["link"]["email"]);
        let lead = if p.data["link"]["sent"] == true {
            format!("We emailed {email}. You can also share this link.")
        } else {
            format!("No email was sent. Share this link with {email}.")
        };
        let form = col()
            .gap(px(16.))
            .child(p.help(format!("{lead} It works once, for that email, for 7 days.")))
            .child(
                row()
                    .flex_nowrap()
                    .child(
                        line(link.to_owned(), 12., 18., p.p.ink)
                            .truncate()
                            .min_w_0()
                            .flex_1()
                            .border_1()
                            .border_color(rgb(p.p.line))
                            .rounded(px(6.))
                            .p(px(10.)),
                    )
                    .child(p.copy("Copy link", link.into(), cx)),
            )
            .child(
                row()
                    .justify_end()
                    .child(p.button("Done", cx, |p, _, cx| super::team_projects::dismiss(p, cx))),
            );
        return super::team_projects::dialog(p, "Invitation link", form, cx);
    }
    settings(p, cx).unwrap_or_else(|| {
        let name = s(&p.data["team"]["name"]).to_owned();
        if name.is_empty() {
            return p.wait(cx);
        }
        let head = header(p, &name, list(&p.data["members"]["members"]).len(), cx);
        p.with_header(head, p.tabs(TABS, &p.query("tab"), p.wait(cx), cx))
    })
}

fn settings(p: &mut Page, cx: &mut Ctx<Page>) -> Option<View> {
    let team = p.segment(2);
    let data = p.read(
        "team",
        json!({"id":team,"name":"Design","version":1}),
        request!(r::get_teams_team_id(&team)),
        cx,
    )?;
    let m = p.read(
        "members",
        json!({"members":[{"name":"Kai Patel","you":true},{"name":"Sam Lee","userId":"sam"}]}),
        request!(r::get_teams_team_id_members(&team)),
        cx,
    )?;
    let pending = p.read(
        "pending",
        json!({"invitations":[{"email":"alex@example.org","id":"1"}]}),
        request!(r::get_teams_team_id_invitations(&team)),
        cx,
    )?;
    if has(&p.data["user"], "projects") {
        p.read(
            "issue-key",
            json!({"issueKey":"DES"}),
            {
                let team = team.clone();
                move |api, _| async move {
                    Ok(json!(
                        r::get_teams_team_issue_key(&team)
                            .send(&api)
                            .await
                            .inspect_err(|_| eprintln!("Cannot read optional team issue key"))
                            .ok()
                    ))
                }
            },
            cx,
        )?;
    }
    let members = list(&m["members"]);
    let Some(v) = data["version"].as_i64().filter(|v| *v > 0) else {
        return Some(
            col()
                .gap(px(12.))
                .child(p.help("Unable to load team settings."))
                .child(p.button("Retry", cx, |p, _, _| {
                    p.invalidate("team");
                })),
        );
    };
    watch_team(p, cx);
    let name = s(&data["name"]).to_owned();
    let selected = p.query("tab");
    let tab = TABS
        .iter()
        .find(|t| t.0 == selected)
        .map_or("members", |t| t.0);
    let mut b = col().gap(px(16.));
    match tab {
        "members" => {
            b = b.gap_0();
            for (index, person) in members.iter().enumerate() {
                let label = person_name(person);
                let id = s(&person["userId"]).to_owned();
                b = b.child(
                    row()
                        .id(format!("team-person-{id}"))
                        .gap(px(12.))
                        .py(px(10.))
                        .when(index>0,|d| d.border_t_1().border_color(rgb(if p.dark {p.p.line} else {0xf3f4f6})))
                        .child(p.avatar(person, 24., cx))
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    row()
                                        .gap(px(4.))
                                        .child(p.heading(label.to_owned()).truncate())
                                        .when(person["you"] == true, |d| d.child(line("(you)",11.,16.5,0x99a1af).font_weight(FontWeight::MEDIUM))),
                                )
                                .when(!s(&person["name"]).is_empty(), |d| {
                                    d.child(
                                        line(s(&person["email"]).to_owned(), 11., 16., p.p.quiet)
                                            .truncate(),
                                    )
                                }),
                        )
                        .when(person["you"] != true, |d| {
                            let removed=format!("{label} removed");
                            d.child(p.confirm_with(
                                "Remove",
                                &format!("remove-{id}"),"Remove member",format!("Remove {label} from {name}? Their shared workspaces leave {name} too."),
                                cx,
                                move |p, cx| {
                                    let removed=removed.clone();
                                    p.run(
                                        request!(
                                            r::delete_teams_team_id_members_user_id(
                                                &p.segment(2),
                                                &id
                                            )
                                            .query("version", v)
                                        ),
                                        move|p,_,cx|{p.refresh();p.notify(removed.clone(),cx)},
                                        cx,
                                    )
                                },
                            ))
                        }),
                );
            }
            let imported = list(&pending["imported"]);
            if !imported.is_empty() {
                b=b.child(p.heading("From the imported file")).child(p.help("People who join with the email address in the file get back their work from the old server."));
            }
            for person in imported {
                let email = s(&person["email"]).to_owned();
                let invited = list(&pending["invitations"])
                    .iter()
                    .any(|i| i["email"] == email);
                b = b.child(
                    row()
                        .child(p.heading(person_name(person).to_owned()))
                        .child(p.help(format!("{email} · {}", s(&person["work"]))))
                        .child(if invited {
                            p.help("Invited")
                        } else {
                            p.button("Invite", cx, move |p, _, cx| send(p, email.clone(), cx))
                        }),
                );
            }
        }
        "invitations" => {
            if !p.fields.contains_key("email") {
                p.choices.insert("team-autofocus".into(), "email".into());
            }
            let config = p.read(
                "signup-config",
                json!({}),
                |api, _| async move {
                    Ok(json!(
                        r::get_auth_config()
                            .send(&api)
                            .await
                            .inspect_err(|_| eprintln!("Cannot read signup configuration"))
                            .ok()
                    ))
                },
                cx,
            );
            if config.is_some_and(|c| c["signUpsOff"] == true) {
                b = b.child(p.help(
                    "This server takes no new accounts. Only people who already have one can join.",
                ));
            }
            let field = p.submit_field("email", "Invite by email", "", cx, invite);
            p.fields["email"].update(cx, |e, _| e.placeholder = Some("name@company.com"));
            let send_button = ui::forms::Action::Primary.render(
                "send-team-invitation",
                if p.busy { "Sending…" } else { "Send" },
                p.p,
                p.busy,
                cx.listener(|p, _, _, cx| {
                    invite(p, cx);
                    cx.notify()
                }),
            );
            b = b.gap(px(20.)).child(
                row()
                    .items_end()
                    .flex_nowrap()
                    .when(p.tight, |d| d.flex_col().items_stretch())
                    .child(field.when(!p.tight, |d| d.flex_1()))
                    .child(send_button.when(p.tight, |d| d.w_full())),
            );
            if list(&pending["invitations"]).is_empty() {
                b = b.child(line(
                    "No invitation waiting for an answer.",
                    11.,
                    16.5,
                    p.p.quiet,
                ))
            }
            for i in list(&pending["invitations"]) {
                let email = s(&i["email"]).to_owned();
                let id = s(&i["id"]).to_owned();
                let resend = id.clone();
                let revoked = format!("Invitation to {email} revoked");
                b = b.child(
                    row()
                        .child(
                            col()
                                .min_w_0()
                                .flex_1()
                                .child(p.heading(email.clone()).truncate())
                                .child(p.help(invitation_note(
                                    i,
                                    members,
                                    chrono::Utc::now().timestamp(),
                                ))),
                        )
                        .child(p.button("Resend", cx, move |p, _, cx| {
                            renew(p, resend.clone(), email.clone(), v, cx)
                        }))
                        .child(p.button("Revoke", cx, move |p, _, cx| {
                            let notice = revoked.clone();
                            p.run(
                                request!(
                                    r::delete_teams_team_id_invitations_invitation_id(
                                        &p.segment(2),
                                        &id
                                    )
                                    .query("version", v)
                                ),
                                move |p, _, cx| {
                                    p.reload_team();
                                    p.notify(notice, cx)
                                },
                                cx,
                            )
                        })),
                );
            }
        }
        "activity" => {
            let m = p.read(
                "log",
                json!({"activities":[{"action":"team.created","actor":{"name":"Kai Patel"}}]}),
                request!(r::get_teams_team_id_activities(&team).query("limit", 20)),
                cx,
            )?;
            let items = list(&m["activities"]);
            if items.is_empty() {
                b = b.child(p.help("Nothing yet."))
            }
            let now = chrono::Utc::now().timestamp();
            b = b.gap(px(12.));
            for (index, i) in items.iter().enumerate() {
                let at = s(&i["createdAt"]);
                b = b.child(
                    row()
                        .id(("team-activity", index))
                        .tooltip(ui::tooltip::title(at.to_owned()))
                        .items_start()
                        .flex_nowrap()
                        .gap(px(10.))
                        .child(p.avatar(&i["actor"], 16., cx))
                        .child(
                            col()
                                .min_w_0()
                                .flex_1()
                                .child(line(
                                    activity(i),
                                    12.,
                                    18.,
                                    if p.dark { 0xf4f4f5 } else { 0x1e2939 },
                                ))
                                .child(line(activity_time(at, now), 10., 15., p.p.muted)),
                        ),
                );
            }
            if items.len() >= 20
                && m["end"] != true
                && let Some(last) = items.last()
            {
                let cursor = s(&last["id"]).to_owned();
                b = b.child(p.button("Show older", cx, move |p, _, cx| {
                    p.fetch(
                        request!(
                            r::get_teams_team_id_activities(&p.segment(2))
                                .query("before", &cursor)
                                .query("limit", 20)
                        ),
                        |p, v, _| {
                            let chunk = list(&v["activities"]);
                            p.data["log"]["end"] = json!(chunk.len() < 20);
                            if let Some(a) = p.data["log"]["activities"].as_array_mut() {
                                a.extend_from_slice(chunk)
                            }
                        },
                        cx,
                    )
                }))
            }
        }
        "workspaces" => b = sharing(p, &team, v, cx),
        "data" => {
            let off = list(&p.data["user"]["exportsOff"]);
            let projects = off.iter().any(|k| k == "project");
            b = b.gap(px(12.)).child(p.heading("Export the team"));
            if !off.iter().any(|k| k == "team") {
                let included = if projects {
                    ""
                } else {
                    "its projects with all their issues, "
                };
                b=b.child(help_text(p,format!("Download the team as one file, to bring it to another server: {included}its team workspaces with their skills, and the names and email addresses of its members. Your teammates see in the activity that you did.")).max_w(px(430.)));
                if projects {
                    b=b.child(help_text(p,"The admin of this server has switched off exports of projects, so the team's projects and issues are not in the file."))
                }
                b=b.child(help_text(p,"Workspaces, tasks and Pano docs are in the export of whoever owns them. The file only says which of them the team works with, so export your account too.").max_w(px(430.)));
            }
            b = b.child(p.export(Some(&team), cx).justify_end())
        }
        _ => {
            let left = format!("You left {name}");
            let leave = p.confirm_with(
                "Leave team",
                "leave",
                "Leave team",
                if members.len() <= 1 {
                    format!("You are the last member: leaving deletes {name}.")
                } else {
                    format!("Leave {name}? Your shares to it are removed.")
                },
                cx,
                move |p, cx| {
                    let notice = left.clone();
                    p.run_then(
                        request!(
                            r::post_teams_team_id_leave(&p.segment(2), &Default::default())
                                .json(&json!({"version":v}))
                        ),
                        Page::teams_changed,
                        move |p, _, cx| {
                            p.refresh_teams(cx);
                            p.go("/", cx);
                            p.notify(notice.clone(), cx)
                        },
                        cx,
                    )
                },
            );
            b = b.child(danger_row(
                p,
                "Leave Team",
                "Your shares to it are removed. The last member to leave deletes the team.",
                false,
                leave,
            ));
            let delete = ui::forms::Action::Danger
                .render(
                    "delete-team",
                    "Delete team",
                    p.p,
                    p.busy,
                    cx.listener(|p, _, _, cx| {
                        p.set_mode("delete");
                        cx.notify()
                    }),
                )
                .when(p.small, |d| d.w_full());
            b = b.child(danger_row(
                p,
                "Delete Team",
                "Delete the team for everyone in it. This action is irreversible.",
                true,
                div().child(delete),
            ));
            if p.mode == "delete" {
                let prompt = ui::confirmation::Confirmation::new(
                    ui::confirmation::Variant::Danger,
                    "Delete team",
                    p.p,
                    p.tight,
                );
                let body = col()
                    .gap(px(12.))
                    .child(format!(
                        "Delete {name} for everyone in it? This cannot be undone."
                    ))
                    .child(p.field("confirm", &format!("Type {name} to confirm."), "", cx));
                let footer = prompt
                    .footer()
                    .child(p.choose("Cancel", "", cx))
                    .child(p.action(
                        ui::forms::Action::Danger,
                        !super::account_delete::matches(
                            p.fields["confirm"].read(cx).value(),
                            &name,
                        ),
                        "Delete team",
                        cx,
                        move |p, _, cx| {
                            if !super::account_delete::matches(
                                p.fields["confirm"].read(cx).value(),
                                s(&p.data["team"]["name"]),
                            ) {
                                p.error = "The team name does not match.".into();
                                return;
                            }
                            p.run_then(
                                request!(
                                    r::delete_teams_team_id(&p.segment(2)).query("version", v)
                                ),
                                Page::teams_changed,
                                |p, _, cx| {
                                    p.refresh_teams(cx);
                                    p.go("/", cx)
                                },
                                cx,
                            )
                        },
                    ));
                p.question.set(Some((
                    "Delete team",
                    prompt.render(
                        body,
                        footer,
                        cx.listener(|p, _, _, cx| super::account_delete::dismiss(p, cx)),
                    ),
                )));
            }
        }
    }
    let head = header(p, &name, members.len(), cx);
    Some(p.with_header(head, p.tabs(TABS, tab, b, cx)))
}
fn sharing(p: &mut Page, team: &str, version: i64, cx: &mut Ctx<Page>) -> View {
    let Some(data) = p.read(
        "spaces",
        json!({"workspaces":[{"id":"demo","name":"Studio"}]}),
        request!(r::get_workspaces()),
        cx,
    ) else {
        return p.wait(cx);
    };
    let Some(shared) = p.read(
        "shared",
        json!({"workspaces":[{"name":"Studio","teamWorkspaceId":"studio"}]}),
        request!(r::get_teams_team_id_workspaces(team)),
        cx,
    ) else {
        return p.wait(cx);
    };
    let mut body = col().gap(px(12.)).child(help_text(
        p,
        format!(
            "Teammates in {} see the workspaces you share here, and their tasks, read-only.",
            s(&p.data["team"]["name"])
        ),
    ));
    let mut spaces = list(&data["workspaces"])
        .iter()
        .filter(|w| w["archivedAt"].is_null())
        .collect::<Vec<_>>();
    spaces.sort_by_cached_key(|w| {
        (
            !(w["name"] == "supervisor" && s(&w["forkOfId"]).is_empty()),
            s(&w["name"]).to_lowercase(),
        )
    });
    let mut rows = col();
    for (index, w) in spaces.iter().enumerate() {
        let id = s(&w["id"]).to_owned();
        let name = s(&w["name"]);
        let on = list(&shared["workspaces"])
            .iter()
            .any(|item| item["id"] == id);
        let mut item = row()
            .py(px(12.))
            .child(p.heading(name.to_owned()).truncate().flex_1());
        if !s(&w["forkOfId"]).is_empty() {
            item = item.child(p.help("Shared with parent"));
        } else if p.mode == format!("unshare-{id}") {
            let stopped = format!("Stopped sharing {name}");
            item = item.child(p.confirm_with(
                "Stop sharing",
                &format!("unshare-{id}"),
                "Stop sharing",
                format!(
                    "Teammates in {} will stop seeing {name} and its tasks immediately.",
                    s(&p.data["team"]["name"])
                ),
                cx,
                move |p, cx| {
                    let notice = stopped.clone();
                    p.run(
                        request!(
                            r::delete_workspaces_id_shares_team_id(&id, &p.segment(2))
                                .query("version", version)
                        ),
                        move |p, _, cx| {
                            p.refresh();
                            p.notify(notice.clone(), cx)
                        },
                        cx,
                    )
                },
            ));
        } else {
            let shared = format!("Shared {name}");
            let key = format!("share-{id}");
            let change = cx.listener(move |p, _: &(), _, cx| {
                if p.busy {
                    return;
                }
                if on {
                    p.set_mode(&format!("unshare-{id}"))
                } else {
                    let notice = shared.clone();
                    p.run(
                        request!(
                            r::put_workspaces_id_shares_team_id(
                                &id,
                                &p.segment(2),
                                &Default::default()
                            )
                            .json(&json!({"version":version}))
                        ),
                        move |p, _, cx| {
                            p.refresh();
                            p.notify(notice.clone(), cx)
                        },
                        cx,
                    );
                }
                cx.notify()
            });
            item = item.child(
                ui::forms::Toggle::Switch
                    .control(key, &format!("Share {name}"), on, p.p, move |_, w, cx| {
                        change(&(), w, cx)
                    })
                    .min_h(px(24.))
                    .gap(px(0.)),
            );
        }
        rows = rows.child(item.when(index > 0, |d| {
            d.border_t_1()
                .border_color(rgb(if p.dark { p.p.line } else { 0xf3f4f6 }))
        }));
    }
    body = body.child(rows);
    if spaces.is_empty() {
        body = body.child(p.help("You have no workspaces to share."))
    }
    let names = shared_names(&shared["workspaces"]);
    body = body
        .child(p.heading("Team workspaces").pt(px(16.)))
        .child(help_text(p,"Each one's settings: the mission and self-learning strategy it gives the agents of the workspaces shared into it, and where its skills are pushed."));
    if names.is_empty() {
        body = body.child(p.help("No workspace is shared with the team yet."))
    }
    for (name, id) in names {
        body = body.child(
            row()
                .justify_between()
                .child(p.heading(name.to_owned()))
                .child(p.link(
                    "Settings",
                    format!("/teams/{team}/team-workspaces/{id}/settings"),
                    cx,
                )),
        );
    }
    body
}

fn shared_names(workspaces: &Value) -> Vec<(&str, &str)> {
    let mut seen = std::collections::HashSet::new();
    let mut names = Vec::new();
    for w in list(workspaces) {
        let id = s(&w["teamWorkspaceId"]);
        if !id.is_empty() && seen.insert(id) {
            let name = w["sharedName"]
                .as_str()
                .filter(|name| !name.is_empty())
                .unwrap_or(s(&w["name"]));
            names.push((name, id));
        }
    }
    names.sort_by_key(|(name, _)| name.to_lowercase());
    names
}

#[test]
fn group_shared_workspaces() {
    let spaces = json!([{"name":"Duplicate","sharedName":"Search","teamWorkspaceId":"1"},{"name":"Tools","teamWorkspaceId":"1"},{"name":"Build","teamWorkspaceId":"2"},{"name":"Private"}]);
    assert_eq!(shared_names(&spaces), [("Build", "2"), ("Search", "1")]);
    assert!(shared_names(&Value::Null).is_empty());
}

#[test]
fn suggestions_and_invitation_details() {
    assert_eq!(suggest_key("Platform"), "PLT");
    assert_eq!(suggest_key("Design"), "DSG");
    assert_eq!(suggest_key("one two three four"), "OTT");
    assert_eq!(suggest_key("a"), "AXX");
    assert_eq!(suggest_key("123"), "XXX");
    assert_eq!(suggest_key("Team AI"), "TAI");
    for (n, label) in [
        (0, "expired"),
        (1, "in 1 minute"),
        (59, "in 59 minutes"),
        (60, "in 1 hour"),
        (1440, "in 1 day"),
        (3000, "in 2 days"),
    ] {
        assert_eq!(expires(n), label);
    }
    let m = json!([{"userId":"me","email":"me@example.com"}]);
    assert_eq!(
        invitation_note(
            &json!({"invitedBy":"me","expiresAt":"1970-01-01T00:00:30Z"}),
            list(&m),
            0
        ),
        "Sent by me@example.com · expires in 1 minute"
    );
    assert_eq!(invitation_note(&json!({}), &[], 0), "");
}

fn activity_time(at: &str, now: i64) -> String {
    let Ok(date) = chrono::DateTime::parse_from_rfc3339(at) else {
        return String::new();
    };
    let (n, unit) = match now - date.timestamp() {
        ..0 => return String::new(),
        0..60 => return "just now".into(),
        secs @ 60..3600 => (secs / 60, "minute"),
        secs @ 3600..86400 => (secs / 3600, "hour"),
        secs @ 86400..2592000 => (secs / 86400, "day"),
        _ => {
            return date
                .with_timezone(&chrono::Local)
                .format("%-m/%-d/%Y")
                .to_string();
        }
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

fn share_change(d: &Value) -> String {
    let parts = ["tasks", "memory"]
        .into_iter()
        .filter(|k| d[*k] == "on")
        .collect::<Vec<_>>();
    let mut text = if parts.is_empty() {
        "nothing but the workspace".into()
    } else {
        parts.join(", ")
    };
    match s(&d["autoOptInSkills"]) {
        "on" => text.push_str("; new team skills are turned on"),
        "off" => text.push_str("; new team skills stay off"),
        _ => {}
    }
    let own = [
        ("teamMission", "mission"),
        ("teamSelfLearningNote", "self-learning strategy"),
    ]
    .into_iter()
    .filter_map(|(k, name)| (d[k] == "off").then_some(name))
    .collect::<Vec<_>>();
    if !own.is_empty() {
        text.push_str("; keeps its own ");
        text.push_str(&own.join(" and "));
    }
    text
}

fn activity(item: &Value) -> String {
    fn fallback<'a>(name: &'a str, default: &'a str) -> &'a str {
        if name.is_empty() { default } else { name }
    }
    let actor = fallback(person_name(&item["actor"]), "Someone");
    let target = if item["targetUser"].is_object() {
        fallback(person_name(&item["targetUser"]), "Someone")
    } else {
        s(&item["targetEmail"])
    };
    let d = &item["details"];
    let workspace = fallback(s(&d["workspaceName"]), "a workspace");
    let name = fallback(s(&d["name"]), "a team workspace");
    let team = s(&d["teamWorkspace"]);
    let named = |key: &str, kind: &str| match s(&d[key]) {
        "" => format!("a {kind}"),
        value => format!("the {kind} {value}"),
    };
    let skill = || named("skill", "team skill");
    let action = match s(&item["action"]) {
        "team.created" => "created the team".into(),
        "team.renamed" => match (s(&d["from"]), s(&d["to"])) {
            ("", _) | (_, "") => "renamed the team".into(),
            (from, to) => format!("renamed the team from {from} to {to}"),
        },
        "member.invited" => format!("invited {}", fallback(target, "someone")),
        "invitation.revoked" => {
            format!("revoked the invitation to {}", fallback(target, "someone"))
        }
        "invitation.accepted" => "joined".into(),
        "invitation.declined" => "declined the invitation".into(),
        "member.removed" => format!("removed {}", fallback(target, "a member")),
        "member.left" => "left".into(),
        "workspace.shared" => format!(
            "shared {workspace}{}",
            if d["autoOptInSkills"] == "off" {
                "; new team skills stay off"
            } else {
                ""
            }
        ),
        "workspace.shareChanged" => {
            format!("changed what is shared of {workspace}: {}", share_change(d))
        }
        "workspace.unshared" => format!("stopped sharing {workspace}"),
        key @ ("teamSkill.created" | "teamSkill.deleted") => {
            let (verb, prep) = if key == "teamSkill.created" {
                ("created", "in")
            } else {
                ("deleted", "from")
            };
            let mut text = format!("{verb} {}", skill());
            if !team.is_empty() {
                text.push_str(&format!(" {prep} {team}"))
            }
            text
        }
        "teamSkill.given" => format!(
            "gave {} to {}",
            named("skill", "skill"),
            fallback(team, "a team workspace")
        ),
        "teamSkill.optedIn" => format!("opted a workspace into {}", skill()),
        "teamSkill.optedOut" => format!("opted a workspace out of {}", skill()),
        "teamWorkspace.textsChanged" => {
            format!("changed the mission and self-learning strategy of {name}")
        }
        "teamWorkspace.gitSyncChanged" => match (s(&d["repo"]), s(&d["branch"])) {
            ("", _) => format!("stopped pushing the skills of {name}"),
            (repo, "") => format!("set {name} to push its skills to {repo}"),
            (repo, branch) => format!("set {name} to push its skills to {repo} ({branch})"),
        },
        "teamWorkspace.created" => format!("started {}", named("name", "team workspace")),
        "pano.shared" => format!("shared {}", named("docTitle", "Pano doc")),
        "pano.unshared" => format!("stopped sharing {}", named("docTitle", "Pano doc")),
        "team.deleted" => "deleted the team".into(),
        "team.imported" => "imported a file into the team".into(),
        "team.exported" => "exported the team, with its members' email addresses".into(),
        other => return format!("{actor}: {}", fallback(other, "a change")),
    };
    format!("{actor} {action}")
}

#[test]
fn team_history_keeps_names_from_the_event() {
    let details = json!({"skill":"review","teamWorkspace":"Webshop","workspaceName":"Store","name":"Client","docTitle":"Ideas","repo":"dev/ui","branch":"docs","from":"A","to":"B","autoOptInSkills":"off"});
    for (key, expected) in [
        ("team.created", "created the team"),
        ("team.renamed", "renamed the team from A to B"),
        ("member.invited", "invited Sam"),
        ("invitation.revoked", "revoked the invitation to Sam"),
        ("invitation.accepted", "joined"),
        ("invitation.declined", "declined the invitation"),
        ("member.removed", "removed Sam"),
        ("member.left", "left"),
        ("workspace.shared", "shared Store; new team skills stay off"),
        ("workspace.unshared", "stopped sharing Store"),
        (
            "workspace.shareChanged",
            "changed what is shared of Store: nothing but the workspace; new team skills stay off",
        ),
        (
            "teamSkill.created",
            "created the team skill review in Webshop",
        ),
        (
            "teamSkill.deleted",
            "deleted the team skill review from Webshop",
        ),
        ("teamSkill.given", "gave the skill review to Webshop"),
        (
            "teamSkill.optedIn",
            "opted a workspace into the team skill review",
        ),
        (
            "teamSkill.optedOut",
            "opted a workspace out of the team skill review",
        ),
        ("teamWorkspace.created", "started the team workspace Client"),
        (
            "teamWorkspace.textsChanged",
            "changed the mission and self-learning strategy of Client",
        ),
        (
            "teamWorkspace.gitSyncChanged",
            "set Client to push its skills to dev/ui (docs)",
        ),
        ("pano.shared", "shared the Pano doc Ideas"),
        ("pano.unshared", "stopped sharing the Pano doc Ideas"),
        ("team.deleted", "deleted the team"),
        ("team.imported", "imported a file into the team"),
        (
            "team.exported",
            "exported the team, with its members' email addresses",
        ),
    ] {
        assert_eq!(
            activity(
                &json!({"action":key,"actor":{"name":"Kai"},"targetUser":{"name":"Sam"},"details":details})
            ),
            format!("Kai {expected}")
        );
    }
    assert_eq!(activity(&Value::Null), "Someone: a change");
    assert_eq!(
        activity(&json!({"action":"teamSkill.deleted"})),
        "Someone deleted a team skill"
    );
    assert_eq!(
        activity(&json!({"action":"team.renamed"})),
        "Someone renamed the team"
    );
    assert_eq!(
        activity(&json!({"action":"teamWorkspace.gitSyncChanged"})),
        "Someone stopped pushing the skills of a team workspace"
    );
    assert_eq!(
        activity(&json!({"action":"teamWorkspace.gitSyncChanged","details":{"repo":"dev/ui"}})),
        "Someone set a team workspace to push its skills to dev/ui"
    );
    assert_eq!(
        activity(&json!({"action":"member.invited","actor":{"email":"a@b"},"targetEmail":"c@d"})),
        "a@b invited c@d"
    );
    assert_eq!(
        share_change(
            &json!({"tasks":"on","memory":"on","autoOptInSkills":"on","teamMission":"off","teamSelfLearningNote":"off"})
        ),
        "tasks, memory; new team skills are turned on; keeps its own mission and self-learning strategy"
    );
    assert_eq!(share_change(&json!({})), "nothing but the workspace");
}

#[test]
fn team_history_age() {
    let at = "1970-01-01T00:00:00Z";
    for (now, expected) in [
        (-1, ""),
        (0, "just now"),
        (60, "1 minute ago"),
        (120, "2 minutes ago"),
        (3600, "1 hour ago"),
        (172800, "2 days ago"),
    ] {
        assert_eq!(activity_time(at, now), expected)
    }
    assert!(!activity_time(at, 2592000).is_empty());
    assert_eq!(activity_time("", 0), "");
}
