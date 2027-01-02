// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V034 · Workspace settings. Preserve the base snapshot of each draft across tab switches.
use super::*;
#[path = "workspace_settings/danger.rs"]
mod danger;
#[path = "workspace_settings/organization.rs"]
mod organization;
#[path = "workspace_settings/preferences.rs"]
mod preferences;
#[path = "workspace_settings/storage.rs"]
mod storage;
use danger::danger;
use preferences::settings;
use storage::storage;
use ui::forms::Action;
#[cfg(test)]
use {danger::archive_done, storage::cleared};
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
        organization::TAB,
        "Organization",
        r#"<path stroke-width="2" d="M19 21V5a2 2 0 00-2-2H7a2 2 0 00-2 2v16m14 0h2m-2 0h-5m-9 0H3m2 0h5M9 7h1m-1 4h1m4-4h1m-1 4h1m-5 10v-5a1 1 0 011-1h2a1 1 0 011 1v5m-4 0h4"/>"#,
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
    let mut events = stored.as_object().cloned().unwrap_or_default();
    if events.get("channels").is_none_or(Value::is_null) {
        let active = events.values().any(|v| v == true);
        events.insert(
            "channels".into(),
            if active { json!([]) } else { json!(["email"]) },
        );
    }
    Value::Object(events)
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
    let latest = r::read_workspace(&api, &id).await?;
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
        for refusal in [
            None,
            Some(("403 Forbidden", "access revoked")),
            Some(("409 Conflict", "workspace is archived and read-only")),
        ] {
            let server = TestServer::start(move |req| match (req.method.as_str(), refusal) {
                ("GET", _) => reply("200 OK", &[], r#"{"workspace":{"id":"w","description":"original","name":"shop","icon":"updated"},"updatesKeepOmitted":true}"#),
                (_, Some((status, message))) => reply(status, &[], &json!({"error":{"message":message}}).to_string()),
                _ => reply("200 OK", &[], r#"{"workspace":{"id":"w"}}"#)
            }).await;
            let result = save_settings(
                Api::new(&server.url).unwrap(),
                "w".into(),
                initial.clone(),
                draft.clone(),
            )
            .await;
            assert_eq!(
                result.err().map(failure).as_deref(),
                refusal.map(|(_, reason)| reason)
            );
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
            match result {
                Ok(n) if t.work.scope() == pending.0 => done(t, n),
                Ok(_) => {}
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
    // The language is this device's, so it does not wait for the server: the
    // page may be left before that answers.
    if voice_changed {
        let prefs = json!({format!("stt_lang_{id}"):spoken});
        #[cfg(feature = "voice")]
        t.voice_languages.insert(id.clone(), spoken.clone());
        device_save(t, "voice-saving", prefs, cx, move |t, _| {
            if changed {
                t.work.set("voice-saved", spoken);
            } else {
                t.work.clear();
                t.toast = Some(UPDATED.into());
            }
        });
    }
    if changed {
        let sent = t.work.snapshot(cx);
        t.save(
            move |api| save_settings(api, id, base, draft),
            move |t, data, cx| {
                if let Some(conflicts) = data["conflicts"].as_object() {
                    t.work.conflicts.insert(t.work.scope(), conflicts.clone());
                    return;
                }
                t.work.clear_sent(&sent, cx);
                t.toast = Some(UPDATED.into());
            },
            cx,
        )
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
    #[cfg(test)]
    let demo = {
        let mut demo = demo;
        demo["extra"]["repositories"] = json!([{"repo":"example/notes","provider":"github"}]);
        demo
    };
    let Some(data) = t.load(
        demo,
        move |api| async move {
            let mut data = json!(r::read_workspace(&api, &key).await?);
            data["extra"] = integrations::load(&api, &key, &name).await?;
            if matches!(name.as_str(), "storage" | "input" | "notifications") {
                let user = r::get_auth_user().send(&api).await?;
                let local = crate::screens::workspace_device::open(
                    &system::directory()?,
                    &profile,
                    &api,
                    &user,
                )?;
                data["device"] = crate::screens::workspace_device::snapshot(&local);
            }
            Ok(data)
        },
        cx,
    ) else {
        return t.workspace_pending(p);
    };
    let extra = &data["extra"];
    match tab {
        organization::TAB => organization::render(t, id, &data["workspace"], p, cx),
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
        .flex_none()
        .debug_selector(|| "page-dot".into())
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
                .debug_selector(|| "workspace-section".into())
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
    let views = if !small {
        tools = tools.child(views.mr(px(8.)));
        None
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
        );
        Some(views)
    };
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
        organization::TAB => {
            t.has_addon("authn")
                && t.work
                    .places
                    .as_ref()
                    .is_some_and(|places| places.len() > 1)
        }
        "sharing" => t.demo || t.has_addon("teams"),
        "addon-webhook-webhooks" => t.demo || t.has_addon("webhook"),
        "git" => t.work.git_enabled == Some(true),
        _ => true,
    }
}

fn check_git(t: &mut Desktop, cx: &mut Cx) {
    if t.demo || !t.connection.signed || t.work.git_enabled.is_some() || t.work.checking_git {
        return;
    }
    let session = t.work.session.clone();
    t.work.checking_git = true;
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
                t.work.checking_git = false;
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
    organization::check(t, cx);
    let header = header(t, &id, "Settings", p, small, cx);
    // A bookmarked tab cannot enable an integration disabled by the server.
    let mut panel = if t.demo || tab_available(t, tab) {
        custom.unwrap_or_else(|| panel(t, &id, tab, p, cx))
    } else if (tab == "git" && t.work.checking_git)
        || (tab == organization::TAB && t.work.places.is_none() && t.work.places_revision.is_some())
    {
        ui::loading::pending(&t.path, p)
    } else {
        hint("This setting is unavailable in this workspace.", p)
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
            if t.dark { 0xff8082 } else { 0xc10007 }
        } else {
            p.control_text()
        };
        nav = nav.child(
            button(
                k,
                label,
                p.selectable(
                    selected,
                    if k == "danger" {
                        theme::Interaction::Danger
                    } else {
                        theme::Interaction::Menu
                    },
                ),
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
        .debug_selector(|| "settings-panel".into())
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
        .pt(crate::screens::page_top(32.))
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
