// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V017 · Machine sessions, launch, custom agents and machine settings.
use super::*;

#[path = "machine_detail/settings.rs"]
mod settings;
pub(super) use settings::update_machine;
pub(crate) use settings::version_at_least;
use settings::{
    daemon_controls, daemon_title, delete_text, notify, resources, running, save_limit, settings,
    supports_control, update_text,
};
#[path = "machine_detail/launch.rs"]
mod launch;
#[cfg(test)]
use launch::agent_choices;
pub(super) use launch::attach_picker;
use launch::{consented, launch, start_agent};
#[path = "machine_detail/login.rs"]
mod login;
pub(super) use login::{AgentLogin, close_login, sign_in, ways};
#[cfg(test)]
use login::{LoginEvent, run_login, sign_in_methods};
#[path = "machine_detail/agents.rs"]
mod agents;
#[cfg(test)]
use crate::screens::launch_value;
use agents::custom;
#[cfg(test)]
use agents::{command_line, valid_id, words};
pub(super) use agents::{dismiss_removal, submit_field};

pub(super) fn demo(_: &str) -> Value {
    json!({"machine":{ "id":"m0","name":"Station","hostname":"station","enabled":true,"online":true,"os":"linux","arch":"arm64","version":"1.0.0","sessions":1,"metrics":{"cpuPercent":12.0,"memTotal":17179869184u64,"memAvailable":10737418240u64,"uptimeSec":100000,"loadAvg":[0.12,0.18,0.27],"reportedAt":chrono::Utc::now().to_rfc3339(),"disks":[{"mount":"/","total":512000000000u64,"free":180000000000u64},{"mount":"/data","total":1000000000000u64,"free":42000000000u64}]}},"workspaces":[{"name":"Observatory","id":"w0","workingDirectory":"/observatory"},{"name":"Southern field","id":"w1","workingDirectory":"/south"}],"sessions":[{"id":"s0","machineId":"m0","machineName":"Station","workspaceName":"Observatory","workspaceId":"w0","kind":"acp-gateway","agent":"observer","status":"running","cols":100,"rows":32}],"custom":{"agents":[{"id":"observer","name":"Observer","command":["observer","--stdio"]}]},"agents":[{"name":"Observer","id":"observer"}]})
}
pub(super) async fn load(api: Api, key: &str) -> Result<Value> {
    let (machine, sessions, spaces) = tokio::try_join!(
        get_machines_id(key).send(&api),
        get_machines_id_sessions(key).send(&api),
        get_workspaces().send(&api)
    )?;
    let mut d = json!({"machine":machine.machine,"sessions":sessions.sessions,"workspaces":spaces.workspaces});
    if let Some(rows) = d["workspaces"].as_array_mut() {
        rows.retain(|v| s(&v["archivedAt"]).is_empty())
    }
    if d["machine"]["online"] == true {
        let (agents, custom, gateway) = tokio::join!(
            get_machines_id_acp_agents(key).send(&api),
            get_machines_id_custom_agents(key).send(&api),
            get_machines_id_acp_gateway(key).send(&api)
        );
        if let Ok(agents) = agents {
            d["agents"] = json!(agents.agents)
        }
        d["custom"] = custom
            .map(|c| json!(c))
            .unwrap_or_else(|_| json!({"loadError":"Custom agents didn’t load."}));
        d["gateway"] = gateway
            .map(|c| json!(c))
            .unwrap_or_else(|_| json!({"loadError":"Gateway settings didn’t load."}));
    }
    Ok(d)
}
pub(super) fn live(v: &Value) -> bool {
    matches!(s(&v["status"]), "running" | "starting")
}
pub(super) fn can_restart(v: &Value) -> bool {
    ["id", "workspaceId", "machineId", "kind"]
        .iter()
        .all(|k| !s(&v[*k]).is_empty())
}
fn opened(o: &mut Ops, d: Value, cx: &mut Cx) {
    let key = if o.demo {
        "s0".into()
    } else {
        id(&d["session"])
    };
    if key.is_empty() {
        o.error = "The server did not return a session.".into()
    } else {
        o.go(format!("/sessions/{key}"), cx)
    }
}
pub(super) fn session_icon(action: &str, color: u32) -> Svg {
    if action == "Restart" {
        icon(
            r#"<g stroke-width="2.5"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><polyline points="21 3 21 9 15 9"/></g>"#,
            20.,
            color,
        )
    } else {
        icon(
            r#"<rect x="5" y="5" width="14" height="14" rx="2" fill="black" stroke="none"/>"#,
            16.,
            color,
        )
    }
}

