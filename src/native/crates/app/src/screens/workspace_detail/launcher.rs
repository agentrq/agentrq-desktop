// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Machine availability, held sessions and launch consent.
use super::*;

fn available(m: &Value) -> bool {
    m["enabled"] == true && m["online"] == true && m["needsConfirmation"] != true
}
fn held_machine<'a>(machines: &'a [Value], session: &Value) -> Option<&'a Value> {
    let live = matches!(string(session, "status"), "starting" | "running");
    let any = machines.iter().any(available);
    machines.iter().find(|m| {
        m["enabled"] == true
            && m["online"] == true
            && m["needsConfirmation"] == true
            && (!any || live && session["machineId"] == m["id"])
    })
}
fn launch_params(
    machine: &str,
    agent: &str,
    unverified: bool,
    allowed: bool,
    fields: [String; 3],
) -> Result<Value, String> {
    let gateway = agent != "claude-code";
    if machine.is_empty() || agent.is_empty() || !screens::launch_value("agent", agent) {
        return Err("Pick what to run.".into());
    }
    let mut body = json!({"machineId":machine,"kind":if gateway{"acp-gateway"}else{"claude-code"},"cols":100,"rows":30});
    if gateway {
        body["agent"] = json!(agent);
        if unverified {
            if !allowed {
                return Err("Confirm installing this agent without a checksum.".into());
            }
            body["allowUnverified"] = json!(true);
        }
    }
    for (key, value) in [
        "model",
        "effort",
        if gateway { "mode" } else { "autocompact" },
    ]
    .into_iter()
    .zip(fields)
    {
        let v = value.trim();
        if !screens::launch_value(key, v) {
            return Err(format!(
                "Check the {key} value. The daemon cannot accept it."
            ));
        }
        if !v.is_empty() {
            body[key] = json!(v)
        }
    }
    Ok(body)
}
pub(super) fn launcher(t: &mut Desktop, id: &str, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    if t.demo && t.work.data.is_none() {
        t.work.data = Some(data.clone())
    }
    let machines = list(data, "machines");
    let empty = list(data, "tasks").is_empty() && !t.board.tasks.iter().any(|v| v.key.space == id);
    let mut panel = column()
        .items_center()
        .gap(px(8.))
        .child(
            row()
                .size(px(64.))
                .justify_center()
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(if t.dark { p.rail } else { 0xf3f4f6 }))
                .bg(rgb(if t.dark { p.line } else { p.stage }))
                .shadow(ui::theme::shadow_sm())
                .mb(px(12.))
                .child(icon(
                    r#"<path stroke-width="1.5" d="M13 10V3L4 14h7v7l9-11h-7z"/>"#,
                    32.,
                    p.muted,
                )),
        )
        .child(
            text(
                if empty {
                    "Start your first agent"
                } else {
                    "Agent is Offline"
                },
                20.,
                28.,
                p.button,
            )
            .font_weight(FontWeight::BLACK),
        );
    if machines.is_empty() {
        return panel
            .child(
                text(
                    "This workspace is offline. Set up a machine to run its agent.",
                    14.,
                    22.,
                    p.quiet,
                )
                .text_center(),
            )
            .child(
                button(
                    "setup",
                    "Set up a machine",
                    Palette {
                        line: p.accent,
                        ..p
                    },
                    cx,
                    |t, _, _| t.visit("/machines".into()),
                )
                .mt(px(24.))
                .bg(rgb(p.accent))
                .w_full()
                .max_w(px(420.))
                .h(px(38.))
                .rounded(px(4.))
                .justify_center()
                .child(caps("Set up a machine", p.stage)),
            );
    }
    if let Some(held) = held_machine(machines, &data["session"]) {
        let name = held["name"]
            .as_str()
            .filter(|n| !n.is_empty())
            .unwrap_or(string(held, "hostname"));
        panel = panel
            .child(text(
                format!("Agent Offline. {name} waits to be confirmed."),
                11.,
                16.5,
                0xe7000b,
            ))
            .child(link(
                "Confirm the machine",
                format!("/machines/{}", string(held, "id")),
                p,
                cx,
            ));
    }
    use crate::agent_picker::{self, Picker, Purpose};
    use ui::forms::Action;
    let mut online = machines.iter().filter(|v| available(v)).collect::<Vec<_>>();
    online.sort_by_key(|m| string(m, "name").to_lowercase());
    if online.is_empty() {
        if held_machine(machines, &data["session"]).is_some() {
            return panel;
        }
        if let Some(m) = machines
            .iter()
            .filter(|m| m["enabled"] != false && m["online"] != true)
            .max_by_key(|m| string(m, "lastSeenAt"))
        {
            let name = m["name"]
                .as_str()
                .filter(|v| !v.is_empty())
                .unwrap_or(string(m, "hostname"));
            return panel
                .child(
                    text(
                        format!("{name} is offline. On it, run this to start agentrqd again:"),
                        14.,
                        22.75,
                        p.quiet,
                    )
                    .max_w(px(420.))
                    .text_center()
                    .whitespace_normal()
                    .font_weight(FontWeight::MEDIUM),
                )
                .child(screens::serve_command(p).mt(px(24.)).max_w(px(420.)));
        }
        return panel.child(link("Set up a machine", "/machines", p, cx));
    }
    panel = panel.child(
        text(
            "No agent is running here. Start one on your machine.",
            14.,
            22.75,
            p.quiet,
        )
        .text_center()
        .whitespace_normal()
        .font_weight(FontWeight::MEDIUM),
    );
    let previous = agent_picker::last_machine(id, cx);
    let machine = [t.work.get("machine"), previous]
        .into_iter()
        .find(|k| online.iter().any(|m| string(m, "id") == *k))
        .unwrap_or_else(|| {
            if online.len() == 1 {
                string(online[0], "id")
            } else {
                ""
            }
        })
        .to_owned();
    t.work.set("machine", &machine);
    let open = t.work.get("launch-open") == "yes";
    let only = online.len() == 1;
    let mut controls = actions().justify_end().gap(px(8.));
    if !only {
        for m in online.iter() {
            let key = string(m, "id").to_owned();
            controls = controls.child(chip(
                string(m, "name"),
                machine == key,
                p,
                cx,
                move |t, _, _| {
                    if t.work.get("machine") != key {
                        t.work.set("machine", &key);
                        t.work.set("allow-install", "");
                    }
                },
            ));
        }
        controls = controls.child(div().flex_1());
    }
    let mut form = column().w_full().max_w(px(672.)).gap(px(16.)).when(
        query(&t.path, "start") != "agent",
        |d| {
            d.border_1()
                .border_color(rgb(p.line))
                .rounded(px(12.))
                .p(px(20.))
                .bg(rgb(p.stage))
        },
    );
    let mut header = row()
        .justify_between()
        .child(text("Start an agent", 14., 20., p.button).font_weight(FontWeight::BOLD));
    if only {
        header = header.child(
            row()
                .gap(px(6.))
                .child(icon(ui::icons::MACHINE_ICON, 14., p.muted))
                .child(
                    text(string(online[0], "name").to_owned(), 11., 16.5, p.muted)
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD),
                ),
        );
    }
    form = form.child(header);
    let mut reasons = column().gap(px(4.));
    let mut blocked = machine.is_empty();
    if blocked {
        reasons = reasons.child(hint("Pick a machine to run on.", p))
    }
    {
        if let Some(space) = t.board.space(id).filter(|s| s.directory.is_empty()) {
            if space.parent.is_empty() {
                blocked = true;
                reasons=reasons.child(hint("This workspace has no working directory, so there is nowhere on the machine to run.",p))
                    .child(link("Set one in workspace settings",format!("/workspaces/{id}/settings"),p,cx));
            }
            if let Some(parent) = t
                .board
                .space(&space.parent)
                .filter(|s| s.directory.is_empty())
            {
                blocked = true;
                reasons=reasons.child(hint(format!("This fork's folder is made from {0}'s, and {0} has no working directory.",parent.name),p))
                    .child(link(format!("Set one in {}'s settings",parent.name),format!("/workspaces/{}/settings",parent.id),p,cx));
            }
        }
        if let Some(space) = t
            .board
            .space(id)
            .filter(|s| !s.parent.is_empty() && s.directory.is_empty())
        {
            let note = t
                .board
                .space(&space.parent)
                .filter(|s| !s.directory.is_empty())
                .map_or_else(
                    || "a folder will be made for this fork".into(),
                    |s| format!("a folder will be made from {}", s.directory),
                );
            form =
                form.child(hint(format!("Runs in a folder of its own — {note}"), p).mt(px(-12.)));
        }

        if t.work
            .launch_panel
            .as_ref()
            .is_none_or(|e| e.read(cx).workspace != id || e.read(cx).machine != machine)
        {
            t.work.set("allow-install", "");
            let initial = t
                .work
                .launch_panel
                .as_ref()
                .map(|e| e.read(cx))
                .filter(|e| e.workspace == id)
                .map(|e| Pick {
                    mode: String::new(),
                    ..e.draft.clone()
                })
                .unwrap_or_default();
            let launch = cx.new(|cx| {
                let mut picker = Picker::new(
                    id.to_owned(),
                    machine.clone(),
                    Purpose::Launch,
                    vec![],
                    t.registry.clone(),
                    initial,
                    Pick::default(),
                    p,
                    cx,
                );
                picker.workspace_form = true;
                picker
            });
            cx.observe(&launch, |_, _, cx| cx.notify()).detach();
            cx.subscribe(&launch, |t, source, event, cx| {
                if t.work.launch_panel.as_ref() == Some(&source)
                    && let agent_picker::Event::Change(d) = event
                    && t.work.get("allow-install") != d.agent
                {
                    t.work.set("allow-install", "");
                    cx.notify()
                }
            })
            .detach();
            t.work.launch_panel = Some(launch);
        }
        let launch = t
            .work
            .launch_panel
            .as_ref()
            .expect("launch panel initialized above");
        form = form.child(agent_picker::embedded(launch, p, cx).max_w_full());
        let picker = launch.read(cx);
        let draft = picker.draft.clone();
        let agent = draft.agent.clone();
        let terminal = agent == "claude-code";
        let checking = picker.checking_launch();
        let picked = picker.agent();
        let sign = picker.needs_sign_in();
        let unverified = picker.unverified.contains(&agent) && !terminal;
        let allowed = t.work.get("allow-install") == agent;
        if unverified {
            let weak = cx.weak_entity();
            let selected = agent.clone();
            form = form.child(ui::forms::Toggle::CheckBox.render(
                "launch-consent",
                &screens::install_warning(&agent),
                allowed,
                p,
                move |on, _, cx| {
                    let _ = weak.update(cx, |t, cx| {
                        t.work.set("allow-install", if on { &selected } else { "" });
                        cx.notify()
                    });
                },
            ));
        }
        let fields = [
            draft.model.clone(),
            draft.effort.clone(),
            if terminal {
                draft.compact.clone()
            } else {
                draft.mode.clone()
            },
        ];
        let payload = launch_params(&machine, &agent, unverified, allowed, fields);
        if let Err(why) = &payload
            && !machine.is_empty()
        {
            blocked = true;
            reasons = reasons.child(hint(why.clone(), p))
        }
        let quick = only && !blocked && !checking && !sign;
        let busy = t.work.saving;
        let label = if busy {
            "Starting…".into()
        } else if !open && !quick {
            "Start an agent".into()
        } else if sign {
            "Sign in".into()
        } else {
            format!("Start {}", picked.name)
        };
        let disabled = busy || open && (checking || blocked && !sign);
        let weak = cx.weak_entity();
        let action = Action::Primary.render("start-agent", &label, p, disabled, move |_, _, cx| {
            let _ = weak.update(cx, |t, cx| {
                if !open && !quick {
                    t.work.set("launch-open", "yes");
                    cx.notify();
                    return;
                }
                let Some(panel) = t.work.launch_panel.clone() else {
                    return;
                };
                let current = panel.read(cx);
                if current.draft != draft
                    || current.machine != machine
                    || current.checking_launch()
                    || current.needs_sign_in() != sign
                    || t.work.saving
                {
                    return;
                }
                if sign {
                    t.work.signing_in = Some((panel, unverified && allowed));
                    cx.notify();
                    return;
                }
                let Ok(payload) = &payload else { return };
                if blocked || unverified && t.work.get("allow-install") != draft.agent {
                    return;
                }
                let ws = current.workspace.clone();
                let machine = machine.clone();
                let draft = draft.clone();
                t.save(
                    call!(r::post_workspaces_id_agent(&ws, &Default::default()).json(payload)),
                    move |t, v, cx| {
                        agent_picker::remember(&ws, &machine, &draft, cx);
                        if let Some(key) = v["session"]["id"].as_str() {
                            t.visit(format!("/sessions/{key}"))
                        }
                    },
                    cx,
                );
            });
        });
        if !open {
            panel = panel.child(action.w_full().max_w(px(420.)).mt(px(16.)));
            if only {
                let mut note = format!("on {}", string(online[0], "name"));
                if quick {
                    let d = &picker.draft;
                    note.push_str(" · ");
                    note.push_str(if d.model.is_empty() {
                        "default model"
                    } else {
                        agent_picker::name_in(&picked.models, &d.model)
                    });
                    if !d.effort.is_empty() {
                        note.push_str(&format!(
                            " · {}",
                            agent_picker::name_in(&picked.efforts, &d.effort)
                        ))
                    }
                    note.push_str(" ·");
                }
                panel = panel.child(row().gap(px(4.)).child(hint(note, p)).when(quick, |d| {
                    d.child(
                        button("change-agent", "Change", p, cx, |t, _, _| {
                            t.work.set("launch-open", "yes")
                        })
                        .child(hint("Change", p).underline()),
                    )
                }))
            }
            return panel;
        }
        let weak = cx.weak_entity();
        controls = controls
            .child(
                Action::Cancel.render("cancel-launch", "Cancel", p, false, move |_, _, cx| {
                    let _ = weak.update(cx, |t, cx| {
                        t.work.set("launch-open", "");
                        t.work.set("allow-install", "");
                        cx.notify()
                    });
                }),
            )
            .child(action);
        column()
            .items_center()
            .w_full()
            .child(form.when(blocked, |d| d.child(reasons)).child(controls))
    }
}
#[std::prelude::v1::test]
fn held_session_and_launch_consent() {
    let machines = json!([{"id":"one","online":true,"enabled":true},{"id":"held","online":true,"enabled":true,"needsConfirmation":true}]);
    let all = machines.as_array().unwrap();
    assert!(held_machine(all, &Value::Null).is_none());
    assert!(held_machine(&all[1..], &Value::Null).is_some());
    assert!(held_machine(all, &json!({"machineId":"held","status":"running"})).is_some());
    assert!(held_machine(all, &json!({"machineId":"held","status":"stopped"})).is_none());
    let params = |id, on, model: &str| {
        launch_params(
            "m",
            id,
            id == "unsafe",
            on,
            [model.to_string(), "".into(), " slow ".into()],
        )
    };
    for id in ["", "--flag", "unsafe"] {
        assert!(params(id, false, "").is_err())
    }
    assert!(params("safe", true, "--flag").is_err());
    let v = params("unsafe", true, " model ").unwrap();
    assert_eq!(v["allowUnverified"], true);
    assert_eq!(v["model"], "model");
    assert_eq!(v["mode"], "slow");
    assert_eq!(v["kind"], "acp-gateway");
    let v = params("claude-code", true, "").unwrap();
    assert_eq!(v["autocompact"], "slow");
    for key in ["agent", "allowUnverified", "mode", "model", "effort"] {
        assert!(v.get(key).is_none())
    }
    assert!(
        params("safe", true, "")
            .unwrap()
            .get("allowUnverified")
            .is_none()
    );
}
