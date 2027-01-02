// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Organization settings. Only an admin can change another member's role.
use super::billing::{ordered, waiting};
use super::{account::*, account_delete, invitation};
use gpui::{FontWeight, div, rgb};
use ui::forms::{Action, Choice, Picked, Select, SelectKind};
fn name(m: &Value) -> &str {
    m["name"]
        .as_str()
        .filter(|v| !v.is_empty())
        .unwrap_or(s(&m["email"]))
}
fn role(v: &Value) -> &'static str {
    if v["role"] == "admin" {
        "Admin"
    } else {
        "Member"
    }
}
fn n(v: &Value) -> i64 {
    v.as_i64().unwrap_or_default()
}
fn capacity(org: &Value) -> (String, String, String) {
    let total = n(&org["people"]);
    let invited = n(&org["invited"]);
    let seats = n(&org["seats"]);
    let people = total - invited;
    let order = ordered(people, invited, n(&org["ordered"]));
    if org["invitePeople"] != true || seats <= 0 || org["seatsUnknown"] == true {
        return (String::new(), String::new(), order);
    }
    let unit = if seats == 1 { "seat" } else { "seats" };
    let taken = if total > seats {
        format!("{total} in or invited, {seats} {unit}")
    } else {
        format!("{total} of {seats} {unit} taken")
    };
    let mut full = waiting(people, invited, seats);
    if full.is_empty() && total >= seats {
        full = if total > seats {
            "There are more people than seats.".into()
        } else if seats == 1 {
            "The only seat is taken.".into()
        } else {
            format!(
                "All {seats} seats are taken{}.",
                if invited > 0 {
                    ", open invitations included"
                } else {
                    ""
                }
            )
        }
    }
    (taken, full, order)
}
fn expires(at: &Value) -> String {
    let days = chrono::DateTime::parse_from_rfc3339(s(at))
        .map(|d| (d.timestamp() - chrono::Utc::now().timestamp() + 86399) / 86400)
        .unwrap_or(0);
    if days > 1 {
        format!("expires in {days} days")
    } else {
        "expires within a day".into()
    }
}
fn suggestion(founder: &Value) -> String {
    let Some(first) = s(&founder["name"]).split_whitespace().next() else {
        return String::new();
    };
    let text = format!("{first}’s organization");
    static RESERVED: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)\p{Cf}|agentrq|\.\p{L}{2}")
            .expect("valid organization name pattern")
    });
    if text.encode_utf16().count() > 60 || RESERVED.is_match(&text) {
        String::new()
    } else {
        text
    }
}
fn invite(p: &mut Page, cx: &mut Ctx<Page>) {
    let email = p.value("email", cx);
    if !email
        .split_once('@')
        .is_some_and(|(u, d)| !u.is_empty() && !d.is_empty() && !d.contains('@'))
        || email.contains(char::is_whitespace)
    {
        p.error = "Enter an email address.".into();
        return;
    }
    let unnamed = p.data["org"]["organization"]["unnamed"] == true;
    let name = p.value("newName", cx);
    if unnamed && (name.is_empty() || name.encode_utf16().count() > 60) {
        p.error = "Enter a name of up to 60 characters.".into();
        return;
    }
    let role = p
        .choices
        .get("inviteRole")
        .cloned()
        .unwrap_or("member".into());
    let body = r::InviteRequest {
        email: Some(email.clone()),
        role: Some(role),
        ..Default::default()
    };
    p.run(
        move |api, _| async move {
            if unnamed
                && r::get_organization()
                    .send(&api)
                    .await?
                    .organization
                    .is_some_and(|o| o.unnamed == Some(true))
            {
                r::put_organization(&r::RenameRequest {
                    name: Some(name),
                    ..Default::default()
                })
                .send(&api)
                .await?;
            }
            Ok(json!(
                r::post_organization_invitations(&body).send(&api).await?
            ))
        },
        move |p, reply, _| sent(p, reply, &email, format!("{email} is invited")),
        cx,
    )
}
fn sent(p: &mut Page, reply: Value, email: &str, said: String) {
    p.refresh();
    if let Some(url) = reply["link"].as_str().filter(|v| !v.is_empty()) {
        p.message.clear();
        p.data["inviteLink"] = json!({"url":url,"email":email,"id":reply["invitation"]["id"]})
    } else {
        p.message = said
    }
}
fn rename(p: &mut Page, cx: &mut Ctx<Page>) {
    let name = p.value("name", cx);
    if name.is_empty() || name.encode_utf16().count() > 60 {
        p.error = "Enter a name of up to 60 characters.".into();
        return;
    }
    p.run(
        request!(r::put_organization(&r::RenameRequest {
            name: Some(name),
            ..Default::default()
        })),
        |p, _, _| {
            p.refresh();
            p.message = "Organization renamed.".into()
        },
        cx,
    )
}
fn ask(p: &mut Page, kind: &str, m: &Value) {
    p.mode = "person-confirm".into();
    p.data["question"] = json!({"kind":kind,"member":m})
}
pub(super) fn cancel(p: &mut Page, _: &mut Ctx<Page>) {
    p.mode.clear();
    p.selects.clear()
}
fn change_role(p: &mut Page, id: &str, role: &str, cx: &mut Ctx<Page>) {
    p.run(
        request!(r::put_organization_members_id(
            id,
            &r::RoleRequest {
                role: Some(role.into()),
                ..Default::default()
            }
        )),
        Page::saved,
        cx,
    )
}
pub(super) fn question(p: &Page, cx: &Ctx<Page>) -> View {
    let q = &p.data["question"];
    let member = &q["member"];
    let id = s(&member["userId"]).to_owned();
    let (title, desc, confirm) = match s(&q["kind"]) {
        "leave" => (
            "Leave this organization?".into(),
            "Your access ends within seconds. What is yours in this organization is kept, closed, and yours again if you are invited and join once more. Public links you created keep working.",
            "Leave",
        ),
        "demote" => (
            "Stop being an admin?".into(),
            "You will no longer invite, remove or change anybody.",
            "Become a member",
        ),
        _ => (
            format!("Remove {}?", name(member)),
            "Their access ends within seconds. What is theirs in this organization is kept, closed, and theirs again if they are invited and join once more. Public links they created keep working.",
            "Remove",
        ),
    };
    ui::confirmation::Confirmation::new(ui::confirmation::Variant::Danger, title, p.p, p.tight)
        .prompt(desc, confirm, p.busy, cx, cancel, move |p, cx| {
            cancel(p, cx);
            match s(&p.data["question"]["kind"]) {
                "leave" => p.run_then(
                    request!(r::delete_organization_membership()),
                    account_delete::left(p),
                    account_delete::removed,
                    cx,
                ),
                "demote" => change_role(p, &id, "member", cx),
                _ => p.run(
                    request!(r::delete_organization_members_id(&id)),
                    Page::saved,
                    cx,
                ),
            }
        })
}
fn roles(p: &mut Page, m: Option<&Value>, cx: &mut Ctx<Page>) -> View {
    let id = m.map(|v| s(&v["userId"])).unwrap_or("").to_owned();
    let key = format!("role-{id}");
    let current = m
        .map(|v| s(&v["role"]))
        .unwrap_or_else(|| p.choices.get("inviteRole").map_or("member", String::as_str));
    let label = m
        .map(|v| format!("Role of {}", name(v)))
        .unwrap_or_else(|| "Role of who you invite".into());
    if !p.selects.contains_key(&key) {
        let items = ["member", "admin"].map(|id| Choice {
            id: id.into(),
            name: if id == "admin" { "Admin" } else { "Member" }.into(),
            detail: String::new(),
        });
        let chooser =
            cx.new(|cx| Select::new(SelectKind::Select, &label, items.into(), current, p.p, cx));
        let member = m.cloned();
        cx.subscribe(&chooser, move |p, _, Picked(role), cx| {
            if p.busy {
                p.selects.clear();
                cx.notify();
                return;
            }
            if let Some(m) = &member {
                if role == "member" && m["userId"] == p.data["user"]["id"] {
                    ask(p, "demote", m)
                } else if m["role"] != *role {
                    change_role(p, &id, role, cx)
                }
                p.selects.clear();
            } else {
                p.choices.insert("inviteRole".into(), role.clone());
            }
            cx.notify()
        })
        .detach();
        p.selects.insert(key.clone(), chooser);
    }
    div()
        .when(m.is_some() || !p.tight, |d| d.w(px(112.)))
        .child(p.selects[&key].clone())
}
fn form(p: &mut Page, founder: &Value, cx: &mut Ctx<Page>) -> View {
    let new = !p.fields.contains_key("email");
    let _ = p.submit_field("email", "Invite by email", "", cx, invite);
    let email = p.fields["email"].clone();
    if new {
        email.update(cx, |e, _| e.placeholder = Some("name@company.com"));
        cx.subscribe(&email, |p, _, event, cx| {
            if matches!(event, ui::editor::EditorEvent::Changed) {
                p.error.clear();
                cx.notify()
            }
        })
        .detach()
    }
    let mut out = col().gap(px(8.));
    if p.data["config"]["signUpsOff"] == true {
        out = out.child(line(
            "This server takes no new accounts. Only people who already have one can join.",
            12.,
            16.,
            p.p.button,
        ))
    }
    let chooser = roles(p, None, cx);
    out = out
        .child(ui::typography::Style::Label.text("Invite by email", p.p))
        .child(
            div()
                .flex()
                .gap(px(8.))
                .when(p.tight, |d| d.flex_col())
                .when(!p.tight, |d| d.items_center())
                .child(div().min_w_0().when(!p.tight, |d| d.flex_1()).child(email))
                .child(chooser)
                .child(p.button("Invite", cx, |p, _, cx| invite(p, cx))),
        );
    if p.data["org"]["organization"]["unnamed"] == true && !p.value("email", cx).is_empty() {
        out = out
            .child(p.submit_field(
                "newName",
                "Name your organization",
                &suggestion(founder),
                cx,
                invite,
            ))
            .child(p.help("Who you invite sees this name."))
    }
    out
}
fn section(p: &Page, label: &str) -> View {
    line(label.to_owned(), 10., 15., p.p.muted).font_weight(FontWeight::BOLD)
}
fn readonly(p: &Page, label: &str, value: String) -> View {
    col()
        .min_w_0()
        .gap(px(8.))
        .child(ui::typography::Style::Label.text(label.to_owned(), p.p))
        .child(
            line(value, 14., 20., p.p.ink)
                .truncate()
                .px(px(12.))
                .py(px(10.))
                .border_1()
                .border_color(rgb(p.p.line))
                .bg(rgb(if p.dark { 0x27272a } else { 0xf9fafb }))
                .rounded(px(8.)),
        )
}
fn demo() -> Value {
    json!({"organization":{"name":"Studio","id":"studio","plan":"Studio","deletable":true,"invitePeople":true,"people":2,"seats":4,"members":[{"userId":"kai","name":"Kai Patel","email":"kai@example.org","role":"admin","founder":true},{"userId":"lee","name":"Sam Lee","email":"sam@example.org","role":"member"}]}})
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let Some(data) = p.read("org", demo(), request!(r::get_organization()), cx) else {
        return p.wait(cx);
    };
    let org = &data["organization"];
    if p.mode == "delete" && org["deletable"] == true {
        let prompt = account_delete::render(p, Some(org), cx);
        p.question.set(Some(("Delete this organization?", prompt)));
    }
    let members = list(&org["members"]);
    let manage = org["invitePeople"] == true || members.len() > 1;
    let admin = manage
        && members
            .iter()
            .any(|m| m["userId"] == p.data["user"]["id"] && m["role"] == "admin");
    let founder = members
        .iter()
        .find(|m| m["founder"] == true)
        .unwrap_or(&Value::Null);
    let closed = p.data["user"]["closed"].is_object();
    let unknown = org["seatsUnknown"] == true;
    let (taken, full, order) = capacity(org);
    let mut grid = div().flex().gap(px(24.)).when(p.small, |d| d.flex_col());
    let name_field = if admin {
        let field = p.submit_field("name", "Organization", s(&org["name"]), cx, rename);
        p.fields["name"].update(cx, |e, _| e.limit_input(60));
        let changed = p.value("name", cx) != s(&org["name"]);
        div()
            .flex()
            .gap(px(8.))
            .items_end()
            .child(field.flex_1())
            .when(changed, |d| {
                d.child(p.button("Save", cx, |p, _, cx| rename(p, cx)))
            })
    } else {
        readonly(p, "Organization", s(&org["name"]).into())
    };
    grid = grid.child(name_field.when(!p.small, |d| d.flex_1()));
    if let Some(plan) = plan_name(org) {
        grid = grid.child(readonly(p, "Plan", plan).when(!p.small, |d| d.flex_1()))
    }
    let mut people = col()
        .border_t_1()
        .border_color(rgb(if p.dark { p.p.line } else { 0xf3f4f6 }))
        .pt(px(24.))
        .gap(px(12.))
        .child(
            row()
                .justify_between()
                .child(section(p, "PEOPLE"))
                .child(p.help(taken)),
        );
    let mut invited = json!({});
    if admin && org["invitePeople"] == true {
        let Some(items) = p.read(
            "invited",
            json!({"invitations":[]}),
            |api, _| async move {
                Ok(r::get_organization_invitations()
                    .send(&api)
                    .await
                    .map(|v| json!(v))
                    .unwrap_or(json!({"unread":true})))
            },
            cx,
        ) else {
            return p.wait(cx);
        };
        invited = items;
        let prompt = |text: &str, label: &str| {
            let path = s(&org["plansUrl"]);
            let path = if path.starts_with("/settings?") || path == "/billing" {
                path
            } else {
                "/billing"
            }
            .to_owned();
            div()
                .flex()
                .gap(px(12.))
                .when(p.tight, |d| d.flex_col())
                .when(!p.tight, |d| d.items_center())
                .child(line(text.to_owned(), 12., 16., p.p.button).when(!p.tight, |d| d.flex_1()))
                .child(
                    p.action(Action::Secondary, false, label, cx, move |p, _, cx| {
                        p.go(&path, cx)
                    }),
                )
        };
        if !order.is_empty() && !closed && !unknown {
            people = people.child(prompt(&order, "Billing"))
        }
        if closed {
            people = people.child(prompt(
                "You need a running plan to invite people.",
                "Billing",
            ))
        } else if unknown {
            people=people.child(prompt("How many seats there are is not known right now, so nobody new can join. Whoever is in stays.","Billing"))
        } else if !full.is_empty() {
            people = people.child(prompt(&full, "Add seats"))
        } else {
            let _ = p.read(
                "config",
                json!({"signUpsOff":true}),
                |api, _| async move { Ok(json!(r::get_auth_config().send(&api).await.ok())) },
                cx,
            );
            people = people.child(form(p, founder, cx))
        }
    } else if !full.is_empty() {
        let admins = members
            .iter()
            .filter(|m| m["role"] == "admin")
            .map(name)
            .collect::<Vec<_>>()
            .join(", ");
        people = people.child(p.help(format!("{full} To add more, ask an admin: {admins}.")))
    }
    let link = &p.data["inviteLink"];
    if let Some(url) = link["url"].as_str() {
        people = people.child(
            col()
                .gap(px(8.))
                .child(p.help(format!(
                    "No email was sent. Share this link with {}. It works once, for that address.",
                    s(&link["email"])
                )))
                .child(
                    row()
                        .child(p.help(url.to_owned()).truncate().flex_1())
                        .child(p.copy("Copy link", url.into(), cx))
                        .child(p.action(Action::Secondary, false, "Done", cx, |p, _, _| {
                            p.data["inviteLink"] = Value::Null
                        })),
                ),
        )
    }
    if invited["unread"] == true {
        people = people.child(line(
            "The open invitations could not be loaded.",
            12.,
            16.,
            0xe7000b,
        ))
    }
    let mut rows = col();
    for (index, m) in members.iter().enumerate() {
        let me = m["userId"] == p.data["user"]["id"];
        let fixed = m["founder"] == true;
        let id = s(&m["userId"]);
        let name = name(m).to_owned();
        let email = s(&m["email"]).to_owned();
        let since = if manage && m["joinedAt"].is_string() {
            format!("Since {}", invitation::day(&m["joinedAt"]))
        } else {
            String::new()
        };
        let mut labels = col().flex_1().min_w_0().child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    p.heading(name.clone())
                        .truncate()
                        .id(format!("name-{id}"))
                        .tooltip(ui::tooltip::title(name)),
                )
                .when(me, |d| {
                    d.child(
                        line("(you)", 11., 16.5, p.p.muted)
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM),
                    )
                }),
        );
        if !s(&m["name"]).is_empty() {
            labels = labels.child(
                line(email.clone(), 11., 16.5, p.p.quiet)
                    .truncate()
                    .id(format!("email-{id}"))
                    .tooltip(ui::tooltip::title(email)),
            )
        }
        if p.tight && !since.is_empty() {
            labels = labels.child(line(since.clone(), 11., 16.5, p.p.quiet))
        }
        let mut controls = div()
            .flex()
            .flex_none()
            .gap(px(12.))
            .items_center()
            .when(p.tight, |d| d.flex_col().items_end().gap(px(4.)));
        if manage && !p.tight {
            controls = controls.child(line(since, 11., 16.5, p.p.quiet).w(px(128.)))
        }
        controls = controls.child(if admin && !fixed {
            roles(p, Some(m), cx)
        } else {
            line(role(m), 11., 16.5, p.p.quiet)
                .font_weight(FontWeight::MEDIUM)
                .when(manage && !p.tight, |d| d.w(px(112.)).px(px(12.)))
        });
        if manage {
            let mut action = div().flex().justify_end().when(!p.tight, |d| d.w(px(56.)));
            if !fixed && (admin || me) {
                let member = m.clone();
                let label = if me { "Leave" } else { "Remove" };
                action = action.child(
                    ui::rows::button(
                        format!("act-{id}"),
                        format!("{label} {}", self::name(m)),
                        p.p,
                        cx.listener(move |p, _, _, cx| {
                            if !p.busy {
                                ask(p, if me { "leave" } else { "remove" }, &member);
                                cx.notify()
                            }
                        }),
                    )
                    .when(!me && !p.tight, |d| {
                        d.opacity(0.)
                            .group_hover("org-person", |d| d.opacity(1.))
                            .focus(|d| d.opacity(1.))
                    })
                    .child(
                        line(
                            label.to_uppercase(),
                            10.,
                            15.,
                            if me { p.p.button } else { 0xe7000b },
                        )
                        .font_weight(FontWeight::BOLD),
                    ),
                )
            }
            controls = controls.child(action)
        }
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .py(px(10.))
                .when(index > 0, |d| d.border_t_1().border_color(rgb(p.p.line)))
                .id(format!("org-person-{id}"))
                .group("org-person")
                .child(p.avatar(m, 24., cx))
                .child(labels)
                .child(controls),
        )
    }
    people = people.child(rows);
    if founder.is_object() && members.len() > 1 {
        people = people.child(p.help(if founder["userId"] == p.data["user"]["id"] {
            "This organization is yours, so you stay its admin and cannot leave it or be removed."
                .into()
        } else {
            format!(
                "The organization is {}’s, who stays its admin and cannot leave it or be removed.",
                name(founder)
            )
        }))
    }
    if !list(&invited["invitations"]).is_empty() {
        people = people.child(section(p, "INVITED").pt(px(12.)))
    }
    for i in list(&invited["invitations"]) {
        let id = s(&i["id"]).to_owned();
        let send = id.clone();
        let email = s(&i["email"]).to_owned();
        let to = email.clone();
        let info = col()
            .min_w_0()
            .when(!p.tight, |d| d.flex_1())
            .child(
                p.heading(email.clone())
                    .truncate()
                    .id(format!("invite-email-{id}"))
                    .tooltip(ui::tooltip::title(email)),
            )
            .child(line(
                format!("{} · {}", role(i), expires(&i["expiresAt"])),
                11.,
                16.5,
                p.p.quiet,
            ));
        let mut actions = row();
        if !closed {
            actions =
                actions.child(
                    p.action(Action::Cancel, false, "Send again", cx, move |p, _, cx| {
                        let to = to.clone();
                        p.run(
                            request!(r::post_organization_invitations_id_send(&send)),
                            move |p, v, _| sent(p, v, &to, format!("Sent again to {to}")),
                            cx,
                        )
                    }),
                )
        }
        actions = actions.child(p.action(
            Action::QuietDanger,
            false,
            "Take back",
            cx,
            move |p, _, cx| {
                p.run(
                    request!(r::delete_organization_invitations_id(&id)),
                    Page::saved,
                    cx,
                )
            },
        ));
        people = people.child(
            div()
                .flex()
                .gap(px(8.))
                .when(p.tight, |d| d.flex_col())
                .when(!p.tight, |d| d.items_center())
                .child(info)
                .child(actions),
        )
    }
    let mut out = col()
        .gap(px(32.))
        .children(move_all::arrival(p, cx))
        .child(grid)
        .child(people)
        .children(move_all::section(p, cx));
    // Incoming answers are in the profile menu and on Billing.
    if !p.demo {
        let _ = invitation::incoming(p, cx);
    }
    if org["deletable"] == true {
        out=out.child(div().flex().when(p.small,|d|d.flex_col()).when(!p.small,|d|d.items_center()).gap(px(24.)).border_1().rounded(px(4.)).border_color(rgb(if p.dark{0x5b292e}else{0xffc9c9})).p(px(24.)).bg(rgb(if p.dark{0x311e21}else{0xfef2f2})).child(col().min_w_0().when(!p.small,|d|d.flex_1()).child(line("Delete Organization",14.,20.,0xe7000b).font_weight(FontWeight::BOLD)).child(line("Permanently delete this organization and all of its data. This action is irreversible. Your account, your sign-in and your other organizations stay. If you want a copy, export your data from Profile first.",11.,16.5,p.p.quiet).mt(px(4.)))).child(p.action(Action::Danger,false,"Delete organization",cx,|p,_,_|p.set_mode("delete"))))
    }
    out
}
#[test]
fn counts_and_suggestions() {
    let mut o = demo()["organization"].clone();
    assert_eq!(capacity(&o).0, "2 of 4 seats taken");
    o["seats"] = json!(2);
    assert_eq!(capacity(&o).1, "All 2 seats are taken.");
    o["people"] = json!(3);
    o["invited"] = json!(2);
    o["ordered"] = json!(2);
    let c = capacity(&o);
    assert!(c.1.contains("first to say yes"));
    assert!(c.2.contains("order"));
    o["seatsUnknown"] = json!(true);
    assert_eq!(capacity(&o).0, "");
    assert_eq!(suggestion(&json!({"name":"Sam Lee"})), "Sam’s organization");
    assert_eq!(suggestion(&json!({"name":"AgentRQ"})), "");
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

#[tokio::test]
async fn workplace_and_team_requests_stay_in_the_selected_account() {
    use crate::shell::actions::test_server::{TestServer, reply};
    use client::api::{Api, Error};
    let server = TestServer::start(|req| {
        assert_eq!(req.header("x-agentrq-page-account"), Some("account"));
        let body = match (req.method.as_str(), req.target.as_str()) {
            ("GET", "/api/v1/organizations") => r#"{"accounts":[{"accountId":"account"}]}"#,
            ("GET", "/api/v1/organization") => r#"{"organization":{"name":"Lab"}}"#,
            ("POST", "/api/v1/organization") => r#"{"accountId":"new"}"#,
            ("PUT", "/api/v1/organization") => r#"{"organization":{"name":"Studio"}}"#,
            ("PUT", "/api/v1/organization/members/m") => {
                r#"{"organization":{"members":[{"userId":"m","role":"admin"}]}}"#
            }
            (
                "DELETE",
                "/api/v1/organization/members/m"
                | "/api/v1/organization/membership"
                | "/api/v1/organization",
            ) => "{}",
            ("GET", "/api/v1/teams") => r#"{"teams":[{"name":"Blue"}]}"#,
            ("POST", "/api/v1/teams") => r#"{"name":"Green"}"#,
            _ => {
                return reply(
                    "403 Forbidden",
                    &[],
                    r#"{"error":{"message":"Admin required"}}"#,
                );
            }
        };
        reply("200 OK", &[], body)
    })
    .await;
    let api = Api::new(&server.url).unwrap().for_account(Some("account"));
    let workplaces = r::get_organizations().send(&api).await.unwrap();
    assert_eq!(
        workplaces.accounts.unwrap()[0].account_id.as_deref(),
        Some("account")
    );
    let org = r::get_organization()
        .send(&api)
        .await
        .unwrap()
        .organization
        .unwrap();
    assert_eq!(org.name.as_deref(), Some("Lab"));
    let new = r::post_organization(&r::CreateRequest {
        name: Some("New".into()),
        ..Default::default()
    })
    .send(&api)
    .await
    .unwrap();
    assert_eq!(new.account_id.as_deref(), Some("new"));
    let renamed = r::put_organization(&r::RenameRequest {
        name: Some("Studio".into()),
        ..Default::default()
    })
    .send(&api)
    .await
    .unwrap();
    assert_eq!(
        renamed.organization.unwrap().name.as_deref(),
        Some("Studio")
    );
    let updated = r::put_organization_members_id(
        "m",
        &r::RoleRequest {
            role: Some("admin".into()),
            ..Default::default()
        },
    )
    .send(&api)
    .await
    .unwrap();
    assert_eq!(
        updated.organization.unwrap().members.unwrap()[0]
            .role
            .as_deref(),
        Some("admin")
    );
    assert_eq!(
        r::get_teams().send(&api).await.unwrap().teams.unwrap()[0]
            .name
            .as_deref(),
        Some("Blue")
    );
    let team = r::post_teams(&r::TeamNameRequest {
        name: Some("Green".into()),
        ..Default::default()
    })
    .send(&api)
    .await
    .unwrap();
    assert_eq!(team.name.as_deref(), Some("Green"));
    assert!(matches!(
        r::delete_organization_members_id("owner").send(&api).await,
        Err(Error::Http(403, _))
    ));
    r::delete_organization_members_id("m")
        .send(&api)
        .await
        .unwrap();
    r::delete_organization_membership()
        .send(&api)
        .await
        .unwrap();
    r::delete_organization(&r::DeleteRequest {
        name: Some("Studio".into()),
        ..Default::default()
    })
    .send(&api)
    .await
    .unwrap();
    let seen = server.requests();
    assert_eq!(seen.len(), 11);
    for (i, expected) in [
        (2, json!({"name":"New"})),
        (3, json!({"name":"Studio"})),
        (4, json!({"role":"admin"})),
        (6, json!({"name":"Green"})),
        (10, json!({"name":"Studio"})),
    ] {
        assert_eq!(
            serde_json::from_slice::<Value>(&seen[i].body).unwrap(),
            expected
        );
    }
}
