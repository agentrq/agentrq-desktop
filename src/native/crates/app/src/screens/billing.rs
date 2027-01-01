// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Billing amounts are quoted in USD cents. A settlement currency is an
//! exchange-rate notice, never a request to relabel those cents.
use super::{account::*, invitation, no_plan};
use chrono::{DateTime, Local};
use gpui::{Focusable, FontWeight, div, rgb};
use ui::forms::{Action, Segment, SegmentStyle, segmented};

mod plan;
#[cfg(test)]
use plan::lines;
use plan::plan;
mod offers;
use offers::offers;
#[cfg(test)]
use offers::{checkout, consent, eligible};

fn n(v: &Value) -> i64 {
    v.as_i64().or_else(|| s(v).parse().ok()).unwrap_or_default()
}
fn count(v: i64) -> String {
    let digits = v.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',')
        }
        out.push(c)
    }
    out
}
fn plural(v: i64, word: &str) -> String {
    let end = if v == 1 {
        word.into()
    } else {
        match word {
            "person" => "people".into(),
            "person is" => "people are".into(),
            "seat is" => "seats are".into(),
            "more seat is" => "more seats are".into(),
            _ => format!("{word}s"),
        }
    };
    format!("{} {end}", count(v))
}
fn money(c: i64) -> String {
    if c % 100 == 0 {
        format!("{}${}", if c < 0 { "-" } else { "" }, count(c / 100))
    } else {
        pays(c, false, "")
    }
}
fn pays(c: i64, taxed: bool, each: &str) -> String {
    format!(
        "{}${}.{:02}{}{}{}",
        if c < 0 { "-" } else { "" },
        count(c / 100),
        c.unsigned_abs() % 100,
        if each.is_empty() { "" } else { " " },
        each,
        if taxed { " + tax" } else { "" }
    )
}
fn each(period: &str) -> &'static str {
    if period == "year" {
        "a year"
    } else {
        "a month"
    }
}
fn by(period: &str) -> &'static str {
    if period == "year" {
        "by the year"
    } else {
        "by the month"
    }
}
fn parsed(v: &Value) -> Option<DateTime<Local>> {
    DateTime::parse_from_rfc3339(s(v))
        .ok()
        .map(|d| d.with_timezone(&Local))
}
pub(super) fn day(v: &Value) -> String {
    parsed(v)
        .map(|d| d.format("%B %-d, %Y").to_string())
        .unwrap_or_default()
}
fn time(v: &Value) -> String {
    parsed(v)
        .map(|d| d.format("%B %-d, %Y at %-I:%M %p").to_string())
        .unwrap_or_default()
}
fn whole(text: &str, lo: i64, hi: i64) -> Option<i64> {
    let t = text.trim();
    if !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse().ok().filter(|x| (lo..=hi).contains(x))
}
fn wrong(lo: i64, hi: i64) -> String {
    format!("Give a whole number from {} to {}.", count(lo), count(hi))
}
fn price(o: &Value, period: &str, agent: bool) -> i64 {
    n(&o[match (period, agent) {
        ("year", true) => "agentYear",
        ("year", false) => "seatYear",
        (_, true) => "agentMonth",
        _ => "seatMonth",
    }])
}
fn off(o: &Value) -> String {
    let (m, y) = (n(&o["seatMonth"]), n(&o["seatYear"]));
    let less = m * 12 - y;
    if m <= 0 || y <= 0 || less <= 0 {
        return String::new();
    }
    format!(
        "{} off",
        if less >= m {
            plural(less / m, "month")
        } else {
            money(less)
        }
    )
}
fn room(o: &Value, seats: i64) -> i64 {
    let a = n(&o["agentsIncluded"]);
    let lim = &o["limits"]["agents"];
    if a == 0 && (lim.is_null() || lim == "unlimited") {
        0
    } else {
        (n(&o["agentsMost"]) - a).max(0) * seats
    }
}
fn kept(o: &Value) -> String {
    let d = &o["limits"]["data"];
    if d == "unlimited" {
        "with no time limit".into()
    } else if n(d) > 0 {
        format!("for {}", plural(n(d), "day"))
    } else {
        String::new()
    }
}
fn features(o: &Value, period: &str, seats: i64) -> Vec<String> {
    let mut f = vec![];
    let a = n(&o["agentsIncluded"]);
    let lim = &o["limits"]["agents"];
    if a > 0 {
        let total = if seats > 1 {
            format!(", {} with {}", count(a * seats), plural(seats, "seat"))
        } else {
            String::new()
        };
        f.push(format!(
            "{} per user{total}",
            plural(a, "active agent connection")
        ))
    } else if lim == "unlimited" {
        f.push("As many active agent connections as you want".into())
    } else if !lim.is_null() {
        f.push(format!(
            "Up to {}",
            plural(n(lim), "active agent connection")
        ))
    }
    if price(o, period, true) > 0 && room(o, 1) > 0 {
        f.push(format!(
            "Additional agent connections for {} {} each",
            money(price(o, period, true)),
            each(period)
        ))
    }
    if !kept(o).is_empty() {
        f.push(format!("Finished tasks are kept {}", kept(o)))
    }
    f
}
fn tax(b: &Value, p: &Value) -> &'static str {
    if p["taxed"] == true {
        " + tax"
    } else if b["addsTax"] == true && (!p.is_object() || p["discounted"] == true) {
        " + tax where it applies"
    } else {
        ""
    }
}
fn join(b: &Value, seats: i64) -> String {
    let invited = n(&b["invited"]);
    let free = (seats - n(&b["people"])).max(0);
    let who = if free >= invited {
        if invited == 1 {
            "they can join.".into()
        } else {
            "all of them can join.".into()
        }
    } else if free > 0 {
        format!("only {} of them can join.", count(free))
    } else {
        "they can’t join yet.".into()
    };
    format!(
        "{} invited. With {} {who}",
        plural(invited, "person is"),
        plural(seats, "seat")
    )
}
pub(super) fn waiting(people: i64, invited: i64, seats: i64) -> String {
    let short = people + invited - seats;
    if invited == 0 || short <= 0 {
        return String::new();
    }
    let free = seats - people;
    let are = plural(invited, "person is");
    let more = plural(short, "more seat is");
    if free <= 0 {
        return format!("{are} invited, and no seat is free: they can’t join yet. {more} needed.");
    }
    format!(
        "{are} invited, and {} free: the first {}to say yes can join. {more} needed for everybody.",
        plural(free, "seat is"),
        if free == 1 {
            String::new()
        } else {
            format!("{} ", count(free))
        }
    )
}
pub(super) fn ordered(people: i64, invited: i64, seats: i64) -> String {
    if seats <= 0 || invited == 0 || people + invited <= seats {
        return String::new();
    }
    format!(
        "An order for {} is open on Stripe’s page. Until it is paid or runs out, no more than {} can be in.",
        plural(seats, "seat"),
        plural(seats, "person")
    )
}
fn trial(b: &Value, o: &Value) -> i64 {
    if b["trialUsed"] == true {
        0
    } else {
        n(&o["trialDays"])
    }
}
// Resolve the local fallback on the request worker, never while drawing an offer.
fn with_region(mut billing: Value) -> Value {
    if billing.is_object() && !billing["british"].is_boolean() {
        let zone = std::env::var("TZ").ok().or_else(|| {
            let path = std::fs::read_link("/etc/localtime").ok()?;
            Some(path.to_str()?.split_once("zoneinfo/")?.1.to_owned())
        });
        if let Some(british) = zone.as_deref().and_then(british_zone) {
            billing["british"] = Value::Bool(british);
        }
    }
    billing
}

