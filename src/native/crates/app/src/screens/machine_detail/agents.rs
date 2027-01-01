// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Custom agent commands and gateway configuration.
use super::*;

pub(super) fn valid_id(v: &str) -> bool {
    v.len() <= 128
        && v.starts_with(|c: char| c.is_ascii_alphanumeric())
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}
pub(super) fn words(line: &str) -> Option<Vec<String>> {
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
pub(super) fn command_line(v: &Value) -> String {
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
pub(in super::super) fn submit_field(o: &mut Ops, gateway_field: bool, cx: &mut Cx) {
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

pub(in super::super) fn dismiss_removal(o: &mut Ops) {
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
pub(super) fn custom(o: &mut Ops, cx: &mut Cx) -> Div {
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
                        o.labelled_action(
                            format!("edit-{}", id(v)),
                            format!("Edit {}", id(v)),
                            cx,
                            move |o, _| edit_agent(o, agent.clone()),
                        )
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
                            o.labelled_action(
                                "primary-save-custom",
                                if o.saving_agent {
                                    "Saving…"
                                } else {
                                    "Save agent"
                                },
                                cx,
                                save_custom,
                            )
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
