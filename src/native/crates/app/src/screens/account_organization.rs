// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Organization settings. Only an admin can change another member's role.
use super::{account::*, account_delete, invitation};
fn invited(p: &mut Page, reply: Value, _: &mut Ctx<Page>) {
    p.refresh();
    p.data["inviteLink"] = reply["link"].clone()
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let Some(data)=p.read("org",json!({"organization":{"name":"Studio","id":"studio","plan":"Studio","deletable":true,"invitePeople":true,"members":[{"userId":"kai","name":"Kai Patel","role":"admin","founder":true},{"userId":"lee","name":"Sam Lee","role":"member"}]}}),request!(r::get_organization()),cx)else{return p.wait(cx)};
    let org = &data["organization"];
    if p.mode == "delete" && org["deletable"] == true {
        return account_delete::render(p, Some(org), cx);
    }
    let members = list(&org["members"]);
    let me = members.iter().find(|m| m["userId"] == p.data["user"]["id"]);
    let admin = me.is_some_and(|m| m["role"] == "admin");
    let mut b = col().gap(px(16.));
    if admin && (org["invitePeople"] == true || members.len() > 1) {
        b = b
            .child(p.field("name", "Organization", s(&org["name"]), cx))
            .child(p.button("Rename", cx, |p, _, cx| {
                if let Some(name) = p.required("name", cx) {
                    p.run(
                        request!(r::put_organization(&r::RenameRequest {
                            name: Some(name),
                            ..Default::default()
                        })),
                        Page::saved,
                        cx,
                    )
                }
            }))
    } else {
        b = b.child(
            p.title(s(&org["name"]).to_owned())
                .id("organization-name")
                .tooltip(ui::tooltip::title(s(&org["name"]).to_owned())),
        )
    }
    if let Some(plan) = plan_name(org) {
        b = b.child(p.help(format!("Plan · {plan}")))
    }
    b = b.child(p.heading("People"));
    for m in members {
        let id = s(&m["userId"]).to_owned();
        let email = s(&m["email"]);
        let name = m["name"]
            .as_str()
            .filter(|n| !n.is_empty())
            .unwrap_or(email);
        let mut person = row()
            .id(format!("org-person-{id}"))
            .child(p.avatar(m, 24., cx))
            .child(
                p.heading(name.to_owned())
                    .id("person-name")
                    .tooltip(ui::tooltip::title(name.to_owned())),
            )
            .child(
                p.help(format!("{} · {}", email, s(&m["role"])))
                    .id("person-email")
                    .when(!email.is_empty(), |d| {
                        d.tooltip(ui::tooltip::title(email.to_owned()))
                    }),
            );
        if admin && m["founder"] != true && m["userId"] != p.data["user"]["id"] {
            let role = if m["role"] == "admin" {
                "member"
            } else {
                "admin"
            };
            let target = id.clone();
            person = person
                .child(p.confirm(
                    &format!("Make {role}"),
                    &format!("role-{id}"),
                    cx,
                    move |p, cx| {
                        p.run(
                            request!(
                                r::put_organization_members_id(&target, &Default::default())
                                    .json(&json!({"role":role}))
                            ),
                            Page::saved,
                            cx,
                        )
                    },
                ))
                .child(
                    p.confirm("Remove", &format!("remove-{id}"), cx, move |p, cx| {
                        p.run(
                            request!(r::delete_organization_members_id(&id)),
                            Page::saved,
                            cx,
                        )
                    }),
                )
        }
        b = b.child(person)
    }
    if admin && org["invitePeople"] == true {
        let Some(data) = p.read(
            "invited",
            json!({"invitations":[]}),
            request!(r::get_organization_invitations()),
            cx,
        ) else {
            return p.wait(cx);
        };
        let admin = p.checked("admin", false);
        b = b.child(p.field("email", "Email", "", cx)).child(
            row()
                .child(p.toggle("admin", "Admin", admin, cx))
                .child(p.button("Invite", cx, move |p, _, cx| {
                    if let Some(email) = p.required("email", cx) {
                        p.run(
                            request!(r::post_organization_invitations(&Default::default()).json(
                                &json!({"email":email,"role":if admin{"admin"}else{"member"}})
                            )),
                            invited,
                            cx,
                        )
                    }
                })),
        );
        if let Some(link) = p.data["inviteLink"].as_str().filter(|s| !s.is_empty()) {
            b = b.child(p.copy("Copy invitation link", link.to_owned(), cx))
        }
        for i in list(&data["invitations"]) {
            let id = s(&i["id"]).to_owned();
            let send = id.clone();
            b = b.child(
                row()
                    .child(
                        p.help(s(&i["email"]).to_owned())
                            .id(format!("invite-email-{id}"))
                            .tooltip(ui::tooltip::title(s(&i["email"]).to_owned())),
                    )
                    .child(p.button("Resend", cx, move |p, _, cx| {
                        p.run(
                            request!(r::post_organization_invitations_id_send(&send)),
                            invited,
                            cx,
                        )
                    }))
                    .child(
                        p.confirm("Revoke", &format!("revoke-{id}"), cx, move |p, cx| {
                            p.run(
                                request!(r::delete_organization_invitations_id(&id)),
                                Page::saved,
                                cx,
                            )
                        }),
                    ),
            )
        }
    }
    let Some(waiting) = invitation::incoming(p, cx) else {
        return p.wait(cx);
    };
    for i in list(&waiting["invitations"]) {
        b = b.child(invitation::invitation(p, i, cx))
    }
    for a in list(&p.data["accounts"]["accounts"]) {
        let id = a["accountId"].clone();
        let active = p.data["user"]["accountId"]
            .as_str()
            .unwrap_or(s(&p.data["user"]["id"]));
        if id != active {
            b = b.child(p.button(
                &format!("Switch to {}", s(&a["name"])),
                cx,
                move |p, _, cx| Page::switch(p, json!({"accountId":id}), cx),
            ))
        }
    }
    if p.data["accounts"]["canCreate"] == true {
        b = b.child(p.link("Create an organization", "/new-organization", cx))
    }
    if me.is_some_and(|m| m["founder"] != true) {
        b = b.child(p.confirm("Leave organization", "leave", cx, |p, cx| {
            p.run(
                request!(r::delete_organization_membership()),
                account_delete::removed,
                cx,
            )
        }))
    }
    if org["deletable"] == true {
        b = b.child(p.choose("Delete organization", "delete", cx))
    }
    b
}

fn plan_name(org: &Value) -> Option<String> {
    let named = |name: &str| {
        let mut text = name.to_owned();
        if let Some(initial) = text.get_mut(..1) {
            initial.make_ascii_uppercase()
        }
        text
    };
    match s(&org["plan"]) {
        "" | "unknown" => None,
        plan => Some(match s(&org["licenseType"]) {
            "" => named(plan),
            kind => format!("{} ({})", named(plan), named(kind)),
        }),
    }
}
#[test]
fn plan_is_only_shown_when_known() {
    assert_eq!(plan_name(&json!({"plan":"unknown"})), None);
    assert_eq!(
        plan_name(&json!({"plan":"licensed","licenseType":"commercial"})).as_deref(),
        Some("Licensed (Commercial)")
    );
    assert_eq!(
        plan_name(&json!({"plan":"studio"})).as_deref(),
        Some("Studio")
    );
}