fn british_zone(zone: &str) -> Option<bool> {
    match zone.trim_start_matches("Etc/") {
        "" | "UTC" | "UCT" | "GMT" | "GMT+0" | "GMT-0" | "GMT0" | "Universal" | "Zulu"
        | "Greenwich" | "Unknown" | "Atlantic/Reykjavik" => None,
        "Europe/London" | "Europe/Belfast" | "GB" | "GB-Eire" => Some(true),
        _ => Some(false),
    }
}

fn reminder_key(billing: &Value) -> &'static str {
    match billing["british"].as_bool() {
        Some(true) => "remindersBritish",
        Some(false) => "remindersElsewhere",
        None => "reminders",
    }
}

fn order(b: &Value, o: &Value, period: &str, seats: i64) -> Value {
    let mut out = json!({"planId":o["id"],"period":period,"seats":seats,"seatAmount":price(o,period,false),"agentAmount":price(o,period,true),"trialDays":trial(b,o),"planName":o["name"],"addsTax":b["addsTax"],"terms":b["terms"],"refunds":b["refunds"],"renewal":b["renewals"][period],"knowsDeleted":!s(&b["deletedAt"]).is_empty()});
    let told = &o["promises"][period];
    if told.is_object() {
        for key in ["newPrice", "reminders"] {
            out[key] = told[key].clone()
        }
        let key = reminder_key(b);
        out["remindersShown"] = told
            .get(key)
            .filter(|v| !v.is_null())
            .unwrap_or(&told["reminders"])
            .clone()
    }
    out
}
/// What has to be known before an order, as the web lists it.
fn facts(
    b: &Value,
    offer: &Value,
    period: &str,
    seats: i64,
    today: chrono::NaiveDate,
) -> Vec<(&'static str, String)> {
    let cents = seats * price(offer, period, false);
    let tax = if b["addsTax"] == true {
        " + tax where it applies"
    } else {
        ""
    };
    let amount = format!("{}{tax}", pays(cents, false, ""));
    let days = if b["trialUsed"] == true {
        0
    } else {
        offer["trialDays"].as_u64().unwrap_or_default()
    };
    let monthly = if period == "year" {
        format!(
            " That is about {} a month{}.",
            pays((cents + 6) / 12, false, ""),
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
    let key = reminder_key(b);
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
fn agreement(
    p: &Page,
    key: String,
    sentence: String,
    terms: Option<String>,
    cx: &mut Ctx<Page>,
) -> View {
    let on = p.checked(&key, false);
    let page = cx.weak_entity();
    let target = key.clone();
    let words = div()
        .text_size(px(14.))
        .line_height(px(24.))
        .text_color(rgb(p.p.ink))
        .cursor_pointer();
    let words = if let Some(url) = terms
        && let Some(start) = sentence.find("Terms of Service")
    {
        let span = start..start + "Terms of Service".len();
        let ranges = vec![0..span.start, span.clone(), span.end..sentence.len()];
        let style = gpui::HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            underline: Some(gpui::UnderlineStyle {
                thickness: px(1.),
                ..Default::default()
            }),
            ..Default::default()
        };
        let styled = gpui::StyledText::new(sentence.clone()).with_highlights([(span, style)]);
        let link = url.clone();
        let owner = cx.weak_entity();
        words
            .id(format!("terms-{target}"))
            .focusable()
            .tab_stop(true)
            .role(gpui::Role::Link)
            .aria_label("Terms of Service")
            .on_key_down(cx.listener(move |p, e: &gpui::KeyDownEvent, _, cx| {
                if e.keystroke.key == "enter" {
                    p.panel(&link, cx);
                    cx.stop_propagation();
                    cx.notify()
                }
            }))
            .child(
                gpui::InteractiveText::new("billing-terms", styled).on_click(
                    ranges,
                    move |i, _, cx| {
                        let _ = owner.update(cx, |p, cx| {
                            if i == 1 {
                                p.panel(&url, cx)
                            } else if !p.busy {
                                p.choices.insert(target.clone(), (!on).to_string());
                            }
                            cx.notify()
                        });
                    },
                ),
            )
    } else {
        words
            .id(format!("label-{target}"))
            .child(sentence.clone())
            .on_click(cx.listener(move |p, _, _, cx| {
                if !p.busy {
                    p.choices.insert(target.clone(), (!on).to_string());
                    cx.notify()
                }
            }))
    };
    gpui::div()
        .flex()
        .items_start()
        .gap(px(4.))
        .child(
            ui::forms::Toggle::CheckBox
                .render(key.clone(), "", on, p.p, move |on, _, cx| {
                    let _ = page.update(cx, |p, cx| {
                        p.choices.insert(key.clone(), on.to_string());
                        cx.notify()
                    });
                })
                .aria_label(sentence.clone())
                .flex_none(),
        )
        .child(words.py(px(4.)).flex_1().min_w_0())
}
fn subscribed(b: &Value) -> bool {
    matches!(s(&b["status"]), "trial" | "active" | "pastDue" | "unpaid")
}
fn pays_on(b: &Value) -> bool {
    matches!((parsed(&b["paidUntil"]),parsed(&b["endsAt"])),(Some(p),Some(e)) if e>p)
}
fn pays_next(b: &Value) -> bool {
    subscribed(b)
        && b["unknownPrice"] != true
        && b["status"] != "unpaid"
        && b["paidUntil"].is_string()
        && (!b["endsAt"].is_string() || pays_on(b))
}
fn changeable(b: &Value) -> bool {
    matches!(s(&b["status"]), "trial" | "active")
        && b["unknownPrice"] != true
        && b["plan"].is_object()
        && !b["endsAt"].is_string()
        && !b["next"].is_object()
        && !b["pendingUntil"].is_string()
        && b["changing"] != true
}
fn seats_now(b: &Value) -> i64 {
    n(&b["people"]).max(n(&b["seats"]))
}
fn bounds(b: &Value, agents: bool) -> (i64, i64, i64) {
    let people = n(&b["people"]);
    let seats = n(&b["seats"]);
    let extra = n(&b["extraAgents"]);
    if agents {
        (
            extra,
            0,
            extra.max(if n(&b["agentAmount"]) > 0 {
                room(&b["plan"], seats_now(b))
            } else {
                0
            }),
        )
    } else {
        (
            seats,
            people.max(seats.min(people + n(&b["invited"]))),
            n(&b["seatsMost"]),
        )
    }
}
fn change_says(b: &Value, c: &Value, q: &Value, currency: &str) -> Vec<String> {
    let period = s(&c["period"]);
    let rate = pays(
        n(&q["recurring"]),
        q["recurringTaxed"] == true,
        each(period),
    );
    let from = day(&q["from"]);
    let disc = q["discounted"] == true;
    let mut out = vec![];
    if q["atOnce"] == true {
        out.push(if costs(q){format!("It counts at once, and you pay {} now: the new price, less what is left of what you have paid.",due(q))}else{"It counts at once, and you pay nothing now.".into()});
        out.push(format!(
            "From {from} {} {rate}.",
            if disc { "Stripe estimates" } else { "it is" }
        ));
    } else {
        out.push(format!("Until {from} everything stays as it is. From then on {} {rate}. You can take it back until then.",if disc{"Stripe estimates"}else{"you pay"}))
    }
    let seats = n(&q["seats"]);
    let a = n(&b["plan"]["agentsIncluded"]);
    if !c["seats"].is_number() {
        if seats > n(&b["seats"]) {
            out.push(format!(
                "It is for {}, as many as you are people now. You have paid for {} so far.",
                plural(seats, "seat"),
                count(n(&b["seats"]))
            ))
        }
    } else if a > 0 {
        out.push(if n(&b["people"]) > 1 {
            format!(
                "Each user has {} of their own, however many seats there are.",
                plural(a, "active agent connection")
            )
        } else {
            format!(
                "{} {} with {}.",
                plural(seats, "seat"),
                if seats == 1 { "comes" } else { "come" },
                plural(a * seats, "active agent connection")
            )
        })
    }
    if n(&q["invited"]) > 0 && seats < n(&q["people"]) + n(&q["invited"]) {
        out.push(join(q, seats))
    }
    let other = c["planId"] != b["plan"]["id"];
    let old = n(&b["extraAgents"]);
    let extra = n(&c["extraAgents"]);
    let had = plural(old, "additional agent connection");
    if other || period != s(&b["period"]) {
        if old > 0 {
            if extra == 0 {
                out.push(format!(
                    "Your {had} {} not come along: none are sold with it.",
                    if old == 1 { "does" } else { "do" }
                ))
            } else if old > extra {
                out.push(format!(
                    "Of your {had} only {} can come along.",
                    count(extra)
                ))
            } else if other {
                out.push(format!("It comes with your {had}."))
            }
        }
        if n(&q["agentAmount"]) > 0 {
            out.push(format!(
                "An additional agent connection is {} {}{} then.",
                money(n(&q["agentAmount"])),
                each(period),
                if q["recurringTaxed"] == true {
                    " + tax"
                } else {
                    ""
                }
            ))
        }
    }
    if !currency.is_empty() {
        out.push(format!(
            "You pay in {currency}, each time at the exchange rate of that day."
        ))
    }
    if disc {
        out.push("There is a discount on your subscription. One for a single payment is not in this estimate, and once a discount ends you pay more.".into())
    }
    out
}
fn costs(q: &Value) -> bool {
    n(&q["due"]) != 0 || q["dueTaxed"] == true
}
fn due(q: &Value) -> String {
    pays(n(&q["due"]), q["dueTaxed"] == true, "")
}
const OLD: &str = "Stripe could not be asked just now, so this may not be the newest.";
const NOT_YET: &str = "Stripe could not be asked again, so it may not show here yet.";
const UNSURE: &str = "Stripe could not be asked yet. Your change may have been made, and paid. You can change something again once this is clear.";
const WAY: &str = "Your payment is on its way, which can take a few days. Everything works meanwhile, and you get the receipt by email when it has arrived.";
fn failure(e: Error, fallback: &str) -> Value {
    let (status, msg) = match e {
        Error::Http(status, body) if status < 500 => (
            status,
            body["error"]["message"]
                .as_str()
                .unwrap_or(fallback)
                .to_owned(),
        ),
        _ => (0, fallback.into()),
    };
    json!({"failure":msg,"code":status})
}
macro_rules! attempt {
    ($req:expr,$text:expr) => {{
        let call = request!($req);
        move |api, account| async move {
            Ok(call(api, account)
                .await
                .unwrap_or_else(|e| failure(e, $text)))
        }
    }};
}
use attempt;
fn clear_ticks(p: &mut Page) {
    p.choices.retain(|k, _| !k.starts_with("agree-"));
    p.data["consent"] = Value::Null
}
fn show(p: &mut Page, b: Value) {
    clear_ticks(p);
    for (key, k) in [("billSeats", "seats"), ("billExtra", "extraAgents")] {
        if b[k] != p.data["billing"][k] {
            p.fields.remove(key);
            p.choices.remove(key);
        }
    }
    p.data["billing"] = b;
    p.data["payment"] = Value::Null;
    p.data["stale"] = Value::Null;
    p.data["unsure"] = json!(false);
}
fn paid(p: &mut Page) {
    let text = if p.data["billing"]["status"] == "trial" {
        "Your trial has begun.".into()
    } else {
        format!(
            "Thank you. {}",
            if p.data["payment"]["onItsWay"] == true {
                WAY
            } else {
                "Your subscription has begun. You can cancel at any time under Manage subscription."
            }
        )
    };
    p.data["news"] = json!(text);
    p.data["begun"] = json!(true);
    p.data["confirming"] = json!(false);
}
fn payment(p: &mut Page, cx: &mut Ctx<Page>) {
    if !pays_next(&p.data["billing"]) {
        if p.data["confirming"] == true {
            paid(p)
        }
        return;
    }
    p.run(
        attempt!(r::get_billing_payment(), ""),
        |p, v, _| {
            if n(&v["amount"]) != 0
                || ["onItsWay", "taxed", "discounted"]
                    .iter()
                    .any(|&k| v[k] == true)
            {
                p.data["payment"] = v
            }
            if p.data["confirming"] == true {
                paid(p)
            }
        },
        cx,
    )
}
async fn refresh_billing(
    api: Api,
    account: String,
    fallback: &'static str,
) -> client::api::Result<Value> {
    attempt!(r::post_billing_refresh(), fallback)(api, account)
        .await
        .map(with_region)
}

fn confirm_return(p: &mut Page, left: usize, cx: &mut Ctx<Page>) {
    if left == 0 {
        p.data["confirming"] = json!(false);
        p.data["unconfirmed"] = json!(true);
        p.data["news"] = json!(
            "Stripe has not confirmed your subscription yet. If you have paid, look here again in a few minutes. You need not pay again."
        );
        return;
    }
    p.run(
        move |api, account| refresh_billing(api, account, ""),
        move |p, b, cx| {
            if subscribed(&b) {
                show(p, b);
                payment(p, cx);
                return;
            }
            cx.spawn(async move |page, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(2))
                    .await;
                let _ = page.update(cx, |p, cx| {
                    if p.data["confirming"] == true {
                        confirm_return(p, left - 1, cx);
                        cx.notify()
                    }
                });
            })
            .detach();
        },
        cx,
    )
}
fn fresh(p: &mut Page, reason: &'static str, cx: &mut Ctx<Page>) {
    clear_ticks(p);
    p.run(
        move |api, account| refresh_billing(api, account, reason),
        |p, v, cx| {
            if let Some(msg) = v["failure"].as_str() {
                if p.data["unsure"] != true {
                    p.data["stale"] = json!(msg);
                    p.data["unsure"] = json!(msg != OLD)
                }
            } else {
                show(p, v);
                payment(p, cx)
            }
            if p.data["back"] == true
                && p.data["billing"]["canSubscribe"] == true
                && p.data["stale"].is_null()
            {
                p.data["news"] = json!("Nothing was charged.")
            }
            p.data["back"] = Value::Null;
        },
        cx,
    )
}
fn start(p: &mut Page, cx: &mut Ctx<Page>) {
    let org = p.query("organization");
    let back = p.query("checkout");
    let b = &p.data["billing"];
    let elsewhere = !org.is_empty() && b["organizationId"] != org;
    let customer = b["hasCustomer"] == true;
    p.data["started"] = json!(true);
    if back == "done" && !elsewhere {
        p.data["confirming"] = json!(true);
        p.data["news"] = json!(
            "Stripe is confirming your subscription. This page changes by itself, usually within a few seconds."
        );
        confirm_return(p, 15, cx);
        return;
    }
    if elsewhere {
        if back == "done" {
            p.data["news"] = json!(
                "You subscribed for another organization. This page shows the one you work in now."
            )
        } else if back.is_empty() {
            p.data["news"] = json!(
                "This page shows the organization you work in now. Your email was about another one: nothing here changes that one."
            )
        }
    }
    p.data["back"] = json!(back == "back" && !elsewhere);
    if customer {
        fresh(p, OLD, cx)
    } else if p.data["back"] == true && p.data["billing"]["canSubscribe"] == true {
        p.data["news"] = json!("Nothing was charged.")
    }
}
fn hosted(p: &mut Page, v: Value, cx: &mut Ctx<Page>) {
    clear_ticks(p);
    if v["failure"].is_string() {
        p.data["problem"] = v["failure"].clone();
        if v["code"] == 409 {
            fresh(p, OLD, cx)
        }
        return;
    }
    let url = v["url"].as_str().unwrap_or(s(&v["payUrl"]));
    p.panel(url, cx);
    if p.error.is_empty() {
        p.data["gone"] = json!(true)
    }
}
fn undo(p: &mut Page, cx: &mut Ctx<Page>) {
    let b = &p.data["billing"];
    let mut v = json!({});
    if b["pendingUntil"].is_string() {
        v["pendingUntil"] = b["pendingUntil"].clone()
    } else {
        for k in ["from", "priceId", "seats", "extraAgents"] {
            v[k] = b["next"][k].clone()
        }
    }
    p.run(
        attempt!(
            r::post_billing_change_undo(&Default::default()).json(&v),
            "No clear answer came. The change may have been taken back, or not: look at your plan."
        ),
        |p, v, cx| {
            if v["failure"].is_string() {
                hosted(p, v, cx);
                return;
            }
            p.data["news"] = json!("Taken back. Everything stays as it is.");
            fresh(p, NOT_YET, cx)
        },
        cx,
    )
}
pub(super) fn close(p: &mut Page, cx: &mut Ctx<Page>) {
    if p.data["saving"] == true {
        return;
    }
    p.mode.clear();
    p.data["quote"] = Value::Null;
    if p.data["seen"] == "old" {
        fresh(p, OLD, cx)
    } else if p.data["seen"] == "unsure" {
        fresh(p, UNSURE, cx)
    }
}
fn ask(p: &mut Page, cx: &mut Ctx<Page>) {
    let c = &p.data["change"];
    p.run(
        attempt!(
            r::post_billing_quote(&Default::default()).json(c),
            "That did not work. Try again."
        ),
        |p, v, _| {
            if p.mode != "change" {
                return;
            }
            if v["failure"].is_string() {
                p.data["changeError"] = v["failure"].clone();
                if n(&v["code"]) >= 400 && v["code"] != 424 {
                    p.data["seen"] = json!("old")
                }
            } else if v["due"].is_number() && v["recurring"].is_number() && v["from"].is_string() {
                p.data["quote"] = v
            } else {
                p.data["changeError"] = json!("That did not work. Try again.")
            }
        },
        cx,
    )
}
fn change(p: &mut Page, title: String, c: Value, cx: &mut Ctx<Page>) {
    if !changeable(&p.data["billing"]) || p.data["unsure"] == true || p.data["gone"] == true {
        return;
    }
    p.mode = "change".into();
    p.data["changeTitle"] = json!(title);
    p.data["change"] = c;
    for key in ["changeError", "quote", "seen", "news", "problem"] {
        p.data[key] = Value::Null
    }
    ask(p, cx)
}
fn confirm(p: &mut Page, cx: &mut Ctx<Page>) {
    if p.mode != "change" || !p.data["quote"].is_object() || p.busy {
        return;
    }
    let mut c = p.data["change"].clone();
    c["quote"] = p.data["quote"].take();
    let now = c["quote"]["atOnce"] == true;
    p.data["saving"] = json!(true);
    p.data["changeError"] = Value::Null;
    p.run(attempt!(r::post_billing_change(&Default::default()).json(&c),"No clear answer came. The change may have been made, and paid: look at your plan before you try again."),move|p,v,cx|{
 p.data["saving"]=json!(false);
 if v["failure"].is_string(){
 p.data["changeError"]=v["failure"].clone();
 p.data["seen"]=json!(if n(&v["code"])>=400&&v["code"]!=424{"old"}else{"unsure"});
 if v["code"]==409{ask(p,cx)}return}
 p.mode.clear();
 if !s(&v["payUrl"]).is_empty(){hosted(p,v,cx)}else{p.data["news"]=json!(if now{"Your plan is changed."}else{"Your change is planned."});fresh(p,NOT_YET,cx)}
 },cx)
}
pub(super) fn dialog(p: &Page, cx: &Ctx<Page>) -> View {
    let q = &p.data["quote"];
    let saving = p.data["saving"] == true;
    let asking = p.busy && !saving;
    let prompt = ui::confirmation::Confirmation::new(
        ui::confirmation::Variant::Neutral,
        s(&p.data["changeTitle"]).to_owned(),
        p.p,
        p.tight,
    );
    let mut body = col().gap(px(12.));
    if let Some(msg) = p.data["changeError"].as_str() {
        body = body.child(line(msg.to_owned(), 14., 22.75, 0xe7000b))
    }
    if asking {
        body = body.child(line("Asking Stripe what it costs…", 14., 22.75, p.p.quiet))
    }
    if q.is_object() {
        for text in change_says(
            &p.data["billing"],
            &p.data["change"],
            q,
            s(&p.data["payment"]["currency"]),
        ) {
            body = body.child(line(text, 14., 22.75, p.p.quiet).font_weight(FontWeight::MEDIUM))
        }
    }
    let available = q.is_object() || p.busy;
    let mut footer = prompt.footer().child(Action::Cancel.render(
        "close-change",
        if available { "Cancel" } else { "Close" },
        p.p,
        saving,
        cx.listener(|p, _, _, cx| {
            close(p, cx);
            cx.notify()
        }),
    ));
    if available {
        let label = if costs(q) {
            format!("Change and pay {}", due(q))
        } else {
            "Change".into()
        };
        footer = footer.child(Action::Primary.render(
            "confirm-quote",
            &label,
            p.p,
            !q.is_object() || p.busy,
            cx.listener(|p, _, _, cx| {
                confirm(p, cx);
                cx.notify()
            }),
        ))
    }
    prompt.render(
        body,
        footer,
        cx.listener(|p, _, _, cx| {
            close(p, cx);
            cx.notify()
        }),
    )
}
fn number(p: &mut Page, key: &'static str, label: &str, initial: i64, cx: &mut Ctx<Page>) -> View {
    let new = !p.fields.contains_key(key);
    let _ = p.field(key, label, &initial.to_string(), cx);
    let editor = p.fields[key].clone();
    if new {
        cx.subscribe(&editor, move |p, e, event, cx| {
            if p.fields.get(key) != Some(&e) {
                return;
            }
            match event {
                ui::editor::EditorEvent::Changed => {
                    if key == "startSeats" {
                        clear_ticks(p)
                    }
                    cx.notify()
                }
                ui::editor::EditorEvent::Submit(_) if !p.busy && key != "startSeats" => {
                    ask_amount(p, key, cx);
                    cx.notify()
                }
                _ => {}
            }
        })
        .detach()
    }
    div().w(px(112.)).flex_none().child(editor)
}
fn ask_amount(p: &mut Page, key: &str, cx: &mut Ctx<Page>) {
    let agents = key == "billExtra";
    let b = &p.data["billing"];
    let (now, lo, hi) = bounds(b, agents);
    let text = p.value(key, cx);
    let Some(v) = whole(&text, lo, hi) else {
        let mut why = wrong(lo, hi);
        if whole(&text, 0, lo - 1).is_some() && n(&b["invited"]) > 0 {
            why += &format!(
                " {} held by open invitations: take them back under Organization to have fewer.",
                plural(n(&b["invited"]), "seat is")
            )
        }
        p.choices.insert(key.into(), why);
        return;
    };
    p.choices.remove(key);
    if v == now {
        return;
    }
    let mut c =
        json!({"planId":b["plan"]["id"],"period":b["period"],"extraAgents":b["extraAgents"]});
    c[if agents { "extraAgents" } else { "seats" }] = json!(v);
    let title = if agents && v == 0 {
        "Go on without additional agent connections?".into()
    } else {
        format!(
            "Change to {}?",
            plural(
                v,
                if agents {
                    "additional agent connection"
                } else {
                    "seat"
                }
            )
        )
    };
    change(p, title, c, cx)
}
fn amounts(p: &mut Page, b: &Value, cx: &mut Ctx<Page>) -> View {
    let most = bounds(b, true).2;
    let tax = tax(b, &p.data["payment"]);
    let per = each(s(&b["period"]));
    let included = n(&b["plan"]["agentsIncluded"]);
    let mut forms = div()
        .flex()
        .gap(px(if p.tight { 24. } else { 32. }))
        .when(p.tight, |d| d.flex_col());
    for (key, label, agents) in [
        ("billSeats", "Seats", false),
        ("billExtra", "Additional agent connections", true),
    ] {
        if agents && most == 0 {
            break;
        }
        let now = bounds(b, agents).0;
        let field = number(p, key, label, now, cx);
        let why = if agents {
            format!(
                "Each is {} {per}{tax}, on top of those that come with the seats.",
                money(n(&b["agentAmount"]))
            )
        } else {
            format!(
                "Each is {} {per}{tax}{}. Each user needs one{}.",
                money(n(&b["seatAmount"])),
                if included > 0 {
                    format!(", with {}", plural(included, "active agent connection"))
                } else {
                    String::new()
                },
                if n(&b["invited"]) > 0 {
                    ", and each open invitation holds one"
                } else {
                    ""
                }
            )
        };
        let help = if let Some(msg) = p.choices.get(key) {
            line(msg.clone(), 12., 20., 0xe7000b)
        } else {
            small(p, why)
        };
        forms = forms.child(
            col()
                .when(!p.tight, |d| d.flex_1())
                .min_w_0()
                .child(line(label, 14., 24., p.p.ink).font_weight(FontWeight::SEMIBOLD))
                .child(help.flex_grow(1.))
                .child(
                    row()
                        .gap(px(12.))
                        .mt(px(8.))
                        .child(field)
                        .when(!agents, |d| d.child(muted(p, "seats")))
                        .child(p.action(
                            Action::Primary,
                            p.value(key, cx) == now.to_string(),
                            "Change",
                            cx,
                            move |p, _, cx| ask_amount(p, key, cx),
                        )),
                ),
        )
    }
    let desc = if b["status"] == "trial" {
        "A change counts at once, and nothing is paid before the trial is over."
    } else {
        "More count at once, and you pay for the rest of this period. Fewer count from the next payment on."
    };
    col()
        .child(
            p.heading(if most > 0 {
                "Seats and additional agent connections"
            } else {
                "Seats"
            })
            .line_height(px(24.)),
        )
        .child(small(
            p,
            format!("{desc} You see what it costs before anything changes."),
        ))
        .child(forms.mt(px(20.)))
}
fn small(p: &Page, t: impl Into<gpui::SharedString>) -> View {
    line(t, 12., 20., p.p.quiet)
}
fn muted(p: &Page, t: impl Into<gpui::SharedString>) -> View {
    line(t, 14., 24., p.p.quiet)
}
fn heading(p: &Page, t: impl Into<gpui::SharedString>) -> View {
    line(t, 16., 28., p.p.ink).font_weight(FontWeight::SEMIBOLD)
}
fn demo(start: bool) -> Value {
    let o = json!({"id":1,"name":"Studio","seatMonth":1200,"seatYear":12000,"agentMonth":400,"agentYear":4000,"agentsIncluded":2,"agentsMost":10,"description":"Shared workspaces and projects","limits":{"data":"90"}});
    if start {
        return json!({"status":"none","canSubscribe":true,"people":2,"seatsMost":100,"offers":[o],"terms":{"url":"https://example.org/terms","version":"1.0"},"refunds":"No refunds.","renewals":{"month":"I agree to automatic monthly renewal.","year":"I agree to automatic yearly renewal."}});
    }
    json!({"plan":o,"seats":4,"people":3,"seatsMost":100,"status":"active","period":"month","billed":true,"hasCustomer":true,"seatAmount":1200,"agentAmount":400,"extraAgents":0,"paidUntil":"2027-02-01T12:00:00Z","offers":[o]})
}
async fn load_billing(api: Api, account: String) -> client::api::Result<Value> {
    // Invitations are optional and must not keep a plan from loading.
    let invitations =
        request!(r::get_incoming_organization_invitations())(api.clone(), account.clone());
    let bill = request!(r::get_billing())(api, account);
    let (billing, incoming) = tokio::join!(
        bill,
        tokio::time::timeout(std::time::Duration::from_secs(2), invitations)
    );
    let billing = billing
        .map(with_region)
        .unwrap_or_else(|e| failure(e, "Your plan could not be loaded."));
    let incoming = incoming.ok().and_then(client::api::Result::ok);
    Ok(json!({"billing": billing, "incoming": incoming}))
}

