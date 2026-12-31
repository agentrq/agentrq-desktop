// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Device-local timed notification rules, scoped to a profile.
use super::account::*;
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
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
    until: Instant,
    kinds: Vec<&'static str>,
}
impl Rule {
    fn active(&self, kind: &str, now: Instant) -> bool {
        now < self.until && self.kinds.contains(&kind)
    }
}
static RULES: LazyLock<Mutex<HashMap<String, Rule>>> = LazyLock::new(Default::default);
pub(crate) fn muted(profile: &str, kind: &str) -> bool {
    RULES
        .lock()
        .ok()
        .and_then(|rules| {
            rules
                .get(profile)
                .map(|rule| rule.active(kind, Instant::now()))
        })
        .unwrap_or_default()
}
pub(super) fn render(p: &Page, cx: &Ctx<Page>) -> View {
    let mut b = col().gap(px(16.));
    if p.data["user"]["closed"].is_null() {
        let on = p.data["settings"]["settings"]["email"]["news"] == "on";
        b = b
            .child(p.heading("Email"))
            .child(
                row()
                    .child(p.help("News about new features"))
                    .child(
                        p.button(if on { "On" } else { "Off" }, cx, move |p, _, cx| {
                            let patch = json!({"email":{"news":if on{"off"}else{"on"}}});
                            p.run(
                                request!(r::put_account_settings(&Default::default()).json(&patch)),
                                |p, v, _| p.data["settings"] = v,
                                cx,
                            )
                        }),
                    ),
            )
    }
    b = b.child(p.heading("Silence notifications"));
    let id = p.profile.clone();
    let existing = RULES.lock().ok().and_then(|rules| rules.get(&id).cloned());
    if let Some(rule) = existing.filter(|r| r.until > Instant::now()) {
        return b
            .child(
                p.help(format!(
                    "Silenced for {} more minutes.",
                    rule.until
                        .saturating_duration_since(Instant::now())
                        .as_secs()
                        .div_ceil(60)
                )),
            )
            .child(p.button("Turn back on", cx, move |_, _, _| {
                if let Ok(mut rules) = RULES.lock() {
                    rules.remove(&id);
                }
            }));
    }
    for (key, label) in TYPES {
        b = b.child(p.toggle(key, label, p.checked(key, true), cx))
    }
    let minutes = p
        .choices
        .get("minutes")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(60);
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
        .child(p.button("Silence", cx, move |p, _, _| {
            let kinds = TYPES
                .iter()
                .map(|t| t.0)
                .filter(|k| p.checked(k, true))
                .collect::<Vec<_>>();
            if kinds.is_empty() {
                p.error = "Select at least one notification type.".into();
                return;
            }
            if let Ok(mut rules) = RULES.lock() {
                rules.insert(
                    id.clone(),
                    Rule {
                        until: Instant::now() + Duration::from_secs(minutes * 60),
                        kinds,
                    },
                );
            }
        }))
}
#[test]
fn expiry_and_category() {
    let now = Instant::now();
    let r = Rule {
        until: now + Duration::from_secs(1),
        kinds: vec!["task.status"],
    };
    assert!(r.active("task.status", now));
    assert!(!r.active("task.status", r.until));
    assert!(!r.active("reply.received", now));
}
