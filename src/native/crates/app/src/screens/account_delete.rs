// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Deletion requires the exact phrase and a successful subscription lookup.
use super::account::*;
const PHRASE: &str = "DELETE ALL MY DATA";
pub(super) fn matches(input: &str, expected: &str) -> bool {
    !expected.is_empty() && input == expected
}
// A removed organization is no longer a valid page account. Query the
// remaining memberships unbound and move this session to the first one.
// If either read fails, re-identifying still reaches the recovery page.
pub(super) async fn switch_after_removal(api: Api) -> client::api::Result<()> {
    let api = api.for_account(None);
    let accounts = r::get_organizations().send(&api).await?;
    if let Some(id) = accounts
        .accounts
        .unwrap_or_default()
        .into_iter()
        .filter_map(|a| a.account_id)
        .find(|id| !id.is_empty())
    {
        r::post_auth_refresh_account(&r::PostAuthRefreshAccountBody {
            account_id: Some(id),
            ..Default::default()
        })
        .send(&api)
        .await?;
    }
    Ok(())
}

pub(super) fn render(p: &mut Page, org: Option<&Value>, cx: &mut Ctx<Page>) -> View {
    let name = org.map_or(PHRASE, |o| s(&o["name"])).to_owned();
    let org_id = org.map(|o| s(&o["id"]).to_owned());
    let account = org.is_none();
    let mut body=col().gap(px(12.)).child(p.heading(if account{"Delete your account?"}else{"Delete this organization?"}))
 .child(p.help(if account{"Your workspaces, tasks, messages, files, memories, skills, Pano docs, machines and connections are deleted for good. Agents on your machines that are online stop, and you are signed out everywhere."}else{"This permanently deletes the organization and its data for all members."}));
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
        .child(row().child(p.choose("Close", "", cx)).child(p.button(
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
                        {
                            let delete = request!(r::delete_organization(&r::DeleteRequest {
                                name: Some(name.clone()),
                                ..Default::default()
                            }));
                            move |api: Api, account| async move {
                                delete(api.clone(), account).await?;
                                let _ = switch_after_removal(api).await;
                                Ok(Value::Null)
                            }
                        },
                        |p, _, cx| p.reload(cx),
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
