// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Offer selection and consent to the displayed checkout terms.
use super::*;

pub(super) fn eligible(b: &Value, period: &str, changing: bool) -> Vec<Value> {
    list(&b["offers"])
        .iter()
        .filter(|o| {
            price(o, period, false) > 0
                && !(changing && o["id"] == b["plan"]["id"] && period == s(&b["period"]))
        })
        .cloned()
        .collect()
}
pub(super) fn consent(b: &Value, period: &str, seats: i64) -> Value {
    let today = Local::now().date_naive();
    let offers = eligible(b, period, false)
        .iter()
        .map(|o| {
            json!([
                order(b, o, period, seats),
                facts(b, o, period, seats, today)
            ])
        })
        .collect::<Vec<_>>();
    json!([b["organizationId"], offers])
}
pub(super) fn checkout(
    b: &Value,
    period: &str,
    seats: i64,
    id: &Value,
    seen: &Value,
    ticked: impl Fn(&str) -> bool,
) -> Option<Value> {
    if b["canSubscribe"] != true
        || !matches!(period, "month" | "year")
        || seats < n(&b["people"]).max(1)
        || seats > n(&b["seatsMost"])
        || s(&b["renewals"][period]).trim().is_empty()
        || *seen != consent(b, period, seats)
    {
        return None;
    }
    let o = eligible(b, period, false)
        .into_iter()
        .find(|o| o["id"] == *id)?;
    let mut v = order(b, &o, period, seats);
    if !agreements(&v)
        .iter()
        .all(|(key, _)| ticked(&format!("{key}-{id}")))
    {
        return None;
    }
    v["agreesToRenew"] = json!(true);
    Some(v)
}
pub(super) fn offers(p: &mut Page, b: &Value, changing: bool, cx: &mut Ctx<Page>) -> View {
    let sold: Vec<_> = ["month", "year"]
        .into_iter()
        .filter(|period| !eligible(b, period, false).is_empty())
        .collect();
    if sold.is_empty() {
        return if changing {
            div()
        } else {
            muted(p, "There is no plan on sale right now.")
        };
    }
    let wanted = p
        .choices
        .get("period")
        .cloned()
        .unwrap_or_else(|| p.query("period"));
    let period = if sold.contains(&wanted.as_str()) {
        if wanted == "year" { "year" } else { "month" }
    } else if changing && sold.contains(&s(&b["period"])) && b["period"] == "year" {
        "year"
    } else {
        sold[0]
    };
    let title = if changing {
        "Change your plan"
    } else {
        "Choose a plan"
    };
    let mut top = row()
        .gap(px(12.))
        .justify_between()
        .child(p.heading(title).line_height(px(24.)).flex_none());
    if sold.len() > 1 {
        let all = list(&b["offers"]);
        let saved = off(&all[0]);
        let year = if !saved.is_empty() && all.iter().all(|o| off(o) == saved) {
            format!("Yearly, {saved}")
        } else {
            "Yearly".into()
        };
        let page = cx.weak_entity();
        top = top.child(segmented(
            "bill-period",
            title,
            vec![Segment::from("Monthly"), Segment::from(year.as_str())],
            usize::from(period == "year"),
            SegmentStyle::Default,
            p.p,
            move |i, _, cx| {
                let _ = page.update(cx, |p, cx| {
                    let new = if i == 1 { "year" } else { "month" };
                    if new != period {
                        clear_ticks(p);
                        p.choices.insert("period".into(), new.into());
                        cx.notify()
                    }
                });
            },
        ))
    }
    let mut out = col().gap(px(20.)).child(top);
    let mut seats = seats_now(b);
    let mut valid = true;
    if !changing {
        let people = n(&b["people"]).max(1);
        let hi = n(&b["seatsMost"]);
        let field = number(p, "startSeats", "Seats", people, cx);
        let typed = p.value("startSeats", cx);
        let picked = whole(&typed, people, hi);
        valid = picked.is_some();
        seats = picked.unwrap_or(n(&p.data["kept"]).max(people));
        p.data["kept"] = json!(seats);
        let seen = consent(b, period, seats);
        if seen != p.data["consent"] {
            clear_ticks(p);
            p.data["consent"] = seen
        }
        let help = if !valid && !typed.is_empty() {
            line(wrong(people, hi), 12., 20., 0xe7000b)
        } else {
            small(
                p,
                format!(
                    "One for each user. You are {} now, and can add seats later.",
                    plural(people, "person")
                ),
            )
        };
        let mut fields = row()
            .gap_x(px(12.))
            .gap_y(px(6.))
            .child(line("Seats", 14., 24., p.p.ink).font_weight(FontWeight::SEMIBOLD))
            .child(field)
            .child(
                help.when(p.tight, |d| d.w_full())
                    .when(!p.tight, |d| d.flex_1().min_w(px(256.))),
            );
        if n(&b["invited"]) > 0 {
            fields = fields.child(
                line(
                    join(b, seats),
                    14.,
                    24.,
                    if seats < people + n(&b["invited"]) {
                        if p.dark { 0xfee685 } else { 0x973c00 }
                    } else {
                        p.p.quiet
                    },
                )
                .w_full(),
            )
        }
        out = out.child(fields)
    }
    out = out.child(small(
        p,
        "You connect your own agents, such as Claude Code or Codex; AgentRQ doesn’t include any.",
    ));
    if if changing {
        p.data["payment"]["discounted"] == true
    } else {
        b["promotionCodes"] == true
    } {
        out=out.child(small(p,if changing{"All amounts below are before discounts."}else{"All amounts below are before discounts. You can enter a promotion code on Stripe’s page, which shows what you pay with it."}))
    }
    let mut rows = col().border_t_1().border_color(rgb(p.p.line));
    let shown = eligible(b, period, changing);
    if shown.is_empty() {
        rows = rows.child(
            muted(
                p,
                format!("You have the only plan that is sold {}.", by(period)),
            )
            .py(px(20.))
            .border_b_1()
            .border_color(rgb(p.p.line)),
        )
    }
    for o in shown {
        let amount = price(&o, period, false);
        let name = s(&o["name"]);
        let id = o["id"].clone();
        let mut desc = col()
            .min_w_0()
            .when(!p.tight, |d| d.flex_1())
            .child(heading(p, name.to_owned()));
        if !s(&o["description"]).is_empty() {
            desc = desc.child(muted(p, s(&o["description"]).to_owned()))
        }
        let mut items = col().gap(px(6.)).mt(px(12.));
        for f in features(&o, period, seats) {
            items = items.child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(div().pt(px(4.)).child(ui::icons::icon(
                        r#"<path stroke-width="2" d="M4 12l5 5L20 6"/>"#,
                        16.,
                        p.p.quiet,
                    )))
                    .child(line(f, 14., 24., p.p.ink).flex_1().min_w_0()),
            )
        }
        let mut right = col()
            .when(!p.tight, |d| d.w(px(224.)).text_right().items_end())
            .child(line(money(amount), 24., 32., p.p.ink).font_weight(FontWeight::BLACK))
            .child(small(p, format!("per user {}", each(period))));
        if !changing || seats > 1 {
            right = right.child(line(
                format!(
                    "{} {} for {}",
                    money(amount * seats),
                    each(period),
                    plural(seats, "seat")
                ),
                14.,
                24.,
                p.p.ink,
            ))
        }
        let other = if period == "year" {
            off(&o)
        } else if n(&o["seatYear"]) > 0 {
            format!("or {} per user a year", money(n(&o["seatYear"])))
        } else {
            String::new()
        };
        if !other.is_empty() {
            right = right.child(small(p, other))
        }
        if changing {
            let same = b["plan"]["id"] == id;
            let title = if same {
                format!("Pay for {name} {}?", by(period))
            } else {
                format!("Change to {name}?")
            };
            let label = if same {
                format!("Pay {}", by(period))
            } else {
                format!("Change to {name}")
            };
            let extra = if price(&o, period, true) > 0 {
                room(&o, seats).min(n(&b["extraAgents"]))
            } else {
                0
            };
            let target = json!({"planId":id,"period":period,"extraAgents":extra});
            right = right.child(
                p.button(&label, cx, move |p, _, cx| {
                    change(p, title.clone(), target.clone(), cx)
                })
                .mt(px(12.)),
            )
        }
        let mut item = col()
            .gap(px(16.))
            .py(px(20.))
            .border_b_1()
            .border_color(rgb(p.p.line))
            .child(
                div()
                    .flex()
                    .gap(px(if p.tight { 16. } else { 32. }))
                    .when(p.tight, |d| d.flex_col())
                    .child(desc.child(items))
                    .child(right),
            );
        if !changing {
            let mut costs = col().gap(px(6.));
            for (label, text) in facts(b, &o, period, seats, Local::now().date_naive()) {
                costs = costs.child(
                    div()
                        .flex()
                        .gap(px(if p.tight { 12. } else { 16. }))
                        .child(small(p, label).w(px(84.)).flex_none())
                        .child(line(text, 12., 20., p.p.ink).min_w_0().flex_1().when(
                            matches!(label, "Due today" | "First payment" | "After that"),
                            |d| d.font_weight(FontWeight::SEMIBOLD),
                        )),
                )
            }
            let order = order(b, &o, period, seats);
            let mut terms = col().min_w_0().when(!p.tight, |d| d.flex_1());
            for (key, sentence) in agreements(&order) {
                let link = if key == "agree-terms" {
                    order["terms"]["url"].as_str().map(str::to_owned)
                } else {
                    None
                };
                terms = terms.child(agreement(p, format!("{key}-{id}"), sentence, link, cx));
            }
            let days = trial(b, &o);
            let label = if days > 0 {
                format!("Try it for {}", plural(days, "day"))
            } else {
                format!("Subscribe to {name}")
            };
            let agreed = valid
                && checkout(b, period, seats, &id, &p.data["consent"], |k| {
                    p.checked(k, false)
                })
                .is_some();
            let take = p.action(Action::Primary, !agreed, &label, cx, move |p, _, cx| {
                if p.data["gone"] == true
                    || p.data["confirming"] == true
                    || p.value("startSeats", cx).parse::<i64>().ok() != Some(seats)
                {
                    return;
                }
                let Some(v) = checkout(
                    &p.data["billing"],
                    period,
                    seats,
                    &id,
                    &p.data["consent"],
                    |k| p.checked(k, false),
                ) else {
                    return;
                };
                clear_ticks(p);
                p.data["problem"] = Value::Null;
                p.data["news"] = Value::Null;
                p.run(
                    attempt!(
                        r::post_billing_checkout(&Default::default()).json(&v),
                        "That did not work. Try again."
                    ),
                    hosted,
                    cx,
                )
            });
            item = item.child(
                col().gap(px(12.)).child(costs).child(
                    div()
                        .flex()
                        .when(p.tight, |d| d.flex_col())
                        .when(!p.tight, |d| d.items_end())
                        .gap(px(if p.tight { 12. } else { 32. }))
                        .child(terms)
                        .child(take),
                ),
            )
        }
        rows = rows.child(item)
    }
    let tax = tax(b, &p.data["payment"]);
    let foot = if changing {
        format!(
            "{}You see what it costs before anything changes.",
            if tax.is_empty() {
                String::new()
            } else {
                format!("All prices{tax}. ")
            }
        )
    } else {
        "The prices are in US dollars. If you pay in another currency on Stripe's page, each payment follows the exchange rate of its day.".into()
    };
    out.child(rows).child(small(p, foot))
}
