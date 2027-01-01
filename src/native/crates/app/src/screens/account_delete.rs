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
    p.run_then(
        request!(r::post_auth_refresh_account(
            &r::PostAuthRefreshAccountBody {
                account_id,
                ..Default::default()
            }
        )),
        |d, _, _| d.reload_account(),
        |p, _, cx| p.reload(cx),
        cx,
    )
}

/// The rest of [`removed`] for a page that was left meanwhile.
pub(super) fn left(
    p: &Page,
) -> impl FnOnce(&mut crate::Desktop, &Value, &mut Ctx<crate::Desktop>) + use<> {
    let next = remaining_account(&p.data["user"], &p.data["accounts"]);
    move |d, _, cx| d.switch_account(next, cx)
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

pub(super) fn dismiss(p: &mut Page, cx: &mut Ctx<Page>) {
    if p.busy {
        return;
    }
    if p.choices.remove("discard").is_none() && p.choices.remove("skill-delete").is_none() {
        p.data["cancelErrors"] = Value::Null;
        p.set_mode("");
    }
    cx.notify();
}

fn retention(founder: bool) -> String {
    let records = "Billing records and what you agreed to before buying are kept for 7 years, without your name or email address. Stripe keeps the invoices, which have both.";
    if founder {
        format!(
            "A subscription of your deleted organization ends today, without a refund for unused days, except where the law gives you that right. {records}"
        )
    } else {
        records.to_owned()
    }
}

fn subscription_notice(sub: &Value) -> String {
    let day = super::billing::day(&sub["until"]);
    let refund = "There is no refund for unused days, except where the law gives you that right.";
    let trial = sub["trial"] == true;
    match s(&sub["standing"]) {
        "runs" if trial=>format!("If you want, you can go on using the trial until {day}, and pay nothing."),
        "runs"=>format!("{refund} If you want, you can keep your subscription until {day} and use the time you paid for."),
        "canceled" if trial=>format!("Your trial is cancelled. Everything works until {day}, and you pay nothing."),
        "canceled"=>format!("Your subscription is cancelled. Everything works until {day}, and nothing more is charged. {refund}"),
        "late"=>"The last payment of your subscription did not go through, so there is no paid time left to use.".into(),
        "byHand"=>format!("Your subscription was set up in Stripe itself, so it cannot be cancelled here. {refund} To use the time you paid for, ask the people who run this server to cancel it, and delete nothing until then."),
        "elsewhere"=>"Your subscription is in another Stripe account than the one this server uses now, so deleting does not end it. Before you delete, ask the people who run this server to cancel it there, or you may be charged again.".into(),
        _=>"Whether a subscription would end, and until when it is paid for, could not be read.".into()
    }
}

#[test]
fn cancellation_warns_about_unpaid_and_external_subscriptions() {
    for standing in ["runs", "canceled"] {
        let mut sub = json!({"standing":standing,"until":"2027-02-02T12:00:00Z"});
        assert!(subscription_notice(&sub).contains("refund"));
        sub["trial"] = json!(true);
        assert!(!subscription_notice(&sub).contains("refund"));
        assert!(subscription_notice(&sub).contains("nothing"));
    }
    for (standing, warning) in [
        ("late", "did not go through"),
        ("byHand", "cannot be cancelled here"),
        ("elsewhere", "charged again"),
        ("unknown", "could not be read"),
    ] {
        assert!(subscription_notice(&json!({"standing":standing})).contains(warning));
    }
    assert!(retention(true).contains("ends today"));
    assert!(!retention(false).contains("ends today"));
    assert!(retention(false).contains("7 years"));
}

fn subscriptions<'a>(reply: &'a Value, org: Option<&str>) -> Vec<&'a Value> {
    list(&reply["subscriptions"])
        .iter()
        .filter(|v| org.is_none_or(|id| v["organizationId"] == id))
        .collect()
}
fn after(subs: &[&Value]) -> String {
    let days = subs
        .iter()
        .filter_map(|x| x["dataDays"].as_u64())
        .max()
        .unwrap_or(0);
    if days > 0 {
        format!(
            "After that we email you, and your data is deleted {days} days after that email at the earliest. You can delete it yourself at any time before."
        )
    } else {
        "After that your data stays until you delete it.".into()
    }
}
fn group_notice(all: &[&Value], offers: &[Value]) -> String {
    if let [only] = all {
        return subscription_notice(only);
    }
    let paid = all
        .iter()
        .any(|x| x["trial"] != true && !matches!(s(&x["standing"]), "late" | "elsewhere"));
    let keep = if offers.is_empty() {
        "What you delete has these subscriptions:"
    } else if offers.iter().all(|x| x["trial"] == true) {
        "If you want, you can go on using each trial until its date, and pay nothing."
    } else {
        "If you want, you can keep each subscription until its date and use the time you paid for."
    };
    if paid {
        format!(
            "There is no refund for unused days, except where the law gives you that right. {keep}"
        )
    } else {
        keep.into()
    }
}
fn summary(sub: &Value) -> String {
    let day = super::billing::day(&sub["until"]);
    let note=match s(&sub["standing"]) {
        "runs" if sub["trial"]==true=>format!("trial until {day}"),
        "runs"=>format!("paid until {day}"),
        "canceled"=>format!("cancelled, works until {day}"),
        "late"=>"the last payment did not go through, so there is no paid time left to use".into(),
        "byHand"=>"set up in Stripe itself, so ask the people who run this server to cancel it".into(),
        "elsewhere"=>"in another Stripe account, which deleting does not end: ask the people who run this server to cancel it there first, or you may be charged again".into(),
        _=>subscription_notice(sub)
    };
    format!("{}: {note}", s(&sub["name"]))
}
fn cancel_label(offers: &[Value], several: bool) -> String {
    match offers {
        [one] if several => format!("Cancel the subscription of {}", s(&one["name"])),
        [_] => "Cancel the subscription".into(),
        many => format!("Cancel the {} subscriptions", many.len()),
    }
}
async fn cancel_offers(
    api: Api,
    account: String,
    offers: Vec<Value>,
    several: bool,
) -> client::api::Result<Value> {
    let mut errors = Vec::new();
    for sub in offers {
        let body = r::CancelFounded {
            until: Some(s(&sub["until"]).to_owned()),
            ..Default::default()
        };
        let req = r::post_billing_founded_id_cancel(s(&sub["organizationId"]), &body);
        let req = if account.is_empty() {
            req
        } else {
            req.account(&account)
        };
        if let Err(err) = req.send(&api).await {
            let message = explain(err);
            errors.push(if several {
                format!("{}: {message}", s(&sub["name"]))
            } else {
                message
            });
        }
    }
    Ok(json!(errors.join("\n")))
}
#[tokio::test]
async fn cancellation_is_scoped_and_continues_after_partial_failure() {
    use crate::shell::actions::test_server::{TestServer, reply};
    let server = TestServer::start(|req| {
        if req.target.ends_with("/a/cancel") {
            reply("403 Forbidden", &[], r#"{"error":{"message":"Denied"}}"#)
        } else {
            reply("200 OK", &[], r#"{"until":"2027-03-01"}"#)
        }
    })
    .await;
    let data = json!({"subscriptions":[
        {"organizationId":"a","name":"Alpha","standing":"runs","trial":true,"until":"2027-02-01","dataDays":10},
        {"organizationId":"b","name":"Beta","standing":"runs","until":"2027-03-01","dataDays":30},
        {"organizationId":"c","name":"Other","standing":"elsewhere"}]});
    let all = subscriptions(&data, None);
    let one = subscriptions(&data, Some("a"));
    assert_eq!(one.len(), 1);
    assert!(summary(one[0]).contains("Alpha: trial"));
    assert!(summary(all[2]).contains("charged again"));
    assert!(after(&all).contains("30 days"));
    let offers = running(&all);
    assert!(group_notice(&all, &offers).contains("no refund"));
    assert!(!group_notice(&one, &running(&one)).contains("refund"));
    assert_eq!(cancel_label(&offers, true), "Cancel the 2 subscriptions");
    assert_eq!(
        cancel_label(&running(&one), true),
        "Cancel the subscription of Alpha"
    );
    assert_eq!(
        cancel_label(&running(&one), false),
        "Cancel the subscription"
    );
    assert_eq!(
        cancel_offers(Api::new(&server.url).unwrap(), "acct".into(), offers, true)
            .await
            .unwrap(),
        "Alpha: Denied"
    );
    let calls = server.requests();
    assert_eq!(calls.len(), 2);
    assert!(calls[1].target.ends_with("/b/cancel"));
    assert_eq!(
        serde_json::from_slice::<Value>(&calls[1].body).unwrap()["until"],
        "2027-03-01"
    );
}
fn running(all: &[&Value]) -> Vec<Value> {
    all.iter()
        .copied()
        .filter(|x| x["standing"] == "runs")
        .cloned()
        .collect()
}

pub(super) fn render(p: &mut Page, org: Option<&Value>, cx: &mut Ctx<Page>) -> View {
    let name = org.map_or(PHRASE, |o| s(&o["name"])).to_owned();
    let org_id = org.map(|o| s(&o["id"]).to_owned());
    let account = org.is_none();
    let elsewhere = other_accounts(&p.data["user"], &p.data["accounts"]);
    let (title, warning) = if account {
        let whose = if elsewhere.is_empty() {
            "Your"
        } else {
            "Your own"
        };
        (
            "Delete your account?",
            format!(
                "{whose} workspaces, tasks, messages, files, memories, skills, Pano docs, machines and connections are deleted for good. Agents on your machines that are online stop, and you are signed out everywhere."
            ),
        )
    } else {
        ("Delete this organization?", "Its workspaces, tasks, messages, files, memories, skills, Pano docs, machines and connections are deleted for good, agents on its machines that are online stop, and open invitations are taken back.".to_owned())
    };
    let mut body = col().gap(px(12.)).child(warning);
    let prompt =
        ui::confirmation::Confirmation::new(ui::confirmation::Variant::Danger, title, p.p, p.tight);
    if account {
        if !elsewhere.is_empty() {
            body = body.child(p.help(format!(
                "What you wrote or made in {elsewhere} stays there."
            )));
        }
        body=body.child(p.help("Your name, email address and picture are erased too. An anonymous record that an account was deleted stays."));
    }
    let mut close = "Cancel";
    if has(&p.data["user"], "stripe") {
        let founder = !account
            || list(&p.data["accounts"]["accounts"])
                .iter()
                .any(|a| a["founder"] == true);
        body = body.child(p.help(retention(founder)));
        let demo = json!({"subscriptions":[{"organizationId":"studio","name":"Studio","standing":"runs","until":"2027-02-01T12:00:00Z"}]});
        let Some(reply) = p.read(
            "subscriptions",
            demo,
            request!(r::get_billing_founded()),
            cx,
        ) else {
            let footer = prompt.footer().child(p.choose("Cancel", "", cx));
            let body = if p.error.is_empty() {
                body.child(p.help("Looking for a subscription that would end…"))
            } else {
                body.child(p.help("Whether a subscription would end, and until when it is paid for, could not be read."))
                    .child(p.button("Try again",cx,|p,_,_|p.error.clear()))
            };
            return prompt.render(body, footer, cx.listener(|p, _, _, cx| dismiss(p, cx)));
        };
        if !reply["subscriptions"].is_array() {
            let footer = prompt.footer().child(p.choose("Close", "", cx));
            let body = body
                .child(p.help("Subscriptions could not be verified."))
                .child(p.button("Try again", cx, |p, _, _| {
                    p.invalidate("subscriptions");
                }));
            return prompt.render(body, footer, cx.listener(|p, _, _, cx| dismiss(p, cx)));
        }
        let all = subscriptions(&reply, org_id.as_deref());
        let several = all.len() > 1;
        if !all.is_empty() {
            close = "Close";
            let offers = running(&all);
            body = body.child(p.help(group_notice(&all, &offers)));
            if several {
                for sub in &all {
                    body = body.child(p.help(summary(sub)));
                }
            }
            if let Some(first) = offers.first() {
                let waits = if offers.iter().any(|x| x["waits"] == true) {
                    " A change that you planned is taken back first."
                } else {
                    ""
                };
                let until = if offers.len() > 1 {
                    "the date of each".to_owned()
                } else {
                    super::billing::day(&first["until"])
                };
                let after = after(&offers.iter().collect::<Vec<_>>());
                let label = cancel_label(&offers, several);
                body=body.child(row().child(p.heading(label.clone())).child(line("Recommended",10.,15.,p.p.stage).font_weight(gpui::FontWeight::BOLD).px(px(6.)).py(px(2.)).rounded(px(2.)).bg(gpui::rgb(p.p.ink)))).child(p.help(format!("Nothing is charged any more, and everything works until {until}. Nothing is deleted now.{waits} {after}")))
                    .child(p.action(ui::forms::Action::Primary, p.busy, if p.pending_label==Some("cancel") {"Cancelling…"} else {&label},cx,move|p,_,cx|{
                        let offers=offers.clone();
                        p.run(move|api,account|cancel_offers(api,account,offers,several),|p,errors,_|{
                            // Keep the typed confirmation and refetch before offering a retry.
                            p.invalidate("subscriptions");
                            p.data["cancelErrors"]=errors;
                        },cx); if p.busy {p.pending_label=Some("cancel");}
                    }));
            } else {
                let canceled: Vec<_> = all
                    .iter()
                    .copied()
                    .filter(|x| x["standing"] == "canceled")
                    .collect();
                if let Some(first) = canceled.first() {
                    let what = if canceled.len() > 1 { "one" } else { "it" };
                    let place = if !account {
                        "open Billing".into()
                    } else if canceled.len() > 1 {
                        "open Billing in its organization".into()
                    } else {
                        format!("open Billing in {}", s(&first["name"]))
                    };
                    body=body.child(p.help(format!("{} To keep {what} after all, {place} before then and choose Manage subscription.",after(&canceled))));
                }
            }
            body = body.child(p.heading("Delete now"));
        }
        if let Some(message) = p.data["cancelErrors"].as_str().filter(|m| !m.is_empty()) {
            body = body.child(
                gpui::div()
                    .id("cancel-errors")
                    .role(gpui::Role::Alert)
                    .aria_label(message.to_owned())
                    .child(message.to_owned()),
            );
        }
    }
    if !account {
        body = body.child(p.help("You then work in your other organization."));
    }
    let body = body.child(p.field("confirmation", &format!("Type {name} to confirm."), "", cx));
    let footer = prompt
        .footer()
        .child(p.choose(close, "", cx))
        .child(p.action(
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
                    p.run_then(
                        request!(r::delete_account(&r::DeleteAccountBody {
                            confirmation: Some(name.clone()),
                            ..Default::default()
                        })),
                        |d, _, _| d.leave(crate::worker::Command::AccountGone),
                        |p, _, cx| p.account_gone(cx),
                        cx,
                    )
                } else {
                    p.run_then(
                        request!(r::delete_organization(&r::DeleteRequest {
                            name: Some(name.clone()),
                            ..Default::default()
                        })),
                        left(p),
                        removed,
                        cx,
                    )
                }
            },
        ));
    prompt.render(body, footer, cx.listener(|p, _, _, cx| dismiss(p, cx)))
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