pub(super) fn confirm_session(o: &Ops, cx: &Cx) -> Div {
    let restart = o.panel == "Restart";
    let action = if restart { "Restart" } else { "Stop" };
    o.confirm(
        format!("{action} this session"),
        format!(
            "{} stops now{}. Whatever it is doing is cut off, and its terminal is not kept.",
            session_label(&o.item),
            if restart {
                " and starts again as a new session"
            } else {
                ""
            }
        ),
        action,
        cx,
        move |o, cx| {
            let key = id(&o.item);
            if restart {
                let size = TerminalSize {
                    cols: o.item["cols"].as_i64(),
                    rows: o.item["rows"].as_i64(),
                    ..Default::default()
                };
                save!(o, cx, post_sessions_id_restart(&key, &size), opened)
            } else {
                save!(o, cx, delete_sessions_id(&key), move |o, d, cx| {
                    if o.demo {
                        if let Some(rows) = o.data["sessions"].as_array_mut() {
                            rows.retain(|v| id(v) != key)
                        } else {
                            o.data["session"]["status"] = json!("ended")
                        }
                    }
                    o.saved(d, cx)
                })
            }
        },
    )
}
const SECTIONS: [(&str, &str); 5] = [
    (
        "Sessions",
        r#"<path stroke-width="2" d="M4 6h16M4 12h16M4 18h7"/>"#,
    ),
    (
        "New Session",
        r#"<path stroke-width="2" d="M12 4v16m8-8H4"/>"#,
    ),
    (
        "Custom Agents",
        r#"<path stroke-width="2" d="M17 14v6m-3-3h6M6 10h2a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v2a2 2 0 002 2zm10 0h2a2 2 0 002-2V6a2 2 0 00-2-2h-2a2 2 0 00-2 2v2a2 2 0 002 2zM6 20h2a2 2 0 002-2v-2a2 2 0 00-2-2H6a2 2 0 00-2 2v2a2 2 0 002 2z"/>"#,
    ),
    (
        "Machine Info",
        r#"<path stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"/>"#,
    ),
    (
        "Settings",
        r#"<path stroke-width="2" d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z"/>"#,
    ),
];
fn section_index(index: usize, key: &str) -> Option<usize> {
    let n = SECTIONS.len();
    match key {
        "up" => Some((index + n - 1) % n),
        "down" => Some((index + 1) % n),
        "home" => Some(0),
        "end" => Some(n - 1),
        _ => None,
    }
}
fn sections(o: &Ops, cx: &mut Cx) -> Div {
    let p = o.p;

    let mut nav = col()
        .gap(px(4.))
        .flex_none()
        .when(!o.narrow, |d| d.w(px(192.)));
    for (index, (label, path)) in SECTIONS.into_iter().enumerate() {
        let active = o.tab == label || o.tab.is_empty() && index == 0;
        let color = if active { p.stage } else { p.quiet };

        nav = nav.child(
            o.labelled_action(label, label, cx, move |o, _| {
                if !active {
                    o.close();
                    o.tab = label.into()
                }
            })
            .tab_stop(true)
            .role(Role::Tab)
            .aria_selected(active)
            .on_key_down(cx.listener(move |o, e: &KeyDownEvent, w, cx| {
                if e.keystroke.modifiers == Modifiers::default()
                    && let Some(next) = section_index(index, &e.keystroke.key)
                {
                    cx.stop_propagation();
                    if !o.busy && next != index {
                        o.close();
                        o.tab = SECTIONS[next].0.into();
                        ui::rows::tab_arrows(index, SECTIONS.len())(e, w, cx);
                        cx.notify()
                    }
                }
            }))
            .justify_start()
            .h(px(36.))
            .rounded(px(2.))
            .px(px(16.))
            .gap(px(12.))
            .when(active, |d| {
                d.bg(rgb(if p.stage == ui::theme::DARK.stage {
                    0xffffff
                } else {
                    p.ink
                }))
                .shadow(p.settings_shadow())
            })
            .child(icon(path, 16., color))
            .child(ui::rows::tracked(
                &label.to_uppercase(),
                10.,
                1.,
                color,
                FontWeight::BOLD,
            )),
        );
    }
    nav
}

