// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Device-local timed notification rules, scoped to a profile.
use crate::shell::AccountClock;
use super::account::*;
use gpui::{FontWeight, Role, Toggled, div, rgb};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};
const TYPES: [(&str, &str); 5] = [
    ("task.created", "Task Created"),
    ("task.status", "Status Update"),
    ("reply.received", "New Message"),
    ("agent.needsInput", "Agent Needs You"),
    ("agent.connection", "Agent Connection"),
];
#[derive(Clone)]
struct Rule {
    until: i64,
    kinds: Vec<&'static str>,
}
impl Rule {
    fn active(&self, kind: &str, now: i64) -> bool {
        now < self.until && self.kinds.contains(&kind)
    }
}
/// When the silence ends, on the account's clock, with the day when it is not
/// today.
fn until_label(end: chrono::NaiveDateTime, today: chrono::NaiveDate, h24: bool) -> String {
    let time = if h24 { "%H:%M" } else { "%I:%M %p" };
    if end.date() == today {
        end.format(time).to_string()
    } else {
        end.format(&format!("%a {time}")).to_string()
    }
}
#[test]
fn silence_end_follows_the_account_clock() {
    let day = chrono::NaiveDate::from_ymd_opt(2027, 1, 6).unwrap();
    let end = day.and_hms_opt(15, 0, 0).unwrap();
    assert_eq!(until_label(end, day, true), "15:00");
    assert_eq!(until_label(end, day, false), "03:00 PM");
    let before = day.pred_opt().unwrap();
    assert_eq!(until_label(end, before, true), "Wed 15:00");
    assert_eq!(until_label(end, before, false), "Wed 03:00 PM");
}
static RULES: LazyLock<Mutex<HashMap<String, Rule>>> = LazyLock::new(Default::default);
pub(crate) fn muted(profile: &str, kind: &str) -> bool {
    RULES
        .lock()
        .ok()
        .and_then(|rules| {
            rules
                .get(profile)
                .map(|rule| rule.active(kind, chrono::Utc::now().timestamp()))
        })
        .unwrap_or_default()
}
fn decode(raw: &str, now: i64) -> Option<Rule> {
    let value: Value = serde_json::from_str(raw).ok()?;
    let until = value["until"].as_i64()?;
    let kinds: Vec<_> = TYPES
        .iter()
        .map(|t| t.0)
        .filter(|k| list(&value["kinds"]).iter().any(|v| v == k))
        .collect();
    (until > now && !kinds.is_empty()).then_some(Rule { until, kinds })
}
pub(crate) fn restore(profile: &str, local: Option<&client::local::Local>) {
    let raw = local
        .and_then(|l| l.settings.preferences.get("accountSilence"))
        .map_or("", String::as_str);
    if let Ok(mut rules) = RULES.lock() {
        rules.remove(profile);
        if let Some(rule) = decode(raw, chrono::Utc::now().timestamp()) {
            rules.insert(profile.into(), rule);
        }
    }
}
fn save(p: &Page, rule: Option<Rule>, cx: &mut Ctx<Page>) {
    let raw = rule
        .as_ref()
        .map(|r| json!({"until":r.until,"kinds":r.kinds}).to_string())
        .unwrap_or_default();
    if let Ok(mut rules) = RULES.lock() {
        rules.remove(&p.profile);
        if let Some(rule) = rule {
            rules.insert(p.profile.clone(), rule);
        }
    }
    p.save_device(json!({"accountSilence":raw}), cx);
}
fn switch(
    p: &Page,
    key: &'static str,
    name: &'static str,
    on: bool,
    icon: Option<&str>,
    cx: &Ctx<Page>,
) -> View {
    let disabled = key == "news" && (p.busy || p.data["settings"].is_null());
    let (bg, border, knob) = match (p.dark, on) {
        (true, true) => (p.p.accent, p.p.accent, p.p.stage),
        (false, true) => (p.p.ink, p.p.ink, p.p.stage),
        (true, false) => (p.p.rail, p.p.idle, p.p.quiet),
        _ => (p.p.line, p.p.rail, p.p.stage),
    };
    col().child(
        div()
            .id(key)
            .role(Role::Switch)
            .aria_label(name)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .when(!disabled, |d| d.focusable().tab_stop(true).cursor_pointer())
            .when(disabled, |d| d.opacity(0.4))
            .flex()
            .items_center()
            .gap(px(16.))
            .p(px(16.))
            .rounded(px(4.))
            .bg(rgb(if p.dark { 0x202023 } else { p.p.hover }))
            .focus_visible(|d| d.border_1().border_color(rgb(p.p.muted)))
            .when_some(icon, |d, path| {
                d.child(
                    div()
                        .p(px(8.))
                        .border_1()
                        .border_color(rgb(p.p.line))
                        .rounded(px(4.))
                        .bg(rgb(p.p.stage))
                        .child(ui::icons::icon(
                            &format!("<path d='{path}'/>"),
                            16.,
                            p.p.accent,
                        )),
                )
            })
            .child(
                line(name, 12., 16., p.p.button)
                    .font_weight(FontWeight::BOLD)
                    .flex_1(),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .w(px(44.))
                    .h(px(24.))
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(border))
                    .bg(rgb(bg))
                    .child(
                        div()
                            .ml(px(if on { 23. } else { 3. }))
                            .size(px(16.))
                            .rounded_full()
                            .bg(rgb(knob)),
                    ),
            )
            .on_click(cx.listener(move |p, _, _, cx| {
                if disabled {
                    return;
                }
                if key == "news" {
                    let patch = json!({"email":{"news":if on{"off"}else{"on"}}});
                    if p.demo {
                        p.data["settings"]["settings"]["email"] = patch["email"].clone()
                    } else {
                        p.run(
                            request!(r::put_account_settings(&Default::default()).json(&patch)),
                            |p, v, _| p.data["settings"] = v,
                            cx,
                        )
                    }
                } else {
                    p.choices.insert(key.into(), (!on).to_string());
                }
                cx.notify()
            })),
    )
}
pub(super) fn render(p: &Page, cx: &Ctx<Page>) -> View {
    let mut b = col().gap(px(8.));
    if p.data["user"]["closed"].is_null() {
        let on = p.data["settings"]["settings"]["email"]["news"] == "on";
        b=b.child(line("Email",12.,16.,p.p.button).font_weight(FontWeight::BOLD))
            .child(switch(p,"news","News about new features",on,None,cx)).when(p.data["settings"].is_null()&&!p.error.is_empty(),|b|b.child(line("Could not read this setting.",11.,16.5,0xdc2626)))
            .child(line("Off unless you turn it on. Emails about terms, security and changes to the service come either way.",11.,16.,p.p.quiet).mb(px(24.)))
    }
    b = b.child(
        line("SILENCE TOASTS ON THIS DEVICE", 10., 15., p.p.muted)
            .font_weight(FontWeight::BOLD)
            .mb(px(8.)),
    );
    let id = p.profile.clone();
    let existing = RULES.lock().ok().and_then(|rules| rules.get(&id).cloned());
    if let Some(rule) = existing.filter(|r| r.until > chrono::Utc::now().timestamp()) {
        let labels = TYPES
            .iter()
            .filter(|t| rule.kinds.contains(&t.0))
            .map(|t| t.1)
            .collect::<Vec<_>>();
        let label = if labels.len() == TYPES.len() {
            "All toasts".to_owned()
        } else {
            labels.join(", ")
        };
        let h24 = cx
            .try_global::<AccountClock>()
            .map_or_else(|| AccountClock::new("").0, |c| c.0);
        let until = chrono::DateTime::from_timestamp(rule.until, 0)
            .map(|t| {
                until_label(
                    t.with_timezone(&chrono::Local).naive_local(),
                    chrono::Local::now().date_naive(),
                    h24,
                )
            })
            .unwrap_or_default();
        return b
            .child(p.help(format!("{label} silenced until {until}.")))
            .child(p.button("Turn back on", cx, |p, _, cx| save(p, None, cx)));
    }
    let icons = [
        "M12 4v16m8-8H4",
        "M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z",
        "M8 10h.01M12 10h.01M16 10h.01M9 16H5a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v8a2 2 0 01-2 2h-5l-5 5v-5z",
        super::account_icons::path("danger"),
        super::account_icons::path("connections"),
    ];
    for ((key, label), icon) in TYPES.into_iter().zip(icons) {
        b = b.child(switch(p, key, label, p.checked(key, true), Some(icon), cx));
    }
    let minutes = p
        .choices
        .get("minutes")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(30);
    let mut durations = row();
    for (n, label) in [
        (15, "15m"),
        (30, "30m"),
        (60, "1h"),
        (120, "2h"),
        (240, "4h"),
        (480, "8h"),
    ] {
        durations = durations.child(p.button(
            &format!("{}{label}", if n == minutes { "✓ " } else { "" }),
            cx,
            move |p, _, _| {
                p.choices.insert("minutes".into(), n.to_string());
            },
        ))
    }
    b.child(durations)
        .child(p.button("Silence", cx, move |p, _, cx| {
            let kinds = TYPES
                .iter()
                .map(|t| t.0)
                .filter(|k| p.checked(k, true))
                .collect::<Vec<_>>();
            if kinds.is_empty() {
                p.error = "Select at least one notification type.".into();
                return;
            }
            save(p,Some(Rule{until:chrono::Utc::now().timestamp()+minutes*60,kinds}),cx);
        }))
        .child(p.help("Holds back pop-ups on this device for the time picked. Email, push and Slack are not affected."))
}
#[test]
fn expiry_and_category() {
    let raw = r#"{"until":110,"kinds":["task.status","unknown"]}"#;
    let r = decode(raw, 109).unwrap();
    assert!(r.active("task.status", 109));
    assert!(!r.active("task.status", r.until));
    assert!(!r.active("reply.received", 109));
    assert!(!r.active("unknown", 109));
    assert!(decode(raw, 110).is_none());
    assert!(decode("broken", 0).is_none());
    assert!(decode(r#"{"until":110,"kinds":[]}"#, 109).is_none());
}
