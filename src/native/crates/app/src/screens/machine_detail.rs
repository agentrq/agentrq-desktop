// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V017 · Machine sessions, launch, custom agents and machine settings.
use super::*;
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
            o.action(label, "", cx, move |o, _| {
                if !active {
                    o.close();
                    o.tab = label.into()
                }
            })
            .tab_stop(true)
            .role(Role::Tab)
            .aria_selected(active)
            .aria_label(label)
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
fn valid_id(v: &str) -> bool {
    v.len() <= 128
        && v.starts_with(|c: char| c.is_ascii_alphanumeric())
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}
fn words(line: &str) -> Option<Vec<String>> {
    let mut args = vec![];
    let mut quote = None;
    let mut word = String::new();
    for c in line.chars() {
        if Some(c) == quote {
            quote = None
        } else if quote.is_none() && word.is_empty() && matches!(c, '\'' | '"') {
            quote = Some(c)
        } else if quote.is_none() && c.is_whitespace() {
            if !word.is_empty() {
                args.push(std::mem::take(&mut word))
            }
        } else {
            word.push(c)
        }
    }
    if !word.is_empty() {
        args.push(word)
    }
    (quote.is_none() && !args.is_empty()).then_some(args)
}
fn command_line(v: &Value) -> String {
    list(v)
        .iter()
        .map(|x| {
            let w = s(x);
            if w.contains(char::is_whitespace) {
                if w.contains('"') {
                    format!("'{w}'")
                } else {
                    format!("\"{w}\"")
                }
            } else {
                w.into()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
fn gateway_runs(program: &str, fallback: &str) -> String {
    if !program.is_empty() {
        format!("Runs {program}")
    } else if !fallback.is_empty() {
        format!("Runs {fallback}, set on this machine with --acp-gateway.")
    } else {
        "Runs npx -y @agentrq/acp-gateway@latest, the default.".into()
    }
}
fn available(o: &Ops, k: &str, card: &mut Div, cx: &Cx) -> bool {
    let v = &o.data[k];
    let error = s(&v["loadError"]);
    let why = s(&v["unavailable"]);
    if !error.is_empty() {
        *card = std::mem::replace(card, div())
            .child(o.note(error.to_owned()))
            .child(o.action(format!("retry-{k}"), "Retry", cx, Ops::reload));
    } else if o.data["machine"]["online"] != true || !why.is_empty() {
        let msg = match (k, why) {
            ("custom", "outdated") => {
                "Update agentrqd on this machine to add custom agents from here."
            }
            ("custom", _) => {
                "This machine is not connected. Its custom agents show here once it is."
            }
            (_, "outdated") => "Update agentrqd on this machine to set its acp-gateway from here.",
            _ => "This machine is not connected. Its acp-gateway setting shows here once it is.",
        };
        *card = std::mem::replace(card, div()).child(o.note(msg));
    } else {
        return true;
    }
    false
}
fn custom_field(
    o: &mut Ops,
    key: &str,
    label: &str,
    hint: &'static str,
    value: &str,
    cx: &mut Cx,
) -> Div {
    let field = o.field(key, label, value, 1, cx);
    field.update(cx, |e, _| {
        e.placeholder = (!matches!(key, "command" | "program")).then_some(hint);
        e.disabled = o.busy || key == "id" && !id(&o.item).is_empty();
        if matches!(key, "command" | "program") {
            e.code_face = Some(ui::fonts::system_mono())
        }
    });
    col()
        .flex_1()
        .gap(px(6.))
        .child(
            line()
                .gap(px(3.))
                .child(
                    text(
                        label.trim_end_matches(" (optional)").to_owned(),
                        12.,
                        16.,
                        o.p.ink,
                    )
                    .font_weight(FontWeight::BOLD),
                )
                .when(key == "name", |d| {
                    d.child(text("(optional)", 12., 16., o.p.muted).font_weight(FontWeight::MEDIUM))
                }),
        )
        .child(div().relative().child(field).when(
            matches!(key, "command" | "program") && o.val(key, cx).is_empty(),
            |d| {
                let fallback = s(&o.data["gateway"]["default"]);
                let value = if key == "program" && !fallback.is_empty() {
                    fallback
                } else {
                    hint
                };
                d.child(
                    text(
                        value.to_owned(),
                        14.,
                        20.,
                        if o.p.stage == ui::theme::DARK.stage {
                            0x52525c
                        } else {
                            o.p.muted
                        },
                    )
                    .absolute()
                    .left(px(13.))
                    .right(px(13.))
                    .top(px(11.))
                    .font_family(ui::fonts::system_mono())
                    .truncate(),
                )
            },
        ))
}
pub(super) fn submit_field(o: &mut Ops, gateway_field: bool, cx: &mut Cx) {
    if o.tab == "Settings" {
        save_limit(o, cx)
    } else if o.tab == "Custom Agents" {
        if gateway_field {
            let value = o.val("program", cx);
            if value != s(&o.data["gateway"]["program"]) {
                gateway(o, value, cx);
            }
        } else {
            save_custom(o, cx)
        }
    }
}

// The agent editor and gateway form are independent. A removal dialog
// may be opened over either draft, including while editing a different row.
fn edit_agent(o: &mut Ops, agent: Value) {
    o.error.clear();
    o.item = agent;
    o.panel = if o.item.is_null() {
        String::new()
    } else {
        "Edit agent".into()
    };
    for key in ["id", "name", "command"] {
        o.fields.remove(key);
    }
}

pub(super) fn dismiss_removal(o: &mut Ops) {
    o.error.clear();
    o.panel = if id(&o.item).is_empty() {
        String::new()
    } else {
        "Edit agent".into()
    };
    if let Some(item) = o.item.as_object_mut() {
        item.remove("removing");
    }
}

fn save_custom(o: &mut Ops, cx: &mut Cx) {
    if o.busy {
        return;
    }
    let key = o.val("id", cx);
    if !valid_id(&key) {
        return;
    }
    let Some(command) = words(&o.val("command", cx)) else {
        return;
    };
    let body = SaveMachineCustomAgentRequest {
        name: Some(o.val("name", cx)),
        command: Some(command),
        ..Default::default()
    };
    save!(
        o,
        cx,
        put_machines_id_custom_agents_agent(&o.id, &key, &body),
        |o, data, _| {
            if !o.demo {
                o.data["custom"] = data;
            }
            edit_agent(o, Value::Null);
        }
    );
    o.saving_agent = o.busy;
}
fn custom(o: &mut Ops, cx: &mut Cx) -> Div {
    let p = o.p;
    let dark = p.stage == ui::theme::DARK.stage;
    let data = o.data.clone();
    if let Some(key) = o.item["removing"].as_str() {
        let key = key.to_owned();
        o.confirm(
            "Remove custom agent",
            format!("Remove {key} from this machine? Sessions running it now keep running until they end."),
            "Remove",
            cx,
            move |o, cx| {
                save!(
                    o,
                    cx,
                    delete_machines_id_custom_agents_agent(&o.id, &key),
                    |o, data, _| {
                        if !o.demo {
                            o.data["custom"] = data;
                        }
                        if o.item["removing"] == o.item["id"] {
                            edit_agent(o, Value::Null);
                        } else {
                            dismiss_removal(o);
                        }
                    }
                )
            },
        );
    }
    let narrow = o.narrow;
    let heading = |title: &'static str, desc: &'static str| {
        col()
            .gap(px(4.))
            .child(text(title, 14., 20., p.button).font_weight(FontWeight::BOLD))
            .child(text(desc, 11., 16.5, p.quiet).pr(px(if narrow { 6. } else { 12. })))
    };
    let mut card=o.card().p(px(if o.narrow{24.}else{32.})).shadow(ui::theme::shadow_sm()).border_color(rgb(if dark{0x27272a}else{0xf3f4f6})).bg(rgb(if dark{0x18181b}else{p.stage})).gap(px(24.))
 .child(heading("Custom agents","ACP agents the registry does not list, started on this machine from a command you give. agentrqd keeps them on the machine, and New Session lists each by its id."));
    if available(o, "custom", &mut card, cx) {
        let mut agents = col().pb(px(if narrow { 2. } else { 1. }));
        if list(&data["custom"]["agents"]).is_empty() {
            agents = agents.child(text(
                "No custom agents yet. Add one below to start it from New Session.",
                12.,
                16.,
                p.muted,
            ))
        }
        for v in list(&data["custom"]["agents"]) {
            let agent = v.clone();
            let remove_id = id(v);
            let command = command_line(&v["command"]);
            let label = if name(v).is_empty() { id(v) } else { name(v) };
            let action = |d: Row| {
                d.opacity(0.)
                    .group_hover("agent-row", |d| d.opacity(1.))
                    .focus_visible(|d| d.opacity(1.))
            };
            agents = agents.child(
                line()
                    .group("agent-row")
                    .py(px(8.))
                    .child(
                        col()
                            .flex_1()
                            .gap(px(2.))
                            .child(
                                line()
                                    .gap(px(6.))
                                    .child(
                                        text(label, 14., 20., p.ink)
                                            .font_weight(FontWeight::BOLD)
                                            .truncate(),
                                    )
                                    .when(!name(v).is_empty(), |d| {
                                        d.child(
                                            text(id(v), 10., 15., p.quiet)
                                                .font_family(ui::fonts::system_mono()),
                                        )
                                    }),
                            )
                            .child(
                                text(command.clone(), 11., 16.5, p.quiet)
                                    .id(format!("agent-command-{}", id(v)))
                                    .tooltip(ui::tooltip::title(command))
                                    .font_family(ui::fonts::system_mono())
                                    .truncate(),
                            ),
                    )
                    .child(action(
                        o.action(format!("edit-{}", id(v)), "", cx, move |o, _| {
                            edit_agent(o, agent.clone())
                        })
                        .aria_label(format!("Edit {}", id(v)))
                        .tooltip(ui::tooltip::title("Edit"))
                        .child(icon(PENCIL, 14., p.muted)),
                    ))
                    .child(action(
                        o.action(format!("delete-{}", id(v)), "", cx, move |o, _| {
                            o.dialog_scroll = Default::default();
                            o.panel = "Remove custom agent".into();
                            o.item["removing"] = json!(remove_id);
                        })
                        .aria_label(format!("Remove {}", id(v)))
                        .tooltip(ui::tooltip::title("Remove"))
                        .w(px(32.))
                        .child(icon(BIN, 14., p.muted)),
                    )),
            );
        }
        card = card.child(agents);
        if let Some(error) = data["custom"]["error"].as_str() {
            card = card.child(o.note(error.to_owned()).text_color(rgb(0xef4444)))
        }
        let editing = id(&o.item);
        let title = if editing.is_empty() {
            "ADD A CUSTOM AGENT".into()
        } else {
            format!("EDIT {}", editing.to_uppercase())
        };
        let mut key = custom_field(o, "id", "ID", "bub", &editing, cx);
        let value = o.val("id", cx);
        if !value.is_empty() && !valid_id(&value) {
            key = key.child(text(
                "Letters, digits, dots, dashes and underscores, starting with a letter or digit.",
                11.,
                16.5,
                0xef4444,
            ))
        }
        let fields = div()
            .flex()
            .gap(px(16.))
            .when(o.narrow, |d| d.flex_col())
            .child(key)
            .child(custom_field(
                o,
                "name",
                "Name (optional)",
                "Bub",
                &name(&o.item),
                cx,
            ));
        let command=custom_field(o,"command","Command","/usr/local/bin/bub-acp-server",&command_line(&o.item["command"]),cx).flex_none()
 .child(text("The full path of the program that speaks ACP on stdin and stdout, then its arguments, separated by spaces. Put quotes around a path or argument with a space in it. The machine checks the program is there before saving.",11.,16.5,p.quiet).pb(px(2.)));
        let disabled = !valid_id(&value) || words(&o.val("command", cx)).is_none();
        card = card.child(
            col()
                .gap(px(16.))
                .child(
                    ui::rows::tracked(&title, 10., 1., p.muted, FontWeight::BLACK)
                        .line_height(px(15.)),
                )
                .child(fields)
                .child(command)
                .child(
                    line()
                        .justify_end()
                        .when(!editing.is_empty(), |d| {
                            d.child(o.action("cancel-edit", "Cancel", cx, |o, _| {
                                edit_agent(o, Value::Null)
                            }))
                        })
                        .child(
                            o.action("primary-save-custom", "", cx, save_custom)
                                .aria_label(if o.saving_agent {
                                    "Saving…"
                                } else {
                                    "Save agent"
                                })
                                .bg(rgb(p.ink))
                                .rounded(px(4.))
                                .child(ui::rows::tracked(
                                    if o.saving_agent {
                                        "SAVING…"
                                    } else {
                                        "SAVE AGENT"
                                    },
                                    11.,
                                    1.,
                                    p.stage,
                                    FontWeight::BLACK,
                                ))
                                .h(px(38.))
                                .w(px(125.))
                                .when(disabled, |d| {
                                    d.bg(rgb(if dark { 0x5e5e61 } else { 0xb3b3b3 }))
                                }),
                        ),
                ),
        );
    }
    card=card.child(heading("ACP gateway","The program that runs ACP agents on this machine for your account. Without one, agentrqd fetches it with npx; on a machine with no npm registry, install acp-gateway there and give its full path.").mt(px(16.)));
    if available(o, "gateway", &mut card, cx) {
        let program = s(&data["gateway"]["program"]);
        let fallback = s(&data["gateway"]["default"]);
        let field = custom_field(
            o,
            "program",
            "Program",
            "/opt/acp-gateway/bin/acp-gateway",
            program,
            cx,
        )
        .flex_none();
        let changed = o.val("program", cx) != program;
        let error = s(&data["gateway"]["error"]);
        card = card
            .child(field.child(o.note(gateway_runs(program, fallback))))
            .when(!error.is_empty(), |d| {
                d.child(o.note(error.to_owned()).text_color(rgb(0xef4444)))
            })
            .child(
                line()
                    .justify_end()
                    .when(!program.is_empty() || !error.is_empty(), |d| {
                        d.child(
                            o.action("clear", "Clear", cx, |o, cx| gateway(o, String::new(), cx)),
                        )
                    })
                    .child(
                        o.primary("Save", cx, move |o, cx| {
                            if changed {
                                gateway(o, o.val("program", cx), cx)
                            }
                        })
                        .when(!changed, |d| d.opacity(0.3)),
                    ),
            );
    }
    card
}
#[std::prelude::v1::test]
fn gateway_precedence() {
    assert_eq!(gateway_runs("/app", "/fallback"), "Runs /app");
    assert!(
        gateway_runs("", "/fallback").contains("/fallback, set on this machine with --acp-gateway")
    );
    assert!(gateway_runs("", "").ends_with(", the default."));
}
fn gateway(o: &mut Ops, program: String, cx: &mut Cx) {
    save!(
        o,
        cx,
        put_machines_id_acp_gateway(
            &o.id,
            &SetMachineAcpGatewayRequest {
                program: Some(program),
                ..Default::default()
            }
        ),
        |o, data, _| {
            if !o.demo {
                o.data["gateway"] = data;
            }
            o.fields.remove("program");
        }
    )
}
fn machine_key(o: &Ops) -> String {
    if o.key == "V024" {
        s(&o.data["session"]["machineId"]).into()
    } else {
        o.id.clone()
    }
}
#[derive(Default, PartialEq)]
struct Prompt {
    link: String,
    code: String,
    paste: bool,
    enter: bool,
}
// The link can carry a token, and the code authorizes a device.
impl std::fmt::Debug for Prompt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prompt").finish_non_exhaustive()
    }
}

#[std::prelude::v1::test]
fn login_debug_omits_link_and_code() {
    let prompt = read_prompt("https://example.org/?token=private\nABCD-1234");
    assert!(!prompt.link.is_empty() && !prompt.code.is_empty());
    assert_eq!(format!("{prompt:?}"), "Prompt { .. }");
}

fn read_prompt(output: &str) -> Prompt {
    use std::sync::LazyLock;
    static LINK: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r#"https?://[^\s"'<>]+"#).unwrap());
    static CODE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\b[A-Z0-9]{4,5}-[A-Z0-9]{4,5}\b").unwrap());
    static PASTE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?i)\b(paste|enter)\b[^.]*\bcode\b").unwrap());
    let mut prompt = Prompt::default();
    for line in output.lines() {
        let line = line
            .trim_start_matches(|c: char| c.is_whitespace() || ('⠁'..='⣿').contains(&c))
            .trim_start_matches("[auth]")
            .trim();
        if [
            "[acp-gateway]",
            "agentrqd: ",
            "npm ",
            "Running terminal login",
            "Complete the login in your terminal",
            "Logging in with",
        ]
        .iter()
        .any(|p| line.starts_with(p))
        {
            continue;
        }
        if let Some(m) = LINK.find(line) {
            let link = m
                .as_str()
                .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}']);
            if prompt.link.is_empty()
                && let Ok(url) = url::Url::parse(link)
                && !matches!(
                    url.host_str(),
                    None | Some("localhost" | "127.0.0.1" | "[::1]")
                )
            {
                prompt.link = link.to_owned()
            }
        } else if let Some(m) = CODE.find(line) {
            prompt.code = m.as_str().to_owned()
        }
        prompt.enter |= line.to_ascii_lowercase().contains("press enter once");
        prompt.paste |= PASTE.is_match(line);
    }
    prompt.paste &= prompt.code.is_empty();
    prompt
}
#[std::prelude::v1::test]
fn login_prompts() {
    let p = read_prompt(
        "npm https://example.org\nhttp://localhost:8000/\n[auth] https://login.example.com/ABCD-1234).\nPaste your code",
    );
    assert_eq!(p.link, "https://login.example.com/ABCD-1234");
    assert!(p.paste);
    assert!(p.code.is_empty());
    let p = read_prompt("Enter this code: ABCD-12345\nPress Enter once done");
    assert!(!p.paste);
    assert!(p.enter);
    assert_eq!(p.code, "ABCD-12345");
    assert_eq!(
        read_prompt("file:///abc\nhttp://[::1]/test"),
        Prompt::default()
    );
}

