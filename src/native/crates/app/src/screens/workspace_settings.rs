// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V034 · Workspace settings. Preserve the base snapshot of each draft across tab switches.
use super::*;
use ui::forms::Action;
#[path = "workspace_integrations.rs"]
mod integrations;
pub(super) use integrations::host_mark;
pub(crate) use integrations::{access, hosts, matches, provider};
#[path = "team_sharing.rs"]
mod team_sharing;
pub(super) const TABS: &[(&str, &str, &str)] = &[
    (
        "general",
        "General",
        r#"<path stroke-width="2" d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z M15 12a3 3 0 11-6 0 3 3 0 016 0z"/>"#,
    ),
    (
        "automations",
        "Automations",
        r#"<path stroke-width="2" d="M13 10V3L4 14h7v7l9-11h-7z"/>"#,
    ),
    (
        "notifications",
        "Notifications",
        r#"<path stroke-width="2" d="M15 17h5l-1.405-1.405A2.032 2.032 0 0118 14.158V11a6.002 6.002 0 00-4-5.659V5a2 2 0 10-4 0v.341C7.67 6.165 6 8.388 6 11v3.159c0 .538-.214 1.055-.595 1.436L4 17h5m6 0v1a3 3 0 11-6 0v-1m6 0H9"/>"#,
    ),
    (
        "memories",
        "Memories",
        r#"<path stroke-width="2" d="M12 6.253v13m0-13C10.832 5.477 9.246 5 7.5 5S4.168 5.477 3 6.253v13C4.168 18.477 5.754 18 7.5 18s3.332.477 4.5 1.253m0-13C13.168 5.477 14.754 5 16.5 5c1.747 0 3.332.477 4.5 1.253v13C19.832 18.477 18.247 18 16.5 18c-1.746 0-3.332.477-4.5 1.253"/>"#,
    ),
    (
        "presets",
        "Presets",
        r#"<path stroke-width="2" d="M7 20l4-16m2 16l4-16M6 9h14M4 15h14"/>"#,
    ),
    (
        "skills",
        "Skills",
        r#"<path stroke-width="2" d="M12 11.5v9M12 11.5c-2-1.3-4.5-2-7.5-2V19c3 0 5.5.7 7.5 2M12 11.5c2-1.3 4.5-2 7.5-2V19c-3 0-5.5.7-7.5 2M15.5 1.5c.3 1.6 1.4 2.7 3 3-1.6.3-2.7 1.4-3 3-.3-1.6-1.4-2.7-3-3 1.6-.3 2.7-1.4 3-3zM8 3.5c.2.9.6 1.3 1.5 1.5-.9.2-1.3.6-1.5 1.5-.2-.9-.6-1.3-1.5-1.5.9-.2 1.3-.6 1.5-1.5z"/>"#,
    ),
    (
        "git",
        "Git Sync",
        r#"<path stroke-width="2" d="M6 3v12M18 9a3 3 0 100-6 3 3 0 000 6zM6 21a3 3 0 100-6 3 3 0 000 6zM18 9a9 9 0 01-9 9"/>"#,
    ),
    (
        "sharing",
        "Sharing",
        r#"<path stroke-width="2" d="M17 20h5v-2a3 3 0 00-5.356-1.857M17 20H7m10 0v-2c0-.656-.126-1.283-.356-1.857M7 20H2v-2a3 3 0 015.356-1.857M7 20v-2c0-.656.126-1.283.356-1.857m0 0a5.002 5.002 0 019.288 0M15 7a3 3 0 11-6 0 3 3 0 016 0zm6 3a2 2 0 11-4 0 2 2 0 014 0zM7 10a2 2 0 11-4 0 2 2 0 014 0z"/>"#,
    ),
    ("slack", "Slack", ui::icons::SLACK),
    (
        "input",
        "Input",
        r#"<path stroke-width="2" d="M8 12h.01M12 12h.01M16 12h.01M21 12c0 4.418-4.03 8-9 8a9.863 9.863 0 01-4.255-.949L3 20l1.395-3.72C3.512 15.042 3 13.574 3 12c0-4.418 4.03-8 9-8s9 3.582 9 8z"/>"#,
    ),
    (
        "storage",
        "Local Storage",
        r#"<path stroke-width="2" d="M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4"/>"#,
    ),
    (
        "addon-webhook-webhooks",
        "Webhooks",
        crate::screens::webhooks::ICON,
    ),
    (
        "danger",
        "Danger Zone",
        r#"<path stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z"/>"#,
    ),
];
pub(super) const EVENTS: [(&str, &str); 4] = [
    ("taskCreated", "Task Created"),
    ("taskStatusUpdated", "Status Update"),
    ("taskReceivedMessage", "New Message"),
    ("agentNeedsInput", "Agent Needs You"),
];

// With no recorded choice, the first event offers email. Existing events
// without channels must stay silent, as must an explicitly empty list.
fn notification_form(stored: &Value) -> Value {
    let mut events = if stored.is_object() {
        stored.clone()
    } else {
        json!({})
    };
    if events["channels"].is_null() {
        let active = events.as_object().unwrap().values().any(|v| v == true);
        events["channels"] = if active { json!([]) } else { json!(["email"]) };
    }
    events
}
#[test]
fn channel_defaults_respect_explicit_choices_and_silent_events() {
    for stored in [Value::Null, json!({}), json!({"taskCreated":false})] {
        assert_eq!(notification_form(&stored)["channels"], json!(["email"]));
    }
    for stored in [
        json!({"channels":[]}),
        json!({"taskCreated":true}),
        json!({"workspaceArchived":true}),
    ] {
        assert_eq!(notification_form(&stored)["channels"], json!([]));
    }
    let sms = json!({"channels":["sms"]});
    assert_eq!(notification_form(&sms), sms);
}

pub(super) fn patch(
    base: &Value,
    current: &Value,
    draft: &Value,
    sparse: bool,
) -> Result<Value, Vec<&'static str>> {
    let mut out = json!({});
    let mut conflicts = vec![];
    for key in [
        "name",
        "description",
        "icon",
        "workingDirectory",
        "notificationSettings",
        "autoAllowedTools",
        "allowAllCommands",
        "clearContextDefault",
        "selfLearningLoopNote",
        "inputSendDelaySeconds",
    ] {
        if let Some(value) = draft.get(key).filter(|v| **v != base[key]) {
            if current[key] != base[key] && current[key] != *value {
                conflicts.push(key);
            }
            out[key] = value.clone()
        } else if !sparse && let Some(value) = current.get(key) {
            out[key] = value.clone()
        }
    }
    if conflicts.is_empty() {
        Ok(out)
    } else {
        Err(conflicts)
    }
}
async fn save_settings(api: Api, id: String, base: Value, draft: Value) -> ApiResult<Value> {
    let latest = r::get_workspaces_id(&id).send(&api).await?;
    let current = json!(latest.workspace);
    match patch(
        &base,
        &current,
        &draft,
        latest.updates_keep_omitted == Some(true),
    ) {
        Err(keys) => {
            let mut conflicts = json!({});
            for key in keys {
                conflicts[key] = current[key].clone();
            }
            Ok(json!({"conflicts":conflicts}))
        }
        Ok(body) => {
            if body != json!({}) {
                r::patch_workspaces_id(&id, &Default::default())
                    .json(&json!({"workspace":body}))
                    .send(&api)
                    .await?;
            }
            Ok(Value::Null)
        }
    }
}

