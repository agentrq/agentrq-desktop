// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Settings panels that save independently of the workspace form.
use super::*;
pub(super) async fn load(api: &Api, id: &str, tab: &str) -> ApiResult<Value> {
    Ok(match tab {
        "presets" => json!(r::get_workspaces_id_presets(id).send(api).await?),
        "git" => json!(
            r::get_workspaces_id_git_sync(id)
                .query("repositories", true)
                .send(api)
                .await?
        ),
        "sharing" => json!({"shares":r::get_workspaces_id_shares(id).send(api).await?.shares,
            "teams":r::get_teams().send(api).await?.teams,"peers":r::get_workspaces_id_teammate_memories(id).send(api).await.ok().and_then(|v|v.teammates)}),
        _ => Value::Null,
    })
}
pub(super) fn presets(t: &mut Desktop, id: &str, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let mut d = column()
        .gap(px(12.))
        .child(heading("Presets", true, p))
        .child(hint("Type # in a task to insert a preset.", p));
    if list(data, "presets").is_empty() {
        d = d.child(hint("No presets yet.", p))
    }
    for preset in list(data, "presets") {
        let name = string(preset, "name").to_owned();
        let body = string(preset, "body").to_owned();
        let (ws, old) = (id.to_string(), name.clone());
        d = d.child(
            actions()
                .id(name.clone())
                .child(caption(format!("#{name}"), p))
                .child(chip("Edit", false, p, cx, move |t, _, cx| {
                    t.work.set("editing", &name);
                    t.work.replace("Preset name", &name, cx);
                    t.work.replace("Preset text", &body, cx)
                }))
                .child(confirm(t, &old.clone(), "Delete", p, cx, move |t, cx| {
                    t.save(
                        call!(r::delete_workspaces_id_presets_name(&ws, &old)),
                        saved,
                        cx,
                    )
                })),
        )
    }
    let ws = id.to_string();
    d.child(field_row(t, "Preset name", "", 1, p, cx))
        .child(field_row(t, "Preset text", "", 5, p, cx))
        .child(
            actions()
                .child(chip("Cancel", false, p, cx, |t, _, _| t.work.clear()))
                .child(chip("Save preset", true, p, cx, move |t, _, cx| {
                    let name = t.work.value("Preset name", cx);
                    let body = t.work.value("Preset text", cx);
                    let old = t.work.get("editing").to_owned();
                    if name.trim().is_empty() || body.trim().is_empty() {
                        t.work.error = "Enter a name and text.".into();
                        return;
                    }
                    let payload = json!({"name":name,"body":body});
                    let done = |t: &mut Desktop, _, _: &mut Cx| t.work.clear();
                    if old.is_empty() {
                        t.save(
                            call!(
                                r::post_workspaces_id_presets(&ws, &Default::default())
                                    .json(&payload)
                            ),
                            done,
                            cx,
                        )
                    } else {
                        t.save(
                            call!(
                                r::put_workspaces_id_presets_name(&ws, &old, &Default::default())
                                    .json(&payload)
                            ),
                            done,
                            cx,
                        )
                    }
                })),
        )
}
pub(super) fn git(t: &mut Desktop, id: &str, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let mut tabs = actions();
    let current = data["provider"].as_str().unwrap_or("github");
    for host in ["github", "gitlab"] {
        tabs = tabs.child(choice(t, "provider", host, host, current, p, cx))
    }
    let mut d = column()
        .gap(px(12.))
        .child(heading("Git Sync", true, p))
        .child(tabs);
    for r in list(data, "repositories") {
        let repo = string(r, "repo").to_owned();
        let host = string(r, "provider").to_owned();
        d = d.child(chip(repo.clone(), false, p, cx, move |t, _, cx| {
            t.work.set("provider", &host);
            t.work.replace("Repository", &repo, cx)
        }))
    }
    let provider = t.work.or("provider", current).to_string();
    let ws = id.to_string();
    let target = ws.clone();
    d=d.child(field_row(t,"Repository",string(data,"repo"),1,p,cx)).child(field_row(t,"Branch",string(data,"branch"),1,p,cx))
        .child(actions().child(link("Connections","/settings?tab=integrations",p,cx)).child(chip("Save",true,p,cx,move|t,_,cx|{
            let payload=json!({"provider":provider,"repo":t.work.value("Repository",cx),"branch":t.work.value("Branch",cx)});
            t.save(call!(r::put_workspaces_id_git_sync(&ws,&Default::default()).json(&payload)),saved,cx)
        })));
    if data["enabled"] == true {
        d = d
            .child(hint(
                format!(
                    "{} {}",
                    string(data, "lastSyncedAt"),
                    string(data, "lastError")
                ),
                p,
            ))
            .child(confirm(
                t,
                "stop-sync",
                "Stop syncing",
                p,
                cx,
                move |t, cx| {
                    t.save(
                        call!(r::delete_workspaces_id_git_sync(&target)),
                        |t, _, _| t.work.clear(),
                        cx,
                    )
                },
            ))
    }
    d
}
const SLACK_UNAVAILABLE: &str = "Slack is not available on this server right now.";
const NO_FILE_SCOPE: &str =
    "This server cannot ask Slack to read files right now. Try again in a few minutes.";