// Sessions follow the viewport breakpoints. Resource tiles have a
// separate container breakpoint because they share the row with the tabs.
pub(super) fn session_columns(width: f32) -> usize {
    if width >= 1280. {
        3
    } else if width >= 640. {
        2
    } else {
        1
    }
}

#[std::prelude::v1::test]
fn session_grid_breakpoints() {
    assert_eq!(
        [420., 639., 640., 1279., 1280., 1356.].map(session_columns),
        [1, 1, 2, 2, 3, 3]
    );
}

fn sessions(o: &Ops, cx: &Cx) -> Div {
    let rows = list(&o.data["sessions"]);
    let p = o.p;
    let dark = p.stage == ui::theme::DARK.stage;
    let running = rows.iter().filter(|s| live(s)).count();
    let mut page = o
        .card()
        .border_color(rgb(if dark { p.line } else { 0xf3f4f6 }))
        .shadow(ui::theme::shadow_sm())
        .p(px(if o.narrow { 24. } else { 32. }))
        .gap(px(16.))
        .bg(rgb(if dark { 0x18181b } else { p.stage }))
        .child(
            line()
                .gap(px(4.))
                .child(text("Sessions", 14., 20., p.button).font_weight(FontWeight::BOLD))
                .child(
                    text(format!("({running} running)"), 14., 20., p.muted)
                        .font_weight(FontWeight::MEDIUM),
                ),
        );
    if rows.is_empty() {
        return page.child(text(
            "No agents have run on this machine yet.",
            12.,
            16.,
            p.muted,
        ));
    }
    let grid = o
        .sections
        .rows("sessions", rows.len().div_ceil(o.columns), 90., 8.)
        .render(|index| {
            let start = index * o.columns;
            let chunk = &rows[start..(start + o.columns).min(rows.len())];
            let mut group = line().items_start();
            for session in chunk {
                let k = id(session);
                let space = s(&session["workspaceId"]);
                let title = session_label(session);
                let held = o.data["machine"]["needsConfirmation"] == true;
                let (dot, color) = match s(&session["status"]) {
                    "running" if !held => (0x00bc7d, if dark { 0x00d492 } else { 0x009966 }),
                    "starting" if !held => (0xfe9a00, if dark { 0xffb900 } else { 0xe17100 }),
                    "failed" => (0xfb2c36, if dark { 0xff6467 } else { 0xe7000b }),
                    _ => (if dark { 0x52525c } else { p.rail }, p.muted),
                };
                let mut row = line()
                    .items_start()
                    .flex_1()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(if dark { p.line } else { 0xf3f4f6 }))
                    .bg(rgb(if dark { 0x1d1d20 } else { 0xfbfcfd }))
                    .p(px(12.))
                    .child(
                        div()
                            .flex_none()
                            .mt(px(6.))
                            .id(format!("session-dot-{k}"))
                            .tooltip(ui::tooltip::title(s(&session["status"]).to_owned()))
                            .size(px(8.))
                            .rounded_full()
                            .bg(rgb(dot)),
                    )
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                o.link("", format!("/workspaces/{space}"), cx)
                                    .aria_label(format!("Open this workspace, {title}"))
                                    .tooltip(ui::tooltip::title("Open this workspace"))
                                    .min_w_0()
                                    .child(
                                        text(title.to_owned(), 12., 16., p.ink)
                                            .flex_1()
                                            .min_w_0()
                                            .truncate(),
                                    )
                                    .px_0()
                                    .h(px(16.))
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::BOLD)
                                    .justify_start()
                                    .truncate(),
                            )
                            .child(
                                text(summary(session, held), 10., 15., color)
                                    .font(ui::theme::tabular(400))
                                    .truncate(),
                            )
                            .when(!s(&session["error"]).is_empty(), |d| {
                                d.child(text(s(&session["error"]).to_owned(), 10., 15., 0xef4444))
                            }),
                    );
                if live(session) {
                    let locked = o.data["machine"]["needsConfirmation"] == true;
                    let mut actions = line().gap(px(4.)).flex_none().child(
                        o.action(format!("term-{k}"), "", cx, move |o, cx| {
                            if !locked {
                                o.go(format!("/sessions/{k}"), cx)
                            }
                        })
                        .aria_label("Open the terminal")
                        .tooltip(ui::tooltip::title("Open the terminal"))
                        .size(px(28.))
                        .px_0()
                        .rounded(px(6.))
                        .bg(rgb(p.accent))
                        .when(locked, |d| d.opacity(0.5))
                        .child(icon(
                            r#"<path stroke-width="2.5" d="m4 17 6-6-6-6m8 14h8"/>"#,
                            14.,
                            p.stage,
                        )),
                    );
                    for action in ["Restart", "Stop"] {
                        if action == "Restart" && !can_restart(session) {
                            continue;
                        }
                        let item = session.clone();
                        let disabled = action == "Restart" && locked;
                        actions = actions.child(
                            o.action(format!("{action}-{}", id(session)), "", cx, move |o, _| {
                                if !disabled {
                                    o.open(action, item.clone())
                                }
                            })
                            .aria_label(format!("{action} this session"))
                            .tooltip(ui::tooltip::title(format!("{action} this session")))
                            .size(px(28.))
                            .px_0()
                            .rounded(px(6.))
                            .bg(rgb(if dark { 0x27272a } else { p.stage }))
                            .border_1()
                            .border_color(rgb(if dark { 0x3f3f46 } else { p.line }))
                            .when(disabled, |d| d.opacity(0.5))
                            .child(
                                session_icon(action, if dark { 0xd4d4d8 } else { 0x4a5565 })
                                    .size(px(if action == "Restart" { 14. } else { 12. })),
                            ),
                        )
                    }
                    row = row.child(actions)
                }
                group = group.child(row)
            }
            for _ in chunk.len()..o.columns {
                // Match the padding and border in the occupied grid cells.
                group = group.child(grow().px(px(13.)))
            }
            group.into_any_element()
        });
    page = page.child(grid);
    page
}
fn session_label(v: &Value) -> &str {
    let title = s(&v["workspaceName"]).trim();
    if title.is_empty() {
        v["kind"]
            .as_str()
            .filter(|v| !v.is_empty())
            .unwrap_or("agent")
    } else {
        title
    }
}
fn summary(v: &Value, held: bool) -> String {
    let mut parts = Vec::new();
    let kind = v["kind"].as_str().unwrap_or("agent");
    if session_label(v) != kind {
        parts.push(kind.to_owned())
    }
    parts.push(v["status"].as_str().unwrap_or("unknown").to_owned());
    if let Some(n) = v["exitCode"].as_i64() {
        parts.push(format!("exit {n}"))
    }
    if v["restored"] == true {
        parts.push("restored".into())
    }
    if held && live(v) {
        parts.push("waits for the machine to be confirmed".into())
    }
    parts.join(" · ")
}
pub(super) fn render(o: &mut Ops, window: &Window, cx: &mut Cx) -> Div {
    if o.item["spin"] == true || o.item["workspaceLaunch"] == true {
        if o.item["openSignIn"] == true && !o.busy {
            o.item["openSignIn"] = json!(false);
            sign_in(o, cx)
        }
        return ways(o, cx);
    }
    let machine = o.data["machine"].clone();
    if machine.is_null() {
        return col().child(o.link("Machine not found · Machines", "/machines", cx));
    }
    let online = machine["online"] == true;
    let title = machine["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or(machine["hostname"].as_str())
        .unwrap_or("Machine");
    let subtitle = format!(
        "{}/{} · agentrqd {} · {}",
        s(&machine["os"]),
        s(&machine["arch"]),
        machine["version"].as_str().unwrap_or("—"),
        if online { "online" } else { "offline" }
    );
    let mut page = col().flex_none().gap(px(24.)).child(
        line()
            .items_start()
            .mb(px(9.))
            .child(
                o.link("", "/machines", cx)
                    .aria_label("Machines")
                    .child(ui::rows::tracked(
                        "← MACHINES",
                        11.,
                        1.1,
                        o.p.muted,
                        FontWeight::BLACK,
                    ))
                    .px_0()
                    .h(px(32.))
                    .debug_selector(|| "machine-back".into())
                    .text_size(px(11.))
                    .justify_start()
                    .text_color(rgb(o.p.muted))
                    .font_weight(FontWeight::BLACK),
            )
            .child(o.title(title.to_owned(), subtitle).min_w_0()),
    );
    if machine["needsConfirmation"] == true {
        let addr = machine["connectedFrom"]
            .as_str()
            .filter(|v| !v.is_empty())
            .unwrap_or("an unknown address");
        let state = if online {
            "online".to_owned()
        } else {
            machines::offline_label(&machine)
        };
        let prompt = ui::confirmation::Confirmation::new(
            ui::confirmation::Variant::Warning,
            "Confirm this machine",
            o.p,
            o.narrow,
        );
        let mut card=col().gap(px(8.)).child(o.note("Somebody left this account. New work and terminals are paused until you say this machine is yours. Agents that are already running may go on; you can stop them. Do not confirm it if you do not recognise where it connects from. If somebody else could have copied this machine's login, delete the machine and add it again."));
        if machine["tokenNotKept"] == true {
            card=card.child(o.note("It could not save its new login. Free disk space there, or let agentrqd write to its folder, then try again.").text_color(rgb(0xef4444)))
        }
        if machine["needsUpdate"] == true {
            card=card.child(o.note("This agentrqd is too old to get a new login. Confirm it, then update it now, or it asks again.").text_color(rgb(0xef4444)))
        }
        let seen = s(&machine["connectedFrom"]).to_owned();
        let body = card.child(format!("{title} · connects from {addr} · {state}"));
        let footer = prompt.footer().child(
            o.primary(
                if machine["tokenNotKept"] == true {
                    "Try again"
                } else {
                    "It is mine"
                },
                cx,
                move |o, cx| {
                    if !online {
                        return;
                    }
                    let req = MachineConfirmation {
                        connected_from: Some(seen.clone()),
                        ..Default::default()
                    };
                    save!(o, cx, post_machines_id_confirm(&o.id, &req), |o, d, cx| {
                        let message = if o.data["machine"]["needsUpdate"] == true {
                            "Confirmed. Now update agentrqd there"
                        } else {
                            "Confirmed. The new login comes with its next connection"
                        };
                        let _ = o.owner.update(cx, |t, cx| {
                            t.toast = Some(message.into());
                            cx.notify()
                        });
                        o.saved(d, cx)
                    })
                },
            )
            .when(!online, |d| d.opacity(0.5)),
        );
        page = page.child(
            o.card()
                .p_0()
                .border_color(rgb(0xf59e0b))
                .child(prompt.persistent(body, footer)),
        )
    } else if machine["credentialStale"] == true {
        page=page.child(o.note(if machine["needsUpdate"]==true{"This agentrqd is too old to get a new login. Update it now, or it asks again: with Update daemon here when it is offered, or with agentrqd update on that machine."}else{"Somebody left this account and this machine still has its old token. It gets a new one at its next report; if this stays, update agentrqd there."}))
    }
    if machines::needs_serve(&machine) {
        let dark = o.p.stage == ui::theme::DARK.stage;
        let heading = text(machines::offline_label(&machine), 14., 20., o.p.ink)
            .font_weight(FontWeight::BOLD);
        let hint=text(
            "agentrqd is not running there, or cannot reach this server. On the machine, run this to start it again:",
            11.,16.5,o.p.quiet,
        ).mt(px(4.)).whitespace_normal();
        page = page.child(
            o.card()
                .gap_0()
                .bg(rgb(o.p.stage))
                .border_color(rgb(if dark { o.p.line } else { 0xf3f4f6 }))
                .child(heading)
                .child(hint)
                .child(crate::screens::serve_command(o.p).mt(px(8.))),
        );
    }
    if supports_control(s(&machine["version"])) == Some(false) {
        page = page.child(o.note("Update to 0.9.3+ for forks and more."))
    }
    if !s(&machine["availableVersion"]).is_empty() {
        page = page.child(daemon_controls(
            o,
            cx,
            true,
            ui::scale::units(window.viewport_size().width) < 640.,
        ))
    }
    match o.panel.as_str() {
        "Stop" | "Restart" => {
            confirm_session(o, cx);
        }
        "Daemon" => {
            o.confirm(
                daemon_title(&o.item),
                update_text(running(o)),
                if s(&o.item["availableVersion"]).is_empty() {
                    "Restart"
                } else {
                    "Update"
                },
                cx,
                |o, cx| {
                    let req = RestartMachine {
                        version: Some(s(&o.item["availableVersion"]).into()),
                        ..Default::default()
                    };
                    save!(o, cx, post_machines_id_restart(&o.id, &req), |o, _, cx| {
                        let doing = if s(&o.item["availableVersion"]).is_empty() {
                            "restarting"
                        } else {
                            "updating"
                        };
                        let _ = o.owner.update(cx, |t, cx| {
                            t.toast = Some(format!("The machine is {doing}; its sessions will come back as new terminals"));
                            cx.notify()
                        });
                        // A full reload waits for agent discovery on the very
                        // daemon we just stopped. Refresh the server rows only.
                        o.close();
                        if !o.demo {
                            o.refresh(cx);
                        }
                    })
                },
            );
        }
        "Remove machine" => {
            o.confirm(
                "Delete machine",
                delete_text(&machine, running(o)),
                "Delete",
                cx,
                |o, cx| {
                    save!(o, cx, delete_machines_id(&o.id), |o, _, cx| {
                        notify(o, "Machine deleted", cx);
                        o.go("/machines".into(), cx)
                    })
                },
            );
        }
        _ => {}
    }
    if o.tab.is_empty() && list(&o.data["sessions"]).is_empty() {
        o.tab = "New Session".into()
    }
    let layout = div()
        .flex()
        .items_start()
        .gap(px(24.))
        .when(o.narrow, |d| d.flex_col().items_stretch())
        .child(sections(o, cx));
    let content = match o.tab.as_str() {
        "New Session" => launch(o, cx),
        "Custom Agents" => custom(o, cx),
        "Machine Info" => resources(o, &machine["metrics"], window),
        "Settings" => settings(o, ui::scale::units(window.viewport_size().width) < 640., cx),
        _ => sessions(o, cx),
    };
    let resources = matches!(o.tab.as_str(), "New Session" | "Machine Info" | "Settings");
    page.child(
        layout.child(
            col()
                .when(!o.narrow, |d| d.flex_1())
                .when(resources, |d| {
                    d.rounded(px(12.))
                        .shadow(ui::theme::shadow_sm())
                        .border_1()
                        .border_color(rgb(if o.p.stage == ui::theme::DARK.stage {
                            o.p.line
                        } else {
                            0xf3f4f6
                        }))
                        .bg(rgb(o.p.stage))
                        .p(px(if o.narrow { 24. } else { 32. }))
                })
                .child(content),
        ),
    )
}
#[cfg(test)]
mod tests {
    use super::{can_restart, command_line, live, valid_id, words};
    use serde_json::json;
    #[tokio::test]
    async fn sign_in_method_lookup_is_a_single_read_even_when_refused() {
        use crate::shell::actions::test_server::{TestServer, reply};
        for denied in [false, true] {
            let server = TestServer::start(move |req| {
                assert_eq!(req.method, "GET");
                assert_eq!(req.target, "/api/v1/machines/m/agent-sign-in?agent=qa");
                if denied {
                    reply("403 Forbidden", &[], r#"{"error":"Not allowed"}"#)
                } else {
                    reply(
                        "200 OK",
                        &[],
                        r#"{"agent":"qa","ways":[{"kind":"link","id":"browser"}]}"#,
                    )
                }
            })
            .await;
            let methods = super::sign_in_methods(
                super::Api::new(&server.url).unwrap(),
                "m".into(),
                "qa".into(),
            )
            .await;
            if denied {
                assert!(matches!(methods, Err(client::api::Error::Http(403, _))));
            } else {
                assert_eq!(methods.unwrap()["ways"][0]["kind"], "link");
            }
            assert_eq!(server.seen.lock().unwrap().len(), 1);
        }
    }
    #[tokio::test]
    async fn short_lived_login_uses_its_own_exit_even_before_start_returns() {
        use super::{Api, LoginEvent, run_login};
        use crate::shell::actions::test_server::{TestServer, reply};
        use tokio::sync::mpsc::unbounded_channel;
        for status in ["exited", "killed", "failed", "cancel"] {
            let (changes, updates) = unbounded_channel();
            let server = TestServer::start(move |req| {
                if req.method == "DELETE" {
                    return reply("204 No Content", &[], "");
                }
                reply(
                    "202 Accepted",
                    &[],
                    r#"{"session":{"id":"login","status":"starting"}}"#,
                )
            })
            .await;
            let (tx, mut events) = unbounded_channel();
            changes
                .send(json!({"id":"other","status":"failed"}))
                .unwrap();
            changes
                .send(json!({"id":"login","status":"running"}))
                .unwrap();
            if status != "cancel" {
                changes
                    .send(json!({"id":"login","status":status,"exitCode":0,"error":"stopped"}))
                    .unwrap();
            }
            drop(changes);
            run_login(
                Api::new(&server.url).unwrap(),
                "w".into(),
                Default::default(),
                updates,
                tx,
            )
            .await;
            assert!(matches!(events.recv().await,Some(LoginEvent::Started(k)) if k=="login"));
            let result = events.recv().await;
            match status {
                "exited" => assert!(matches!(result, Some(LoginEvent::Done))),
                "cancel" => assert!(result.is_none()),
                _ => assert!(matches!(result,Some(LoginEvent::Failed(e)) if e=="stopped")),
            }
            let requests = server.seen.lock().unwrap();
            assert_eq!(requests[0].target, "/api/v1/workspaces/w/agent/sign-in");
            assert_eq!(requests.len(), if status == "cancel" { 2 } else { 1 });
            if status == "cancel" {
                assert_eq!(requests[1].method, "DELETE");
                assert_eq!(requests[1].target, "/api/v1/sessions/login");
            }
        }
    }
    #[test]
    fn machine_navigation() {
        for (i, key, next) in [
            (0, "up", Some(4)),
            (4, "down", Some(0)),
            (2, "home", Some(0)),
            (2, "end", Some(4)),
            (1, "left", None),
        ] {
            assert_eq!(super::section_index(i, key), next);
        }
    }
    #[test]
    fn machine_choices_and_launch_parameters() {
        let data =
            json!({"agents":[{"id":"a","name":"A"}],"custom":{"agents":[{"id":"a"},{"id":"b"}]}});
        let choices = super::agent_choices(&data);
        assert_eq!(choices.len(), 3);
        assert_eq!(choices[2].0, "b");
        for (field, value, ok) in [
            ("mode", "", true),
            ("mode", "read.only", true),
            ("mode", "--flag", false),
            ("mode", "a/b", false),
            ("model", "a/b:1", true),
            ("model", "a|b", false),
            ("model", r"a\b", false),
            ("model", "a\nb", false),
        ] {
            assert_eq!(super::launch_value(field, value), ok);
        }
        assert!(!super::launch_value("model", &"a".repeat(257)));
        assert!(!super::launch_value("effort", &"x".repeat(129)));
    }
    #[test]
    fn command_parsing() {
        let args = json!(["bin", "two words", "--flag"]);
        assert_eq!(json!(words(&command_line(&args)).unwrap()), args);
        assert!(words("'unfinished").is_none());
        assert!(words("").is_none());
        for bad in ["../run", "a b", "", "-x"] {
            assert!(!valid_id(bad))
        }
        assert!(valid_id("user.agent-1"))
    }
    #[test]
    fn controls() {
        let mut v = json!({"id":"a","workspaceId":"w","machineId":"m","status":"running"});
        assert!(live(&v));
        assert!(!can_restart(&v));
        v["kind"] = "acp-gateway".into();
        assert!(can_restart(&v));
        v["status"] = "ended".into();
        assert!(!live(&v))
    }
}
