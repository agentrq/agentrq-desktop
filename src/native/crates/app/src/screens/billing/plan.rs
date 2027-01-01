// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Current subscription, upcoming charges and plan actions.
use super::*;

fn plan_title(name: &str) -> String {
    if name
        .split_whitespace()
        .next_back()
        .is_some_and(|w| w.eq_ignore_ascii_case("plan"))
    {
        name.into()
    } else {
        format!("{name} plan")
    }
}
fn called(name: &str) -> String {
    let lower = name.to_lowercase();
    let mut words = lower.split_whitespace().collect::<Vec<_>>();
    if words.last() == Some(&"plan") {
        words.pop();
    }
    if words.len() > 2
        || words.contains(&"plan")
        || matches!(
            words.first(),
            Some(&("a" | "an" | "the" | "my" | "our" | "your"))
        )
    {
        format!("plan \"{name}\"")
    } else {
        plan_title(name)
    }
}
fn headline(b: &Value) -> (String, String) {
    if b["unknownPrice"] == true {
        return("A subscription made in Stripe".into(),"It is none of the plans here, and can only be changed in Stripe. Everything works as before.".into());
    }
    let status = s(&b["status"]);
    let name = b["plan"]["name"].as_str();
    let title = plan_title(name.unwrap_or("Your"));
    let how = by(s(&b["period"]));
    if subscribed(b) {
        let text = if b["endsAt"].is_string() {
            let until = format!("Cancelled. It works until {}", day(&b["endsAt"]));
            match status {
                "unpaid" => "Cancelled. The open invoice is still to be paid.".into(),
                "pastDue" => format!("{until}. The open invoice is still to be paid."),
                _ if pays_on(b) => format!("{until}, and is paid {how} until then."),
                _ => format!(
                    "{until}, and nothing more is charged. To keep it, renew it under Manage subscription."
                ),
            }
        } else {
            match status {
                "trial" => format!(
                    "Trial until {}. To pay nothing, cancel before then under Manage subscription.",
                    time(&b["paidUntil"])
                ),
                "active" => format!("Active, paid {how}."),
                _ => format!("Paid {how}."),
            }
        };
        return (title, text);
    }
    let open = "Everything works without one for now.";
    let go = if b["closed"] == true {
        "Choose a plan to go on working."
    } else {
        open
    };
    let stays = !b["deletesAt"].is_string() && !b["deletedAt"].is_string();
    match status {
        "undecided" => (
            "No plan needed yet".into(),
            "Everything works as before.".into(),
        ),
        "free" => (
            title,
            if !b["freeEndsAt"].is_string() {
                "You pay nothing for it.".into()
            } else {
                format!(
                    "It ends on {}. Choose a plan before then to go on working. {}",
                    day(&b["freeEndsAt"]),
                    if b["deletesAt"].is_string() {
                        format!(
                            "If you have none by {}, your data is deleted from then on, and cannot be brought back.",
                            time(&b["deletesAt"])
                        )
                    } else {
                        "Your data stays.".into()
                    }
                )
            },
        ),
        "freeEnded" => (
            "No plan".into(),
            format!(
                "Your {} has ended. {go}{}",
                name.map(called).unwrap_or("plan".into()),
                if stays {
                    " Your data stays, however long you take."
                } else {
                    ""
                }
            ),
        ),
        "ended" => (
            "Cancelled".into(),
            format!(
                "Your {}subscription ended on {}. {go}{}",
                name.map(|v| format!("{v} ")).unwrap_or_default(),
                day(&b["endedAt"]),
                if stays {
                    " Your data is still here."
                } else {
                    ""
                }
            ),
        ),
        _ => (
            "No plan yet".into(),
            if b["closed"] == true {
                "Choose a plan to start working. Nothing runs until then, and nothing is deleted."
            } else {
                open
            }
            .into(),
        ),
    }
}
pub(super) fn lines(b: &Value, pay: &Value) -> Vec<(&'static str, String, String)> {
    let mut out = vec![];
    let plan = &b["plan"];
    if !(subscribed(b) || b["status"] == "free") || !plan.is_object() || b["unknownPrice"] == true {
        return out;
    }
    let tax = if pay.is_object() { tax(b, pay) } else { "" };
    let paid = |num, word, amount| {
        format!(
            "{} for {} {}{tax}",
            plural(num, word),
            money(num * amount),
            each(s(&b["period"]))
        )
    };
    if pays_next(b) {
        let trial = b["status"] == "trial";
        let when = if trial && !b["endsAt"].is_string() {
            "when the trial ends".into()
        } else {
            format!("on {}", day(&b["paidUntil"]))
        };
        let value = if pay.is_object() {
            format!(
                "{}{} {when}",
                pays(n(&pay["amount"]), pay["taxed"] == true, ""),
                if when.starts_with("when") { "," } else { "" }
            )
        } else {
            let mut when = when;
            when[..1].make_ascii_uppercase();
            when
        };
        let cur = s(&pay["currency"]);
        out.push((
            if trial {
                "First payment"
            } else {
                "Next payment"
            },
            value,
            if cur.is_empty() {
                String::new()
            } else {
                format!("Paid in {cur}, at the exchange rate of that day.")
            },
        ))
    }
    let people = n(&b["people"]);
    let seats = n(&b["seats"]);
    let invited = n(&b["invited"]);
    let used = people + invited;
    if subscribed(b) {
        let mut seats_text = if used > seats {
            format!("{} in or invited, {}", count(used), plural(seats, "seat"))
        } else {
            format!("{} of {} taken", count(used), plural(seats, "seat"))
        };
        if invited > 0 {
            seats_text += &format!(": {}, {} invited", plural(people, "person"), count(invited))
        }
        out.push((
            "Seats",
            seats_text,
            paid(seats, "seat", n(&b["seatAmount"])),
        ))
    }
    let extra = n(&b["extraAgents"]);
    let more = if extra > 0 {
        paid(extra, "additional agent connection", n(&b["agentAmount"]))
    } else {
        String::new()
    };
    let a = n(&plan["agentsIncluded"]);
    let limit = &plan["limits"]["agents"];
    let active = b["activeAgents"].as_i64().map(count);
    let label = "Active agent connections";
    if b["status"] == "unpaid" || (a == 0 && limit.is_null()) {
        if extra > 0 {
            out.push(("Additional agent connections", more, String::new()))
        }
    } else if a == 0 && limit == "unlimited" {
        out.push(if let Some(v) = active {
            (
                label,
                format!("{v} active"),
                if more.is_empty() {
                    "There is no limit.".into()
                } else {
                    format!("No limit, and {more}")
                },
            )
        } else {
            (label, "No limit".into(), more)
        })
    } else if people > 1 {
        let mut under = active
            .map(|v| format!("You have {v} active."))
            .unwrap_or_default();
        if extra > 0 {
            under += &format!(" {more}, shared by everyone.")
        }
        out.push((
            label,
            format!("{} for each user", count(if a > 0 { a } else { n(limit) })),
            under.trim().into(),
        ))
    } else {
        let inc = if a > 0 { a * seats } else { n(limit) };
        let most = count(inc + extra);
        out.push((
            label,
            active
                .map(|v| format!("{v} of {most} active"))
                .unwrap_or_else(|| format!("Up to {most}")),
            if extra > 0 {
                format!("{} included, {more}", count(inc))
            } else {
                String::new()
            },
        ))
    }
    if b["status"] != "unpaid" && !kept(plan).is_empty() {
        out.push((
            "Finished tasks",
            format!("Kept {}", kept(plan)),
            String::new(),
        ))
    }
    out
}
fn next(b: &Value) -> String {
    let v = &b["next"];
    let from = day(&v["from"]);
    if !v["plan"].is_object() {
        return format!("From {from} it changes to something that was set up in Stripe.");
    }
    let extra = n(&v["extraAgents"]);
    let seats = n(&v["seats"]);
    format!(
        "From {from} you have {} with {}{}, paid {}.{}",
        s(&v["plan"]["name"]),
        plural(seats, "seat"),
        if extra > 0 {
            format!(" and {}", plural(extra, "additional agent connection"))
        } else {
            String::new()
        },
        by(s(&v["period"])),
        if seats < n(&b["seats"]) {
            " Nobody can be invited to the seats that go."
        } else {
            ""
        }
    )
}
fn notice(b: &Value) -> String {
    if b["unknownPrice"] == true {
        return String::new();
    }
    if b["pendingUntil"].is_string() {
        return format!(
            "Your change waits for its payment. Pay the open invoice under Manage subscription until {}, or take the change back.",
            time(&b["pendingUntil"])
        );
    }
    match s(&b["status"]){"pastDue"=>"The last payment did not go through. Everything works while Stripe tries it again. To pay it now, open Manage subscription.","unpaid"=>"The last payment did not go through, and Stripe has stopped trying. Open Manage subscription and pay the open invoice to go on working.",_=>""}.into()
}
fn deletion(b: &Value) -> String {
    if b["status"] == "free" {
        String::new()
    } else if b["deletedAt"].is_string() {
        format!(
            "Your data was deleted on {}. With a plan you start anew.",
            time(&b["deletedAt"])
        )
    } else if b["deletesAt"].is_string() {
        format!(
            "Your data is deleted from {} on, and cannot be brought back. To keep it, choose a plan before then. Each person in your organization can also export their own data before then, in the settings of their account.",
            time(&b["deletesAt"])
        )
    } else {
        String::new()
    }
}
fn banner(p: &Page, text: String, kind: &str, action: Option<View>) -> View {
    let (bg, border, ink) = match (kind, p.dark) {
        ("error", false) => (0xfef2f2, 0xffc9c9, 0xc10007),
        ("error", true) => (0x311e21, 0x5b292e, 0xffa2a2),
        ("warning", false) => (0xfffbeb, 0xfee685, 0x973c00),
        ("warning", true) => (0x31261b, 0x60451b, 0xfee685),
        _ => (if p.dark { 0x202023 } else { 0xf9fafb }, p.p.line, p.p.ink),
    };
    let warning = kind == "warning";
    div()
        .flex()
        .when(p.tight, |d| d.flex_col())
        .when(!p.tight, |d| d.items_center())
        .gap(px(12.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(border))
        .bg(rgb(bg))
        .p(px(12.))
        .child(
            line(
                text,
                if warning { 14. } else { 12. },
                if warning { 24. } else { 20. },
                ink,
            )
            .when(!p.tight, |d| d.flex_1())
            .min_w_0(),
        )
        .children(action)
}
pub(super) fn plan(p: &Page, b: &Value, can: bool, cx: &Ctx<Page>) -> View {
    let pay = &p.data["payment"];
    let confirming = p.data["confirming"] == true;
    let mut out = col().gap(px(16.));
    let needs = notice(b);
    let pending = b["pendingUntil"].is_string();
    let changing = b["changing"] == true;
    let portal = |label| {
        p.action(Action::Secondary, false, label, cx, |p, _, cx| {
            p.run(
                attempt!(r::post_billing_portal(), "That did not work. Try again."),
                hosted,
                cx,
            )
        })
    };
    let take_back = || {
        p.action(
            Action::Secondary,
            changing,
            "Take it back",
            cx,
            |p, _, cx| undo(p, cx),
        )
    };
    let look = || {
        p.action(Action::Secondary, false, "Look again", cx, |p, _, cx| {
            fresh(p, OLD, cx)
        })
    };
    if !needs.is_empty() {
        out = out.child(banner(
            p,
            needs.clone(),
            "error",
            Some(if pending {
                take_back()
            } else {
                portal("Manage subscription")
            }),
        ))
    }
    let deleted = deletion(b);
    if !confirming && !deleted.is_empty() {
        out = out.child(banner(p, deleted, "error", None))
    }
    if let Some(news) = p.data["news"].as_str() {
        out = out.child(banner(
            p,
            news.into(),
            "",
            (p.data["begun"] == true).then(|| p.link("Open your workspaces", "/", cx)),
        ))
    } else if pay["onItsWay"] == true && !confirming {
        out = out.child(banner(p, WAY.into(), "", None))
    }
    let stale = p.data["stale"].as_str();
    if changing || stale.is_some() {
        out=out.child(banner(p,stale.unwrap_or("A change is still being made. You can change something again once it is through, in a few minutes at most.").into(),"",Some(look())))
    }
    let (title, says) = if confirming {
        (
            "Almost there".into(),
            "Nothing else is needed from you.".into(),
        )
    } else {
        headline(b)
    };
    let mut head = row()
        .items_start()
        .justify_between()
        .gap_x(px(24.))
        .gap_y(px(12.))
        .child(
            col()
                .flex_grow(1.)
                .flex_basis(px(256.))
                .min_w_0()
                .child(heading(p, title))
                .child(muted(p, says))
                .when(subscribed(b), |d| {
                    d.child(
                        small(p, "Payment details and invoices are on Stripe's page.").mt(px(4.)),
                    )
                }),
        );
    if b["hasCustomer"] == true && !confirming && (needs.is_empty() || pending) {
        if subscribed(b) || b["unknownPrice"] == true {
            head = head.child(portal("Manage subscription"))
        } else if b["billed"] == true {
            head = head.child(portal("Invoices"))
        } else if stale.is_some() || p.data["unconfirmed"] == true {
            head = head.child(portal("Manage subscription"))
        }
    }
    out = out.child(head);
    if let Some(msg) = p.data["problem"].as_str() {
        out = out.child(line(msg.to_owned(), 14., 20., 0xe7000b))
    }
    if confirming {
        return out;
    }
    let people = n(&b["people"]);
    let invited = n(&b["invited"]);
    let seats = n(&b["seats"]);
    if b["seatsUnknown"] == true {
        let why = if b["unknownPrice"] == true {
            "What was bought in Stripe is of no plan here"
        } else {
            "How many seats there are is not known right now"
        };
        out = out.child(banner(
            p,
            format!("{why}, so nobody new can join. Whoever is in stays."),
            "warning",
            (!changing && stale.is_none()).then(look),
        ))
    } else {
        let q = waiting(
            people,
            invited,
            b["next"]["seats"]
                .as_i64()
                .filter(|v| *v > 0)
                .unwrap_or(seats)
                .min(seats),
        );
        if !q.is_empty() && matches!(s(&b["status"]), "trial" | "active" | "pastDue") {
            out = out.child(banner(
                p,
                q,
                "warning",
                can.then(|| {
                    p.action(Action::Secondary, false, "Add seats", cx, |p, w, cx| {
                        if let Some(e) = p.fields.get("billSeats") {
                            w.focus(&e.focus_handle(cx), cx);
                            e.update(cx, |e, cx| e.select_all(cx))
                        }
                    })
                }),
            ))
        }
        let open = ordered(people, invited, n(&b["ordered"]));
        if !open.is_empty() {
            out = out.child(banner(p, open, "warning", None))
        }
    }
    if b["next"].is_object() && b["unknownPrice"] != true {
        out = out.child(banner(
            p,
            next(b),
            "",
            b["next"]["plan"].is_object().then(take_back),
        ))
    }
    let facts = lines(b, pay);
    if !facts.is_empty() {
        let mut table = col().border_t_1().border_color(rgb(p.p.line));
        for (label, text, under) in facts {
            table = table.child(
                div()
                    .flex()
                    .when(p.tight, |d| d.flex_col())
                    .gap_x(px(24.))
                    .py(px(12.))
                    .border_b_1()
                    .border_color(rgb(p.p.line))
                    .child(muted(p, label).when(!p.tight, |d| d.w(px(192.)).flex_none()))
                    .child(
                        col()
                            .when(!p.tight, |d| d.flex_1())
                            .min_w_0()
                            .child(line(text, 14., 24., p.p.ink))
                            .when(!under.is_empty(), |d| d.child(small(p, under))),
                    ),
            )
        }
        out = out.child(table);
        if pay["discounted"] == true {
            out=out.child(small(p,"There is a discount on your subscription, and the payment shown is with whatever is left of it by then. Once it ends, you pay the prices shown here."))
        }
    }
    out
}