fn slack_url(channel: &Value, files: bool) -> Result<&str, &'static str> {
    let url = string(channel, "authUrl");
    if !url.starts_with("https://") {
        return Err(SLACK_UNAVAILABLE);
    }
    if files && !decode(url).contains("files:read") {
        return Err(NO_FILE_SCOPE);
    }
    Ok(url)
}

fn connect_slack(t: &mut Desktop, id: &str, files: bool, cx: &mut Cx) {
    // OAuth URLs expire and are single use. Recheck the grant at click time.
    t.save(
        call!(r::get_workspaces_id(id)),
        move |t, data, cx| match slack_url(&data["workspace"]["slack"], files) {
            Ok(url) => t.open_account_page(url.into(), cx),
            Err(message) => t.toast = Some(message.into()),
        },
        cx,
    )
}

#[test]
fn slack_requires_a_fresh_file_grant() {
    for scope in ["files:read", "files%3Aread", "files%3aread"] {
        let url = format!("https://slack.com/oauth?scope=chat:write,{scope}");
        assert_eq!(slack_url(&json!({"authUrl":url}), true), Ok(url.as_str()));
    }
    let limited = json!({"authUrl":"https://slack.com/oauth?scope=chat:write"});
    assert!(slack_url(&limited, false).is_ok());
    assert_eq!(slack_url(&limited, true), Err(NO_FILE_SCOPE));
    assert_eq!(slack_url(&Value::Null, true), Err(SLACK_UNAVAILABLE));
    assert_eq!(
        slack_url(&json!({"authUrl":"http://example.org/files:read"}), true),
        Err(SLACK_UNAVAILABLE)
    );
}