// The subscription belongs to the dialog. Closing it, changing methods or leaving
// the page also cancels a session that was still being created.
pub(super) struct AgentLogin {
    _updates: gpui::Subscription,
    _listener: gpui::Task<()>,
    term: Option<Entity<terminal::Terminal>>,
    checking: bool,
}
enum LoginEvent {
    Started(String),
    Done,
    Failed(String),
}
// Login sessions are removed on exit. A GET after that point returns 404
// for both success and failure. Subscribe before starting so a fast login's
// final event waits in the channel until the POST tells us its session id.
async fn run_login(
    api: Api,
    space: String,
    body: StartAgentSignInRequest,
    mut updates: tokio::sync::mpsc::UnboundedReceiver<Value>,
    tx: tokio::sync::mpsc::UnboundedSender<LoginEvent>,
) {
    let key = match post_workspaces_id_agent_sign_in(&space, &body)
        .send(&api)
        .await
    {
        Ok(reply) => reply.session.and_then(|v| v.id).unwrap_or_default(),
        Err(e) => {
            let _ = tx.send(LoginEvent::Failed(e.to_string()));
            return;
        }
    };
    if key.is_empty() {
        let _ = tx.send(LoginEvent::Failed(
            "The machine did not start a sign-in.".into(),
        ));
        return;
    }
    let _ = tx.send(LoginEvent::Started(key.clone()));
    while let Some(change) = updates.recv().await {
        if s(&change["id"]) != key {
            continue;
        }
        let result = match s(&change["status"]) {
            "exited" if change["exitCode"] == 0 => LoginEvent::Done,
            "failed" | "exited" | "killed" => LoginEvent::Failed(s(&change["error"]).into()),
            _ => continue,
        };
        let _ = tx.send(result);
        return;
    }
    let _ = delete_sessions_id(&key).send(&api).await;
}
fn begin_login(o: &mut Ops, cx: &mut Cx) {
    let Some(api) = o.api.clone() else { return };
    let space = s(&o.item["workspaceId"]).to_owned();
    if space.is_empty() {
        o.error = "No workspace selected.".into();
        return;
    }
    let body = StartAgentSignInRequest {
        machine_id: Some(machine_key(o)),
        agent: Some(s(&o.item["agent"]).into()),
        way: Some(id(&o.item["way"])),
        allow_unverified: Some(consented(o)),
        cols: Some(1000),
        rows: Some(40),
        ..Default::default()
    };
    let (tx, mut events) = tokio::sync::mpsc::unbounded_channel();
    o.error.clear();
    let Some(owner) = o.owner.upgrade() else {
        return;
    };
    let (changes, updates) = tokio::sync::mpsc::unbounded_channel();
    let subscription = cx.subscribe(&owner, move |_, _, change: &SessionChanged, _| {
        let _ = changes.send(change.0.clone());
    });
    let client = api.clone();
    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        rt.block_on(run_login(api, space, body, updates, tx));
    });
    let listener = cx.spawn(async move |weak, cx| {
        loop {
            let event = events.recv().await;
            if !weak
                .update(cx, |o, cx| {
                    let Some(login) = o.agent_login.as_mut() else {
                        return false;
                    };
                    match event {
                        Some(LoginEvent::Started(key)) => {
                            let term =
                                cx.new(|cx| terminal::Terminal::login(client.clone(), key, cx));
                            cx.observe(&term, |_, _, cx| cx.notify()).detach();
                            login.term = Some(term);
                        }
                        Some(LoginEvent::Done) => {
                            o.item["done"] = json!(true);
                            o.agent_login = None;
                            if let Some(panel) = &o.agent_panel {
                                panel.update(cx, |p, cx| p.recheck(cx));
                            }
                        }
                        Some(LoginEvent::Failed(error)) => {
                            o.error = format!("The sign-in did not finish. {error}");
                            o.agent_login = None;
                        }
                        None => {
                            o.error = "The sign-in did not finish.".into();
                            o.agent_login = None;
                        }
                    }
                    cx.notify();
                    o.agent_login.is_some()
                })
                .unwrap_or(false)
            {
                break;
            }
        }
    });
    o.agent_login = Some(AgentLogin {
        _updates: subscription,
        _listener: listener,
        term: None,
        checking: false,
    });
}
fn choose_way(o: &mut Ops, v: Value, cx: &mut Cx) {
    o.agent_login = None;
    o.secrets.clear();
    o.fields.remove("login-code");
    o.error.clear();
    o.item["replace"] = json!(false);
    o.item["way"] = v;
    if o.item["way"]["kind"] == "link" {
        begin_login(o, cx)
    }
}
async fn sign_in_methods(api: Api, machine: String, agent: String) -> Result<Value> {
    let methods = get_machines_id_agent_sign_in(&machine)
        .query("agent", &agent)
        .send(&api)
        .await?;
    Ok(json!(methods))
}

