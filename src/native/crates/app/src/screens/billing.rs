// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV007 · Only hosted payment and customer pages leave the native panel.
use super::{account::*, no_plan};
fn demo() -> Value {
    json!({"plan":{"name":"Studio","id":1},"seats":4,"people":3,"status":"active","period":"month","billed":true,"hasCustomer":true,"offers":[{"id":1,"name":"Studio","seatMonth":1200,"seatYear":12000,"agentMonth":400,"agentYear":4000,"description":"Shared workspaces and projects"}]})
}
fn hosted(p: &mut Page, v: Value, cx: &mut Ctx<Page>) {
    let url = v["url"]
        .as_str()
        .or(v["payUrl"].as_str())
        .unwrap_or_default();
    if url.is_empty() {
        p.refresh()
    } else {
        p.panel(url, cx)
    }
}
fn price(offer: &Value, period: &str, agent: bool) -> i64 {
    offer[match (period, agent) {
        ("year", true) => "agentYear",
        ("year", false) => "seatYear",
        (_, true) => "agentMonth",
        _ => "seatMonth",
    }]
    .as_i64()
    .unwrap_or_default()
}
fn order(b: &Value, offer: &Value, period: &str, seats: u64) -> Value {
    let mut out = json!({"planId":offer["id"],"period":period,"seats":seats,"seatAmount":price(offer,period,false),"agentAmount":price(offer,period,true),"trialDays":if b["trialUsed"]==true{json!(0)}else{offer["trialDays"].clone()},"planName":offer["name"],"addsTax":b["addsTax"],"terms":b["terms"],"refunds":b["refunds"],"agreesToRenew":true,"renewal":b["renewals"][period],"knowsDeleted":!s(&b["deletedAt"]).is_empty()});
    let told = &offer["promises"][period];
    if told.is_object() {
        for key in ["newPrice", "reminders"] {
            out[key] = told[key].clone()
        }
        let key = match b["british"].as_bool() {
            Some(true) => "remindersBritish",
            Some(false) => "remindersElsewhere",
            None => "reminders",
        };
        out["remindersShown"] = told.get(key).unwrap_or(&told["reminders"]).clone()
    }
    out
}
fn money(cents: i64) -> String {
    format!("\u{24}{:.2}", cents as f64 / 100.)
}
/// What has to be known before an order, as the web lists it.
fn facts(
    b: &Value,
    offer: &Value,
    period: &str,
    seats: u64,
    today: chrono::NaiveDate,
) -> Vec<(&'static str, String)> {
    let cents = seats as i64 * price(offer, period, false);
    let tax = if b["addsTax"] == true {
        " + tax where it applies"
    } else {
        ""
    };
    let amount = format!("{}{tax}", money(cents));
    let days = if b["trialUsed"] == true {
        0
    } else {
        offer["trialDays"].as_u64().unwrap_or_default()
    };
    let monthly = if period == "year" {
        format!(
            " That is about {} a month{}.",
            money((cents + 6) / 12),
            if tax.is_empty() { "" } else { ", before tax" }
        )
    } else {
        String::new()
    };
    let credit = if b["hasCustomer"] == true {
        ", less a credit if you have one"
    } else {
        ""
    };
    let mut out = vec![(
        "Due today",
        if days > 0 {
            "Nothing.".into()
        } else {
            format!("{amount}{credit}.")
        },
    )];
    if days > 0 {
        let first = today + chrono::Days::new(days);
        out.push((
            "First payment",
            format!(
                "On {}, if you start today: {amount}.",
                first.format("%B %-d, %Y")
            ),
        ))
    }
    out.push((
        "After that",
        format!("The same every {period}, until you cancel.{monthly}"),
    ));
    out.push((
        "At least",
        if days > 0 {
            "Nothing, if you cancel before the first payment.".into()
        } else {
            format!("{amount}, if you cancel before the next payment.")
        },
    ));
    out.push((
        "To cancel",
        "Choose Manage subscription on this page, at any time before a payment.".into(),
    ));
    let told = &offer["promises"][period];
    if let Some(price) = told["newPrice"].as_str() {
        out.push(("New price", price.into()))
    }
    let key = match b["british"].as_bool() {
        Some(true) => "remindersBritish",
        Some(false) => "remindersElsewhere",
        None => "reminders",
    };
    if let Some(reminders) = told[key].as_str().or(told["reminders"].as_str()) {
        out.push(("Reminders", reminders.into()))
    }
    out
}
/// Nobody goes on to pay without having ticked each of these.
fn agreements(order: &Value) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if order["terms"].is_object() {
        let version = s(&order["terms"]["version"]);
        out.push((
            "agree-terms",
            format!(
                "I agree to the Terms of Service ({version}). {}",
                s(&order["refunds"])
            )
            .trim_end()
            .to_owned(),
        ))
    }
    out.push((
        "agree-renewal",
        match s(&order["renewal"]) {
            "" => "I agree that the subscription renews until I cancel it.".into(),
            renewal => renewal.into(),
        },
    ));
    out
}
fn agreement(p: &Page, key: &'static str, sentence: String, cx: &mut Ctx<Page>) -> View {
    let on = p.checked(key, false);
    let page = cx.weak_entity();
    gpui::div()
        .flex()
        .items_start()
        .gap(px(4.))
        .child(
            ui::forms::Toggle::CheckBox
                .render(key, "", on, p.p, move |on, _, cx| {
                    let _ = page.update(cx, |p, cx| {
                        p.choices.insert(key.into(), on.to_string());
                        cx.notify()
                    });
                })
                .aria_label(sentence.clone())
                .flex_none(),
        )
        .child(
            line(sentence, 13., 20., p.p.ink)
                .py(px(4.))
                .flex_1()
                .min_w_0(),
        )
}
fn review(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let o = p.data["order"].clone();
    let change = o.get("quote").is_some();
    let mut b = col().gap(px(12.)).child(p.heading("Review your plan"));
    if let Some(q) = o.get("quote") {
        b = b.child(p.help(format!(
                "Due now {} · Recurring {} · From {}",
                money(
                    q["dueTotal"]
                        .as_i64()
                        .or(q["due"].as_i64())
                        .unwrap_or_default()
                ),
                money(
                    q["recurringTotal"]
                        .as_i64()
                        .or(q["recurring"].as_i64())
                        .unwrap_or_default()
                ),
                s(&q["from"])
            )));
        if q["discounted"] == true {
            b = b.child(p.help("A discount applies to this quote."))
        }
    } else {
        b = b.child(p.heading(format!(
            "{} · {} seats · {} per seat per {}",
            s(&o["planName"]),
            o["seats"],
            money(o["seatAmount"].as_i64().unwrap_or_default()),
            s(&o["period"])
        )));
        for fact in list(&p.data["facts"]) {
            b = b.child(p.help(format!("{}: {}", s(&fact[0]), s(&fact[1]))))
        }
        if o["knowsDeleted"] == true {
            b = b.child(p.help("Deleted data cannot be restored."))
        }
        if let Some(url) = o["terms"]["url"].as_str() {
            let url = url.to_owned();
            b = b.child(p.button("Terms of Service", cx, move |p, _, cx| p.panel(&url, cx)))
        }
        for (key, sentence) in agreements(&o) {
            b = b.child(agreement(p, key, sentence, cx))
        }
    }
    let agreed = change || agreements(&o).iter().all(|(key, _)| p.checked(key, false));
    let label = if change {
        "Confirm change".into()
    } else if let Some(days) = o["trialDays"].as_u64().filter(|days| *days > 0) {
        format!("Try it for {days} days")
    } else {
        format!("Subscribe to {}", s(&o["planName"]))
    };
    b.child(p.choose("Cancel", "", cx)).child(p.action(
        ui::forms::Action::Primary,
        !agreed,
        &label,
        cx,
        move |p, _, cx| {
            let o = p.data["order"].clone();
            if change {
                p.run(
                    request!(r::post_billing_change(&Default::default()).json(&o)),
                    hosted,
                    cx,
                )
            } else {
                p.run(
                    request!(r::post_billing_checkout(&Default::default()).json(&o)),
                    hosted,
                    cx,
                )
            }
        },
    ))
}
pub(super) fn panel(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    if p.mode == "review" {
        return review(p, cx);
    }
    let Some(b) = p.read("billing", demo(), request!(r::get_billing()), cx) else {
        return p.wait(cx);
    };
    let mut body = col().gap(px(16.));
    if p.demo {
        body = body.child(p.help("Simulated billing data"))
    }
    body = body
        .child(
            p.title(
                b["plan"]["name"]
                    .as_str()
                    .unwrap_or("No active plan")
                    .to_owned(),
            ),
        )
        .child(p.help(format!(
            "{} · {} seats · {} people",
            s(&b["status"]),
            b["seats"].as_i64().unwrap_or_default(),
            b["people"].as_i64().unwrap_or_default()
        )));
    for (k, label) in [
        ("paidUntil", "Paid until"),
        ("endsAt", "Ends"),
        ("deletesAt", "Data deletion"),
        ("pendingUntil", "Pending until"),
    ] {
        if let Some(date) = b[k].as_str() {
            body = body.child(p.help(format!("{label} · {date}")))
        }
    }
    if b["billed"] == true {
        let Some(payment) = p.read(
            "payment",
            json!({"amount":4200,"discounted":true}),
            request!(r::get_billing_payment()),
            cx,
        ) else {
            return p.wait(cx);
        };
        if let Some(amount) = payment["amount"].as_i64() {
            body = body.child(p.heading(format!(
                "Next payment · {} {}",
                money(amount),
                s(&payment["currency"])
            )))
        }
        if payment["discounted"] == true {
            body = body.child(p.help("There is a discount on your next payment."))
        }
        if payment["onItsWay"] == true {
            body = body.child(p.help("A payment is on its way."))
        }
    }
    let mut actions = row().child(p.button("Look again", cx, |p, _, cx| {
        p.run(
            request!(r::post_billing_refresh()),
            |p, v, _| {
                p.refresh();
                p.data["billing"] = v
            },
            cx,
        )
    }));
    if b["hasCustomer"] == true {
        actions = actions.child(p.button("Manage subscription", cx, |p, _, cx| {
            p.run(request!(r::post_billing_portal()), hosted, cx)
        }))
    }
    if b["next"].is_object() || b["pendingUntil"].is_string() {
        let mut shown = json!({});
        if b["pendingUntil"].is_string() {
            shown["pendingUntil"] = b["pendingUntil"].clone()
        } else {
            for k in ["from", "priceId", "seats", "extraAgents"] {
                shown[k] = b["next"][k].clone()
            }
        }
        actions = actions.child(p.confirm("Take back change", "undo", cx, move |p, cx| {
            p.run(
                request!(r::post_billing_change_undo(&Default::default()).json(&shown)),
                Page::saved,
                cx,
            )
        }))
    }
    body = body.child(actions);
    if b["promotionCodes"] == true {
        body = body.child(p.help("Enter a promotion code at checkout."))
    }
    if b["trialElsewhere"] == true {
        body = body.child(p.help("Your free trial was used in another organization."))
    }
    if b["closed"] == true {
        body = body.child(no_plan::exports(p, cx))
    }
    if b["changing"] == true || b["unknownPrice"] == true || b["seatsUnknown"] == true {
        return body.child(p.help("Check your plan again before making changes."));
    }
    if list(&b["offers"]).is_empty() {
        return body.child(p.help("There is no plan on sale right now."));
    }
    let period = p
        .choices
        .get("period")
        .cloned()
        .unwrap_or_else(|| b["period"].as_str().unwrap_or("month").into());
    let mut options = row();
    for (key, label) in [("month", "Monthly"), ("year", "Yearly")] {
        options = options.child(p.button(
            &format!("{}{label}", if period == key { "✓ " } else { "" }),
            cx,
            move |p, _, _| {
                p.choices.insert("period".into(), key.into());
            },
        ))
    }
    let seats = b["seats"]
        .as_u64()
        .unwrap_or(1)
        .max(b["people"].as_u64().unwrap_or(1))
        .max(1);
    body = body
        .child(options)
        .child(p.field("seats", "Seats", &seats.to_string(), cx));
    if b["billed"] == true {
        body = body.child(p.field(
            "agents",
            "Additional agent connections",
            &b["extraAgents"].as_u64().unwrap_or_default().to_string(),
            cx,
        ))
    }
    for offer in list(&b["offers"]) {
        let amount = price(offer, &period, false);
        let period = period.clone();
        let offer = offer.clone();
        body = body
            .child(p.heading(format!(
                "{} · {} per seat per {period}",
                s(&offer["name"]),
                money(amount)
            )))
            .child(p.help(s(&offer["description"]).to_owned()));
        if b["canSubscribe"] != true && b["billed"] != true {
            continue;
        }
        body=body.child(p.button("Review plan",cx,move|p,_,cx|{
        let Ok(seats)=p.value("seats",cx).parse::<u64>()else{p.error="Enter a seat count.".into();return};
        if seats==0{p.error="At least one seat is required.".into();return}
        if p.data["billing"]["canSubscribe"]==true{
            p.data["order"]=order(&p.data["billing"],&offer,&period,seats);
            p.data["facts"]=json!(facts(&p.data["billing"],&offer,&period,seats,chrono::Local::now().date_naive()));
            // Ticks are for the exact order that stands there.
            p.choices.retain(|k,_|!k.starts_with("agree-"));
            p.mode="review".into()
        }else{
            let Ok(agents)=p.value("agents",cx).parse::<u64>()else{p.error="Enter the number of additional agents.".into();return};
            let mut change=json!({"planId":offer["id"],"period":period,"seats":seats,"extraAgents":agents});
            p.run(request!(r::post_billing_quote(&Default::default()).json(&change)),move|p,quote,_|{change["quote"]=quote;p.data["order"]=change;p.mode="review".into()},cx)
        }
    }))
    }
    body
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    if p.accounts(cx).is_none() {
        return p.wait(cx);
    }
    if p.member() {
        let path = if p.data["user"]["closed"].is_object() {
            "/no-plan"
        } else {
            "/settings?tab=addon-authn-organization"
        };
        let page = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = page.update(cx, |p, cx| p.go(path, cx));
        });
        return p.wait(cx);
    }
    let b = panel(p, cx);
    p.layout(
        "Billing",
        "Your plan and what it costs.",
        p.card().max_w(px(896.)).child(b),
    )
}
#[test]
fn checkout_terms() {
    let b = json!({"trialUsed":true,"british":true,"renewals":{"year":"renew"},"deletedAt":"yesterday"});
    let plan = json!({"seatYear":500,"agentYear":200,"seatMonth":80,"agentMonth":20,"trialDays":7,"promises":{"year":{"remindersBritish":"notice"}}});
    let v = order(&b, &plan, "year", 2);
    assert_eq!(v["remindersShown"], "notice");
    assert_eq!(v["seatAmount"], 500);
    assert_eq!(v["agentAmount"], 200);
    assert_eq!(v["trialDays"], 0);
    assert_eq!(v["knowsDeleted"], true);
    let v = order(&json!({}), &plan, "month", 1);
    assert_eq!(v["trialDays"], 7);
    assert_eq!(v["seatAmount"], 80);
    assert_eq!(v["agentAmount"], 20)
}
#[test]
fn nothing_is_agreed_unseen() {
    let b = json!({"addsTax":true,"british":true,"hasCustomer":true});
    let offer = json!({"seatYear":2400,"seatMonth":300,"trialDays":0,
        "promises":{"year":{"newPrice":"Told first","reminders":"r","remindersBritish":"gb"}}});
    let today = chrono::NaiveDate::from_ymd_opt(2027, 1, 30).unwrap();
    let shown = facts(&b, &offer, "year", 2, today);
    assert_eq!(
        shown[0].1,
        "$48.00 + tax where it applies, less a credit if you have one."
    );
    assert_eq!(
        shown[1].1,
        "The same every year, until you cancel. That is about $4.00 a month, before tax."
    );
    assert_eq!(shown[4], ("New price", "Told first".into()));
    assert_eq!(shown[5], ("Reminders", "gb".into()));
    let trial = json!({"seatMonth":300,"trialDays":3});
    let shown = facts(&json!({}), &trial, "month", 1, today);
    assert_eq!(shown[0].1, "Nothing.");
    assert_eq!(
        shown[1],
        (
            "First payment",
            "On February 2, 2027, if you start today: $3.00.".into()
        )
    );
    assert_eq!(shown.len(), 5);
    let keys = |o: Value| agreements(&o);
    let both = keys(json!({"terms":{"version":"v2"},"refunds":"No refunds.","renewal":"Renews."}));
    assert_eq!(
        both[0].1,
        "I agree to the Terms of Service (v2). No refunds."
    );
    assert_eq!(both[1], ("agree-renewal", "Renews.".into()));
    assert_eq!(keys(json!({})).len(), 1);
}
