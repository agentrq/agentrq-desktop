// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Deletion requires the exact phrase and a successful subscription lookup.
use super::account::*;
const PHRASE: &str = "DELETE ALL MY DATA";
pub(super) fn matches(input: &str, expected: &str) -> bool {
    !expected.is_empty() && input == expected
}
// The server closes the current account immediately on deletion or
// departure. Its membership list can only be read before the operation.
fn remaining_account(user: &Value, accounts: &Value) -> String {
    let current = user["accountId"].as_str().unwrap_or(s(&user["id"]));
    list(&accounts["accounts"])
        .iter()
        .map(|a| s(&a["accountId"]))
        .find(|id| !id.is_empty() && *id != current)
        .unwrap_or_default()
        .to_owned()
}

pub(super) fn removed(p: &mut Page, _: Value, cx: &mut Ctx<Page>) {
    p.data["removed"] = json!(remaining_account(&p.data["user"], &p.data["accounts"]));
    resume(p, cx)
}

fn resume(p: &mut Page, cx: &mut Ctx<Page>) {
    // An empty id returns to the personal account or no-organization page.
    let account_id = Some(s(&p.data["removed"]).to_string());
    p.run(
        request!(r::post_auth_refresh_account(
            &r::PostAuthRefreshAccountBody {
                account_id,
                ..Default::default()
            }
        )),
        |p, _, cx| p.reload(cx),
        cx,
    )
}

pub(super) fn recovery(p: &Page, cx: &Ctx<Page>) -> View {
    p.center(
        col()
            .gap(px(12.))
            .child(p.title("This organization is no longer available"))
            .child(p.button("Continue", cx, |p, _, cx| resume(p, cx)))
            .child(p.button("Sign out", cx, |p, _, cx| p.sign_out(cx))),
    )
}

#[test]
fn fallback_skips_the_removed_membership() {
    let accounts = json!({"accounts":[{},{"accountId":"home"},{"accountId":"studio"}]});
    assert_eq!(
        remaining_account(&json!({"id":"home"}), &accounts),
        "studio"
    );
    assert_eq!(
        remaining_account(&json!({"id":"home","accountId":"studio"}), &accounts),
        "home"
    );
    assert_eq!(remaining_account(&json!({"id":"home"}), &Value::Null), "");
}

pub(super) fn render(p: &mut Page, org: Option<&Value>, cx: &mut Ctx<Page>) -> View {
    let name = org.map_or(PHRASE, |o| s(&o["name"])).to_owned();
    let org_id = org.map(|o| s(&o["id"]).to_owned());
    let account = org.is_none();
    let elsewhere = other_accounts(&p.data["user"], &p.data["accounts"]);
    let mut body=col().gap(px(12.)).child(p.heading(if account{"Delete your account?"}else{"Delete this organization?"}))
 .child(p.help(if account{format!("{} workspaces, tasks, messages, files, memories, skills, Pano docs, machines and connections are deleted for good. Agents on your machines that are online stop, and you are signed out everywhere.",if elsewhere.is_empty(){"Your"}else{"Your own"})}else{"This permanently deletes the organization and its data for all members.".into()}));
    if account {
        if !elsewhere.is_empty() {
            body = body.child(p.help(format!(
                "What you wrote or made in {elsewhere} stays there."
            )));
        }
        body=body.child(p.help("Your name, email address and picture are erased too. An anonymous record that an account was deleted stays."));
    }
    if has(&p.data["user"], "stripe") {
        let Some(reply)=p.read("subscriptions",json!({"subscriptions":[{"organizationId":"studio","name":"Studio","standing":"runs","until":"2027-02-01"}]}),request!(r::get_billing_founded()),cx)else{return p.wait(cx)};
        if !reply["subscriptions"].is_array() {
            return body
                .child(p.help("Subscriptions could not be verified."))
                .child(p.button("Try again", cx, |p, _, _| {
                    p.data.as_object_mut().unwrap().remove("subscriptions");
                }))
                .child(p.choose("Close", "", cx));
        }
        for sub in list(&reply["subscriptions"]).iter().filter(|sub| {
            org_id
                .as_ref()
                .is_none_or(|id| sub["organizationId"] == *id)
        }) {
            let id = s(&sub["organizationId"]).to_owned();
            let until = s(&sub["until"]).to_owned();
            body = body.child(p.heading(format!(
                "{} · {} · {until}",
                s(&sub["name"]),
                s(&sub["standing"])
            )));
            if sub["standing"] == "runs" {
                body=body.child(p.help("Deleting now ends this subscription. To keep access until the paid period ends, cancel the subscription instead."))
            .child(p.button("Cancel subscription at period end",cx,move|p,_,cx|{
                p.run(request!(r::post_billing_founded_id_cancel(&id,&Default::default()).json(&json!({"until":until}))),|p,_,_|{p.refresh();p.message="Subscription cancellation scheduled.".into()},cx)
            }))
            }
        }
    }
    body.child(p.field("confirmation", &format!("Type {name} to confirm"), "", cx))
        .child(row().child(p.choose("Close", "", cx)).child(p.action(
            ui::forms::Action::Danger,
            !matches(p.fields["confirmation"].read(cx).value(), &name),
            if account {
                "Delete my account"
            } else {
                "Delete organization"
            },
            cx,
            move |p, _, cx| {
                if !matches(p.fields["confirmation"].read(cx).value(), &name) {
                    p.error = "The confirmation does not match.".into();
                    return;
                }
                if account {
                    p.run(
                        request!(r::delete_account(&r::DeleteAccountBody {
                            confirmation: Some(name.clone()),
                            ..Default::default()
                        })),
                        |p, _, cx| p.sign_out(cx),
                        cx,
                    )
                } else {
                    p.run(
                        request!(r::delete_organization(&r::DeleteRequest {
                            name: Some(name.clone()),
                            ..Default::default()
                        })),
                        removed,
                        cx,
                    )
                }
            },
        )))
}
#[test]
fn exact_confirmation() {
    assert!(matches(PHRASE, PHRASE));
    assert!(!matches("", ""));
    assert!(!matches(" Studio", "Studio"));
    assert!(!matches("studio", "Studio"))
}

fn other_accounts(user: &Value, accounts: &Value) -> String {
    let mut names = list(&accounts["accounts"])
        .iter()
        .filter(|a| a["accountId"] != user["id"] && a["to"].is_null())
        .filter_map(|a| a["name"].as_str())
        .filter(|n| !n.is_empty())
        .collect::<Vec<_>>();
    match names.pop() {
        Some(last) if names.is_empty() => last.into(),
        Some(last) => format!("{} and {last}", names.join(", ")),
        None => String::new(),
    }
}
#[test]
fn deletion_lists_other_memberships_only() {
    let user = json!({"id":"a"});
    assert_eq!(other_accounts(&user, &Value::Null), "");
    let data = json!({"accounts":[{"accountId":"a","name":"Own"},{"accountId":"b","name":"Sky"},{"to":"/new","name":"Create"}]});
    assert_eq!(other_accounts(&user, &data), "Sky");
    assert_eq!(other_accounts(&json!({"id":"c"}), &data), "Own and Sky");
}