pub(super) fn sign_in(o: &mut Ops, cx: &mut Cx) {
    let agent = s(&o.item["agent"]).to_owned();
    if agent.is_empty() {
        o.error = "Select an agent.".into();
        return;
    }
    o.dialog_scroll = Default::default();
    o.panel = "Sign in".into();
    o.data["signIn"] = Value::Null;
    o.item["done"] = json!(false);
    let machine = machine_key(o);
    o.request(
        cx,
        move |api| sign_in_methods(api, machine, agent),
        |o, d, cx| {
            let first = d["ways"][0].clone();
            o.data["signIn"] = d;
            choose_way(o, first, cx)
        },
    )
}
fn save_key(o: &mut Ops, remove: bool, cx: &mut Cx) {
    let way = id(&o.item["way"]);
    let key = if remove {
        String::new()
    } else {
        o.secrets[&way].0.read(cx).value().trim().to_owned()
    };
    if !remove && key.is_empty() {
        return;
    }
    let body = SaveAgentKeyRequest {
        agent: Some(s(&o.item["agent"]).into()),
        way: Some(way.clone()),
        key: Some(key),
        ..Default::default()
    };
    save!(
        o,
        cx,
        put_machines_id_agent_sign_in_key(&machine_key(o), &body),
        move |o, _, _| {
            o.secrets.clear();
            o.item["done"] = json!(!remove);
            o.item["way"]["saved"] = json!(!remove);
            if let Some(rows) = o.data["signIn"]["ways"].as_array_mut() {
                for v in rows {
                    if id(v) == way {
                        v["saved"] = json!(!remove)
                    }
                }
            }
        }
    )
}
fn submit_login(o: &mut Ops, paste: bool, cx: &mut Cx) {
    let line = if paste {
        o.val("login-code", cx)
    } else {
        String::new()
    };
    if paste && line.is_empty() {
        return;
    }
    if let Some(login) = o.agent_login.as_mut() {
        if login
            .term
            .as_ref()
            .is_some_and(|t| t.read(cx).submit_login(&line))
        {
            login.checking = true;
            o.error.clear();
            o.fields.remove("login-code");
        } else {
            o.error = "Reconnecting to the machine. Try again in a moment.".into()
        }
    }
}
pub(super) fn ways(o: &mut Ops, cx: &mut Cx) -> Div {
    let machine = if o.key == "V024" {
        s(&o.item["machineName"]).to_owned()
    } else {
        name(&o.data["machine"])
    };
    let agent = s(&o.item["agent"]).to_owned();
    let way = o.item["way"].clone();
    let done = o.item["done"] == true;
    let workspace = o.item["workspaceLaunch"] == true;
    let machine_dialog = o.key == "V017" && !workspace && o.item["spin"] != true;
    let display = o
        .agent_panel
        .as_ref()
        .filter(|_| workspace || machine_dialog)
        .map(|p| p.read(cx).agent())
        .filter(|a| a.id == agent && !a.name.is_empty())
        .map(|a| a.name)
        .unwrap_or_else(|| agent.clone());
    let context = format!("On {machine}, for every workspace that runs {display} there.");
    let mut panel = if workspace || machine_dialog {
        let close = o
            .action("dismiss-login", "", cx, move |o, cx| {
                dismiss_login(o, workspace, cx);
            })
            .aria_label("Close")
            .size(px(20.))
            .px_0()
            .child(icon(
                r#"<path stroke-width="2" d="M6 6l12 12M6 18L18 6"/>"#,
                16.,
                o.p.muted,
            ));
        let context = gpui::StyledText::new(context).with_highlights([(
            3..3 + machine.len(),
            gpui::HighlightStyle {
                font_weight: Some(FontWeight::SEMIBOLD),
                color: Some(rgb(o.p.ink).into()),
                ..Default::default()
            },
        )]);
        col().relative().flex_none().gap(px(12.))
        .when_else(o.narrow,|d|d.px(px(24.)).pt(px(86.)).pb(px(24.)),|d|d.pl(px(88.)).pr(px(32.)).pt(px(32.)).pb(px(29.)))
        .child(line().absolute().left(px(if o.narrow {24.}else{32.})).top(px(if o.narrow{28.}else{32.})).size(px(40.)).justify_center().rounded(px(8.)).bg(rgb(o.p.hover)).border_1().border_color(rgb(if o.p.stage==ui::theme::DARK.stage {0x3f3f46} else {o.p.line}))
            .child(icon(r#"<path stroke-width="1.75" d="M15 7a2 2 0 012 2m4 0a6 6 0 01-7.743 5.743L11 17H9v2H7v2H4a1 1 0 01-1-1v-2.586a1 1 0 01.293-.707l5.964-5.964A6 6 0 1121 9z"/>"#,20.,o.p.quiet)))
        .child(close.absolute().top(px(if o.narrow{34.}else{37.})).right(px(if o.narrow{20.}else{24.})))
        .child(text(format!("Sign in to {display}"),20.,28.,o.p.ink).font_weight(FontWeight::BOLD).whitespace_normal())
        .child(div().mt(px(-3.)).text_size(px(14.)).line_height(px(23.)).text_color(rgb(o.p.quiet)).whitespace_normal().child(context))
    } else {
        o.card()
            .child(format!("Sign in to {display}"))
            .child(o.note(context))
    };
    let ways = list(&o.data["signIn"]["ways"]);
    if done {
        let message = if way["kind"] == "key" {
            format!("{display} uses this key from its next start.")
        } else {
            format!("{display} is signed in on {machine}.")
        };
        panel = panel.child(
            line()
                .when(workspace, |d| {
                    d.child(icon(
                        r#"<path stroke-width="2.5" d="M5 12l4 4L19 6"/>"#,
                        14.,
                        o.p.ink,
                    ))
                })
                .child(text(message, 13., 20., o.p.ink).whitespace_normal()),
        );
    } else if o.data["signIn"].is_null() && o.busy {
        panel = panel.child(o.note(format!("Asking {machine} how {agent} signs in…")))
    } else if ways.is_empty() {
        if !o.error.is_empty() {
            panel = panel.child(o.action("retry-login", "Try again", cx, sign_in))
        } else {
            panel=panel.child(text(format!("{display} has no sign-in that can be finished from another device. Sign it in on {machine} itself."),11.,18.,o.p.quiet).font_weight(FontWeight::MEDIUM).mt(px(4.)).whitespace_normal())
        }
    } else {
        if ways.len() > 1 {
            let selected = ways
                .iter()
                .position(|entry| id(entry) == id(&way))
                .unwrap_or_default();
            let options = ways
                .iter()
                .map(|entry| {
                    let mut label = name(entry);
                    if label.is_empty() {
                        label = if entry["kind"] == "key" {
                            "API key".into()
                        } else {
                            "Account".into()
                        };
                    }
                    ui::forms::Segment {
                        label,
                        disabled: o.busy,
                    }
                })
                .collect();
            let owner = cx.weak_entity();
            panel = panel.child(ui::forms::segmented(
                "agent-methods",
                "Sign-in method",
                options,
                selected,
                ui::forms::SegmentStyle::Stretch,
                o.p,
                move |index, _, cx| {
                    let _ = owner.update(cx, |o, cx| {
                        if !o.busy
                            && let Some(value) = list(&o.data["signIn"]["ways"]).get(index).cloned()
                        {
                            choose_way(o, value, cx);
                            cx.notify();
                        }
                    });
                },
            ));
        }
        if way["kind"] == "key" {
            if way["saved"] == true && o.item["replace"] != true {
                panel = panel.child(format!("A key is saved on {machine}.")).child(
                    wrap()
                        .child(o.action("remove-key", "Remove", cx, |o, cx| save_key(o, true, cx)))
                        .child(o.action("replace-key", "Replace", cx, |o, _| {
                            o.item["replace"] = json!(true)
                        })),
                )
            } else {
                let link = s(&way["keyLink"]).to_owned();
                if link.starts_with("https://") {
                    panel = panel.child(
                        o.action("get-key", "Get a key", cx, move |_, cx| cx.open_url(&link)),
                    )
                }
                panel=panel.child(o.secret(id(&way),way["keyLabel"].as_str().unwrap_or("API key"),false,cx))
 .child(o.note(format!("Kept on {machine} in a file only you can read. AgentRQ passes it on and never stores it.")))
 .child(o.primary("Save key",cx,|o,cx|save_key(o,false,cx)).when(o.secrets[&id(&way)].0.read(cx).value().trim().is_empty(),|d|d.opacity(0.5)))
            }
        } else if let Some(login) = &o.agent_login {
            let prompt = login
                .term
                .as_ref()
                .map(|t| read_prompt(&t.read(cx).login_prompt()))
                .unwrap_or_default();
            if prompt.link.is_empty() {
                panel = panel.child(o.note(format!("Getting a sign-in link from {machine}…")))
            } else {
                panel = panel
                    .child("1. Open the sign-in page and sign in")
                    .child(
                        o.action("open-link", "Open sign-in page", cx, move |_, cx| {
                            cx.open_url(&prompt.link)
                        }),
                    );
                if !prompt.code.is_empty() {
                    panel = panel.child("2. Enter this code there").child(
                        wrap().child(prompt.code.clone()).child(o.copy(
                            "Device code",
                            prompt.code,
                            cx,
                        )),
                    );
                    if !prompt.enter {
                        panel = panel.child(
                            o.note(format!("{agent} finishes here on its own once you have.")),
                        )
                    }
                }
                if login.checking {
                    panel = panel.child("Signing in…")
                } else if prompt.paste {
                    panel = panel
                        .child(o.input("login-code", "2. Paste the code the page shows", "", 1, cx))
                        .child(o.primary("Sign in", cx, |o, cx| submit_login(o, true, cx)))
                } else if prompt.enter {
                    panel = panel
                        .child(o.primary("I've signed in", cx, |o, cx| submit_login(o, false, cx)))
                } else {
                    panel = panel.child(o.note("Waiting for you…"))
                }
            }
        } else {
            panel = panel.child(o.action("retry-login", "Try again", cx, begin_login))
        }
    }
    if o.item["spin"] == true {
        return panel
            .when(done, |d| {
                d.child(o.primary("Spin up", cx, |o, cx| {
                    close_login(o);
                    let _ = o.owner.update(cx, |t, cx| t.finish_spin_sign_in(true, cx));
                }))
            })
            .child(o.action(
                "close-login",
                if done { "Close" } else { "Cancel" },
                cx,
                |o, cx| {
                    close_login(o);
                    let _ = o.owner.update(cx, |t, cx| t.finish_spin_sign_in(false, cx));
                },
            ));
    }
    if workspace || machine_dialog {
        let label = if done { "Close" } else { "Cancel" };
        let dark = o.p.stage == ui::theme::DARK.stage;
        let mut footer = wrap()
            .when_else(o.narrow, |d| d.justify_center(), |d| d.justify_end())
            .gap(px(12.))
            .px(px(20.))
            .py(px(12.))
            .rounded_b(px(4.))
            .bg(rgb(if dark { 0x121214 } else { 0xfafbfc }))
            .border_t_1()
            .border_color(rgb(o.p.line))
            .child(
                o.action("close-login", "", cx, move |o, cx| {
                    dismiss_login(o, workspace, cx);
                })
                .aria_label(label)
                .h(px(38.))
                .px(px(16.))
                .child(ui::rows::tracked(
                    &label.to_uppercase(),
                    11.,
                    1.1,
                    if dark { 0xd4d4d8 } else { o.p.button },
                    FontWeight::BLACK,
                )),
            );
        if done {
            let title = format!("Start {display}");
            let checking = agent != "claude-code"
                && o.agent_panel
                    .as_ref()
                    .is_some_and(|panel| panel.read(cx).checking);
            footer = footer.child(
                o.action(format!("primary-{title}"), "", cx, move |o, cx| {
                    if machine_dialog {
                        close_login(o);
                    }
                    start_agent(o, cx)
                })
                .aria_label(title.clone())
                .rounded(px(4.))
                .bg(rgb(o.p.ink))
                .h(px(38.))
                .px(px(20.))
                .opacity(if checking { 0.5 } else { 1. })
                .child(ui::rows::tracked(
                    &title.to_uppercase(),
                    11.,
                    1.1,
                    o.p.stage,
                    FontWeight::BLACK,
                )),
            );
        }
        return col().flex_none().child(panel).child(footer);
    }
    panel.child(o.action(
        "close-login",
        if done { "Close" } else { "Cancel" },
        cx,
        |o, cx| {
            close_login(o);
            if let Some(panel) = &o.agent_panel {
                panel.update(cx, |p, cx| p.recheck(cx))
            }
        },
    ))
}
fn dismiss_login(o: &mut Ops, workspace: bool, cx: &mut Cx) {
    close_login(o);
    if workspace {
        let _ = o.owner.update(cx, |t, cx| t.close_workspace_login(cx));
    } else if let Some(panel) = &o.agent_panel {
        panel.update(cx, |p, cx| p.recheck(cx));
    }
}
pub(super) fn close_login(o: &mut Ops) {
    o.agent_login = None;
    o.secrets.clear();
    o.fields.remove("login-code");
    o.panel.clear();
    o.error.clear();
    o.data["signIn"] = Value::Null;
}
fn consented(o: &Ops) -> bool {
    o.item["consent"] == true && o.item["consentFor"] == o.item["agent"]
}
use crate::screens::launch_value;
fn agent_choices(data: &Value) -> Vec<(String, String)> {
    let mut choices = vec![("claude-code".into(), "Claude Code".into())];
    let mut seen = HashSet::from(["claude-code".to_owned()]);
    for v in list(&data["agents"])
        .iter()
        .chain(list(&data["custom"]["agents"]))
    {
        let k = id(v);
        if !k.is_empty() && seen.insert(k.clone()) {
            choices.push((k.clone(), v["name"].as_str().unwrap_or(&k).to_owned()))
        }
    }
    choices
}
fn workspace_blocker(data: &Value, key: &str) -> Option<(String, String)> {
    let spaces = list(&data["workspaces"]);
    let Some(space) = spaces.iter().find(|v| v["id"] == key) else {
        return Some(("No workspace selected.".into(), String::new()));
    };
    if space["agentConnected"] == true {
        return Some((
            "This workspace already has an agent connected.".into(),
            String::new(),
        ));
    }
    if s(&space["workingDirectory"]).is_empty() {
        let parent = s(&space["forkOfId"]);
        if parent.is_empty() {
            return Some(("This workspace has no working directory, so there is nowhere on the machine to run.".into(),key.into()));
        }
        if let Some(v) = spaces.iter().find(|v| v["id"] == parent)
            && s(&v["workingDirectory"]).is_empty()
        {
            let title = name(v);
            return Some((
                format!(
                    "This fork's folder is made from {title}'s, and {title} has no working directory."
                ),
                parent.into(),
            ));
        }
    }
    None
}
fn session_blocker(data: &Value, key: &str) -> Option<(String, String)> {
    if let Some(v) = list(&data["sessions"])
        .iter()
        .find(|v| v["workspaceId"] == key && live(v))
    {
        return Some((
            format!(
                "This machine is already running a {} for that workspace.",
                v["kind"].as_str().unwrap_or("agent")
            ),
            String::new(),
        ));
    }
    None
}
#[std::prelude::v1::test]
fn launch_reasons() {
    let mut data = json!({"workspaces":[{"id":"w","name":"Parent"},{"id":"f","forkOfId":"w"},{"id":"c","agentConnected":true},{"id":"other","forkOfId":"hidden"}]});
    assert!(workspace_blocker(&data, "").is_some());
    assert_eq!(workspace_blocker(&data, "w").unwrap().1, "w");
    assert_eq!(workspace_blocker(&data, "f").unwrap().1, "w");
    assert!(
        workspace_blocker(&data, "c")
            .unwrap()
            .0
            .contains("connected")
    );
    assert!(workspace_blocker(&data, "other").is_none());
    data["workspaces"][0]["workingDirectory"] = json!("/tmp");
    assert!(workspace_blocker(&data, "f").is_none());
    data["sessions"] = json!([{"workspaceId":"f","status":"starting"}]);
    assert!(
        session_blocker(&data, "f")
            .unwrap()
            .0
            .contains("already running")
    );
}
fn launch_blockers(
    data: &Value,
    key: &str,
    pick: &crate::model::Pick,
    consent_needed: bool,
) -> Vec<(String, String)> {
    let m = &data["machine"];
    let machine = if m.is_null() {
        Some("Loading…")
    } else if m["enabled"] == false {
        Some("This machine is disabled. Enable it below to run agents on it.")
    } else if m["online"] != true {
        Some("This machine is offline. Start agentrqd on it, and it will reconnect on its own.")
    } else if m["needsConfirmation"] == true {
        Some("New work and terminals are paused until you say this machine is yours.")
    } else {
        None
    };
    let mut reasons: Vec<_> = [
        machine.map(|s| (s.to_owned(), String::new())),
        workspace_blocker(data, key),
        session_blocker(data, key),
    ]
    .into_iter()
    .flatten()
    .collect();
    let params = [
        ("agent", &pick.agent),
        ("model", &pick.model),
        ("effort", &pick.effort),
        if pick.agent == "claude-code" {
            ("autocompact", &pick.compact)
        } else {
            ("mode", &pick.mode)
        },
    ];
    if let Some((field, _)) = params.iter().find(|(k, v)| !launch_value(k, v)) {
        reasons.push((
            format!("Check the {field} value. The daemon cannot accept it."),
            String::new(),
        ))
    } else if consent_needed {
        reasons.push((
            "Confirm installing this agent without a checksum.".into(),
            String::new(),
        ))
    }
    reasons
}
#[std::prelude::v1::test]
fn simultaneous_blockers() {
    let mut data = json!({"machine":{"online":false},"workspaces":[{"id":"w"}],"sessions":[{"status":"starting","workspaceId":"w"}]});
    let pick = crate::model::Pick {
        agent: "x".into(),
        ..Default::default()
    };
    let reasons = launch_blockers(&data, "w", &pick, true);
    assert_eq!(reasons.len(), 4);
    assert_eq!(reasons[1].1, "w");
    data["machine"]["online"] = json!(true);
    data["workspaces"][0]["workingDirectory"] = json!("/tmp");
    data["sessions"][0]["status"] = json!("stopped");
    assert!(launch_blockers(&data, "w", &pick, false).is_empty());
    data["machine"]["needsConfirmation"] = json!(true);
    assert_eq!(launch_blockers(&data, "w", &pick, false).len(), 1);
}
// Zero means there is no highlighted row yet.
fn next_target(current: usize, count: usize, down: bool) -> usize {
    match (count, down) {
        (0, _) => 0,
        (_, true) => current % count + 1,
        (_, false) if current <= 1 || current > count => count,
        _ => current - 1,
    }
}
fn workspace_options<'a>(spaces: &'a [Value], query: &str) -> Vec<(&'a Value, Option<&'a Value>)> {
    let by_id: HashMap<_, _> = spaces.iter().map(|v| (s(&v["id"]), v)).collect();
    let mut choices = spaces
        .iter()
        .filter(|v| s(&v["name"]).to_lowercase().contains(query))
        .map(|v| {
            let parent = by_id.get(s(&v["forkOfId"])).copied();
            (v, parent)
        })
        .collect::<Vec<_>>();
    choices.sort_by_cached_key(|(v, parent)| {
        (
            crate::model::natural_name(s(&parent.unwrap_or(v)["name"])),
            id(parent.unwrap_or(v)),
            parent.is_some(),
            crate::model::natural_name(s(&v["name"])),
        )
    });
    choices
}
#[std::prelude::v1::test]
fn workspace_search_order_and_keys() {
    let spaces = json!([{"id":"f","name":"Sky-west","forkOfId":"p"},{"id":"z","name":"Zoom","forkOfId":"missing"},{"id":"p","name":"Sky"}]);
    let rows = workspace_options(list(&spaces), "");
    assert_eq!(
        rows.iter().map(|(w, _)| id(w)).collect::<Vec<_>>(),
        ["p", "f", "z"]
    );
    assert!(rows[2].1.is_none());
    assert_eq!(
        id(workspace_options(list(&spaces), "west")[0].1.unwrap()),
        "p"
    );
    assert_eq!(next_target(0, 0, true), 0);
    assert_eq!(next_target(0, 3, false), 3);
    assert_eq!(next_target(3, 3, true), 1);
    assert_eq!(next_target(1, 3, false), 3);
    assert_eq!(next_target(2, 3, false), 1);
}
fn finish_workspace_search(o: &mut Ops, picked: Option<&str>) {
    if let Some(key) = picked
        && o.item["workspaceId"] != key
    {
        o.item["workspaceId"] = json!(key);
        o.agent_panel = None;
        o.item["consent"] = json!(false);
        o.item["done"] = json!(false);
    }
    o.fields.remove("workspace-search");
    o.workspace_scroll = ScrollHandle::new();
    o.selected = 0;
    o.picker.clear()
}
fn workspace_picker(o: &mut Ops, cx: &mut Cx) -> Div {
    let spaces = list(&o.data["workspaces"]).to_vec();
    let mut form = col()
        .gap(px(2.))
        .child(text("Run an agent here", 14., 20., o.p.button).font_weight(FontWeight::BOLD));
    let help = "Starts it in the workspace's folder on this machine";
    if let [v] = spaces.as_slice() {
        return form.child(o.note(format!("{help}: {}, your only workspace.", name(v))));
    }
    form = form
        .child(text(format!("{help}."), 11., 16.5, o.p.quiet))
        .child(div().h(px(20.)))
        .when(!o.narrow, |d| {
            d.child(
                ui::rows::tracked("WORKSPACE", 10., 1., o.p.muted, FontWeight::BLACK).mb(px(4.)),
            )
        });
    if spaces.is_empty() {
        return form.child(o.note("No workspaces yet."));
    }
    let selected = spaces
        .iter()
        .find(|v| v["id"] == o.item["workspaceId"])
        .map(name)
        .unwrap_or_default();
    let p = o.p;
    let dark = p.stage == ui::theme::DARK.stage;
    let frame = line()
        .h(px(42.))
        .px(px(12.))
        .border_1()
        .border_color(rgb(if dark { 0x3f3f46 } else { 0xd1d5dc }))
        .bg(rgb(if dark { 0x09090b } else { p.stage }))
        .rounded(px(8.))
        .child(icon(ui::icons::WORKSPACE_ICON, 16., p.muted));
    if o.picker != "workspaceId" {
        return form.child(
            frame
                .id("pick-workspace")
                .role(Role::ComboBox)
                .focusable()
                .tab_stop(true)
                .focus_visible(ui::rows::focus_ring)
                .on_key_down(cx.listener(|o, e: &KeyDownEvent, _, cx| {
                    if matches!(e.keystroke.key.as_str(), "down" | "up" | "enter" | "space") {
                        o.picker = "workspaceId".into();
                        o.fields.remove("workspace-search");
                        o.selected = 0;
                        cx.stop_propagation();
                        cx.notify()
                    }
                }))
                .aria_label("Search workspaces")
                .cursor_text()
                .on_click(cx.listener(|o, _, _, cx| {
                    o.picker = "workspaceId".into();
                    o.fields.remove("workspace-search");
                    o.selected = 0;
                    cx.notify()
                }))
                .child(
                    text(
                        if selected.is_empty() {
                            "Search workspaces".to_string()
                        } else {
                            selected.clone()
                        },
                        14.,
                        20.,
                        if selected.is_empty() { p.muted } else { p.ink },
                    )
                    .truncate(),
                ),
        );
    }
    let fresh = !o.fields.contains_key("workspace-search");
    let field = o.field("workspace-search", "Search workspaces", &selected, 1, cx);
    if fresh {
        field.update(cx, |editor, _| {
            editor.placeholder = Some("Search workspaces");
            editor.inline = Some(ui::editor::Inline {
                size: 14.,
                weight: FontWeight::NORMAL,
                line: 20.,
                height: 24.,
            });
        });
        o.item["workspaceTyped"] = json!(false);
        cx.subscribe(&field, |o, _, ev, cx| {
            if matches!(ev, EditorEvent::Changed) {
                o.item["workspaceTyped"] = json!(true);
                cx.notify()
            }
        })
        .detach();
    }
    let q = if o.item["workspaceTyped"] == true {
        o.val("workspace-search", cx).to_lowercase()
    } else {
        String::new()
    };
    let matches = workspace_options(&spaces, &q);
    let scroll = o.workspace_scroll.clone();
    let mut rows = col()
        .id("workspace-choices")
        .role(Role::ListBox)
        .aria_label("Workspaces")
        .max_h(px(256.))
        .track_scroll(&scroll)
        .overflow_y_scroll();
    let count = matches.len().min(50);
    let active = o
        .selected
        .checked_sub(1)
        .and_then(|i| matches.get(i))
        .map(|(v, _)| id(v));
    for (i, &(v, parent)) in matches.iter().take(50).enumerate() {
        let key = id(v);
        let dir = s(&v["workingDirectory"]);
        let (note, tone) = if v["agentConnected"] == true {
            ("AGENT RUNNING".to_string(), 0x009966)
        } else if dir.is_empty()
            && (s(&v["forkOfId"]).is_empty()
                || parent.is_some_and(|v| s(&v["workingDirectory"]).is_empty()))
        {
            ("NO FOLDER SET".to_string(), 0xe17100)
        } else if !dir.is_empty() {
            (dir.to_owned(), p.muted)
        } else if let Some(parent) = parent {
            (
                format!(
                    "a folder will be made from {}",
                    s(&parent["workingDirectory"])
                ),
                p.muted,
            )
        } else {
            ("a folder will be made for this fork".into(), p.muted)
        };
        let label = if let Some(parent) = parent {
            let slug = |v: &Value| {
                name(v)
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join("-")
                    .to_lowercase()
            };
            let full = slug(v);
            full.strip_prefix(&format!("{}-", slug(parent)))
                .filter(|x| !x.is_empty())
                .unwrap_or(&full)
                .to_owned()
        } else {
            name(v)
        };
        let chosen = v["id"] == o.item["workspaceId"];
        rows = rows.child(
            o.action(format!("workspace-{key}"), "", cx, move |o, _| {
                finish_workspace_search(o, Some(&key))
            })
            .aria_label(label.clone())
            .aria_selected(chosen)
            .h(px(28.))
            .justify_start()
            .gap(px(8.))
            .when(o.selected == i + 1, |row| row.bg(rgb(p.hover)))
            .when(parent.is_some(), |row| row.pl(px(24.)))
            .on_mouse_move(cx.listener(move |o, _, _, cx| {
                if o.selected != i + 1 {
                    o.selected = i + 1;
                    cx.notify()
                }
            }))
            .child(icon(
                if parent.is_some() {
                    ui::icons::FORK
                } else {
                    ui::icons::WORKSPACE_ICON
                },
                14.,
                p.quiet,
            ))
            .child(
                text(label, 12., 16., p.ink)
                    .font_weight(if chosen {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .truncate(),
            )
            .child(div().flex_1())
            .child(
                text(note, 10., 14., tone)
                    .when(tone == p.muted, |d| d.font_family(ui::fonts::system_mono()))
                    .truncate(),
            ),
        );
    }
    if matches.is_empty() {
        rows = rows.child(o.note("Nothing matches."))
    }
    if matches.len() > 50 {
        rows = rows.child(o.note(format!(
            "{} more. Keep typing to narrow the list.",
            matches.len() - 50
        )))
    }
    let menu = col()
        .id("workspace-options")
        .occlude()
        .p(px(4.))
        .border_1()
        .border_color(rgb(p.line))
        .rounded(px(12.))
        .bg(rgb(p.stage))
        .shadow(ui::theme::shadow_2xl())
        .child(rows);
    let menu = col()
        .pt(px(45.))
        .child(menu)
        .on_mouse_down_out(cx.listener(|o, _, _, cx| {
            finish_workspace_search(o, None);
            cx.notify()
        }));
    form.child(
        frame
            .relative()
            .child(grow().child(field))
            .capture_key_down(cx.listener(move |o, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "up" | "down" => {
                        o.selected = next_target(o.selected, count, event.keystroke.key == "down");
                        if o.selected > 0 {
                            scroll.scroll_to_item(o.selected - 1)
                        }
                    }
                    "enter" if active.is_some() => finish_workspace_search(o, active.as_deref()),
                    "escape" => finish_workspace_search(o, None),
                    "tab" => {
                        finish_workspace_search(o, None);
                        cx.notify();
                        return;
                    }
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify()
            }))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .child(deferred(menu).with_priority(2)),
            ),
    )
}
pub(super) fn attach_picker(o: &mut Ops, launch: Entity<crate::agent_picker::Picker>, cx: &mut Cx) {
    use crate::agent_picker;
    cx.observe(&launch, |_, _, cx| cx.notify()).detach();
    cx.subscribe(&launch, |o, source, event, cx| {
        if o.agent_panel.as_ref() == Some(&source)
            && let agent_picker::Event::Change(d) = event
            && o.item["agent"] != d.agent
        {
            o.item["consent"] = json!(false);
            o.item["done"] = json!(false);
            o.item["agent"] = json!(d.agent);
            cx.notify()
        }
    })
    .detach();
    o.agent_panel = Some(launch)
}
fn launch(o: &mut Ops, cx: &mut Cx) -> Div {
    if o.item["workspaceId"].is_null() && list(&o.data["workspaces"]).len() == 1 {
        o.item["workspaceId"] = o.data["workspaces"][0]["id"].clone()
    }
    let mut form = workspace_picker(o, cx);
    let choices = agent_choices(&o.data);
    use crate::agent_picker::{self, Picker, Purpose};
    let ws = s(&o.item["workspaceId"]).to_string();
    if o.agent_panel
        .as_ref()
        .is_none_or(|e| e.read(cx).workspace != ws || e.read(cx).machine != o.id)
    {
        let initial = Default::default();
        let launch = cx.new(|cx| {
            let mut picker = Picker::new(
                ws,
                o.id.clone(),
                Purpose::Launch,
                vec![],
                choices,
                initial,
                Default::default(),
                o.p,
                cx,
            );
            picker.machine_form = true;
            picker
        });
        o.item["agent"] = json!(launch.read(cx).draft.agent);
        attach_picker(o, launch, cx);
    }
    let launch = o.agent_panel.as_ref().unwrap();
    form = form
        .child(div().h(px(20.)))
        .when(!o.narrow, |d| {
            d.child(ui::rows::tracked("AGENT", 10., 1., o.p.muted, FontWeight::BLACK).mb(px(4.)))
        })
        .child(
            agent_picker::embedded(launch, o.p, cx)
                .max_w_full()
                .rounded(px(8.)),
        );
    let picker = launch.read(cx);
    let needs_sign_in = picker.needs_sign_in();
    let agent = s(&o.item["agent"]).to_owned();
    let gateway = agent != "claude-code";

    let unverified = gateway
        && (picker.unverified.contains(&agent)
            || list(&o.data["agents"])
                .iter()
                .any(|v| v["id"] == agent && v["unverified"] == true));
    if unverified {
        let selected = agent.clone();
        form = form.child(ui::forms::Toggle::CheckBox.render(
            "allow",
            &crate::screens::install_warning(&agent),
            consented(o),
            o.p,
            {
                let weak = cx.weak_entity();
                move |on, _, cx| {
                    let _ = weak.update(cx, |o, cx| {
                        o.item["consent"] = json!(on);
                        o.item["consentFor"] = json!(selected);
                        cx.notify()
                    });
                }
            },
        ));
    }
    let blockers = launch_blockers(
        &o.data,
        s(&o.item["workspaceId"]),
        &picker.draft,
        unverified && !consented(o),
    );
    let disabled = !blockers.is_empty() || picker.checking_launch() || o.busy;
    let mut reasons = col().gap(px(4.)).flex_1();
    for (why, fix) in blockers {
        reasons = reasons.child(text(why, 11., 16.5, o.p.quiet));
        if !fix.is_empty() {
            let label = if fix == s(&o.item["workspaceId"]) {
                "Set one in workspace settings".to_owned()
            } else {
                let parent = list(&o.data["workspaces"])
                    .iter()
                    .find(|v| v["id"] == fix)
                    .map(name)
                    .unwrap_or_default();
                format!("Set one in {parent}'s settings")
            };
            reasons = reasons.child(
                o.link(&label, format!("/workspaces/{fix}/settings"), cx)
                    .underline(),
            );
        }
    }
    let start = if o.busy {
        "Starting…".to_owned()
    } else {
        format!("Start {}", picker.agent().name)
    };
    if o.item["openSignIn"] == true && !o.busy {
        o.item["openSignIn"] = json!(false);
        sign_in(o, cx);
    }
    if o.panel == "Sign in" {
        let body = ways(o, cx);
        let card = col()
            .id("agent-sign-in")
            .role(Role::Dialog)
            .aria_label(format!("Sign in to {}", s(&o.item["agent"])))
            .map(|d| ui::scale::scroll(d, &o.dialog_scroll))
            .occlude()
            .w_full()
            .max_w(px(448.))
            .max_h_full()
            .overflow_y_scroll()
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(o.p.line))
            .bg(rgb(o.p.stage))
            .shadow(ui::theme::shadow_2xl())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(body);
        o.modal.replace(Some(
            div()
                .flex()
                .justify_center()
                .w_full()
                .max_h_full()
                .child(ui::overlay::dialog(card)),
        ));
    }
    let sign = needs_sign_in && o.item["done"] != true;
    let weak = cx.weak_entity();
    let action = ui::forms::Action::Primary.render(
        "launch-start",
        if sign { "Sign in" } else { &start },
        o.p,
        if sign { o.busy } else { disabled },
        move |_, _, cx| {
            let _ = weak.update(cx, |o, cx| {
                if sign {
                    sign_in(o, cx)
                } else {
                    start_agent(o, cx)
                };
                cx.notify()
            });
        },
    );
    form.child(
        line()
            .mt(px(23.))
            .gap(px(12.))
            .when(o.narrow, |d| d.flex_col().items_stretch())
            .child(reasons)
            .child(action.when(o.narrow, |d| d.w_full())),
    )
}
fn start_agent(o: &mut Ops, cx: &mut Cx) {
    let agent = s(&o.item["agent"]).to_owned();
    let gateway = agent != "claude-code";
    let Some(panel) = &o.agent_panel else { return };
    let picker = panel.read(cx);
    if picker.draft.agent != agent
        || gateway && picker.checking
        || picker.needs_sign_in() && o.item["done"] != true
    {
        return;
    }
    let draft = picker.draft.clone();
    let unverified = gateway
        && (picker.unverified.contains(&agent)
            || list(&o.data["agents"])
                .iter()
                .any(|v| v["id"] == agent && v["unverified"] == true));
    let space = s(&o.item["workspaceId"]);
    if let Some((why, _)) =
        launch_blockers(&o.data, space, &draft, unverified && !consented(o)).first()
    {
        o.error = why.clone();
        return;
    }
    let saved = draft.clone();
    let ws = space.to_owned();
    let optional = |v: String| (!v.is_empty()).then_some(v);
    let body = LaunchAgent {
        machine_id: Some(o.id.clone()),
        kind: Some(
            if gateway {
                "acp-gateway"
            } else {
                "claude-code"
            }
            .into(),
        ),
        agent: gateway.then(|| agent.clone()),
        model: optional(draft.model),
        effort: optional(draft.effort),
        mode: if gateway { optional(draft.mode) } else { None },
        autocompact: if gateway {
            None
        } else {
            optional(draft.compact)
        },
        allow_unverified: Some(unverified && consented(o)),

        cols: Some(100),
        rows: Some(32),
        ..Default::default()
    };
    save!(
        o,
        cx,
        post_workspaces_id_agent(space, &body),
        move |o, d, cx| {
            let ok = o.demo || !id(&d["session"]).is_empty();
            opened(o, d, cx);
            if ok {
                crate::agent_picker::remember(&ws, &o.id, &saved, cx);
                let _ = o.owner.update(cx, |t, cx| {
                    t.toast = Some("Asked the machine to start the agent".into());
                    cx.notify()
                });
            }
        }
    )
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
fn supports_control(version: &str) -> Option<bool> {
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
fn update_text(n: usize) -> String {
    match n {
        0 => "Nothing is running on it.".into(),
        1 => "Stops 1 running session and starts it again. Unsaved work is lost.".into(),
        _ => format!("Stops {n} running sessions and starts them again. Unsaved work is lost."),
    }
}
fn delete_text(m: &Value, n: usize) -> String {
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
fn daemon_title(m: &Value) -> String {
    let version = s(&m["availableVersion"]);
    if version.is_empty() {
        "Restart agentrqd".into()
    } else {
        format!("Update agentrqd to {version}")
    }
}
fn running(o: &Ops) -> usize {
    list(&o.data["sessions"]).iter().filter(|v| live(v)).count()
}
fn daemon_controls(o: &Ops, cx: &Cx, banner: bool, phone: bool) -> Div {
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

pub(super) fn update_machine(o: &mut Ops, next: &Value, cx: &mut Cx) {
    if let Some(field) = o.fields.get("limit")
        && replace_limit(&o.data["machine"], next, field.read(cx).value())
    {
        field.update(cx, |e, cx| e.set_value(&saved_limit(next), cx));
    }
    o.data["machine"] = next.clone();
}

fn notify(o: &Ops, message: &'static str, cx: &mut Cx) {
    let _ = o.owner.update(cx, |t, cx| {
        t.toast = Some(message.into());
        cx.notify();
    });
}

fn save_limit(o: &mut Ops, cx: &mut Cx) {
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

fn settings(o: &mut Ops, phone: bool, cx: &mut Cx) -> Div {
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
fn resources(o: &Ops, m: &Value, window: &Window) -> Div {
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
        col()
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
                    .h(px(16.5))
                    .text_size(px(11.))
                    .justify_start()
                    .text_color(rgb(o.p.muted))
                    .font_weight(FontWeight::BLACK),
            )
            .child(o.title(title.to_owned(), subtitle).flex_none()),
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
