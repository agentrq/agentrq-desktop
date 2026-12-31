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
pub(super) fn slack(t: &mut Desktop, id: &str, channel: &Value, p: Palette, cx: &mut Cx) -> Div {
    let ws = id.to_owned();
    let mut d = column().gap(px(16.)).child(heading("Slack", true, p));
    if !string(channel, "channelId").is_empty() {
        return d
            .child(caption(format!("#{}", string(channel, "channelName")), p))
            .child(confirm(t, "slack", "Disconnect", p, cx, move |t, cx| {
                t.save(call!(r::delete_workspaces_id_slack(&ws)), saved, cx)
            }));
    }
    if let Some(url) = channel["authUrl"]
        .as_str()
        .filter(|s| s.starts_with("https://"))
        .map(str::to_owned)
    {
        d = d.child(chip("Connect", true, p, cx, move |t, _, cx| {
            t.open_account_page(url.clone(), cx)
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