pub(super) fn panel(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    if p.demo {
        if p.data.get("billing").is_none() {
            p.data["billing"] = demo(p.query("demo") == "offer");
            p.data["payment"] = json!({"amount":4200,"discounted":true,"currency":"EUR"});
            p.data["incoming"] = if p.query("demo") == "waiting" {
                json!({"invitations":[{"id":"1","invitedByName":"Sam Lee","organizationName":"Design","role":"member","email":"kai@example.org","expiresAt":"2027-01-07"}]})
            } else {
                json!({"invitations":[]})
            };
            if p.query("demo") == "quote" {
                number(p, "billSeats", "Seats", 4, cx);
                p.fields["billSeats"].update(cx, |e, cx| e.set_value("5", cx));
                ask_amount(p, "billSeats", cx);
                p.message.clear();
                p.data["quote"] = json!({"atOnce":true,"due":875,"dueTotal":920,"recurring":6000,"recurringTotal":6300,"from":"2027-02-01T12:00:00Z","revision":12});
            }
        }
    } else if p.data.get("billing").is_none() {
        if !p.busy && p.error.is_empty() {
            p.run(
                load_billing,
                |p, mut value, _| {
                    p.data["billing"] = value["billing"].take();
                    if value["incoming"].is_object() {
                        p.data["incoming"] = value["incoming"].take();
                    }
                },
                cx,
            )
        }
        return p.wait(cx);
    }
    let b = p.data["billing"].clone();
    let mut out = col().gap(px(32.));
    let invites = list(&p.data["incoming"]["invitations"]);
    if !invites.is_empty() {
        let mut info = col()
            .gap(px(8.))
            .min_w_0()
            .when(!p.tight, |d| d.flex_1())
            .child(line(
                if invites.len() == 1 {
                    "You are invited to join an organization."
                } else {
                    "You are invited to join organizations."
                },
                12.,
                20.,
                p.p.ink,
            ));
        for i in invites {
            info = info.child(invitation::summary(p, i))
        }
        out = out.child(
            div()
                .flex()
                .when(p.tight, |d| d.flex_col())
                .when(!p.tight, |d| d.items_center())
                .gap(px(12.))
                .border_1()
                .border_color(rgb(p.p.line))
                .rounded(px(4.))
                .p(px(12.))
                .bg(rgb(if p.dark { 0x202023 } else { 0xf9fafb }))
                .child(info)
                .child(
                    Action::Secondary
                        .render(
                            "answer-invitations",
                            "Answer",
                            p.p,
                            p.busy,
                            cx.listener(|p, _, _, cx| {
                                if !p.busy {
                                    p.go("/organization-invitation?list=1", cx);
                                    cx.notify();
                                }
                            }),
                        )
                        .when(p.tight, |d| d.w_full()),
                ),
        )
    }
    if let Some(msg) = b["failure"].as_str() {
        if b["code"] == 403 {
            return out.child(muted(p,msg.to_owned())).when(!p.query("organization").is_empty(),|d|d.child(muted(p,"You were sent here for one of your organizations, which may be another one than you work in now.")));
        }
        return out
            .child(line(msg.to_owned(), 14., 24., 0xe7000b))
            .child(
                p.action(Action::Secondary, false, "Try again", cx, |p, _, _| {
                    p.invalidate("billing");
                }),
            );
    }
    if !p.demo && p.data["started"] != true {
        start(p, cx)
    }
    if p.data["returned"] == true && !p.busy {
        p.data["returned"] = Value::Null;
        fresh(p, OLD, cx)
    }
    if p.data["gone"] == true {
        return out.child(
            p.action(Action::Secondary, false, "Look again", cx, |p, _, cx| {
                p.data["gone"] = Value::Null;
                fresh(p, OLD, cx)
            }),
        );
    }
    let can = changeable(&b) && p.data["unsure"] != true;
    out = out.child(plan(p, &b, can, cx));
    if p.data["confirming"] == true {
        return out;
    }
    if b["closed"] == true && b["deletedAt"].is_null() {
        out = out.child(no_plan::exports(p, cx))
    }
    if can {
        out = out.child(amounts(p, &b, cx))
    }
    if b["canSubscribe"] == true
        && b["trialElsewhere"] == true
        && list(&b["offers"]).iter().any(|o| n(&o["trialDays"]) > 0)
    {
        out=out.child(muted(p,"The free trial is one for each user, and yours went to another organization, or a page for it is open there. This one subscribes without it."))
    }
    if can || b["canSubscribe"] == true {
        out = out.child(offers(p, &b, can, cx))
    }
    out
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
#[tokio::test]
async fn billing_load_and_refresh_keep_the_region_when_invitations_fail() {
    use crate::shell::actions::test_server::{TestServer, reply};
    let server = TestServer::start(|req| match req.target.as_str() {
        "/api/v1/billing" => reply("200 OK", &[], r#"{"british":true}"#),
        "/api/v1/billing/refresh" => reply("200 OK", &[], r#"{"british":false}"#),
        "/api/v1/organization-invitations" => reply("403 Forbidden", &[], "{}"),
        other => panic!("unexpected request to {other}"),
    })
    .await;
    let api = Api::new(&server.url).unwrap();
    let first = load_billing(api.clone(), String::new()).await.unwrap();
    assert_eq!(first["billing"]["british"], true);
    assert!(first["incoming"].is_null());
    let fresh = refresh_billing(api, String::new(), "failed").await.unwrap();
    assert_eq!(fresh["british"], false);
}

#[test]
fn renewal_reminders_prefer_an_explicit_region() {
    for (region, key) in [(true, "remindersBritish"), (false, "remindersElsewhere")] {
        assert_eq!(reminder_key(&with_region(json!({"british":region}))), key);
    }
    assert_eq!(reminder_key(&json!({})), "reminders");
    assert_eq!(british_zone("Etc/UTC"), None);
    assert_eq!(british_zone("Europe/London"), Some(true));
    assert_eq!(british_zone("Asia/Tokyo"), Some(false));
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
#[test]
fn consent_covers_only_the_exact_displayed_offer() {
    let mut b = demo(true);
    let seen = consent(&b, "month", 2);
    let id = json!(1);
    let submit = |b: &Value, period: &str, seats: i64, terms: bool, renew: bool| {
        checkout(b, period, seats, &id, &seen, |k| match k {
            "agree-terms-1" => terms,
            "agree-renewal-1" => renew,
            _ => false,
        })
    };
    for (t, r) in [(false, false), (true, false), (false, true)] {
        assert_eq!(submit(&b, "month", 2, t, r), None)
    }
    let v = submit(&b, "month", 2, true, true).unwrap();
    assert_eq!(v["agreesToRenew"], true);
    assert_eq!(v["seatAmount"], 1200);
    for (p, k) in [("month", 1), ("month", 3), ("year", 2), ("other", 2)] {
        assert_eq!(submit(&b, p, k, true, true), None)
    }
    for path in [
        "/terms/version",
        "/renewals/month",
        "/offers/0/name",
        "/refunds",
    ] {
        let mut changed = b.clone();
        *changed.pointer_mut(path).unwrap() = json!("different");
        assert_eq!(submit(&changed, "month", 2, true, true), None)
    }
    b["offers"][0]["seatMonth"] = json!(1);
    assert_eq!(submit(&b, "month", 2, true, true), None);
    b["terms"] = Value::Null;
    assert!(
        checkout(&b, "year", 2, &id, &consent(&b, "year", 2), |k| k
            == "agree-renewal-1")
        .is_some()
    );
}
#[test]
fn quotes_show_server_cents_and_currency() {
    let b = demo(false);
    let q = json!({"due":501,"dueTotal":601,"dueTaxed":true,"recurring":4800,"recurringTaxed":true,"atOnce":true,"from":"2027-02-01T12:00:00Z","seats":5,"discounted":true});
    let c = json!({"period":"month","planId":1,"seats":5});
    let text = change_says(&b, &c, &q, "EUR").join(" ");
    for word in ["$5.01 + tax now", "$48.00 a month + tax", "EUR", "discount"] {
        assert!(text.contains(word), "{text}")
    }
    assert!(!text.contains("6.01"));
    assert_eq!(due(&q), "$5.01 + tax");
    assert_eq!(money(125000), "$1,250");
    assert_eq!(money(125001), "$1,250.01");
    assert_eq!(off(&b["plan"]), "2 months off");
    assert!(eligible(&b, "month", true).is_empty());
    assert_eq!(eligible(&b, "year", true).len(), 1);
    assert!(pays_next(&b));
    assert!(changeable(&b));
    assert_eq!(bounds(&b, true), (0, 0, 32));
    assert!(
        lines(&b, &json!({"amount":2199,"currency":"CAD"}))[0]
            .2
            .contains("CAD")
    );
    assert_eq!(whole(" 02 ", 2, 4), Some(2));
    for s in ["1", "+2", "2.0", "5", "", "-1"] {
        assert_eq!(whole(s, 2, 4), None)
    }
}

#[tokio::test]
async fn scripted_checkout_and_requoted_change() {
    use std::io::{Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let api = Api::new(&format!("http://{}", server.local_addr().unwrap())).unwrap();
    let task = std::thread::spawn(move || {
        for (path, status, response) in [
            (
                "checkout",
                "200 OK",
                json!({"url":"https://example.invalid/test"}),
            ),
            (
                "quote",
                "200 OK",
                json!({"atOnce":true,"due":875,"dueTotal":920,"dueTaxed":true,"recurring":1000,"recurringTotal":1050,"revision":12,"from":"2027-02-01T12:00:00Z"}),
            ),
            (
                "change",
                "409 Conflict",
                json!({"error":{"message":"Price changed"}}),
            ),
            (
                "quote",
                "200 OK",
                json!({"due":900,"dueTotal":945,"revision":13}),
            ),
        ] {
            let (mut stream, _) = server.accept().unwrap();
            let mut buf = Vec::new();
            loop {
                let mut block = [0; 2048];
                let read = stream.read(&mut block).unwrap();
                assert_ne!(read, 0);
                buf.extend_from_slice(&block[..read]);
                if let Some((head, body)) = String::from_utf8_lossy(&buf).split_once("\r\n\r\n")
                    && let Ok(v) = serde_json::from_str::<Value>(body)
                {
                    assert!(head.starts_with(&format!("POST /api/v1/billing/{path} ")));
                    if path == "checkout" {
                        assert_eq!(v["agreesToRenew"], true);
                        assert_eq!(v["terms"]["version"], "1.0");
                        assert_eq!(n(&v["seatAmount"]) * n(&v["seats"]), 2400)
                    }
                    if path == "change" {
                        assert_eq!(v["quote"]["dueTotal"], 920);
                        assert_eq!(v["quote"]["recurringTotal"], 1050);
                        assert_eq!(v["quote"]["revision"], 12)
                    }
                    break;
                }
            }
            write!(stream,"HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{response}",response.to_string().len()).unwrap();
        }
    });
    let b = demo(true);
    let order = checkout(&b, "month", 2, &json!(1), &consent(&b, "month", 2), |_| {
        true
    })
    .unwrap();
    let reply = r::post_billing_checkout(&Default::default())
        .json(&order)
        .send(&api)
        .await
        .unwrap();
    assert_eq!(reply.url.as_deref(), Some("https://example.invalid/test"));
    let mut c = json!({"planId":1,"period":"year","extraAgents":0});
    let quote = || {
        r::post_billing_quote(&Default::default())
            .json(&json!({"planId":1,"period":"year","extraAgents":0}))
    };
    c["quote"] = serde_json::to_value(quote().send(&api).await.unwrap()).unwrap();
    assert_eq!(due(&c["quote"]), "$8.75 + tax");
    let result = attempt!(
        r::post_billing_change(&Default::default()).json(&c),
        "failed"
    )(api.clone(), String::new())
    .await;
    let v: client::api::Result<Value> = result;
    assert_eq!(v.unwrap()["code"], 409);
    let q = quote().send(&api).await.unwrap();
    assert_eq!(q.revision, Some(13));
    task.join().unwrap();
}
