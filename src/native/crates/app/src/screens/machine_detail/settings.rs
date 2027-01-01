// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Daemon controls, session limits and resource readings.
use super::*;

pub(super) fn supports_control(version: &str) -> Option<bool> {
    version_at_least(version, [0, 9, 3])
}
pub(crate) fn version_at_least(version: &str, min: [u64; 3]) -> Option<bool> {
    let (core, pre) = version.split_once('-').unwrap_or((version, ""));
    if version.ends_with('-') || !pre.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.') {
        return None;
    }
    let mut fields = core.split('.');
    let mut n = [0u64; 3];
    for value in &mut n {
        let field = fields.next()?;
        if !field.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        *value = field.parse().ok()?;
    }
    fields
        .next()
        .is_none()
        .then_some(n > min || (n == min && pre.is_empty()))
}
pub(super) fn update_text(n: usize) -> String {
    match n {
        0 => "Nothing is running on it.".into(),
        1 => "Stops 1 running session and starts it again. Unsaved work is lost.".into(),
        _ => format!("Stops {n} running sessions and starts them again. Unsaved work is lost."),
    }
}
pub(super) fn delete_text(m: &Value, n: usize) -> String {
    let title = m["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("this machine");
    let running = match n {
        0 => String::new(),
        1 => " 1 session is still running on it.".into(),
        _ => format!(" {n} sessions are still running on it."),
    };
    format!(
        "{title} will stop being able to connect, and enrolling it again means running the enrolment command on the machine itself.{running}"
    )
}
pub(super) fn daemon_title(m: &Value) -> String {
    let version = s(&m["availableVersion"]);
    if version.is_empty() {
        "Restart agentrqd".into()
    } else {
        format!("Update agentrqd to {version}")
    }
}
pub(super) fn running(o: &Ops) -> usize {
    list(&o.data["sessions"]).iter().filter(|v| live(v)).count()
}
pub(super) fn daemon_controls(o: &Ops, cx: &Cx, banner: bool, phone: bool) -> Div {
    let m = &o.data["machine"];
    let version = s(&m["availableVersion"]);
    let title = if banner {
        format!("agentrqd {version} is available")
    } else {
        daemon_title(m)
    };
    let supported = supports_control(s(&m["version"])) == Some(true);
    let message = if supported {
        update_text(running(o))
    } else {
        "Update agentrqd on this machine by hand to 0.9.3 or newer to restart or update it from here.".into()
    };
    let mut card = if banner { o.card() } else { line() }.child(
        col()
            .flex_1()
            .gap(px(2.))
            .child(text(title, 14., 20., o.p.ink).font_weight(FontWeight::BOLD))
            .child(text(message, 11., 16.5, o.p.quiet)),
    );
    if !supported {
        return card;
    }
    if banner {
        card=card.child(o.note("Sessions come back as new terminals: same agent, same folder, empty scrollback. Claude Code agents resume their conversation."))
    }
    let disabled = m["online"] != true || m["needsConfirmation"] == true;
    let label = if version.is_empty() {
        "Restart daemon"
    } else {
        "Update daemon"
    };
    let action = ui::forms::Action::Secondary.render(
        if banner {"update"}else{"restart-machine"},
        if phone {""} else {label},o.p,disabled || o.busy,
        cx.listener(|o,_,_,cx|{
            o.open("Daemon",o.data["machine"].clone());
            cx.notify()
        }),
    ).aria_label(label).tooltip(ui::tooltip::title(daemon_title(m)))
    .when(phone, |d|d.gap_0().px(px(10.)).child(icon(
        r#"<path stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15"/>"#,16.,o.p.button)));
    card.child(action)
}
#[std::prelude::v1::test]
fn daemon_safeguards() {
    for v in ["dev", "", "1.0", "1.2.3.4", "1.0.0-", "1.2.3-x+y"] {
        assert_eq!(supports_control(v), None)
    }
    for v in ["0.9.2", "0.9.3-rc.1"] {
        assert_eq!(supports_control(v), Some(false))
    }
    for v in ["0.9.3", "0.9.10", "1.0.0-dev"] {
        assert_eq!(supports_control(v), Some(true))
    }
    let m = json!({"name":"Station","availableVersion":"1.2.3"});
    assert_eq!(daemon_title(&m), "Update agentrqd to 1.2.3");
    assert_eq!(daemon_title(&Value::Null), "Restart agentrqd");
    for n in [0, 1, 3] {
        assert_eq!(update_text(n).contains("Unsaved work is lost"), n > 0);
        assert_eq!(delete_text(&m, n).contains("still running"), n > 0)
    }
    assert_eq!(
        summary(&json!({"kind":"agent","status":"running"}), true),
        "running · waits for the machine to be confirmed"
    );
    assert_eq!(
        summary(
            &json!({"workspaceName":"Test","kind":"acp","status":"exited","exitCode":1,"restored":true}),
            true
        ),
        "acp · exited · exit 1 · restored"
    );
}
fn agent_limit(m: &Value) -> (String, String, String) {
    let cap = count(&m["sessionCeiling"]);
    let own = m["maxSessions"].as_u64();
    let limit = count(&m["sessionLimit"]);
    let title = if limit == 0 {
        "No limit".into()
    } else {
        format!("{limit} agents at once")
    };
    let hint = match (cap, own.is_some()) {
        (0, true) => {
            "Set for this machine. Empty uses the server's default; 0 is no limit.".to_owned()
        }
        (0, false) => {
            "The server's default. Set a number for this machine; 0 is no limit.".to_owned()
        }
        (_, true) => {
            format!("Set for this machine, up to the server's {cap}. Empty uses the server's.")
        }
        (_, false) => {
            "Not set for this machine. Set a number to cap it below the server's.".to_owned()
        }
    };
    let say = |n: u64| {
        if n == 0 {
            "no limit".into()
        } else {
            n.to_string()
        }
    };
    let caps = format!(
        "Server {} · This machine {}",
        say(cap as u64),
        own.map(say).unwrap_or_else(|| "not set".into())
    );
    let setting = match s(&m["sessionLimitFrom"]) {
        "machineFlag" => "--max-per-machine",
        "machineEnv" => "AGENTRQD_MAX_PER_MACHINE",
        "profileFlag" => "--max-per-profile",
        "profileEnv" => "AGENTRQD_MAX_PER_PROFILE",
        "profileDefault" => "default",
        "olderDaemon" => {
            return (
                title,
                hint,
                format!(
                    "{caps}. This agentrqd is too old to take the server's limit and may hold it lower with its own --max-per-profile: update agentrqd."
                ),
            );
        }
        _ => return (title, hint, format!("{caps}. The lowest applies.")),
    };
    (
        title,
        hint,
        format!("{caps} · agentrqd's {setting} {limit}. The lowest applies."),
    )
}
fn limit_value(raw: &str, ceiling: usize) -> std::result::Result<Option<u32>, String> {
    if raw.is_empty() {
        return Ok(None);
    }
    let n = raw
        .parse::<u32>()
        .map_err(|_| "Use a non-negative whole number.".to_owned())?;
    if ceiling != 0 && !(1..=ceiling).contains(&(n as usize)) {
        return Err(format!(
            "Enter a number from 1 to {ceiling}, or leave it empty."
        ));
    }
    Ok(Some(n))
}
#[std::prelude::v1::test]
fn server_limits() {
    assert_eq!(limit_value("", 4), Ok(None));
    assert_eq!(limit_value("0", 0), Ok(Some(0)));
    assert_eq!(limit_value("4", 4), Ok(Some(4)));
    for raw in ["0", "5", "-1", "1.5"] {
        assert!(limit_value(raw, 4).is_err())
    }
    assert_eq!(agent_limit(&Value::Null).0, "No limit");
    let m = json!({"sessionCeiling":5,"sessionLimit":2,"maxSessions":3,"sessionLimitFrom":"profileFlag"});
    let (title, hint, sources) = agent_limit(&m);
    assert_eq!(title, "2 agents at once");
    assert!(hint.contains("server's 5"));
    assert!(sources.contains("--max-per-profile 2"));
    assert!(
        agent_limit(&json!({"sessionLimitFrom":"olderDaemon"}))
            .2
            .contains("too old")
    );
}
fn saved_limit(m: &Value) -> String {
    m["maxSessions"]
        .as_i64()
        .map(|n| n.to_string())
        .unwrap_or_default()
}

fn replace_limit(previous: &Value, next: &Value, draft: &str) -> bool {
    previous["maxSessions"] != next["maxSessions"] && draft == saved_limit(previous)
}

#[std::prelude::v1::test]
fn live_limits_preserve_unsubmitted_edits() {
    let unset = json!({});
    let cap = json!({"maxSessions":4});
    assert!(replace_limit(&unset, &cap, ""));
    assert!(replace_limit(&cap, &unset, "4"));
    assert!(!replace_limit(&cap, &unset, "3"));
    assert!(!replace_limit(&cap, &unset, ""));
    assert!(!replace_limit(&cap, &cap, "4"));
    assert_eq!(saved_limit(&json!({"maxSessions":0})), "0");
}

pub(in super::super) fn update_machine(o: &mut Ops, next: &Value, cx: &mut Cx) {
    if let Some(field) = o.fields.get("limit")
        && replace_limit(&o.data["machine"], next, field.read(cx).value())
    {
        field.update(cx, |e, cx| e.set_value(&saved_limit(next), cx));
    }
    o.data["machine"] = next.clone();
}

pub(super) fn notify(o: &Ops, message: &'static str, cx: &mut Cx) {
    let _ = o.owner.update(cx, |t, cx| {
        t.toast = Some(message.into());
        cx.notify();
    });
}

pub(super) fn save_limit(o: &mut Ops, cx: &mut Cx) {
    let n = match limit_value(
        &o.val("limit", cx),
        count(&o.data["machine"]["sessionCeiling"]),
    ) {
        Ok(n) => n,
        Err(e) => {
            o.error = e;
            cx.notify();
            return;
        }
    };
    // Explicit null restores the default. Omitting the field leaves it alone.
    save!(
        o,
        cx,
        patch_machines_id(&o.id, &Default::default()).json(&json!({"maxSessions":n})),
        move |o, d, cx| {
            if o.demo {
                o.data["machine"]["maxSessions"] = json!(n);
            } else {
                o.data["machine"] = d["machine"].clone();
            }
            o.fields.remove("limit");
            notify(o, "Agent limit saved", cx);
        }
    )
}

fn set_enabled(o: &mut Ops, enabled: bool, cx: &mut Cx) {
    save!(
        o,
        cx,
        patch_machines_id(
            &o.id,
            &MachineChanges {
                enabled: Some(enabled),
                ..Default::default()
            }
        ),
        move |o, d, cx| {
            if o.demo {
                o.data["machine"]["enabled"] = json!(enabled);
            } else {
                update_machine(o, &d["machine"], cx);
            }
            notify(
                o,
                if enabled {
                    "Machine enabled"
                } else {
                    "Machine disabled"
                },
                cx,
            );
        }
    )
}

pub(super) fn settings(o: &mut Ops, phone: bool, cx: &mut Cx) -> Div {
    use ui::forms::{Action, Toggle};
    let m = o.data["machine"].clone();
    let enabled = m["enabled"] == true;
    let p = o.p;
    let dark = p.stage == ui::theme::DARK.stage;
    let heading =
        |label: &'static str| text(label, 14., 20., p.button).font_weight(FontWeight::BOLD);
    let description = |msg: String| text(msg, 11., 16.5, p.quiet);
    let tile = |label: &'static str, content: Div| {
        let danger = label == "DANGER ZONE";
        let (bg, border, ink) = match (danger, dark) {
            (true, false) => (0xfffafa, 0xffe2e2, 0xff6467),
            (true, true) => (0x24191e, 0x402026, 0xfb2c36),
            (false, false) => (0xf9fafb, 0xf3f4f6, p.muted),
            (false, true) => (0x202023, 0x27272a, p.muted),
        };
        col()
            .gap(px(8.))
            .when(!phone, |d| d.flex_1())
            .child(
                ui::rows::tracked(label, 10., 1., ink, FontWeight::BLACK)
                    .ml(px(4.))
                    .line_height(px(15.)),
            )
            .child(
                content
                    .bg(rgb(bg))
                    .border_1()
                    .border_color(rgb(border))
                    .rounded(px(8.))
                    .p(px(16.))
                    .gap(px(16.)),
            )
    };
    let toggle = if phone {
        let weak = cx.weak_entity();
        Toggle::Switch
            .render("enable", "", enabled, p, move |next, _, cx| {
                let _ = weak.update(cx, |o, cx| set_enabled(o, next, cx));
            })
            .aria_label("Enabled")
            .flex_none()
    } else {
        Action::Secondary.render(
            "enable",
            if enabled { "Disable" } else { "Enable" },
            p,
            o.busy,
            cx.listener(move |o, _, _, cx| set_enabled(o, !enabled, cx)),
        )
    };
    let availability = tile("AVAILABILITY",line().child(col().flex_1().gap(px(2.)).child(heading(if enabled {"Enabled"}else{"Disabled"}))
        .child(description("Disabling closes this machine's connection immediately and refuses the next one.".into()))).child(toggle));
    let (title, hint, sources) = agent_limit(&m);
    let field = o.field("limit", "Agent limit", &saved_limit(&m), 1, cx);
    field.update(cx, |e, _| {
        e.placeholder = Some("Default");
        e.numeric = true;
        e.allow_empty = true;
        e.disabled = o.busy;
    });
    let limit = tile(
        "AGENT LIMIT",
        wrap()
            .child(
                col()
                    .flex_1()
                    .flex_basis(px(192.))
                    .gap(px(2.))
                    .child(text(title, 14., 20., p.ink).font_weight(FontWeight::BOLD))
                    .child(description(hint))
                    .child(description(sources)),
            )
            .child(
                line()
                    .flex_none()
                    .child(div().w(px(96.)).child(field))
                    .child(Action::Secondary.render(
                        "save-limit",
                        "Save",
                        p,
                        o.busy,
                        cx.listener(|o, _, _, cx| save_limit(o, cx)),
                    )),
            ),
    );
    let daemon = tile("DAEMON", daemon_controls(o, cx, false, phone));
    let danger = tile(
        "DANGER ZONE",
        line()
            .child(
                col()
                    .flex_1()
                    .gap(px(2.))
                    .child(heading("Delete this machine").text_color(rgb(if dark {
                        0xfb2c36
                    } else {
                        0xe7000b
                    })))
                    .child(
                        description(delete_text(&m, running(o))).text_color(rgb(if dark {
                            0x9f9fa9
                        } else {
                            0x4a5565
                        })),
                    ),
            )
            .child(Action::QuietDanger.render(
                "delete",
                "Delete",
                p,
                o.busy,
                cx.listener(|o, _, _, cx| {
                    o.panel = "Remove machine".into();
                    o.dialog_scroll = Default::default();
                    cx.notify()
                }),
            )),
    );
    let pair = |a, b| {
        div()
            .flex()
            .gap(px(16.))
            .when(phone, |d| d.flex_col())
            .child(a)
            .child(b)
    };
    col().gap(px(24.)).child(heading("Settings")).child(
        col()
            .gap(px(16.))
            .child(pair(availability, limit))
            .child(pair(daemon, danger)),
    )
}
fn disk_fill(d: &Value) -> Option<f64> {
    let total = d["total"].as_f64().filter(|n| *n > 0.)?;
    Some(((total - d["free"].as_f64().unwrap_or_default()) / total * 100.).clamp(0., 100.))
}
fn measured(stamp: &str, now: i64) -> Option<String> {
    let then = chrono::DateTime::parse_from_rfc3339(stamp)
        .ok()?
        .timestamp_millis();
    let secs = (now - then + 500) / 1000;
    Some(if secs < 60 {
        "measured just now".into()
    } else {
        format!("measured {} ago", machines::uptime(secs as u64))
    })
}
#[std::prelude::v1::test]
fn stale_and_missing_readings() {
    let then = "1970-01-01T00:00:00Z";
    assert_eq!(measured("", 0), None);
    assert_eq!(measured(then, -1000).unwrap(), "measured just now");
    assert_eq!(measured(then, 59500).unwrap(), "measured 1m ago");
    assert_eq!(disk_fill(&json!({"total":0})), None);
    assert_eq!(disk_fill(&json!({"total":10,"free":1})), Some(90.));
    assert_eq!(disk_fill(&json!({"total":10,"free":12})), Some(0.));
    assert_eq!(disk_fill(&json!({"total":10})), Some(100.));
}
pub(super) fn resources(o: &Ops, m: &Value, window: &Window) -> Div {
    let p = o.p;
    let dark = p.stage == ui::theme::DARK.stage;
    let mut header = line()
        .justify_between()
        .mb(px(8.))
        .child(text("Resources", 14., 20., p.button).font_weight(FontWeight::BOLD));
    if let Some(label) = measured(s(&m["reportedAt"]), chrono::Utc::now().timestamp_millis()) {
        header = header.child(text(label, 11., 16.5, p.muted))
    }
    let mut info = col().gap(px(8.)).child(header);
    if !m.is_object() {
        return info.child(text(
            "This machine has not reported any readings yet.",
            12.,
            16.,
            p.muted,
        ));
    }
    let tile = |d: Div| {
        d.p(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(if dark { p.line } else { 0xf3f4f6 }))
            .bg(rgb(if dark { 0x1d1d20 } else { 0xfbfcfd }))
    };
    let metric = |label: &'static str| {
        tile(col().flex_1()).child(ui::rows::tracked(
            label,
            10.,
            1.,
            p.muted,
            FontWeight::BLACK,
        ))
    };
    let up = metric("UPTIME").child(
        text(
            m["uptimeSec"]
                .as_u64()
                .map(machines::uptime)
                .unwrap_or_else(|| "—".into()),
            16.,
            24.,
            p.ink,
        )
        .font_weight(FontWeight::BOLD),
    );
    let width = ui::scale::units(window.viewport_size().width);
    let phone = width < 640.;
    let stacked = width < 1356.;
    let load = list(&m["loadAvg"]);
    let mut extra = line().items_stretch().child(up);
    if !load.is_empty() {
        let value = load
            .iter()
            .map(|n| n.as_f64().map_or_else(|| "—".into(), |v| format!("{v:.2}")))
            .collect::<Vec<_>>()
            .join("  ");
        extra = extra.child(
            metric("LOAD")
                .child(
                    text(
                        value,
                        if phone { 12. } else { 14. },
                        if phone { 16. } else { 20. },
                        p.ink,
                    )
                    .font_family(ui::fonts::system_mono())
                    .font_weight(FontWeight::BOLD),
                )
                .child(text("1-, 5- and 15-minute", 11., 16.5, p.muted)),
        );
    } else if stacked {
        extra = extra.child(grow())
    }
    let usage = machines::metrics(m, p);
    info = if stacked {
        info.child(usage).child(extra)
    } else {
        info.child(line().items_stretch().child(usage.flex_1()).child(
            extra.flex_1().when(load.is_empty(), |d| {
                d.w(gpui::relative(1. / 3.)).flex_none()
            }),
        ))
    };
    let disks = list(&m["disks"]);
    let figures = disks
        .iter()
        .map(|d| {
            format!(
                "{} free of {}",
                machines::bytes(&d["free"]),
                machines::bytes(&d["total"])
            )
        })
        .collect::<Vec<_>>();
    // Size both shared columns from the text that is actually shown.
    let width = |value: &str, mono: bool| {
        let mut font = ui::theme::tabular(400);
        if mono {
            font.family = ui::fonts::system_mono().into();
        }
        let run = gpui::TextRun {
            len: value.len(),
            font,
            color: rgb(p.muted).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(
                value.to_owned().into(),
                px(if mono { 12. } else { 11. }),
                &[run],
                None,
            )
            .width
            .ceil()
    };
    let figure_width = figures
        .iter()
        .map(|value| width(value, false))
        .fold(px(0.), |a, b| a.max(b));
    let mount_width = disks
        .iter()
        .map(|d| width(s(&d["mount"]), true))
        .fold(px(0.), |a, b| a.max(b))
        .min(px(if o.narrow { 63. } else { 168. }));
    for (d, figure) in disks.iter().zip(figures) {
        let bar = grow().h(px(6.)).rounded_full().overflow_hidden().when_some(
            disk_fill(d),
            |bar, percent| {
                let color = if percent > 90. {
                    0x9f0712
                } else if dark {
                    0xaec477
                } else {
                    0x6a7282
                };
                bar.bg(rgb(if dark { 0x3f3f46 } else { 0xe5e7eb })).child(
                    div()
                        .rounded_full()
                        .h_full()
                        .w(gpui::relative(percent as f32 / 100.))
                        .bg(rgb(color)),
                )
            },
        );
        info = info.child(
            tile(line().gap(px(12.)))
                .child(
                    text(
                        s(&d["mount"]).to_owned(),
                        12.,
                        16.,
                        if dark { 0xe4e4e7 } else { 0x364153 },
                    )
                    .w(mount_width)
                    .truncate()
                    .font_family(ui::fonts::system_mono()),
                )
                .child(bar)
                .child(
                    text(figure, 11., 16.5, p.muted)
                        .font(ui::theme::tabular(400))
                        .w(figure_width)
                        .text_right(),
                ),
        );
    }
    info
}
