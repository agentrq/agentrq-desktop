// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV016 · Team membership and versioned sharing controls.
use super::account::*;
use gpui::{Focusable, Role, div, rgb};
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
        move |p, v, _| {
            if let Some(link) = v["link"].as_str() {
                p.data["link"] = json!({"link":link,"email":mail,"sent":v["emailSent"]});
                p.set_mode("invite-link");
            } else {
                p.refresh()
            }
        },
        cx,
    )
}
fn invite(p: &mut Page, cx: &mut Ctx<Page>) {
    if let Some(mail) = p.required("email", cx) {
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
    p.run(
        request!(
            r::patch_teams_team_id(&p.segment(2), &Default::default())
                .json(&json!({"name":name,"version":version}))
        ),
        |p, v, cx| {
            p.refresh_teams(cx);
            Page::saved(p, v, cx)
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
fn set_key(p: &mut Page, cx: &mut Ctx<Page>) {
    let key = p.value("issueKey", cx).to_ascii_uppercase();
    if key.len() != 3 || !key.chars().all(|c| c.is_ascii_uppercase()) {
        p.error = "Use three capital letters for the issue key.".into();
        return;
    }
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
        head = head
            .child(p.submit_field("name", "Team name", name, cx, rename))
            .child(row().child(p.choose("Cancel", "", cx)).child(p.button(
                "Save",
                cx,
                |p, _, cx| rename(p, cx),
            )));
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
                    w.focus(&p.fields["name"].focus_handle(cx), cx);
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
                    .child(p.button("Set", cx, |p, _, cx| set_key(p, cx)))
                    .child(p.help("3 capital letters, as in ABC-1. It can never be changed.")),
            )
        } else {
            head = head.child(
                row()
                    .mt(px(6.))
                    .child(p.help("Issue key"))
                    .child(p.heading(key.to_owned()))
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
fn expires(minutes: i64) -> String {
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
    let team = p.segment(2);
    let Some(data) = p.read(
        "team",
        json!({"id":team,"name":"Design","version":1}),
        request!(r::get_teams_team_id(&team)),
        cx,
    ) else {
        return p.wait(cx);
    };
    let Some(m) = p.read(
        "members",
        json!({"members":[{"name":"Kai Patel","you":true},{"name":"Sam Lee","userId":"sam"}]}),
        request!(r::get_teams_team_id_members(&team)),
        cx,
    ) else {
        return p.wait(cx);
    };
    let Some(pending) = p.read(
        "pending",
        json!({"invitations":[{"email":"alex@example.org","id":"1"}]}),
        request!(r::get_teams_team_id_invitations(&team)),
        cx,
    ) else {
        return p.wait(cx);
    };
    if has(&p.data["user"], "projects")
        && p.read(
            "issue-key",
            json!({"issueKey":"DES"}),
            {
                let team = team.clone();
                move |api, _| async move {
                    Ok(json!(
                        r::get_teams_team_issue_key(&team).send(&api).await.ok()
                    ))
                }
            },
            cx,
        )
        .is_none()
    {
        return p.wait(cx);
    }
    let members = list(&m["members"]);
    let Some(v) = data["version"].as_i64().filter(|v| *v > 0) else {
        return col()
            .gap(px(12.))
            .child(p.help("Unable to load team settings."))
            .child(p.button("Retry", cx, |p, _, _| {
                p.data.as_object_mut().unwrap().remove("team");
            }));
    };
    let name = s(&data["name"]).to_owned();
    let selected = p.query("tab");
    let tab = TABS
        .iter()
        .find(|t| t.0 == selected)
        .map_or("members", |t| t.0);
    let mut b = col().gap(px(16.));
    match tab {
        "members" => {
            for person in members {
                let label = person_name(person);
                let id = s(&person["userId"]).to_owned();
                b = b.child(
                    row()
                        .id(format!("team-person-{id}"))
                        .gap(px(12.))
                        .py(px(10.))
                        .border_b_1()
                        .border_color(rgb(p.p.line))
                        .child(p.avatar(person, 24., cx))
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    row()
                                        .child(p.heading(label.to_owned()).truncate())
                                        .when(person["you"] == true, |d| d.child(p.help("(you)"))),
                                )
                                .when(!s(&person["name"]).is_empty(), |d| {
                                    d.child(
                                        line(s(&person["email"]).to_owned(), 11., 16., p.p.quiet)
                                            .truncate(),
                                    )
                                }),
                        )
                        .when(person["you"] != true, |d| {
                            d.child(p.confirm_with(
                                "Remove",
                                &format!("remove-{id}"),"Remove member",format!("Remove {label} from {name}? Their shared workspaces leave {name} too."),
                                cx,
                                move |p, cx| {
                                    p.run(
                                        request!(
                                            r::delete_teams_team_id_members_user_id(
                                                &p.segment(2),
                                                &id
                                            )
                                            .query("version", v)
                                        ),
                                        Page::saved,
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
            b = b.child(
                row()
                    .items_end()
                    .child(
                        p.submit_field("email", "Invite by email", "", cx, invite)
                            .flex_1(),
                    )
                    .child(p.button("Send", cx, |p, _, cx| invite(p, cx))),
            );

            if list(&pending["invitations"]).is_empty() {
                b = b.child(p.help("No invitation waiting for an answer."))
            }
            for i in list(&pending["invitations"]) {
                let email = s(&i["email"]).to_owned();
                let id = s(&i["id"]).to_owned();
                let resend = id.clone();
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
                            let email = email.clone();
                            p.run(
                                request!(
                                    r::delete_teams_team_id_invitations_invitation_id(
                                        &p.segment(2),
                                        &resend
                                    )
                                    .query("version", v)
                                ),
                                move |p, v, cx| {
                                    p.data["team"]["version"] = v["version"].clone();
                                    // Revocation succeeded even if the replacement fails.
                                    if let Some(rows) =
                                        p.data["pending"]["invitations"].as_array_mut()
                                    {
                                        rows.retain(|row| row["email"] != email);
                                    }
                                    p.data.as_object_mut().unwrap().remove("link");
                                    if let Some(field) = p.fields.get("email") {
                                        field.update(cx, |e, cx| {
                                            if e.value().is_empty() {
                                                e.set_value(&email, cx)
                                            }
                                        });
                                    }
                                    send(p, email, cx)
                                },
                                cx,
                            )
                        }))
                        .child(
                            p.confirm("Revoke", &format!("revoke-{id}"), cx, move |p, cx| {
                                p.run(
                                    request!(
                                        r::delete_teams_team_id_invitations_invitation_id(
                                            &p.segment(2),
                                            &id
                                        )
                                        .query("version", v)
                                    ),
                                    Page::saved,
                                    cx,
                                )
                            }),
                        ),
                );
            }
        }
        "activity" => {
            let Some(m) = p.read(
                "log",
                json!({"activities":[{"action":"Created team","actor":{"name":"Kai Patel"}}]}),
                request!(r::get_teams_team_id_activities(&team).query("limit", 20)),
                cx,
            ) else {
                return p.wait(cx);
            };
            let items = list(&m["activities"]);
            if items.is_empty() {
                b = b.child(p.help("Nothing yet."))
            }
            for (index, i) in items.iter().enumerate() {
                b = b.child(
                    row()
                        .id(("team-activity", index))
                        .tooltip(ui::tooltip::title(s(&i["createdAt"]).to_owned()))
                        .gap(px(6.))
                        .child(p.avatar(&i["actor"], 16., cx))
                        .child(p.help(format!(
                            "{} · {} · {} {}",
                            s(&i["createdAt"]),
                            s(&i["actor"]["name"]),
                            s(&i["action"]),
                            s(&i["targetEmail"])
                        ))),
                )
            }
            if items.len() >= 20 && m["end"] != true {
                let cursor = s(&items.last().unwrap()["id"]).to_owned();
                b = b.child(p.button("Show older", cx, move |p, _, cx| {
                    p.run(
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
            b = b
                .child(p.heading("Export the team"))
                .child(p.export(Some(&team), cx))
        }
        _ => {
            b = b
                .child(p.heading("Leave team"))
                .child(p.help(
                    "Your shares to it are removed. The last member to leave deletes the team.",
                ))
                .child(p.confirm_with(
                    "Leave",
                    "leave",
                    "Leave team",
                    if members.len() <= 1 {
                        format!("You are the last member: leaving deletes {name}.")
                    } else {
                        format!("Leave {name}? Your shares to it are removed.")
                    },
                    cx,
                    move |p, cx| {
                        p.run(
                            request!(
                                r::post_teams_team_id_leave(&p.segment(2), &Default::default())
                                    .json(&json!({"version":v}))
                            ),
                            |p, _, cx| {
                                p.refresh_teams(cx);
                                p.go("/", cx)
                            },
                            cx,
                        )
                    },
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
                            p.run(
                                request!(
                                    r::delete_teams_team_id(&p.segment(2)).query("version", v)
                                ),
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
            } else {
                b = b
                    .child(p.heading("Delete Team"))
                    .child(
                        p.help("Delete the team for everyone in it. This action is irreversible."),
                    )
                    .child(p.choose("Delete team", "delete", cx))
            }
        }
    }
    let head = header(p, &name, members.len(), cx);
    p.with_header(head, p.tabs(TABS, tab, b, cx))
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
    let mut body = col().gap(px(12.)).child(p.help(format!(
        "Teammates in {} see the workspaces you share here, and their tasks, read-only.",
        s(&p.data["team"]["name"])
    )));
    let mut empty = true;
    for w in list(&data["workspaces"])
        .iter()
        .filter(|w| w["archivedAt"].is_null())
    {
        empty = false;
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
                    p.run(
                        request!(
                            r::delete_workspaces_id_shares_team_id(&id, &p.segment(2))
                                .query("version", version)
                        ),
                        Page::saved,
                        cx,
                    )
                },
            ));
        } else {
            let key = format!("share-{id}");
            let change = cx.listener(move |p, _: &(), _, cx| {
                if p.busy {
                    return;
                }
                if on {
                    p.set_mode(&format!("unshare-{id}"))
                } else {
                    p.run(
                        request!(
                            r::put_workspaces_id_shares_team_id(
                                &id,
                                &p.segment(2),
                                &Default::default()
                            )
                            .json(&json!({"version":version}))
                        ),
                        Page::saved,
                        cx,
                    );
                }
                cx.notify()
            });
            item = item.child(
                ui::forms::Toggle::Switch
                    .render(key, "", on, p.p, move |_, w, cx| change(&(), w, cx))
                    .aria_label(format!("Share {name}")),
            );
        }
        body = body.child(item);
    }
    if empty {
        body = body.child(p.help("You have no workspaces to share."))
    }
    let names = shared_names(&shared["workspaces"]);
    body = body
        .child(p.heading("Team workspaces"))
        .child(p.help("Open settings to edit the team’s mission, self-learning note and skills."));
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
