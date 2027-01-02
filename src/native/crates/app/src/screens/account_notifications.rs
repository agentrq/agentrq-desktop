// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Device-local timed notification rules, scoped to a profile.
use super::account::*;
use crate::shell::AccountClock;
use gpui::{App, FontWeight, Role, Toggled, div, rgb};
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
/// Where a rule is kept: one for the whole account, one per workspace.
fn scope(profile: &str, workspace: &str) -> String {
    if workspace.is_empty() {
        profile.to_owned()
    } else {
        format!("{profile}\u{1}{workspace}")
    }
}
/// A toast is held back while the account's rule or its workspace's holds
/// back its kind.
pub(crate) fn muted(profile: &str, workspace: &str, kind: &str) -> bool {
    let now = chrono::Utc::now().timestamp();
    RULES.lock().ok().is_some_and(|rules| {
        [scope(profile, ""), scope(profile, workspace)]
            .iter()
            .any(|key| rules.get(key).is_some_and(|r| r.active(kind, now)))
    })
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
pub(crate) fn active_silence(raw: &str) -> bool {
    decode(raw, chrono::Utc::now().timestamp()).is_some()
}
const ACCOUNT_PREF: &str = "accountSilence";
const WORKSPACE_PREF: &str = "silence:";
pub(crate) fn restore(profile: &str, local: Option<&client::local::Local>) {
    let now = chrono::Utc::now().timestamp();
    let Ok(mut rules) = RULES.lock() else {
        return;
    };
    let own = format!("{profile}\u{1}");
    rules.retain(|key, _| key != profile && !key.starts_with(&own));
    for (key, raw) in local.iter().flat_map(|l| &l.settings.preferences) {
        let workspace = match key.strip_prefix(WORKSPACE_PREF) {
            Some(id) => id,
            None if key == ACCOUNT_PREF => "",
            None => continue,
        };
        if let Some(rule) = decode(raw, now) {
            rules.insert(scope(profile, workspace), rule);
        }
    }
}
/// Starts or ends a silence and answers the device preference that keeps it.
fn set(profile: &str, workspace: &str, rule: Option<Rule>) -> Value {
    let raw = rule
        .as_ref()
        .map(|r| json!({"until":r.until,"kinds":r.kinds}).to_string())
        .unwrap_or_default();
    if let Ok(mut rules) = RULES.lock() {
        let key = scope(profile, workspace);
        rules.remove(&key);
        if let Some(rule) = rule {
            rules.insert(key, rule);
        }
    }
    let name = if workspace.is_empty() {
        ACCOUNT_PREF.to_owned()
    } else {
        format!("{WORKSPACE_PREF}{workspace}")
    };
    json!({ name: raw })
}
/// "All toasts silenced until 15:00.", or None when nothing is silenced.
pub(crate) fn silenced(profile: &str, workspace: &str, cx: &App) -> Option<String> {
    let rule = RULES
        .lock()
        .ok()
        .and_then(|rules| rules.get(&scope(profile, workspace)).cloned())
        .filter(|r| r.until > chrono::Utc::now().timestamp())?;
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
    Some(format!("{label} silenced until {until}."))
}
/// The names of what can be silenced, and the times to silence it for.
pub(crate) fn kinds() -> impl Iterator<Item = (&'static str, &'static str)> {
    TYPES.into_iter()
}
pub(crate) const DURATIONS: [(i64, &str); 6] = [
    (15, "15m"),
    (30, "30m"),
    (60, "1h"),
    (120, "2h"),
    (240, "4h"),
    (480, "8h"),
];
/// Silences the picked kinds for some minutes, or with none ends the silence.
pub(crate) fn silence(
    profile: &str,
    workspace: &str,
    picked: Option<(i64, Vec<&'static str>)>,
) -> Value {
    let rule = picked.map(|(minutes, kinds)| Rule {
        until: chrono::Utc::now().timestamp() + minutes * 60,
        kinds,
    });
    set(profile, workspace, rule)
}
#[test]
fn workspace_silence_holds_only_that_workspace() {
    let profile = "silence-scope-test";
    let pref = silence(profile, "w1", Some((15, vec!["task.status"])));
    assert!(pref["silence:w1"].as_str().unwrap().contains("task.status"));
    assert!(muted(profile, "w1", "task.status"));
    assert!(!muted(profile, "w2", "task.status"));
    assert!(!muted(profile, "w1", "reply.received"));
    silence(profile, "", Some((15, vec!["reply.received"])));
    assert!(muted(profile, "w2", "reply.received"));
    assert_eq!(silence(profile, "w1", None)["silence:w1"], "");
    assert!(!muted(profile, "w1", "task.status"));
    assert_eq!(silence(profile, "", None)["accountSilence"], "");
    assert!(!muted(profile, "w2", "reply.received"));
}
fn switch(
    p: &Page,
    key: &'static str,
    name: &'static str,
    on: bool,
    icon: Option<&str>,
    cx: &Ctx<Page>,
) -> View {
    let disabled = key == "news"
        && (p.busy || p.data["settings"].is_null() || p.data["settings"]["waiting"] == true);
    let control = div().id(key);
    #[cfg(test)]
    let control = ui::rows::watch_target(control, name);
    col().child(
        control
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
            .when(icon.is_some(), |d| {
                d.border_1()
                    .border_color(gpui::transparent_black())
                    .shadow(ui::theme::shadow_sm())
                    .hover(|s| s.bg(rgb(p.p.line)).border_color(rgb(p.p.idle)))
            })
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
            .child(ui::forms::switch_track(on, p.p).flex_none())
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
    let reply = &p.data["settings"];
    let to_all = reply["newsToAll"] == true;
    if p.data["user"]["closed"].is_null() || to_all {
        let on = reply["settings"]["email"]["news"] == "on";
        let (heading, label, help) = if to_all {
            (
                "Emails from our team",
                "News, tips and questions about AgentRQ",
                "On until you turn it off. Emails that your account needs come either way: about signing in, invitations, payments, the end of a trial, the deletion of data, terms, security and changes to the service.",
            )
        } else {
            (
                "Email",
                "News about new features",
                "Off unless you turn it on. Emails about terms, security and changes to the service come either way.",
            )
        };
        b = b
            .child(
                line(heading, 12., 16., p.p.button)
                    .font_weight(FontWeight::BOLD)
                    .id("news-heading")
                    .role(Role::Heading)
                    .aria_level(2)
                    .aria_label(heading),
            )
            .child(switch(p, "news", label, on, None, cx))
            .when(reply["waiting"] == true, |b| {
                b.child(p.help("The server is not available right now. Trying again…"))
            })
            .when(reply.is_null() && !p.error.is_empty(), |b| {
                b.child(line("Could not read this setting.", 11., 16.5, 0xdc2626))
            })
            .child(
                line(help, 11., 16., p.p.quiet)
                    .mb(px(24.))
                    .id("news-help")
                    .role(Role::Paragraph)
                    .aria_label(help),
            )
    }
    b = b.child(
        line("SILENCE TOASTS ON THIS DEVICE", 10., 15., p.p.muted)
            .font_weight(FontWeight::BOLD)
            .mb(px(8.)),
    );
    let help=line("Holds back pop-ups from every workspace in this browser only, for the time picked. Email, push and Slack are not affected.",11.,17.875,p.p.quiet).font_weight(FontWeight::MEDIUM).mt(px(8.)).whitespace_normal();
    if let Some(text) = silenced(&p.profile, "", cx) {
        return b
            .child(p.help(text))
            .child(p.button("Turn back on", cx, |p, _, cx| {
                p.save_device(silence(&p.profile, "", None), cx)
            }))
            .child(help);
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
    let owner = cx.weak_entity();
    let durations = ui::forms::segmented(
        "silence-durations",
        "Silence duration",
        DURATIONS.iter().map(|(_, label)| (*label).into()).collect(),
        DURATIONS
            .iter()
            .position(|(n, _)| *n == minutes)
            .unwrap_or(1),
        ui::forms::SegmentStyle::Default,
        p.p,
        move |index, _, cx| {
            let _ = owner.update(cx, |p, cx| {
                p.choices
                    .insert("minutes".into(), DURATIONS[index].0.to_string());
                cx.notify()
            });
        },
    );
    let kinds = TYPES
        .into_iter()
        .map(|t| t.0)
        .filter(|k| p.checked(k, true))
        .collect::<Vec<_>>();
    b.child(
        row()
            .mt(px(8.))
            .gap(px(12.))
            .child(durations)
            .child(p.action(
                ui::forms::Action::Primary,
                kinds.is_empty(),
                "Silence",
                cx,
                move |p, _, cx| {
                    p.save_device(silence(&p.profile, "", Some((minutes, kinds.clone()))), cx)
                },
            )),
    )
    .child(help)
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
