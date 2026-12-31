// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV016 · Team membership and versioned sharing controls.
use super::account::*;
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
        |p, v, _| {
            p.refresh();
            if let Some(link) = v["link"].as_str() {
                p.data["link"] = json!(link)
            }
        },
        cx,
    )
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let team = p.segment(2);
    let Some(data) = p.read(
        "team",
        json!({"id":team,"name":"Design","version":1}),
        request!(r::get_teams_team_id(&team)),
        cx,
    ) else {
        return p.wait(cx);
    };
    let v = data["version"].as_i64().unwrap_or_default();
    let name = s(&data["name"]).to_owned();
    let selected = p.query("tab");
    let tab = TABS
        .iter()
        .find(|t| t.0 == selected)
        .map_or("members", |t| t.0);
    let mut b = col().gap(px(16.));
    match tab {
        "members" => {
            let Some(m)=p.read("members",json!({"members":[{"name":"Kai Patel","you":true},{"name":"Sam Lee","userId":"sam"}]}),request!(r::get_teams_team_id_members(&team)),cx)else{return p.wait(cx)};
            b = b
                .child(p.field("name", "Team name", &name, cx))
                .child(p.button("Save", cx, move |p, _, cx| {
                    if let Some(name) = p.required("name", cx) {
                        p.run(
                            request!(
                                r::patch_teams_team_id(&p.segment(2), &Default::default())
                                    .json(&json!({"name":name,"version":v}))
                            ),
                            Page::saved,
                            cx,
                        )
                    }
                }));
            for person in list(&m["members"]) {
                let id = s(&person["userId"]).to_owned();
                b = b.child(
                    row()
                        .child(p.heading(s(&person["name"]).to_owned()))
                        .child(p.help(s(&person["email"]).to_owned()))
                        .when(person["you"] != true, |d| {
                            d.child(p.confirm(
                                "Remove",
                                &format!("remove-{id}"),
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
        }
        "invitations" => {
            let Some(m) = p.read(
                "pending",
                json!({"invitations":[{"email":"alex@example.org","id":"1"}]}),
                request!(r::get_teams_team_id_invitations(&team)),
                cx,
            ) else {
                return p.wait(cx);
            };
            b = b.child(p.field("email", "Email", "", cx)).child(p.button(
                "Invite",
                cx,
                |p, _, cx| {
                    if let Some(email) = p.required("email", cx) {
                        send(p, email, cx)
                    }
                },
            ));
            if let Some(link) = p.data["link"].as_str() {
                b = b.child(p.copy("Copy invitation link", link.into(), cx))
            }
            for i in list(&m["imported"]) {
                let email = s(&i["email"]).to_owned();
                b = b.child(row().child(p.help(email.clone())).child(p.button(
                    "Invite",
                    cx,
                    move |p, _, cx| send(p, email.clone(), cx),
                )))
            }
            if list(&m["invitations"]).is_empty() {
                b = b.child(p.help("No pending invitations."))
            }
            for i in list(&m["invitations"]) {
                let email = s(&i["email"]).to_owned();
                let id = s(&i["id"]).to_owned();
                let resend = id.clone();
                b = b.child(
                    row()
                        .child(p.heading(email.clone()))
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
                b = b.child(p.help("No activity yet."))
            }
            for i in items {
                b = b.child(p.help(format!(
                    "{} · {} · {} {}",
                    s(&i["createdAt"]),
                    s(&i["actor"]["name"]),
                    s(&i["action"]),
                    s(&i["targetEmail"])
                )))
            }
            if items.len() >= 20 && m["end"] != true {
                let cursor = s(&items.last().unwrap()["id"]).to_owned();
                b = b.child(p.button("Load more", cx, move |p, _, cx| {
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
                .child(p.confirm("Leave", "leave", cx, move |p, cx| {
                    p.run(
                        request!(
                            r::post_teams_team_id_leave(&p.segment(2), &Default::default())
                                .json(&json!({"version":v}))
                        ),
                        |p, _, cx| p.go("/", cx),
                        cx,
                    )
                }));
            if p.mode == "delete" {
                b = b
                    .child(p.help(format!(
                        "Delete {name} for everyone in it? This cannot be undone."
                    )))
                    .child(p.field("confirm", &format!("Type {name} to confirm."), "", cx))
                    .child(p.choose("Cancel", "", cx))
                    .child(p.button("Delete team", cx, move |p, _, cx| {
                        if !super::account_delete::matches(
                            p.fields["confirm"].read(cx).value(),
                            s(&p.data["team"]["name"]),
                        ) {
                            p.error = "The team name does not match.".into();
                            return;
                        }
                        p.run(
                            request!(r::delete_teams_team_id(&p.segment(2)).query("version", v)),
                            |p, _, cx| p.go("/", cx),
                            cx,
                        )
                    }))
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
    p.layout("Team settings", &name, p.tabs(TABS, tab, b, cx))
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
    let mut body = col().gap(px(12.));
    if list(&data["workspaces"]).is_empty() {
        body = body.child(p.help("No workspaces to share."));
    }
    for w in list(&data["workspaces"])
        .iter()
        .filter(|w| s(&w["forkOfId"]).is_empty())
    {
        let id = s(&w["id"]).to_owned();
        body = body.child(
            row()
                .child(p.heading(s(&w["name"]).to_owned()))
                .child(p.choose("Sharing", &id, cx)),
        );
        if p.mode != id && p.mode != format!("unshare-{id}") {
            continue;
        }
        let Some(shares) = p.read(
            &format!("share-{id}"),
            json!({"shares":[]}),
            request!(r::get_workspaces_id_shares(&id)),
            cx,
        ) else {
            return p.wait(cx);
        };
        let existing = list(&shares["shares"]).iter().find(|a| a["teamId"] == team);
        let mut values = json!({"version":version});
        for (k, label) in [
            ("tasks", "Tasks"),
            ("memory", "Memory"),
            ("autoOptInSkills", "Skills"),
            ("teamMission", "Team mission"),
            ("teamSelfLearningNote", "Self-learning note"),
        ] {
            let key = format!("{id}-{k}");
            let on = p.checked(&key, existing.is_some_and(|a| a[k] == true));
            values[k] = json!(on);
            body = body.child(p.toggle(&key, label, on, cx))
        }
        if existing.is_some() {
            let remove = id.clone();
            body = body.child(
                p.confirm("Unshare", &format!("unshare-{id}"), cx, move |p, cx| {
                    p.run(
                        request!(
                            r::delete_workspaces_id_shares_team_id(&remove, &p.segment(2))
                                .query("version", version)
                        ),
                        Page::saved,
                        cx,
                    )
                }),
            );
        }
        body = body.child(p.button("Save sharing", cx, move |p, _, cx| {
            p.run(
                request!(
                    r::put_workspaces_id_shares_team_id(&id, &p.segment(2), &Default::default())
                        .json(&values)
                ),
                Page::saved,
                cx,
            )
        }))
    }
    let Some(shared) = p.read(
        "shared",
        json!({"workspaces":[{"name":"Studio","teamWorkspaceId":"studio"}]}),
        request!(r::get_teams_team_id_workspaces(team)),
        cx,
    ) else {
        return p.wait(cx);
    };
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
