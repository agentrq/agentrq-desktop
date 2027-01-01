// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! General, automation, input and notification fields.
use super::*;

fn team_text<'a>(workspace: &'a Value, key: &str) -> Option<(&'a Value, &'a str)> {
    let field = match key {
        "description" => "mission",
        "selfLearningLoopNote" => key,
        _ => return None,
    };
    let flag = format!("{field}InUse");
    let row = list(workspace, "teamTexts")
        .iter()
        .find(|v| v[&flag] == true)?;
    Some((row, string(row, field)))
}
#[test]
fn agent_instructions_follow_the_share_selected_for_each_field() {
    let ws = json!({"teamTexts":[{"name":"First","missionInUse":true,"mission":"Ship"},{"name":"Second","selfLearningLoopNoteInUse":true,"selfLearningLoopNote":"Keep notes"}]});
    assert_eq!(team_text(&ws, "description").unwrap().1, "Ship");
    assert_eq!(
        team_text(&ws, "selfLearningLoopNote").unwrap().1,
        "Keep notes"
    );
    assert!(team_text(&ws, "other").is_none());
    assert!(team_text(&Value::Null, "description").is_none());
}
fn general(t: &mut Desktop, base: &Value, fork: bool, p: Palette, cx: &mut Cx) -> (Div, Value) {
    let stack = t.work.narrow;
    let field_palette = if t.dark {
        Palette {
            stage: 0x09090b,
            ..p
        }
    } else {
        p
    };
    let mut head = div()
        .flex()
        .gap(px(24.))
        .when(stack, |d| d.flex_col())
        .child(
            div()
                .min_w_0()
                .when(!stack, |d| {
                    d.w(gpui::relative(0.25)).pr(px(18.)).mr(px(-18.))
                })
                .child(
                    column()
                        .child(caption("Workspace Name", p))
                        .child(
                            workspace_form::placeholder(
                                t.field(
                                    "Workspace Name",
                                    string(base, "name"),
                                    1,
                                    field_palette,
                                    cx,
                                ),
                                "e.g. project-redstone",
                                field_palette,
                                cx,
                            )
                            .flex_none(),
                        )
                        .gap(px(8.)),
                ),
        );
    let directory = string(base, "workingDirectory");
    head = head.child(if fork {
        column()
            .when(!stack, |d| d.flex_1())
            .child(caption("Working Directory", p))
            .gap(px(8.))
            .min_w_0()
            .child(
                row()
                    .id("fork-directory")
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(ui::rows::focus_ring)
                    .role(Role::TextInput)
                    .aria_label("Working Directory")
                    .aria_description("Read only")
                    .h(px(42.))
                    .px(px(12.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .rounded(px(4.))
                    .bg(rgb(p.hover))
                    .child(
                        text(
                            if directory.is_empty() {
                                "Made on the first launch"
                            } else {
                                directory
                            }
                            .to_owned(),
                            14.,
                            20.,
                            p.muted,
                        )
                        .font_family(ui::fonts::system_mono())
                        .truncate(),
                    )
                    .when(!directory.is_empty(), |d| {
                        d.child(ui::copy::button(
                            "copy-fork-directory",
                            "Copy working directory",
                            directory.to_owned(),
                            p,
                        ))
                    }),
            )
            .child(hint(
                "Made by the machine for this fork. Merging leaves it where it is.",
                p,
            ))
    } else {
        workspace_form::directory(t, directory, field_palette, cx)
            .when(stack, |d| d.flex_none())
            .gap(px(8.))
    });
    let mut content = column().gap(px(32.)).child(head);
    let name = t.work.value("Workspace Name", cx);
    let mut draft = json!({});
    if name != string(base, "name") {
        draft["name"] = json!(workspace_form::slug(&name));
    }
    for (key, label, field, lines, placeholder) in [
        (
            "description",
            "Mission Description",
            "Mission",
            8,
            "What are we building together?",
        ),
        (
            "selfLearningLoopNote",
            "Self-Learning Strategy",
            "Self-learning loop",
            6,
            "Extract successful workarounds and record them in skills md files...",
        ),
    ] {
        let mut group = column().gap(px(8.)).child(caption(label, p));
        if fork && key != "description" {
            content = content.child(group.child(hint(string(base, key).to_owned(), p)));
            continue;
        }
        let input = t.field(field, string(base, key), lines, p, cx);
        if key == "description" && !fork {
            group = group.child(workspace_form::templates(t, string(base, key), p, cx).pb(px(4.)))
        }
        group = group.child(workspace_form::placeholder(input, placeholder, p, cx));
        if key != "description" {
            group = group.child(
                hint(
                    "Guidance for the agent to optimize its strategy over time.",
                    p,
                )
                .mt(px(6.)),
            )
        }
        if let Some((team, source)) = team_text(base, key) {
            let text = source.to_owned();
            let kind = if key == "description" {
                "mission"
            } else {
                "self-learning strategy"
            };
            group = group.child(
                actions()
                    .gap_x(px(3.))
                    .gap_y(px(0.))
                    .when(key == "description", |d| d.mt(px(6.)))
                    .id(format!("team-text-{key}"))
                    .child(
                        hint(
                            format!(
                                "Its agent gets the {kind} of {} in {} instead.",
                                string(team, "name"),
                                string(team, "teamName")
                            ),
                            p,
                        )
                        .max_w_full()
                        .min_w_0()
                        .whitespace_normal(),
                    )
                    .child(
                        button(
                            format!("copy-team-{key}"),
                            format!("Copy team {kind} here"),
                            p,
                            cx,
                            move |t, _, cx| t.work.replace(field, &text, cx),
                        )
                        .flex_none()
                        .child(
                            hint("Copy it here", p)
                                .font_weight(FontWeight::SEMIBOLD)
                                .underline(),
                        ),
                    ),
            );
        }
        content = content.child(group);
        let value = t.work.value(field, cx);
        if value != string(base, key) {
            draft[key] = json!(value)
        }
    }
    if !fork && t.work.value("Working directory", cx) != directory {
        draft["workingDirectory"] = json!(t.work.value("Working directory", cx))
    }
    (content, draft)
}
fn allowed_tool(tool: &str) -> (&str, &str) {
    match tool.split_once(':') {
        Some((name, "*")) => (name, "all commands"),
        Some(parts) => parts,
        None => (tool, "all commands"),
    }
}

#[test]
fn command_scope_preserves_colons_and_marks_unrestricted_tools() {
    assert_eq!(allowed_tool("shell:*"), ("shell", "all commands"));
    assert_eq!(allowed_tool("read"), ("read", "all commands"));
    assert_eq!(allowed_tool("shell:echo x:y"), ("shell", "echo x:y"));
}
fn delivery_button(
    label: &'static str,
    enabled: bool,
    disabled: bool,
    p: Palette,
    cx: &Cx,
    act: impl Fn(&mut Desktop, &mut Window, &mut Cx) + 'static,
) -> Stateful<Div> {
    let dark = p.stage == ui::theme::DARK.stage;
    let email = label == "Email Delivery";
    let desktop = label.starts_with("Desktop Alerts");
    let (fill, border, ink) = match (enabled, dark, email, desktop) {
        (false, true, _, _) => (0x202023, 0x3f3f46, 0xd4d4d8),
        (false, false, _, _) => (0xf9fafb, 0xe5e7eb, if email { 0x6a7282 } else { 0x4a5565 }),
        (_, false, true, _) => (0xeef2ff, 0xe0e7ff, 0x432dd7),
        (_, true, true, _) => (0x202037, 0x282847, 0x7c86ff),
        (_, false, _, true) => (0xf5f3ff, 0xede9fe, 0x7008e7),
        (_, true, _, true) => (0x241d30, 0x352946, 0xa684ff),
        (_, false, _, _) => (0xf0fdf4, 0xdcfce7, 0x008236),
        _ => (0x172a20, 0x163828, 0x05df72),
    };
    let control = if disabled {
        row()
            .id(label)
            .role(if email { Role::CheckBox } else { Role::Button })
            .aria_label(label)
            .aria_description("Disabled")
            .a11y_synthetic_children(ui::rows::disabled)
            .opacity(0.6)
    } else {
        button(label, label, p, cx, act)
    };
    control
        .h(px(38.)).px(px(16.)).gap(px(12.)).flex_shrink_0().rounded(px(4.))
        .border_1().border_color(rgb(border)).bg(rgb(fill)).shadow(ui::theme::shadow_sm())
        .when(email,|b| b.role(gpui::Role::CheckBox)
            .aria_toggled(if enabled {gpui::Toggled::True} else {gpui::Toggled::False})
            .child(row().size(px(16.)).justify_center().rounded(px(4.))
                .bg(rgb(if enabled {0x4f39f6} else {p.stage}))
                .when_else(enabled,
                    |d|d.child(icon(r#"<path stroke-width="5" stroke-linecap="butt" stroke-linejoin="miter" d="M6 10l7 7L24 6"/>"#,16.,0xffffff)),
                    |d|d.border_1().border_color(rgb(p.rail)))))
        .when(desktop,|b| b.child(icon(r#"<path stroke-width="2" d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z"/>"#,14.,if enabled {ink} else {p.muted})))
        .child(ui::rows::tracked(&if disabled && desktop { "...".to_owned() } else {label.to_uppercase()},10.,1.,ink,FontWeight::BOLD))
}

fn preference_row(
    key: &'static str,
    label: &'static str,
    field: String,
    on: bool,
    disabled: bool,
    p: Palette,
    cx: &Cx,
) -> Div {
    let dark = p.stage == ui::theme::DARK.stage;
    let warning = key == "allowAllCommands";
    let automation = warning || key == "clearContextDefault";
    let path = match label {
        "Task Created" => "M12 4v16m8-8H4",
        "Status Update" => "M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z",
        "New Message" => {
            "M8 10h.01M12 10h.01M16 10h.01M9 16H5a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v8a2 2 0 01-2 2h-5l-5 5v-5z"
        }
        "Agent Needs You" => {
            "M12 8v4m0 4h.01M10.29 3.86L1.82 18a2 2 0 001.71 3h16.94a2 2 0 001.71-3L13.71 3.86a2 2 0 00-3.42 0z"
        }
        "Agent Connection" => "M8 10H5a4 4 0 000 8h4m6-12h4a4 4 0 010 8h-3M8 14l8-4",
        "Clear context before each task" => {
            "M8 20H20 M14.5 4.5l5 5a1.5 1.5 0 010 2.12l-7.4 7.4a1.5 1.5 0 01-2.12 0l-5-5a1.5 1.5 0 010-2.12l7.4-7.4a1.5 1.5 0 012.12 0z M8 9l7 7"
        }
        _ => "M13 10V3L4 14h7v7l9-11h-7z",
    };
    let mut words = column().flex_1().min_w_0().gap(px(2.)).child(
        text(
            label,
            12.,
            16.,
            if automation {
                p.ink
            } else if dark {
                0xe4e4e7
            } else {
                0x364153
            },
        )
        .font_weight(FontWeight::BOLD),
    );
    if warning {
        words = words.child(
            text(
                "WARNING: AGENT WILL NOT ASK FOR PERMISSION",
                10.,
                15.,
                if dark { 0xff6467 } else { 0xe7000b },
            )
            .font_weight(FontWeight::BOLD)
            .whitespace_normal(),
        )
    } else if automation {
        words=words.child(text("New tasks start with this on. Before handing a task over, AgentRQ sends /clear to the agent's terminal, so it reads the task without the previous one still in its context. Ignored when this workspace has no running Claude Code session.",10.,16.25,p.quiet).whitespace_normal())
    }
    let border = match (dark, warning) {
        (true, true) => 0x402226,
        (false, true) => 0xffe2e2,
        (true, false) => 0x27272a,
        _ => 0xf3f4f6,
    };
    let fill = match (dark, warning) {
        (true, true) => 0x23191c,
        (false, true) => 0xfffbfb,
        (true, false) => 0x202023,
        _ => 0xf9fafb,
    };
    let content = row()
        .flex_1()
        .min_w_0()
        .gap(px(16.))
        .p(px(if automation { 24. } else { 16. }))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(border))
        .bg(rgb(fill))
        .child(
            row()
                .flex_none()
                .justify_center()
                .size(px(if automation { 42. } else { 34. }))
                .rounded(px(4.))
                .bg(rgb(if dark { p.line } else { p.stage }))
                .border_1()
                .border_color(rgb(if dark { 0x3f3f46 } else { border }))
                .shadow(ui::theme::shadow_sm())
                .child(icon(
                    &format!(r#"<path stroke-width="2" d="{path}"/>"#),
                    if automation { 20. } else { 16. },
                    if warning { 0xfb2c36 } else { p.ink },
                )),
        )
        .child(words)
        .child(ui::forms::switch_track(on, p).flex_none());
    if disabled {
        return div().flex().opacity(0.6).child(content);
    }
    // Event delivery and local silencing have identical visible captions.
    let accessible = if field.starts_with("silence-") {
        format!("Silence {label}")
    } else {
        label.to_owned()
    };
    div().child(
        button(key, accessible, p, cx, move |t, _, _| {
            t.work.set(&field, (!on).to_string())
        })
        .role(gpui::Role::Switch)
        .aria_toggled(if on {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .w_full()
        .child(content.hover(move |d| {
            d.bg(rgb(if warning {
                if dark { 0x301e20 } else { 0xfff5f5 }
            } else {
                p.hover
            }))
        })),
    )
}

/// This workspace's pop-ups held back on this device for a while.
fn silence_toasts(t: &mut Desktop, id: &str, p: Palette, cx: &mut Cx) -> Div {
    use crate::screens::account_notifications as notices;
    let mut card = section(p)
        .gap(px(8.))
        .child(section_title("Silence Toasts On This Device", p).mb(px(8.)));
    let workspace = id.to_owned();
    if let Some(text) = notices::silenced(&t.profile, id, cx) {
        return card.child(hint(text, p)).child(chip(
            "Turn back on",
            false,
            p,
            cx,
            move |t, _, _| {
                t.dispatch(Command::Device(notices::silence(
                    &t.profile, &workspace, None,
                )))
            },
        ));
    }
    for (kind, label) in notices::kinds() {
        let key = format!("silence-{kind}");
        let on = t.work.enabled(&key, true);
        card = card.child(preference_row(kind, label, key, on, false, p, cx));
    }
    let minutes = t.work.get("silence-minutes").parse::<i64>().unwrap_or(30);
    let picked = notices::DURATIONS
        .iter()
        .position(|(n, _)| *n == minutes)
        .unwrap_or(1);
    let choices = notices::DURATIONS
        .iter()
        .map(|(_, label)| ui::forms::Segment::from(*label))
        .collect();
    let choose = cx.processor(|t: &mut Desktop, i: usize, _, cx| {
        t.work
            .set("silence-minutes", notices::DURATIONS[i].0.to_string());
        cx.notify()
    });
    card.child(ui::forms::segmented(
        "silence-for",
        "Silence for",
        choices,
        picked,
        ui::forms::SegmentStyle::Stretch,
        p,
        choose,
    ))
    .child(actions().child(Action::Primary.render("silence", "Silence", p, false, cx.listener(move |t, _, _, cx| {
        let kinds = notices::kinds()
            .map(|k| k.0)
            .filter(|kind| t.work.enabled(&format!("silence-{kind}"), true))
            .collect::<Vec<_>>();
        if kinds.is_empty() {
            t.work.error = "Select at least one notification type.".into();
            cx.notify();
            return;
        }
        t.dispatch(Command::Device(notices::silence(
            &t.profile,
            &workspace,
            Some((minutes, kinds)),
        )));
        cx.notify()
    }))))
    .child(hint(
        "Holds back this workspace's pop-ups on this device for the time picked. Email, push and Slack are not affected.",
        p,
    ))
}
pub(super) fn settings(
    t: &mut Desktop,
    id: &str,
    tab: &str,
    data: &Value,
    p: Palette,
    cx: &mut Cx,
) -> Div {
    reconcile(&mut t.work, &data["workspace"], cx);
    let base = t
        .work
        .originals
        .entry(t.work.scope())
        .or_insert_with(|| data["workspace"].clone())
        .clone();
    let fork = !string(&base, "forkOfId").is_empty();
    let mut body = column().gap(px(16.));
    let mut delivery = actions().gap(px(12.));
    let mut draft = json!({});
    let dev = &data["device"];
    if tab == "notifications" {
        let key = format!("alerts:{id}");
        let on = t.work.enabled("desktop", string(dev, &key) != "false");
        delivery = delivery.child(delivery_button(
            if on {
                "Desktop Alerts On"
            } else {
                "Desktop Alerts Off"
            },
            on,
            t.work.enabled("alerts-saving", false),
            p,
            cx,
            move |t, _, cx| {
                device_save(
                    t,
                    "alerts-saving",
                    json!({(key.clone()):(!on).to_string()}),
                    cx,
                    move |t, _| {
                        t.work.set("desktop", (!on).to_string());
                        t.toast = Some(
                            if on {
                                "Desktop alerts muted"
                            } else {
                                "Desktop alerts enabled"
                            }
                            .into(),
                        );
                    },
                )
            },
        ));
    }
    #[cfg(feature = "voice")]
    if tab == "input" {
        let key = format!("stt_lang_{id}");
        let saved = t
            .voice_languages
            .get(id)
            .map_or(string(dev, &key), String::as_str);
        use ui::forms::{Choice, Select, SelectKind};
        let saved = if saved.is_empty() { "auto" } else { saved };
        t.work.set("voice-saved", saved);
        let scope = t.work.scope();
        let language = t
            .work
            .languages
            .entry(scope)
            .or_insert_with(|| {
                let items = voice::languages()
                    .iter()
                    .map(|(code, name)| Choice {
                        id: code.to_string(),
                        name: name.clone(),
                        detail: String::new(),
                    })
                    .collect();
                let select = cx.new(|cx| {
                    Select::new(
                        SelectKind::Select,
                        "Voice Input Language",
                        items,
                        saved,
                        p,
                        cx,
                    )
                });
                cx.subscribe(&select, |t, _, choice, cx| {
                    t.work.set("voice-language", choice.0.clone());
                    cx.notify();
                })
                .detach();
                select
            })
            .clone();
        body = body.child(
            column()
                .gap(px(8.))
                .max_w(px(320.))
                .child(caption("Voice Input Language", p))
                .child(language)
                .child(hint("The language you speak when using the mic.", p)),
        );
        match dictation::model() {
            Ok(model) if model.installed() => {
                body = body.child(chip(
                    format!("Delete Whisper Base ({} MB)", voice::SIZE_MB),
                    false,
                    p,
                    cx,
                    move |t, _, _| {
                        t.toast = Some(match model.delete() {
                            Ok(()) => "Voice model deleted from this computer.".into(),
                            Err(e) => format!("Could not delete the voice model. {e}"),
                        });
                    },
                ));
            }
            Ok(_) => body = body.child(hint("Voice model not downloaded.", p)),
            Err(e) => body = body.child(hint(e, p)),
        }
    }
    if tab == "input" {
        body = body.child(auto_title(t, id, dev, p, cx));
    }
    // Forks inherit server settings. Device controls above remain independent.
    match tab {
        "automations" => {
            let count = list(&base, "autoAllowedTools")
                .iter()
                .filter(|v| {
                    fork || !t
                        .work
                        .enabled(&format!("remove:{}", v.as_str().unwrap_or_default()), false)
                })
                .count();
            body=body.child(row().justify_between().child(section_title("Auto-Allow List",p))
                .child(text(format!("{count} ACTIVE"),9.,14.,p.quiet).font_weight(FontWeight::BOLD).px(px(8.)).py(px(2.)).border_1().border_color(rgb(p.line)).bg(rgb(p.hover)).rounded(px(4.))))
                .child(text("These tools will execute autonomously without requiring manual confirmation. Trusted tools speed up execution significantly.",11.,17.875,p.quiet).font_weight(FontWeight::MEDIUM).px(px(4.)).whitespace_normal());
            let mut tools = vec![];
            for tool in list(&base, "autoAllowedTools") {
                let name = tool.as_str().unwrap_or_default();
                let k = format!("remove:{name}");
                if !fork && t.work.enabled(&k, false) {
                    continue;
                }
                tools.push(tool);
                let (tool_name, pattern) = allowed_tool(name);
                let dark = t.dark;
                let mut item = row()
                    .gap(px(16.))
                    .p(px(16.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(if t.dark { p.line } else { 0xf3f4f6 }))
                    .bg(rgb(if t.dark { 0x202023 } else { 0xf9fafb }))
                    .shadow(ui::theme::shadow_sm())
                    .hover(move |d| d.border_color(rgb(if dark { 0xffffff } else { 0x101828 })))
                    .child(
                        row()
                            .size(px(34.))
                            .flex_none()
                            .justify_center()
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(if t.dark { 0x3f3f46 } else { 0xf3f4f6 }))
                            .bg(rgb(if t.dark { p.line } else { p.stage }))
                            .shadow(ui::theme::shadow_sm())
                            .child(icon(
                                r#"<path stroke-width="2" d="M13 10V3L4 14h7v7l9-11h-7z"/>"#,
                                16.,
                                if t.dark { 0xffffff } else { 0 },
                            )),
                    )
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(ui::rows::tracked(
                                &tool_name.to_uppercase(),
                                9.,
                                0.9,
                                p.quiet,
                                FontWeight::BOLD,
                            ))
                            .child(
                                text(pattern.to_owned(), 12., 16., p.ink)
                                    .font_family(ui::fonts::system_mono())
                                    .font_weight(FontWeight::BOLD)
                                    .whitespace_normal(),
                            ),
                    );
                if !fork {
                    item = item.child(button(format!("remove-{name}"),format!("Remove {name}"),p,cx,move |t,_,_| t.work.set(&k, "true"))
                        .p(px(8.)).child(icon(r#"<path d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16"/>"#,16.,p.muted)));
                }
                body = body.child(item.when(fork, |d| d.opacity(0.6)));
            }
            if tools.is_empty() {
                body=body.child(column().items_center().py(px(64.)).px(px(32.)).rounded(px(4.)).border_2().border_dashed().border_color(rgb(if t.dark{0x27272a}else{0xf3f4f6})).bg(rgb(if t.dark{0x19191c}else{0xfdfdfe}))
                    .child(row().justify_center().size(px(48.)).rounded_full().bg(rgb(p.stage)).border_1().border_color(rgb(p.line)).shadow(ui::theme::shadow_sm()).mb(px(16.))
                    .child(icon(r#"<path d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z"/>"#,24.,p.line)))
                    .child(section_title("No tools auto-approved",p))
                    .child(text("Tools appear here when you select 'Allow All' during a task execution.",11.,16.5,p.quiet).font_weight(FontWeight::MEDIUM).mt(px(8.)).whitespace_normal().text_center()))
            }
            if tools.len() != list(&base, "autoAllowedTools").len() {
                draft["autoAllowedTools"] = json!(tools)
            }
            for (k, label) in [
                ("allowAllCommands", "YOLO Mode (Execute All)"),
                ("clearContextDefault", "Clear context before each task"),
            ] {
                body = body.child(section(p).child(preference_row(
                    k,
                    label,
                    label.into(),
                    t.work.enabled(label, base[k] == true),
                    fork,
                    p,
                    cx,
                )));
                if !t.work.get(label).is_empty() {
                    draft[k] = json!(t.work.enabled(label, false))
                }
            }
        }
        "notifications" => {
            body = body.child(section_title("Event Triggers", p).mt(px(1.)));
            let mut triggers = column().gap(px(8.));
            let initial = notification_form(&base["notificationSettings"]);
            let mut events = initial.clone();
            for (k, label) in EVENTS {
                triggers = triggers.child(preference_row(
                    k,
                    label,
                    label.into(),
                    t.work.enabled(label, events[k] == true),
                    fork,
                    p,
                    cx,
                ));
                if t.work.enabled(label, initial[k] == true) != (initial[k] == true) {
                    events[k] = json!(t.work.enabled(label, false))
                }
            }
            let mut channels = list(&events, "channels").to_vec();
            let email = channels.contains(&json!("email"));
            let enabled = t.work.enabled("Email Delivery", email);
            let email_choice =
                delivery_button("Email Delivery", enabled, fork, p, cx, move |t, _, _| {
                    t.work.set("Email Delivery", (!enabled).to_string())
                });
            body = body.child(triggers).child(
                section(p)
                    .gap(px(16.))
                    .child(section_title("Delivery Channels", p))
                    .child(
                        actions()
                            .gap(px(12.))
                            .child(email_choice)
                            .child({
                                let active = base["slack"]["installed"] == true;
                                let path = format!("/workspaces/{id}/settings?tab=slack");
                                delivery_button(
                                    if active {
                                        "Slack Active"
                                    } else {
                                        "Setup Slack"
                                    },
                                    active,
                                    false,
                                    p,
                                    cx,
                                    move |t, _, _| t.visit(path.clone()),
                                )
                            })
                            .child(delivery),
                    ),
            );
            if t.work.enabled("Email Delivery", email) != email {
                if email {
                    channels.retain(|c| c != "email")
                } else {
                    channels.push(json!("email"))
                }
                events["channels"] = json!(channels);
                events["channelSwitches"] = json!({"email":enabled});
            }
            if events != initial {
                draft["notificationSettings"] = events;
            }
            body = body.child(silence_toasts(t, id, p, cx));
        }
        "input" => {
            let delay = base["inputSendDelaySeconds"]
                .as_i64()
                .unwrap_or_default()
                .to_string();
            let mut options = actions()
                .id("send-delay")
                .role(Role::RadioGroup)
                .aria_label("Message Send Delay");
            const DELAYS: [&str; 7] = ["0", "3", "5", "10", "15", "30", "60"];
            for (index, n) in DELAYS.into_iter().enumerate() {
                let label = if n == "0" {
                    "Off".into()
                } else {
                    format!("{n}s")
                };
                let selected = t.work.or("delay", &delay) == n;
                let option = row()
                    .gap(px(6.))
                    .px(px(10.))
                    .h(px(31.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(if selected { p.ink } else { p.line }))
                    .when(selected, |d| d.bg(rgb(p.hover)))
                    .child(
                        row()
                            .size(px(12.))
                            .justify_center()
                            .rounded_full()
                            .border_1()
                            .border_color(rgb(if selected { p.ink } else { p.rail }))
                            .when(selected, |d| {
                                d.child(div().size(px(6.)).rounded_full().bg(rgb(p.ink)))
                            }),
                    )
                    .child(
                        text(
                            label.clone(),
                            11.,
                            16.5,
                            if selected { p.ink } else { p.button },
                        )
                        .font_weight(if selected {
                            FontWeight::BOLD
                        } else {
                            FontWeight::MEDIUM
                        }),
                    );
                if fork {
                    options = options.child(option.opacity(0.6));
                } else {
                    options = options.child(
                        button(format!("delay-{n}"), label, p, cx, move |t, _, _| {
                            t.work.set("delay", n.to_string())
                        })
                        .role(gpui::Role::RadioButton)
                        .on_key_down(cx.listener(move |t, e: &KeyDownEvent, w, cx| {
                            let key = match e.keystroke.key.as_str() {
                                "left" => "up",
                                "right" => "down",
                                k => k,
                            };
                            if e.keystroke.modifiers == gpui::Modifiers::default()
                                && let Some(next) = adjacent(&DELAYS, n, key)
                            {
                                ui::rows::tab_arrows(index, DELAYS.len())(e, w, cx);
                                t.work.set("delay", next);
                                cx.notify();
                            }
                        }))
                        .aria_toggled(if selected {
                            gpui::Toggled::True
                        } else {
                            gpui::Toggled::False
                        })
                        .child(option),
                    );
                }
            }
            body=body.child(column().gap(px(8.)).my(px(16.))
                .child(row().mb(px(20.)).child(caption("Message Send Delay",p)).child(div().flex_1().h(px(1.)).bg(rgb(p.line))))
                .child(options)
                .child(hint("Hold sent messages for a countdown before delivery, with a chance to cancel.",p)));
            if let Ok(n) = t.work.get("delay").parse::<i64>() {
                draft["inputSendDelaySeconds"] = json!(n)
            }
        }
        _ => (body, draft) = general(t, &base, fork, p, cx),
    }
    if fork && tab != "general" && !(tab == "input" && cfg!(feature = "voice")) {
        return body;
    }
    let pad = if t.work.compact { 16. } else { 32. };
    body.child(
        save_row(t, id, base, draft, p, cx)
            .when(tab == "automations", |d| d.mt(px(16.)))
            .mx(px(-pad))
            .mb(px(-pad)),
    )
}

fn auto_title(t: &Desktop, id: &str, dev: &Value, p: Palette, cx: &Cx) -> Div {
    let key = format!("auto_title_{id}");
    let on = t.work.enabled("auto-title", string(dev, &key) != "off");
    let label = "Name untitled tasks";
    let pending = t.work.enabled("title-saving", false);
    let toggle = button("auto-title", label, p, cx, move |t, _, cx| {
        device_save(
            t,
            "title-saving",
            json!({(key.clone()):if on{"off"}else{"on"}}),
            cx,
            move |t, _| {
                t.work.set("auto-title", (!on).to_string());
                t.toast = Some(
                    if on {
                        "Untitled tasks will keep their title on this device"
                    } else {
                        "Untitled tasks will be named on this device"
                    }
                    .into(),
                );
            },
        );
    })
    .mt(px(4.))
    .role(Role::Switch)
    .aria_toggled(if on {
        gpui::Toggled::True
    } else {
        gpui::Toggled::False
    })
    .when(pending, |d| d.a11y_synthetic_children(ui::rows::disabled))
    .child(ui::forms::switch_track(on, p).flex_none());
    row().items_start().gap(px(24.)).p(px(24.)).border_1().border_dashed()
        .border_color(rgb(if t.dark{0x3f3f46}else{0xd1d5dc})).rounded(px(4.))
        .bg(rgb(if t.dark{0x1d1d20}else{0xfdfdfe}))
        .child(column().flex_1().min_w_0().gap(px(6.))
            .child(actions().gap(px(8.)).child(text(label,14.,20.,p.ink).font_weight(FontWeight::BOLD).whitespace_normal())
                .child(ui::rows::tracked("THIS DEVICE ONLY",9.,0.9,if t.dark{0x9f9fa9}else{0x6a7282},FontWeight::BLACK).py(px(2.)).px(px(6.)).border_1().border_color(rgb(if t.dark{0x52525c}else{0xd1d5dc})).rounded(px(3.))))
            .child(text("A task you create here without a title is named from its description by the local AI model, in the background.",11.,17.875,if t.dark{0x9f9fa9}else{0x4a5565}).font_weight(FontWeight::MEDIUM).whitespace_normal()))
        .child(toggle)
}

#[gpui::test]
fn local_title_switch_changes_immediately(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| {
        Desktop::new("/workspaces/w0/settings?tab=input".into(), true, true)
    });
    cx.simulate_resize(gpui::size(px(1280.), px(900.)));
    for on in [false, true] {
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let toggle = cx.debug_bounds("Name untitled tasks").unwrap().center();
        cx.simulate_click(toggle, Default::default());
        cx.update(|_, cx| assert_eq!(app.read(cx).work.get("auto-title"), on.to_string()));
    }
}