#[tokio::test]
async fn each_workspace_form_sends_just_its_changes_and_never_replays_a_refusal() {
    use super::test_server::{TestServer, reply};
    let initial = json!({"id":"w","description":"original","name":"shop"});
    for draft in [
        json!({"description":"Mission","workingDirectory":"/work","selfLearningLoopNote":"Learn","name":"store"}),
        json!({"autoAllowedTools":[],"allowAllCommands":true,"clearContextDefault":false}),
        json!({"notificationSettings":{"taskCreated":true,"taskStatusUpdated":false,"agentNeedsInput":true,"taskReceivedMessage":false,"channels":["email"]}}),
        json!({"inputSendDelaySeconds":0}),
    ] {
        for refuse in [false, true] {
            let server=TestServer::start(move|req|match req.method.as_str(){
                "GET"=>reply("200 OK",&[],r#"{"workspace":{"id":"w","description":"original","name":"shop","icon":"updated"},"updatesKeepOmitted":true}"#),
                _ if refuse=>reply("403 Forbidden",&[],r#"{"error":{"message":"access revoked"}}"#),
                _=>reply("200 OK",&[],r#"{"workspace":{"id":"w"}}"#)
            }).await;
            let result = save_settings(
                Api::new(&server.url).unwrap(),
                "w".into(),
                initial.clone(),
                draft.clone(),
            )
            .await;
            assert_eq!(result.is_err(), refuse, "{result:?}");
            let seen = server.seen.lock().unwrap();
            assert_eq!(seen.len(), 2);
            assert!(seen.iter().all(|r| r.target == "/api/v1/workspaces/w"));
            assert_eq!(seen[1].method, "PATCH");
            assert_eq!(
                serde_json::from_slice::<Value>(&seen[1].body).unwrap(),
                json!({"workspace":draft})
            );
        }
    }
}

const UPDATED: &str = "Workspace settings updated";

fn device_save(
    t: &mut Desktop,
    key: &'static str,
    prefs: Value,
    cx: &mut Cx,
    done: impl FnOnce(&mut Desktop, usize) + 'static,
) {
    if t.work.enabled(key, false) {
        return;
    }
    if t.demo {
        done(t, 0);
        return;
    }
    let pending = t.work.key(key);
    let session = t.work.session.clone();
    t.work.set(key, "true");
    let (send, recv) = async_channel::bounded(1);
    t.dispatch(Command::SaveDevice(prefs, send));
    cx.spawn(async move |this, cx| {
        let result = recv
            .recv()
            .await
            .unwrap_or_else(|_| Err("Device storage unavailable".into()));
        let _ = this.update(cx, |t, cx| {
            if !Rc::ptr_eq(&session, &t.work.session) {
                return;
            }
            t.work.values.remove(&pending);
            if t.work.scope() != pending.0 {
                return;
            }
            match result {
                Ok(n) => done(t, n),
                Err(e) => t.toast = Some(e),
            }
            cx.notify();
        });
    })
    .detach();
}

fn commit(t: &mut Desktop, id: String, base: Value, draft: Value, cx: &mut Cx) {
    let changed = draft
        .as_object()
        .is_some_and(|fields| fields.iter().any(|(k, v)| base[k] != *v));
    let spoken = t.work.get("voice-language").to_owned();
    let voice_changed = !spoken.is_empty() && spoken != t.work.get("voice-saved");
    if !changed && !voice_changed {
        t.toast = Some("No changes to save".into());
        return;
    }
    let workspace = id.clone();
    let finish = move |t: &mut Desktop, data: Value, cx: &mut Cx| {
        if let Some(conflicts) = data["conflicts"].as_object() {
            t.work.conflicts.insert(t.work.scope(), conflicts.clone());
            return;
        }
        if voice_changed {
            device_save(
                t,
                "voice-saving",
                json!({format!("stt_lang_{id}"):spoken}),
                cx,
                move |t, _| {
                    #[cfg(feature = "voice")]
                    t.voice_languages.insert(id, spoken);
                    t.work.clear();
                    t.toast = Some(UPDATED.into());
                },
            );
        } else {
            t.work.clear();
            t.toast = Some(UPDATED.into());
        }
    };
    if changed {
        t.save(
            move |api| save_settings(api, workspace, base, draft),
            finish,
            cx,
        )
    } else {
        finish(t, Value::Null, cx)
    }
}
fn save_row(t: &Desktop, id: &str, base: Value, draft: Value, p: Palette, cx: &Cx) -> Div {
    let mut line = actions()
        .justify_end()
        .px(px(16.))
        .py(px(12.))
        .border_t_1()
        .border_color(rgb(if t.dark { p.line } else { 0xf3f4f6 }))
        .bg(if t.dark {
            rgba(0x09090b66)
        } else {
            rgba(0xf9fafb99)
        })
        .gap(px(if t.work.compact { 8. } else { 12. }))
        .when(t.work.compact, |d| d.flex_col_reverse().items_stretch());
    if let Some(conflicts) = t
        .work
        .conflicts
        .get(&t.work.scope())
        .filter(|fields| !fields.is_empty())
    {
        let mut choices = column()
            .gap(px(10.))
            .child(hint("Choose before saving:", p));
        for (key, now) in conflicts {
            choices = choices
                .child(crate::screens::field_clash(
                    key,
                    now,
                    &draft[key],
                    p,
                    t.work.compact,
                ))
                .child(actions().children(
                    [("Keep mine", false), ("Use the saved one", true)].map(|(label, replace)| {
                        let key = key.clone();
                        button(format!("{label}-{key}"), label, p, cx, move |t, _, _| {
                            if let Some(saved) = t
                                .work
                                .conflicts
                                .get_mut(&t.work.scope())
                                .and_then(|remaining| remaining.remove(&key))
                            {
                                t.work.resolve_field(key.clone(), saved, replace);
                            }
                        })
                        .px(px(12.))
                        .h(px(32.))
                        .border_1()
                        .border_color(rgb(p.line))
                        .child(caps(label, p.ink))
                    }),
                ));
        }
        return choices;
    }
    let saving = t.work.saving || t.work.enabled("voice-saving", false);
    let id = id.to_owned();
    line = line
        .child(
            button("cancel-settings", "Cancel", p, cx, |t, _, _| t.back(false))
                .justify_center()
                .h(px(38.))
                .px(px(16.))
                .child(ui::rows::tracked(
                    "CANCEL",
                    11.,
                    1.1,
                    if t.dark { 0xd4d4d8 } else { 0x4a5565 },
                    FontWeight::BLACK,
                )),
        )
        .child(
            button(
                "save-settings",
                "Update Workspace",
                Palette {
                    hover: p.accent,
                    ..p
                },
                cx,
                move |t, _, cx| {
                    if saving {
                        return;
                    }
                    if draft
                        .get("name")
                        .is_some_and(|v| v.as_str().unwrap_or_default().trim().is_empty())
                    {
                        t.work.error = "Enter a workspace name.".into();
                        return;
                    }
                    commit(t, id.clone(), base.clone(), draft.clone(), cx)
                },
            )
            .h(px(38.))
            .px(px(20.))
            .justify_center()
            .bg(rgb(p.accent))
            .rounded(px(4.))
            .child(ui::rows::tracked(
                if saving {
                    "SAVING…"
                } else {
                    "UPDATE WORKSPACE"
                },
                11.,
                1.1,
                p.stage,
                FontWeight::BLACK,
            )),
        );
    line
}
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

fn section_title(label: &str, p: Palette) -> Div {
    ui::rows::tracked(&label.to_uppercase(), 10., 1., p.muted, FontWeight::BOLD).ml(px(4.))
}
fn section(p: Palette) -> Div {
    column()
        .mt(px(16.))
        .border_t_1()
        .border_color(rgb(if p.stage == 0xffffff {
            0xf3f4f6
        } else {
            p.line
        }))
        .pt(px(32.))
}
fn switch_track(on: bool, p: Palette) -> Div {
    let dark = p.stage == ui::theme::DARK.stage;
    let (fill, line, knob) = match (dark, on) {
        (true, true) => (p.accent, p.accent, p.stage),
        (false, true) => (p.ink, p.ink, p.stage),
        (true, false) => (p.rail, p.idle, p.quiet),
        _ => (p.line, p.rail, p.stage),
    };
    div()
        .relative()
        .flex_none()
        .w(px(44.))
        .h(px(24.))
        .rounded_full()
        .border_1()
        .border_color(rgb(line))
        .bg(rgb(fill))
        .child(ui::motion::Thumb(on, knob))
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
            .child(row().size(px(16.)).justify_center().rounded(px(4.)).border_1()
                .border_color(rgb(if enabled {0x4f39f6} else {p.rail}))
                .bg(rgb(if enabled {0x4f39f6} else {p.stage}))
                .when(enabled,|d|d.child(icon(r#"<path stroke-width="3" d="M5 12l4 4L19 6"/>"#,14.,0xffffff)))))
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
        .child(switch_track(on, p));
    if disabled {
        return div().flex().opacity(0.6).child(content);
    }
    div().child(
        button(key, label, p, cx, move |t, _, _| {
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

// Reconcile each untouched editor separately. A local edit must keep its original
// baseline so the save-time conflict check still sees simultaneous remote edits.
fn reconcile(pages: &mut Pages, fresh: &Value, cx: &mut Cx) {
    let scope = pages.scope();
    let Some(previous) = pages.originals.get(&scope) else {
        return;
    };
    if previous["updatedAt"] == fresh["updatedAt"] {
        return;
    }
    let previous = previous.clone();
    let mut next = fresh.clone();
    for (key, label) in [
        ("name", "Workspace Name"),
        ("workingDirectory", "Working directory"),
        ("description", "Mission"),
        ("selfLearningLoopNote", "Self-learning loop"),
    ] {
        if !pages.fields.contains_key(&pages.key(label)) {
            continue;
        }
        let old = string(&previous, key);
        let new = string(fresh, key);
        if old == new {
            continue;
        }
        let local = pages.value(label, cx);
        if local == old {
            pages.replace(label, new, cx);
        } else if local != new {
            next[key] = previous[key].clone();
        }
    }
    for (key, label) in [
        ("allowAllCommands", "YOLO Mode (Execute All)"),
        ("clearContextDefault", "Clear context before each task"),
        ("inputSendDelaySeconds", "delay"),
    ] {
        if !pages.get(label).is_empty() {
            next[key] = previous[key].clone();
        }
    }
    if !pages.get("Email Delivery").is_empty()
        || EVENTS.iter().any(|(_, label)| !pages.get(label).is_empty())
    {
        next["notificationSettings"] = previous["notificationSettings"].clone();
    }
    if pages
        .values
        .keys()
        .any(|(s, k)| s == &scope && k.starts_with("remove:"))
    {
        next["autoAllowedTools"] = previous["autoAllowedTools"].clone();
    }
    pages.originals.insert(scope, next);
}

#[gpui::test]
fn remote_workspace_edits_update_only_untouched_fields(cx: &mut gpui::TestAppContext) {
    let desktop = cx.new(|_| Desktop::new("/workspaces/w/settings".into(), true, false));
    desktop.update(cx,|t,cx|{
        t.work.route=t.path.clone();
        let old=json!({"updatedAt":"1","name":"before","description":"original","inputSendDelaySeconds":1});
        t.work.originals.insert(t.work.scope(),old);
        t.field("Workspace Name","before",1,ui::theme::LIGHT,cx);
        t.field("Mission","my draft",8,ui::theme::LIGHT,cx);
        t.work.set("delay","3");
        let fresh=json!({"updatedAt":"2","name":"after","description":"elsewhere","inputSendDelaySeconds":5});
        reconcile(&mut t.work,&fresh,cx);
        assert_eq!(t.work.value("Workspace Name",cx),"after");
        assert_eq!(t.work.value("Mission",cx),"my draft");
        let original=&t.work.originals[&t.work.scope()];
        assert_eq!(original["name"],"after");
        assert_eq!(original["inputSendDelaySeconds"],1);
        assert_eq!(patch(original,&fresh,&json!({"description":"my draft"}),true),Err(vec!["description"]));
    });
}

fn settings(t: &mut Desktop, id: &str, tab: &str, data: &Value, p: Palette, cx: &mut Cx) -> Div {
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
fn format_bytes(bytes: u64) -> String {
    let mut n = bytes as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if n < 1024. || unit == "GB" {
            return if n < 10. && unit != "B" {
                format!("{:.1} {unit}", (n * 10.).round() / 10.)
            } else {
                format!("{} {unit}", n.round())
            };
        }
        n /= 1024.;
    }
    unreachable!()
}
fn cleared(bytes: usize) -> String {
    if bytes == 0 {
        "There was nothing stored on this device".into()
    } else {
        format!("Local copy cleared, freeing {}", format_bytes(bytes as u64))
    }
}
#[test]
fn storage_units_and_clear_results() {
    for (n, label) in [
        (0, "0 B"),
        (1023, "1023 B"),
        (1024, "1.0 KB"),
        (1280, "1.3 KB"),
        (10752, "11 KB"),
        (1 << 20, "1.0 MB"),
        (1 << 40, "1024 GB"),
    ] {
        assert_eq!(format_bytes(n), label);
    }
    assert_eq!(cleared(0), "There was nothing stored on this device");
    assert_eq!(cleared(1536), "Local copy cleared, freeing 1.5 KB");
}

fn storage(t: &mut Desktop, id: &str, dev: &Value, p: Palette, cx: &mut Cx) -> Div {
    let cache = format!("cache:{id}");
    let retention = format!("retention:{id}");
    let choice = dev.get(&cache).unwrap_or(&dev["cache"]).as_str();
    let on = t.work.enabled(
        "cache",
        crate::screens::workspace_device::cache_on(id, choice),
    );
    let days = dev
        .get(&retention)
        .and_then(Value::as_str)
        .or_else(|| dev["retention"].as_str())
        .unwrap_or("0");
    let label = "Keep a copy on this device";
    let mut body=column().p(px(24.)).gap(px(16.)).border_1().border_dashed().border_color(rgb(p.rail)).rounded(px(4.))
        .bg(rgb(if t.dark{0x1d1d20}else{0xfdfdfe}))
        .child(row().items_start().gap(px(16.))
            .child(column().flex_1().min_w_0().gap(px(6.))
                .child(actions().gap(px(8.)).child(text(label,14.,20.,p.ink).font_weight(FontWeight::BOLD).whitespace_normal())
                .child(ui::rows::tracked("THIS DEVICE ONLY",9.,0.45,p.muted,FontWeight::BLACK).py(px(2.)).px(px(6.)).border_1().border_color(rgb(p.rail)).rounded(px(3.))))
                .child(text("Tasks you open are kept locally so lists appear instantly and you can search their titles and descriptions without a connection.",11.,18.,p.button).font_weight(FontWeight::MEDIUM).whitespace_normal())
                .child(hint("This choice is not shared with your other devices, and the server is always what an open task shows.",p)))
            .child(button("cache",label,p,cx,move|t,_,_|{
                t.work.set("cache",(!on).to_string());
                t.dispatch(Command::Device(json!({(cache.clone()):(!on).to_string()})));
                t.work.refresh()
            }).mt(px(4.)).role(gpui::Role::Switch).aria_toggled(if on{gpui::Toggled::True}else{gpui::Toggled::False}).child(switch_track(on,p))));
    if on {
        let choices = ["Until I clear it", "7 days", "30 days", "90 days"];
        let current = t.work.or("retention", days);
        let selected = ["0", "7", "30", "90"]
            .iter()
            .position(|v| *v == current)
            .unwrap_or(0);
        let change = cx.processor(move |t: &mut Desktop, i: usize, _, cx| {
            let days = ["0", "7", "30", "90"][i];
            t.work.set("retention", days);
            t.dispatch(Command::Device(json!({(retention.clone()):days})));
            t.work.refresh();
            cx.notify()
        });
        body=body.child(column().gap(px(8.)).border_t_1().border_color(rgb(p.line)).pt(px(12.))
            .child(caption("Keep tasks for",p))
            .child(ui::forms::segmented("retention","Keep tasks for",choices.into_iter().map(ui::forms::Segment::from).collect(),selected,ui::forms::SegmentStyle::Default,p,change))
            .child(hint("Counted from the last time you opened a task, not from when it was written — so anything you keep coming back to stays.",p)));
    }
    let ws = id.to_owned();
    let clearing = t.work.enabled("clearing", false);
    body = body.child(
        actions()
            .pt(px(12.))
            .border_t_1()
            .border_color(rgb(p.line))
            .justify_between()
            .child(
                row()
                    .flex_wrap()
                    .gap(px(3.))
                    .child(hint("This device is storing", p))
                    .child(
                        hint(format_bytes(dev["bytes"].as_u64().unwrap_or(0)), p)
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.ink)),
                    )
                    .child(hint("across all workspaces.", p)),
            )
            .child(Action::Secondary.render(
                "clear",
                if clearing {
                    "Clearing"
                } else {
                    "Clear this workspace"
                },
                p,
                clearing,
                cx.listener(move |t, _, _, cx| {
                    device_save(
                        t,
                        "clearing",
                        json!({"clearWorkspace":ws}),
                        cx,
                        |t, bytes| {
                            t.work.refresh();
                            t.toast = Some(cleared(bytes));
                        },
                    );
                    cx.notify()
                }),
            )),
    );
    if !on
        || !list(dev, "tasks")
            .iter()
            .any(|task| task["workspaceId"] == id)
    {
        return body;
    }
    body = body.child(field_row(t, "Search cached tasks", "", 1, p, cx));
    let filter = t.work.value("Search cached tasks", cx).to_lowercase();
    let mut found = false;
    for task in list(dev, "tasks")
        .iter()
        .filter(|task| task["workspaceId"] == id)
    {
        let title = string(task, "title");
        let text = string(task, "body");
        if !format!("{title} {text}").to_lowercase().contains(&filter) {
            continue;
        }
        found = true;
        body = body.child(
            column()
                .child(link(
                    title,
                    format!("/workspaces/{id}/tasks/{}", string(task, "id")),
                    p,
                    cx,
                ))
                .child(hint(text.to_owned(), p)),
        )
    }
    if found {
        body
    } else {
        body.child(hint("No cached tasks found.", p))
    }
}

fn reset_result(
    result: ApiResult<r::PostWorkspacesIdResetIdReply>,
    id: &str,
    skip: bool,
) -> ApiResult<Value> {
    match result {
        Ok(reply) => Ok(json!({"id":reply.id,"clearWorkspace":id})),
        Err(e @ client::api::Error::Http(409, _)) if !skip => {
            Ok(json!({"copyFailed":true,"error":failure(e)}))
        }
        Err(e) => Err(e),
    }
}

#[test]
fn only_first_copy_conflict_can_offer_to_skip() {
    let conflict = |status| Err(client::api::Error::Http(status, json!({})));
    assert_eq!(
        reset_result(conflict(409), "w", false).unwrap()["copyFailed"],
        true
    );
    assert!(reset_result(conflict(409), "w", true).is_err());
    assert!(reset_result(conflict(403), "w", false).is_err());
    let reply = r::PostWorkspacesIdResetIdReply {
        id: Some("new".into()),
        ..Default::default()
    };
    assert_eq!(
        reset_result(Ok(reply), "old", true).unwrap(),
        json!({"id":"new","clearWorkspace":"old"})
    );
}

fn reset(t: &mut Desktop, id: String, skip: bool, cx: &mut Cx) {
    t.save(
        move |api| async move {
            let body = r::PostWorkspacesIdResetIdBody {
                skip_uncopied_files: Some(skip),
                ..Default::default()
            };
            reset_result(
                r::post_workspaces_id_reset_id(&id, &body).send(&api).await,
                &id,
                skip || api.account_refusal().is_some(),
            )
        },
        |t, data, _| {
            if data["copyFailed"] == true {
                t.work.set("confirm", "skip");
                t.toast = Some(string(&data, "error").to_owned());
            } else if let Some(id) = data["id"].as_str() {
                t.visit(format!("/workspaces/{id}"));
                t.toast = Some("Workspace ID reset. Start its agent again.".into());
            }
        },
        cx,
    )
}

fn archive_done(t: &mut Desktop, archived: bool) {
    t.work.set("confirm", "");
    // Live saves invalidate the settings query. Offline previews have no server
    // to read back from, so keep the new state with the workspace.
    if t.demo {
        t.work.set("demo-archived", archived.to_string());
    }
    t.toast = Some(
        if archived {
            "Workspace archived"
        } else {
            "Workspace restored"
        }
        .into(),
    );
}

fn danger(t: &Desktop, id: &str, ws: &Value, p: Palette, cx: &Cx) -> Div {
    let name = string(ws, "name");
    let archived = t
        .work
        .enabled("demo-archived", !string(ws, "archivedAt").is_empty());
    let parent = string(ws, "forkOfId");
    let dark = t.dark;
    let mut body = column().gap(px(16.));
    let card = |title: String, help: String, notice: &str, control: Stateful<Div>| {
        let purge = title == "Purge Workspace";
        let merge = title.starts_with("Merge into ");
        let (edge, fill) = match (dark, purge, merge) {
            (true, _, true) => (0x3f3f46, 0x1d1d20),
            (false, _, true) => (0xe5e7eb, 0xfcfcfd),
            (true, true, _) => (0x4d181b, 0x24181b),
            (false, true, _) => (0xffc9c9, 0xfef2f2),
            (true, false, _) => (0x38181b, 0x231a1d),
            (false, false, _) => (0xffe2e2, 0xfffbfb),
        };
        let detail = column()
            .min_w_0()
            .when(!t.work.narrow, |d| d.flex_1())
            .gap(px(4.))
            .child(
                text(
                    title,
                    14.,
                    20.,
                    if purge {
                        if dark { 0xfb2c36 } else { 0xe7000b }
                    } else {
                        p.ink
                    },
                )
                .font_weight(FontWeight::BOLD),
            )
            .child(
                text(help, 11., 16.5, if dark { 0x9f9fa9 } else { 0x4a5565 })
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_normal(),
            )
            .when(!notice.is_empty(), |d| {
                d.child(
                    text(
                        notice.to_owned(),
                        11.,
                        16.5,
                        if dark { 0xffb900 } else { 0xbb4d00 },
                    )
                    .mt(px(4.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_normal(),
                )
            });
        div()
            .flex()
            .when(t.work.narrow, |d| d.flex_col())
            .when(!t.work.narrow, |d| d.items_center())
            .gap(px(24.))
            .border_1()
            .border_color(rgb(edge))
            .bg(rgb(fill))
            .p(px(24.))
            .pb(px(if !notice.is_empty() {
                26.
            } else if t.work.narrow || purge {
                25.
            } else {
                24.
            }))
            .rounded(px(4.))
            .shadow(ui::theme::shadow_sm())
            .child(detail)
            .child(control)
    };
    let key = id.to_owned();
    if !parent.is_empty() {
        let parent_name = t.board.space(parent).map_or(parent, |s| s.name.as_str());
        let n = t.board.space(id).map(|s| s.unfinished);
        let notice = match n {
            Some(1) => "Not yet: 1 task is not finished.".into(),
            Some(n) if n > 1 => format!("Not yet: {n} tasks are not finished."),
            _ => String::new(),
        };
        body=body.child(card(format!("Merge into {parent_name}"),format!("Stops this fork's agent, moves every task back to {parent_name} with its whole thread, and removes the fork. Its folder is left as it is, unless you choose to delete it."),&notice,
            Action::Primary.render("merge","Merge Fork",p,n!=Some(0)||t.work.saving,cx.listener(move|t,_,_,cx|{t.merge_from_settings(&key,cx);cx.notify()}))));
    } else {
        let count = t.board.spaces.iter().filter(|s| s.parent == id).count();
        if count > 0 {
            body=body.child(text(format!("This workspace has {count} fork{}. Merge {} back before archiving or purging it.",if count==1{""}else{"s"},if count==1{"it"}else{"them"}),11.,16.5,if dark{0x9f9fa9}else{0x4a5565}).font_weight(FontWeight::MEDIUM).whitespace_normal().px(px(4.)).pb(px(1.)))
        }
        body = body.child(card(
            if archived {
                "Restore Workspace"
            } else {
                "Archive Workspace"
            }
            .into(),
            if archived {
                "Bring this workspace back to active status."
            } else {
                "Make this workspace read-only. Connections will be paused."
            }
            .into(),
            "",
            Action::Secondary.render(
                "archive",
                if archived {
                    "Unarchive"
                } else {
                    "Archive Workspace"
                },
                p,
                t.work.saving,
                cx.listener(move |t, _, _, cx| {
                    if archived {
                        t.save(
                            call!(r::post_workspaces_id_unarchive(&key)),
                            |t, _, _| archive_done(t, false),
                            cx,
                        )
                    } else {
                        t.work.set("confirm", "archive");
                        cx.notify()
                    }
                }),
            ),
        ));
        if t.work.get("confirm") == "archive" && !archived {
            let key = id.to_owned();
            body=body.child(warning(t,"archive","Archive",format!("Are you sure you want to archive {}? It will be hidden from the active workspaces list, but you can still access it via direct link. Event triggers and workflow steps that create tasks in it are deleted, and unarchiving does not restore them.",workspace_form::slug(name)),p,cx,move|t,cx|{
                t.save(call!(r::post_workspaces_id_archive(&key)),|t,_,_|archive_done(t,true),cx)
            }));
        }
        body = body.child(card(
            "Purge Workspace".into(),
            "Permanently delete this workspace and all its history. This action is irreversible."
                .into(),
            "",
            Action::Danger.render(
                "purge",
                "Purge Permanent",
                p,
                t.work.saving,
                cx.listener(|t, _, _, cx| {
                    t.work.set("confirm", "purge");
                    cx.notify()
                }),
            ),
        ));
        if t.work.get("confirm") == "purge" {
            let key = id.to_owned();
            body=body.child(warning(t,"purge","Delete",format!("Are you sure you want to permanently delete '{name}'? This will erase all tasks, messages, and configurations. This cannot be undone."),p,cx,move|t,cx|{
                let old=key.clone();
                t.save(move|api|async move{ r::delete_workspaces_id(&old).send(&api).await?;Ok(json!({"clearWorkspace":old}))},|t,_,_|{t.visit("/tasks".into()); t.toast=Some("Workspace purged".into());},cx)
            }));
        }
    }
    body=body.child(card("Reset Workspace ID".into(),"Only needed if this workspace's MCP token has been compromised. The workspace gets a new ID, which revokes every token issued for the old one.".into(),"A running agent stops working until you start it again. Links to this workspace and its tasks change too.",
        Action::Secondary.render("reset","Reset ID",p,t.work.saving,cx.listener(|t,_,_,cx|{t.work.set("confirm","reset");cx.notify()}))).mt(px(16.)));
    let key = id.to_owned();
    match t.work.get("confirm") {
        "reset"=>body.child(warning(t,"reset","Reset ID",format!("Give '{name}' a new ID? Do this only if its MCP token has been compromised. Every token issued for it is revoked: a running agent stops working until you start it again, and links to this workspace and its tasks change too."),p,cx,move|t,cx|reset(t,key.clone(),false,cx))),
        "skip"=>body.child(caption("Some Files Could Not Be Copied",p)).child(warning(t,"skip","Reset anyway","Nothing was changed, so you can try again later. Resetting anyway revokes every MCP token and leaves those files out, along with any not yet tried if the storage stops answering: this workspace can no longer open them, though links copied earlier may still work.".into(),p,cx,move|t,cx|reset(t,key.clone(),true,cx))),
        _=>body
    }
}
// A push completes asynchronously and does not change the workspace stamp.
// Keep the repository choices and the draft editors while status changes.
fn refresh_sync(work: &mut Pages, sync: Value) {
    let Some(data) = work.data.as_mut() else {
        return;
    };
    let extra = &mut data["extra"];
    for key in [
        "enabled",
        "provider",
        "repo",
        "branch",
        "lastSyncedAt",
        "lastCommit",
        "lastUrl",
        "lastError",
    ] {
        extra[key] = sync[key].clone();
    }
}

#[tokio::test]
async fn background_push_failure_and_recovery_preserve_the_picker() {
    use super::test_server::{TestServer, reply};
    let mut pages = Pages {
        data: Some(
            json!({"extra":{"github":{"enabled":true},"repositories":[{"repo":"qa/notes"}]}}),
        ),
        ..Default::default()
    };
    pages.set("picked", "qa/draft");
    for response in [
        json!({"enabled":true,"repo":"qa/notes","branch":"qa","lastError":"refused"}),
        json!({"enabled":true,"repo":"qa/notes","branch":"qa","lastCommit":"abcdef1"}),
        json!({"enabled":false}),
    ] {
        let body = response.to_string();
        let server = TestServer::start(move |req| {
            assert_eq!(req.method, "GET");
            assert_eq!(req.target, "/api/v1/workspaces/w/git-sync");
            reply("200 OK", &[], &body)
        })
        .await;
        let status = r::get_workspaces_id_git_sync("w")
            .send(&Api::new(&server.url).unwrap())
            .await
            .unwrap();
        refresh_sync(&mut pages, json!(status));
        let extra = &pages.data.as_ref().unwrap()["extra"];
        for key in ["enabled", "lastError", "lastCommit", "repo", "branch"] {
            assert_eq!(extra[key], response[key]);
        }
        assert_eq!(extra["github"]["enabled"], true);
        assert_eq!(extra["repositories"][0]["repo"], "qa/notes");
        assert_eq!(pages.get("picked"), "qa/draft");
    }
}

fn refresh_shares(work: &mut Pages, shares: Value) {
    // A changed share also changes the version needed to edit it. Fetch
    // the team and its current permissions together before the next edit.
    if work
        .data
        .as_ref()
        .is_some_and(|data| data["extra"]["shares"] != shares)
        && work.error.is_empty()
    {
        work.refresh()
    }
}

#[test]
fn live_share_changes_reload_the_team_version_only_when_needed() {
    let mut work = Pages::default();
    let shares = json!([{"teamId":"t", "tasks":true}]);
    work.data = Some(json!({"extra":{"shares":shares}}));
    refresh_shares(&mut work, shares);
    assert!(work.data.is_some());
    work.error = "failed".into();
    refresh_shares(&mut work, json!([]));
    assert!(work.data.is_some());
    work.error.clear();
    refresh_shares(&mut work, json!([{"teamId":"t","tasks":false}]));
    assert!(work.data.is_none());
    assert_eq!(work.revision, 1);
    refresh_shares(&mut work, json!([]));
    assert_eq!(work.revision, 1);
}

fn panel(t: &mut Desktop, id: &str, tab: &str, p: Palette, cx: &mut Cx) -> Div {
    if tab == "memories" {
        return memories::render(t, id, p, cx);
    }
    if tab == "skills" {
        return skills::workspace(t, id, p, cx);
    }
    let profile = t.profile.clone();
    // The live board carries the workspace modification time. Invalidate once
    // per change, not on unrelated task or presence events.
    if let Some(stamp) = t
        .board
        .space(id)
        .map(|w| w.updated_at.as_str())
        .filter(|v| !v.is_empty())
        && !t.work.saving
        && t.work.get("board-updated") != stamp
    {
        if !t.work.get("board-updated").is_empty() && t.work.error.is_empty() {
            t.work.refresh();
        }
        t.work.set("board-updated", stamp);
    }
    let key = id.to_owned();
    let name = tab.to_owned();
    let demo = json!({"workspace":{"id":id,"name":"Observatory","slack":{"enabled":true,"installed":true,"channelName":"observatory","channelId":"C0123456789","authUrl":"https://slack.com/oauth/v2/authorize?scope=files%3Aread"},"forkOfId":t.board.space(id).map(|s|s.parent.clone())},
        "extra":{"presets":[{"name":"summary","body":"Summarize the observation."}],"teams":[{"id":"t0","name":"Sky survey","version":1}],"events":["task.created","task.updated"]},"device":{}});
    let Some(data) = t.load(
        demo,
        move |api| async move {
            let mut data = json!(r::get_workspaces_id(&key).send(&api).await?);
            data["extra"] = integrations::load(&api, &key, &name).await?;
            if matches!(name.as_str(), "storage" | "input" | "notifications") {
                let user = r::get_auth_user().send(&api).await?;
                let local = crate::screens::workspace_device::open(&profile, &api, &user)?;
                data["device"] = crate::screens::workspace_device::snapshot(&local);
            }
            Ok(data)
        },
        cx,
    ) else {
        return t.workspace_pending("Loading settings…", p);
    };
    let extra = &data["extra"];
    match tab {
        "presets" => {
            let ws = id.to_owned();
            watch_list(
                t,
                cx,
                move |api| async move { Ok(json!(r::get_workspaces_id_presets(&ws).send(&api).await?)) },
                |pages, fresh| {
                    if let Some(data) = pages.data.as_mut() {
                        data["extra"]["presets"] = fresh["presets"].clone();
                    }
                },
            );
            integrations::presets(t, id, extra, p, cx)
        }
        "git" => {
            let ws = id.to_owned();
            watch_list(
                t,
                cx,
                move |api| async move {
                    Ok(json!(r::get_workspaces_id_git_sync(&ws).send(&api).await?))
                },
                refresh_sync,
            );
            integrations::git(t, id, extra, p, cx)
        }
        "slack" => integrations::slack(t, id, &data["workspace"]["slack"], p, cx),
        "sharing" => {
            let ws = id.to_owned();
            watch_list(
                t,
                cx,
                move |api| async move {
                    Ok(json!(
                        r::get_workspaces_id_shares(&ws).send(&api).await?.shares
                    ))
                },
                refresh_shares,
            );
            team_sharing::render(t, id, &data["workspace"], extra, p, cx)
        }
        "storage" => storage(t, id, &data["device"], p, cx),
        "danger" => danger(t, id, &data["workspace"], p, cx),
        _ => settings(t, id, tab, &data, p, cx),
    }
}
pub(in crate::shell) fn search_hint(p: Palette) -> Div {
    row()
        .gap(px(6.))
        .mr(px(4.))
        .child(
            ui::rows::tracked(
                shortcut_hint!("", "K", ""),
                9.,
                0.9,
                p.muted,
                FontWeight::BLACK,
            )
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.stage))
            .rounded(px(4.))
            .px(px(6.))
            .h(px(18.)),
        )
        .child(text("Search tasks", 10., 15., p.muted).font_weight(FontWeight::MEDIUM))
}
pub(super) fn header(t: &Desktop, id: &str, page: &str, p: Palette, small: bool, cx: &Cx) -> Div {
    let space = t.board.space(id).cloned().unwrap_or_default();
    let activity = space
        .overview
        .as_ref()
        .and_then(|v| v.activity)
        .unwrap_or(Tone::Idle);
    let (color, status) = sidebar::dot(&space, activity, p);
    let moving = !space.asking && matches!(activity, Tone::Ongoing | Tone::Stalled);
    let dot = div()
        .size(px(if small { 8. } else { 10. }))
        .rounded_full()
        .when(!moving, |d| d.bg(rgb(color)))
        .when(
            space.connected || activity != Tone::Idle || space.asking,
            |d| {
                d.shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(0.), rgba((color << 8) | 0x66).into())
                        .blur_radius(px(if moving { 4. } else { 3. })),
                ])
            },
        )
        .id("settings-agent-status")
        .tooltip(ui::tooltip::title(status));
    let dot = if moving {
        dot.child(ui::motion::pulse_dot(if small { 8. } else { 10. }, color))
            .into_any_element()
    } else {
        dot.into_any_element()
    };
    let list = if space.parent.is_empty() {
        id
    } else {
        &space.parent
    };
    let home = format!("/workspaces/{list}");
    let path = home.clone();
    let title = row()
        .gap(px(12.))
        .min_w_0()
        .flex_1()
        .child(dot)
        .child(
            button("back", "Back to workspace", p, cx, move |t, _, _| {
                t.visit(path.clone())
            })
            .min_w_0()
            .child(heading(workspace_form::slug(&space.name), small, p).opacity(0.5)),
        )
        .child(
            heading("/", small, p)
                .mx(px(-6.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(p.rail))
                .flex_none(),
        )
        .child(
            heading(page.to_owned(), small, p)
                .text_color(rgb(p.muted))
                .flex_none(),
        );
    let mut tools = row().gap(px(8.));
    if small {
        tools = tools.child(
            button("search", "Search tasks", p, cx, |t, _, _| {
                t.popup = Some(Popup::Find)
            })
            .size(px(32.))
            .justify_center()
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.stage))
            .rounded(px(8.))
            .mr(px(-4.))
            .child(icon(SEARCH, 14., p.quiet)),
        );
    } else if t.work.show_search_hint {
        tools = tools.child(search_hint(p));
    }
    let mut views = bar(p);
    for (k, svg) in task_list::VIEWS {
        if k == "kanban" && t.work.stack {
            continue;
        }
        let selected = k == workspace_detail::active(&t.path);
        let path = if k == "kanban" {
            format!("{home}/board")
        } else {
            format!("{home}?filter={k}")
        };
        views = views.child(
            button(k, k, p, cx, move |t, _, _| t.visit(path.clone()))
                .w(px(30.))
                .h(px(28.))
                .justify_center()
                .when(selected, |d| {
                    d.bg(rgb(if t.dark { p.rail } else { p.stage }))
                        .shadow(ui::theme::shadow_sm())
                })
                .child(icon(svg, 14., if selected { p.ink } else { p.quiet })),
        )
    }
    let mut views = Some(views);
    if !small {
        tools = tools.child(views.take().unwrap().mr(px(8.)))
    } else {
        tools = tools.child(
            button("filters", "Filters", p, cx, |t, _, _| {
                t.work
                    .set("filters", (!t.work.enabled("filters", false)).to_string())
            })
            .size(px(32.))
            .bg(rgb(p.stage))
            .justify_center()
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(8.))
            .child(icon(ui::icons::FILTERS, 14., p.quiet)),
        )
    }
    let mut buttons = vec![
        (
            "Analytics",
            workspace_detail::STATS,
            format!("{home}/analytics"),
        ),
        (
            "Settings",
            ui::icons::SETTINGS,
            format!("/workspaces/{id}/settings"),
        ),
    ];
    if page == "Analytics" {
        buttons.insert(
            1,
            (
                "Skills",
                workspace_detail::SKILLS,
                format!("/workspaces/{id}/settings?tab=skills"),
            ),
        )
    }
    if small && !space.connected {
        buttons.insert(
            buttons.len() - 1,
            (
                "Start an agent",
                workspace_detail::TERMINAL,
                format!("/workspaces/{id}?start=agent"),
            ),
        );
    }
    for (label, svg, path) in buttons {
        tools = tools.child(
            button(label, label, p, cx, move |t, _, _| t.visit(path.clone()))
                .size(px(32.))
                .justify_center()
                .border_1()
                .border_color(rgb(p.line))
                .bg(rgb(p.stage))
                .rounded(px(8.))
                .shadow(ui::theme::shadow_sm())
                .child(icon(svg, 14., p.quiet)),
        )
    }
    let to = new_task(id, &space.parent);
    tools = tools.child(div().h(px(16.)).w(px(1.)).bg(rgb(p.line)));
    tools = tools.child(
        button(
            "new",
            "New task",
            Palette { line: p.ink, ..p },
            cx,
            move |t, _, _| t.visit(to.clone()),
        )
        .gap(px(8.))
        .h(px(32.))
        .px(px(12.))
        .rounded(px(4.))
        .shadow(ui::theme::shadow_sm())
        .bg(rgb(if t.dark { 0xffffff } else { p.ink }))
        .child(icon(ui::icons::ADD, 14., p.stage))
        .when(!t.work.compact, |d| {
            d.child(ui::rows::tracked(
                "NEW TASK",
                10.,
                1.,
                p.stage,
                FontWeight::BOLD,
            ))
        }),
    );
    let mut header = div()
        .flex()
        .gap(px(12.))
        .flex_shrink_0()
        .when(small, |d| d.flex_col())
        .when(!small, |d| d.items_center())
        .child(title)
        .child(tools);
    if small && t.work.enabled("filters", false) {
        header = header.children(views)
    }
    header
}
// Memories, Skills and Webhooks have independent loaders. Navigation must
// also work when one of them is the first page opened after sign-in.
fn tab_available(t: &Desktop, key: &str) -> bool {
    match key {
        "sharing" => t.demo || t.has_addon("teams"),
        "addon-webhook-webhooks" => t.demo || t.has_addon("webhook"),
        "git" => t.work.git_enabled == Some(true),
        _ => true,
    }
}

fn check_git(t: &mut Desktop, cx: &mut Cx) {
    if t.demo || !t.connection.signed || t.work.git_enabled.is_some() {
        return;
    }
    let session = t.work.session.clone();
    t.work.git_enabled = Some(false);
    boards::run(
        t.profile.clone(),
        cx,
        |api| async move {
            let github = r::get_github().send(&api).await;
            if github.as_ref().is_ok_and(|v| v.enabled == Some(true)) {
                return Ok(true);
            }
            Ok(r::get_gitlab().send(&api).await?.enabled == Some(true))
        },
        move |t, result, _| {
            if Rc::ptr_eq(&session, &t.work.session) {
                t.work.git_enabled = Some(result.unwrap_or(false));
            }
        },
    );
}

#[test]
fn settings_tabs_before_general_has_loaded() {
    let mut t = Desktop::new("/workspaces/w/settings?tab=memories".into(), false, false);
    assert!(tab_available(&t, "memories"));
    assert!(!tab_available(&t, "git"));
    assert!(!tab_available(&t, "sharing"));
    assert!(!tab_available(&t, "addon-webhook-webhooks"));
    t.connection.addons = vec!["teams".into(), "webhook".into()];
    assert!(tab_available(&t, "sharing"));
    assert!(tab_available(&t, "addon-webhook-webhooks"));
    t.path = "/workspaces/w/settings?tab=git".into();
    t.work.git_enabled = Some(false);
    assert!(!tab_available(&t, query(&t.path, "tab")));
    t.work.git_enabled = Some(true);
    assert!(tab_available(&t, "git"));
}

pub(super) fn render(
    t: &mut Desktop,
    p: Palette,
    small: bool,
    custom: Option<Div>,
    cx: &mut Cx,
) -> Div {
    let id = segment(&t.path, "workspaces");
    let tab = if base(&t.path).contains("/settings/skills") {
        "skills"
    } else {
        query(&t.path, "tab")
    };
    let tab = TABS
        .iter()
        .find(|(k, _, _)| *k == tab)
        .map_or("general", |entry| entry.0);
    let home = format!("/workspaces/{id}");
    check_git(t, cx);
    let header = header(t, &id, "Settings", p, small, cx);
    // A bookmarked tab cannot enable an integration disabled by the server.
    let mut panel = if t.demo || tab_available(t, tab) {
        custom.unwrap_or_else(|| panel(t, &id, tab, p, cx))
    } else {
        div()
    };
    let parent = t
        .board
        .space(&id)
        .map(|s| s.parent.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            t.work
                .data
                .as_ref()
                .and_then(|v| v["workspace"]["forkOfId"].as_str())
                .filter(|s| !s.is_empty())
        });
    if let Some(parent) = parent {
        let name = t.board.space(parent).map_or(parent, |s| s.name.as_str());
        panel=column().gap(px(24.)).child(column().p(px(16.)).border_1().border_color(rgb(p.line)).rounded(px(4.)).bg(rgb(p.hover))
            .child(actions().child(hint("Settings, memory and skills are inherited from",p)).child(link(name,format!("/workspaces/{parent}/settings"),p,cx)))
            .child(hint("Change settings there. Memory and skills are the same ones, so what is saved here is saved there.",p))).child(panel);
    }
    let mut nav = column()
        .gap(px(4.))
        .flex_shrink_0()
        .when(!small, |d| d.w(px(192.)));
    let visible = TABS
        .iter()
        .filter(|&&(k, _, _)| (t.demo && k == tab) || tab_available(t, k))
        .copied()
        .collect::<Vec<_>>();
    let order = visible.iter().map(|item| item.0).collect::<Vec<_>>();
    let count = order.len();
    for (index, (k, label, svg)) in visible.into_iter().enumerate() {
        let order = order.clone();
        let workspace = id.clone();
        if k == "danger" {
            nav = nav.child(div().my(px(16.)).h(px(1.)).bg(rgb(p.line)))
        }
        let to = format!("{home}/settings?tab={k}");
        let selected = tab == k;
        let color = if selected && k == "danger" {
            0xffffff
        } else if selected {
            p.stage
        } else if k == "danger" {
            0xff2028
        } else {
            p.quiet
        };
        nav = nav.child(
            button(
                k,
                label,
                if selected {
                    Palette { line: p.ink, ..p }
                } else {
                    p
                },
                cx,
                move |t, _, _| t.visit(to.clone()),
            )
            .role(Role::Tab)
            .on_key_down(cx.listener(move |t, e: &KeyDownEvent, w, cx| {
                if e.keystroke.modifiers == gpui::Modifiers::default()
                    && let Some(next) = adjacent(&order, k, &e.keystroke.key)
                {
                    ui::rows::tab_arrows(index, count)(e, w, cx);
                    t.visit(format!("/workspaces/{workspace}/settings?tab={next}"));
                    cx.notify();
                }
            }))
            .aria_selected(selected)
            .h(px(36.))
            .px(px(16.))
            .gap(px(12.))
            .rounded(px(4.))
            .when(selected, |d| {
                let mut shadows = ui::theme::shadow_lg();
                for shadow in &mut shadows {
                    shadow.color = rgba(if k == "danger" {
                        0xfb2c3633
                    } else {
                        0x0000000d
                    })
                    .into();
                }
                d.bg(rgb(if k == "danger" { 0xe7000b } else { p.ink }))
                    .shadow(shadows)
            })
            .child(icon(svg, 16., color))
            .child(ui::rows::tracked(
                &label.to_uppercase(),
                10.,
                1.,
                color,
                FontWeight::BOLD,
            )),
        )
    }

    let content = card(p)
        .rounded(px(3.))
        .border_color(rgb(if t.dark { p.line } else { 0xf3f4f6 }))
        .min_h(px(500.))
        .overflow_hidden()
        .min_w_0()
        .when(!small, |d| d.flex_1())
        .p(px(if t.work.compact { 16. } else { 32. }))
        .child(panel);
    let panels = div()
        .flex()
        .flex_shrink_0()
        .gap(px(32.))
        .when(small, |d| d.flex_col())
        .when(!small, |d| d.items_start())
        .child(nav)
        .child(content);
    column()
        .flex_1()
        .min_h_0()
        .p(px(if small { 24. } else { 16. }))
        .gap(px(32.))
        .child(header)
        .child(scroll(&t.path).child(panels))
}

#[gpui::test]
fn team_links_copy_only_the_selected_workspace_text(cx: &mut gpui::TestAppContext) {
    let (app, cx) =
        cx.add_window_view(|_, _| Desktop::new("/workspaces/w0/settings".into(), true, false));
    cx.simulate_resize(gpui::size(px(1280.), px(960.)));
    app.update(cx, |t, cx| {
        t.work.route = t.path.clone();
        t.work.originals.insert(
            t.work.scope(),
            json!({
                "name":"Observatory",
                "teamTexts":[{"missionInUse":true, "mission":"Ship",
                    "selfLearningLoopNoteInUse":true, "selfLearningLoopNote":"Learn"}]
            }),
        );
        cx.notify();
    });
    for (label, strategy) in [
        ("Copy team mission here", ""),
        ("Copy team self-learning strategy here", "Learn"),
    ] {
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let button = cx.debug_bounds(label).unwrap();
        assert!(button.size.height <= px(17.));
        cx.simulate_click(button.center(), Default::default());
        app.update(cx, |t, cx| {
            let work = &t.work;
            assert_eq!(work.value("Mission", cx), "Ship");
            assert_eq!(work.value("Self-learning loop", cx), strategy);
            for key in ["Mission", "Self-learning loop"] {
                assert_eq!(
                    work.fields[&work.key(key)].read(cx).textarea_line_height,
                    20.
                );
            }
        });
    }
}

#[gpui::test]
fn desktop_alerts_toggle_on_the_device(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| {
        Desktop::new(
            "/workspaces/w0/settings?tab=notifications".into(),
            true,
            true,
        )
    });
    cx.simulate_resize(gpui::size(px(1280.), px(900.)));
    for (label, on) in [("Desktop Alerts On", false), ("Desktop Alerts Off", true)] {
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let button = cx.debug_bounds(label).unwrap().center();
        cx.simulate_click(button, Default::default());
        cx.update(|_, cx| assert_eq!(app.read(cx).work.get("desktop"), on.to_string()));
    }
}

#[tokio::test]
async fn simultaneous_conflicts_are_returned_together_before_any_write() {
    use super::test_server::{TestServer, reply};
    let server=TestServer::start(|_|reply("200 OK",&[],r#"{"workspace":{"id":"w","name":"saved","description":"saved"},"updatesKeepOmitted":true}"#)).await;
    let data = save_settings(
        Api::new(&server.url).unwrap(),
        "w".into(),
        json!({"name":"old","description":"old"}),
        json!({"name":"mine","description":"mine"}),
    )
    .await
    .unwrap();
    assert_eq!(
        data,
        json!({"conflicts":{"name":"saved","description":"saved"}})
    );
    let requests = server.seen.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, "GET");
}

#[gpui::test]
fn delay_keys_move_selection_and_wrap(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| {
        Desktop::new("/workspaces/w0/settings?tab=input".into(), true, false)
    });
    cx.simulate_resize(gpui::size(px(1280.), px(880.)));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let first = cx.debug_bounds("Off").unwrap().center();
    cx.simulate_click(first, Default::default());
    for (key, value) in [
        ("left", "60"),
        ("down", "0"),
        ("right", "3"),
        ("end", "60"),
        ("home", "0"),
    ] {
        cx.simulate_keystrokes(key);
        cx.update(|_, cx| assert_eq!(app.read(cx).work.get("delay"), value, "{key}"));
    }
}
#[gpui::test]
fn settings_feedback_and_archive_keep_the_workspace(cx: &mut gpui::TestAppContext) {
    let route = "/workspaces/w0/settings?tab=danger";
    let app = cx.new(|_| Desktop::new(route.into(), true, false));
    app.update(cx, |t, cx| {
        t.work.route = route.into();
        let base = json!({"name":"One"});
        commit(t, "w0".into(), base.clone(), base.clone(), cx);
        assert_eq!(t.toast.as_deref(), Some("No changes to save"));
        commit(t, "w0".into(), base, json!({"name":"Two"}), cx);
        assert_eq!(t.toast.as_deref(), Some(UPDATED));
        for (on, label) in [(true, "Workspace archived"), (false, "Workspace restored")] {
            t.work.set("confirm", "archive");
            archive_done(t, on);
            assert_eq!(t.path, route);
            assert_eq!(t.work.get("confirm"), "");
            assert_eq!(t.work.enabled("demo-archived", false), on);
            assert_eq!(t.toast.as_deref(), Some(label));
        }
    });
}

#[cfg(feature = "voice")]
#[gpui::test]
fn language_stays_local_and_waits_for_update(cx: &mut gpui::TestAppContext) {
    let app = cx.new(|_| Desktop::new("/workspaces/w0/settings?tab=input".into(), true, false));
    let select = app.update(cx, |t, cx| {
        t.work.route = t.path.clone();
        let _ = settings(
            t,
            "w0",
            "input",
            &json!({"workspace":{},"device":{}}),
            ui::theme::LIGHT,
            cx,
        );
        t.work.languages[&t.work.scope()].clone()
    });
    select.update(cx, |_, cx| cx.emit(ui::forms::Picked("de".into())));
    let rx = app.update(cx, |t, cx| {
        assert_eq!(t.work.get("voice-language"), "de");
        assert!(t.voice_languages.is_empty());
        let rx = t.connection.record_commands();
        t.demo = false;
        commit(t, "w0".into(), json!({}), json!({}), cx);
        assert!(t.work.enabled("voice-saving", false));
        rx
    });
    let Command::SaveDevice(values, reply) = rx.try_recv().unwrap() else {
        panic!("expected a device-only write")
    };
    assert_eq!(values, json!({"stt_lang_w0":"de"}));
    reply.try_send(Ok(0)).unwrap();
    cx.run_until_parked();
    app.update(cx, |t, _| {
        assert_eq!(t.voice_languages["w0"], "de");
        assert_eq!(t.toast.as_deref(), Some(UPDATED));
        assert!(!t.work.enabled("voice-saving", false));
    });
}

#[gpui::test]
fn device_write_waits_for_confirmation_and_recovers_after_failure(cx: &mut gpui::TestAppContext) {
    let app = cx.new(|_| Desktop::new("/workspaces/w0/settings?tab=storage".into(), false, false));
    let rx = app.update(cx, |t, _| {
        t.work.route = t.path.clone();
        t.connection.record_commands()
    });
    for result in [Err("disk full".to_string()), Ok(1024)] {
        app.update(cx, |t, cx| {
            for _ in 0..2 {
                device_save(t, "clearing", json!({"clearWorkspace":"w0"}), cx, |t, n| {
                    t.toast = Some(cleared(n))
                });
            }
            assert!(t.work.enabled("clearing", false));
        });
        let Command::SaveDevice(_, reply) = rx.try_recv().unwrap() else {
            panic!("expected one write")
        };
        assert!(rx.is_empty());
        let expected = result.clone().map(cleared).unwrap_or_else(|e| e);
        reply.try_send(result).unwrap();
        cx.run_until_parked();
        app.update(cx, |t, _| {
            assert_eq!(t.toast.as_ref(), Some(&expected));
            assert!(!t.work.enabled("clearing", false));
        });
    }
}
#[test]
fn concurrent_workspace_edits() {
    let base = json!({"name":"One","description":"A"});
    let latest = json!({"name":"Two","description":"A","mcpToken":"private"});
    let changes = json!({"name":"One","description":"B"});
    assert_eq!(
        patch(&base, &latest, &changes, true).unwrap(),
        json!({"description":"B"})
    );
    assert_eq!(
        patch(&base, &latest, &changes, false).unwrap(),
        json!({"name":"Two","description":"B"})
    );
    assert_eq!(
        patch(&base, &latest, &json!({"name":"Three"}), true).unwrap_err(),
        vec!["name"]
    );
    assert_eq!(
        patch(
            &base,
            &json!({"name":"Two","description":"B"}),
            &json!({"name":"Three","description":"C"}),
            true
        ),
        Err(vec!["name", "description"])
    );
    assert!(patch(&base, &latest, &json!({"name":"Two"}), true).is_ok());
}

fn adjacent<'a>(order: &[&'a str], current: &str, key: &str) -> Option<&'a str> {
    let i = order.iter().position(|&v| v == current)?;
    let n = order.len();
    Some(
        order[match key {
            "up" => (i + n - 1) % n,
            "down" => (i + 1) % n,
            "home" => 0,
            "end" => n - 1,
            _ => return None,
        }],
    )
}
#[test]
fn navigate_visible_settings_tabs() {
    let all = TABS.iter().map(|row| row.0).collect::<Vec<_>>();
    assert_eq!(adjacent(&all, "skills", "down"), Some("git"));
    assert_eq!(adjacent(&all, "git", "down"), Some("sharing"));
    let order = ["general", "skills", "danger"];
    for (key, want) in [
        ("up", "danger"),
        ("down", "skills"),
        ("end", "danger"),
        ("home", "general"),
    ] {
        assert_eq!(adjacent(&order, "general", key), Some(want));
    }
    assert_eq!(adjacent(&order, "skills", "escape"), None);
    assert_eq!(adjacent(&[], "skills", "up"), None);
}
