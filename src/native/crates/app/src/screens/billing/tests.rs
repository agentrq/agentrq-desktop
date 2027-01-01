// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;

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