pub(super) fn slack(t: &mut Desktop, id: &str, channel: &Value, p: Palette, cx: &mut Cx) -> Div {
    let ws = id.to_owned();
    let dark = t.dark;
    let logo = row()
        .size(px(54.))
        .flex_none()
        .justify_center()
        .border_1()
        .rounded(px(4.))
        .shadow(ui::theme::shadow_sm())
        .border_color(rgb(if dark { 0x333337 } else { 0xf3f4f6 }))
        .bg(rgb(if dark { 0x27272a } else { 0xf9fafb }))
        .child(icon(ui::icons::SLACK, 32., 0x101828));
    let description = text(
        "Provision or assign a dedicated channel to sync conversations with your agent.",
        11.,
        16.5,
        p.quiet,
    )
    .font_weight(FontWeight::MEDIUM)
    .whitespace_normal();
    let mut d = column().gap(px(24.)).child(
        row().gap(px(16.)).child(logo).child(
            column()
                .flex_1()
                .min_w_0()
                .child(text("Slack Connection", 16., 24., p.ink).font_weight(FontWeight::BOLD))
                .child(description),
        ),
    );
    if channel["installed"] == true {
        let mut buttons = if t.work.narrow {
            column().w_full()
        } else {
            row().flex_wrap()
        };
        buttons = buttons.gap(px(8.));
        for (files, name) in [(true, "Add to Slack again"), (false, "Disconnect Channel")] {
            if files && slack_url(channel, true).is_err() {
                continue;
            }
            let id = ws.clone();
            let (border, ink) = match (files, dark) {
                (true, true) => (0x3f3f46, 0xf4f4f5),
                (true, false) => (0xe5e7eb, 0x1f2937),
                (false, true) => (0x541b20, 0xff6467),
                (false, false) => (0xfecaca, 0xe7000b),
            };
            buttons = buttons.child(
                button(name, name, p, cx, move |t, _, cx| {
                    if files {
                        connect_slack(t, &id, true, cx)
                    } else {
                        t.save(
                            call!(r::delete_workspaces_id_slack(&id)),
                            |t, _, _| t.toast = Some("Slack channel unlinked successfully".into()),
                            cx,
                        )
                    }
                })
                .justify_center()
                .h(px(38.))
                .px(px(if files { 20. } else { 19.5 }))
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(border))
                .bg(rgb(if dark { 0x18181b } else { 0xffffff }))
                .child(ui::rows::tracked(
                    &name.to_uppercase(),
                    11.,
                    1.1,
                    ink,
                    FontWeight::BLACK,
                )),
            );
        }
        let status = row()
            .h(px(16.))
            .gap(px(12.))
            .child(div().size(px(10.)).rounded_full().bg(rgb(0x00c950)))
            .child(ui::rows::tracked(
                "LINKED TO SLACK",
                12.,
                0.6,
                if dark { 0x05df72 } else { 0x016630 },
                FontWeight::BOLD,
            ));
        let mut details = if t.work.narrow {
            column()
        } else {
            row().items_start()
        };
        for (label, value) in [
            (
                "SLACK CHANNEL",
                format!("#{}", string(channel, "channelName")),
            ),
            ("CHANNEL ID", string(channel, "channelId").into()),
            (
                "PROVISION TYPE",
                if channel["autoCreated"] == true {
                    "AUTO-CREATED PRIVATE CHANNEL"
                } else {
                    "MANUALLY LINKED CHANNEL"
                }
                .into(),
            ),
        ] {
            details = details.child(
                column()
                    .when(!t.work.narrow, |d| d.flex_1())
                    .gap(px(4.))
                    .child(ui::rows::tracked(label, 9., 0.9, p.muted, FontWeight::BOLD))
                    .child(
                        text(value, 12., 16., p.button)
                            .font_weight(FontWeight::BOLD)
                            .when(label != "PROVISION TYPE", |d| {
                                d.font_family(ui::fonts::system_mono())
                            }),
                    ),
            );
        }
        return d
            .child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .p(px(24.))
                    .gap(px(24.))
                    .border_1()
                    .border_color(rgb(if dark { 0x152f22 } else { 0xdcfce7 }))
                    .rounded(px(4.))
                    .bg(rgb(if dark { 0x171b1a } else { 0xfcfffd }))
                    .shadow(ui::theme::shadow_sm())
                    .child(status)
                    .child(buttons),
            )
            .child(
                details
                    .p(px(24.))
                    .gap(px(24.))
                    .border_1()
                    .rounded(px(4.))
                    .border_color(rgb(p.line))
                    .bg(rgb(if dark { 0x202023 } else { 0xf9fafb })),
            );
    }
    if slack_url(channel, false).is_ok() {
        let id = ws.clone();
        d = d.child(chip("Add to Slack", true, p, cx, move |t, _, cx| {
            connect_slack(t, &id, false, cx)
        }))
    }
    d.child(field_row(t,"Channel ID","",1,p,cx)).child(field_row(t,"Channel name","",1,p,cx)).child(chip("Link channel",false,p,cx,move|t,_,cx|{
        let payload=json!({"channelName":t.work.value("Channel name",cx),"channelId":t.work.value("Channel ID",cx)});
        t.save(call!(r::put_workspaces_id_slack(&ws,&Default::default()).json(&payload)),saved,cx)
    }))
}
pub(super) fn sharing(t: &mut Desktop, id: &str, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let mut d = column().gap(px(16.)).child(heading("Sharing", true, p));
    if list(data, "teams").is_empty() {
        d = d.child(hint("No teams available.", p))
    }
    for team in list(data, "teams") {
        let tid = string(team, "id");
        let share = list(data, "shares").iter().find(|s| s["teamId"] == tid);
        let mut line = actions()
            .id(tid.to_string())
            .child(caption(string(team, "name").to_owned(), p));
        let mut payload = json!({"version":share.and_then(|s|s["version"].as_i64()).unwrap_or(0)});
        for (key, label) in [
            ("tasks", "Tasks"),
            ("memory", "Memory"),
            ("autoOptInSkills", "Skills"),
            ("teamMission", "Team mission"),
            ("teamSelfLearningNote", "Team learning note"),
        ] {
            let name = format!("{tid}-{key}");
            let on = t.work.enabled(&name, share.is_some_and(|s| s[key] == true));
            payload[key] = json!(on);
            line = line.child(chip(label, on, p, cx, move |t, _, _| {
                t.work.set(&name, (!on).to_string())
            }))
        }
        let (ws, team) = (id.to_string(), tid.to_string());
        line = line.child(chip(
            if share.is_some() { "Update" } else { "Share" },
            true,
            p,
            cx,
            move |t, _, cx| {
                t.save(
                    call!(
                        r::put_workspaces_id_shares_team_id(&ws, &team, &Default::default())
                            .json(&payload)
                    ),
                    saved,
                    cx,
                )
            },
        ));
        if let Some(s) = share {
            let (ws, team, version) = (
                id.to_string(),
                tid.to_string(),
                s["version"].as_i64().unwrap_or_default(),
            );
            line = line.child(confirm(t, tid, "Stop sharing", p, cx, move |t, cx| {
                t.save(
                    call!(
                        r::delete_workspaces_id_shares_team_id(&ws, &team)
                            .query("version", version)
                    ),
                    saved,
                    cx,
                )
            }))
        }
        d = d.child(line)
    }
    for peer in list(data, "peers") {
        let (ws, user, on) = (
            id.to_string(),
            string(peer, "userId").to_string(),
            peer["included"] == true,
        );
        d = d.child(chip(
            format!("Include {}’s memories", string(peer, "name")),
            on,
            p,
            cx,
            move |t, _, cx| {
                t.save(
                    call!(
                        r::put_workspaces_id_teammate_memories_user_id(
                            &ws,
                            &user,
                            &Default::default()
                        )
                        .json(&json!({"included":!on}))
                    ),
                    saved,
                    cx,
                )
            },
        ))
    }
    d
}
