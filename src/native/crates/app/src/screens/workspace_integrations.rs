// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Settings panels that save independently of the workspace form.
use super::*;
pub(super) async fn load(api: &Api, id: &str, tab: &str) -> ApiResult<Value> {
    Ok(match tab {
        "presets" => json!(r::get_workspaces_id_presets(id).send(api).await?),
        "git" => {
            let mut sync = json!(r::get_workspaces_id_git_sync(id).send(api).await?);
            sync["github"] = json!(r::get_github().send(api).await.ok());
            sync["gitlab"] = json!(r::get_gitlab().send(api).await.ok());
            sync["repositories"] = json!(
                r::get_workspaces_id_git_sync(id)
                    .query("repositories", true)
                    .send(api)
                    .await
                    .ok()
                    .and_then(|v| v.repositories)
            );
            sync
        }
        "sharing" => json!({"shares":r::get_workspaces_id_shares(id).send(api).await?.shares,
            "teams":r::get_teams().send(api).await?.teams,"peers":r::get_workspaces_id_teammate_memories(id).send(api).await.ok().and_then(|v|v.teammates)}),
        _ => Value::Null,
    })
}
pub(super) fn presets(t: &mut Desktop, id: &str, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let mut d = column()
        .gap(px(12.))
        .child(actions().justify_between().child(caption("Presets",p)).child(caption(format!("{} Saved",list(data,"presets").len()),p)))
        .child(hint("Type # and a preset's name in a task or reply, and its message takes the name's place.", p));
    if list(data, "presets").is_empty() {
        d = d.child(
            column()
                .items_center()
                .gap(px(8.))
                .py(px(40.))
                .px(px(32.))
                .border_dashed()
                .border_2()
                .border_color(rgb(p.line))
                .child(caption("No presets yet", p))
                .child(hint(
                    r#"Add one below, like #pull-n-push for "pull latest main, tag and push"."#,
                    p,
                )),
        )
    }
    for preset in list(data, "presets") {
        let name = string(preset, "name").to_owned();
        let body = string(preset, "body").to_owned();
        let (ws, old) = (id.to_string(), name.clone());
        d = d.child(
            actions()
                .id(name.clone())
                .child(
                    column()
                        .min_w_0()
                        .flex_1()
                        .gap(px(4.))
                        .child(caption(format!("#{name}"), p))
                        .child(hint(body.clone(), p).whitespace_normal()),
                )
                .child(chip("Edit", false, p, cx, move |t, _, cx| {
                    t.work.set("editing", &name);
                    t.work.replace("Preset name", &name, cx);
                    t.work.replace("Preset text", &body, cx)
                }))
                .child(confirm(t, &old.clone(), "Remove", p, cx, move |t, cx| {
                    t.save(
                        call!(r::delete_workspaces_id_presets_name(&ws, &old)),
                        saved,
                        cx,
                    )
                })),
        )
    }
    let ws = id.to_string();
    let editing = t.work.get("editing").to_owned();
    let name = t.field("Preset name", "", 1, p, cx);
    let msg = t.field("Preset text", "", 4, p, cx);
    let disabled = t.work.saving
        || workspace_form::slug(name.read(cx).value()).is_empty()
        || msg.read(cx).value().trim().is_empty();
    d.child(
        caption(
            if editing.is_empty() {
                "Add a Preset".into()
            } else {
                format!("Edit #{editing}")
            },
            p,
        )
        .pt(px(32.))
        .border_t_1()
        .border_color(rgb(p.line)),
    )
    .child(caption("Name", p))
    .child(name)
    .child(hint(
        "Lowercase letters and digits joined by hyphens, like skills.",
        p,
    ))
    .child(caption("Message", p))
    .child(msg)
    .child(
        actions()
            .justify_end()
            .when(!editing.is_empty(), |d| {
                d.child(chip("Cancel", false, p, cx, |t, _, _| t.work.clear()))
            })
            .child(Action::Primary.render(
                "save-preset",
                if editing.is_empty() {
                    "Add Preset"
                } else {
                    "Save Preset"
                },
                p,
                disabled,
                cx.listener(move |t, _, _, cx| {
                    let name = workspace_form::slug(&t.work.value("Preset name", cx));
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
                }),
            )),
    )
}
fn hosts(data: &Value) -> Vec<&'static str> {
    ["github", "gitlab"]
        .into_iter()
        .filter(|&h| data[h]["enabled"] == true || data["enabled"] == true && data["provider"] == h)
        .collect()
}
fn provider(data: &Value, repo: &str, picked: &str, host: &str) -> String {
    let same = |name: &str| name.eq_ignore_ascii_case(repo);
    if !host.is_empty() && same(picked) {
        return host.into();
    }
    if let Some(row) = list(data, "repositories")
        .iter()
        .find(|v| same(string(v, "repo")))
    {
        return string(row, "provider").into();
    }
    if data["enabled"] == true && same(string(data, "repo")) {
        return string(data, "provider").into();
    }
    let hosts = hosts(data);
    if repo.matches('/').count() > 1 && hosts.contains(&"gitlab") {
        return "gitlab".into();
    }
    hosts.first().copied().unwrap_or("github").into()
}
fn matches(data: &Value, repo: &str) -> Vec<(String, String)> {
    let query = repo.trim().to_lowercase();
    let mut hits = list(data, "repositories")
        .iter()
        .filter_map(|v| {
            let name = string(v, "repo");
            name.to_lowercase()
                .contains(&query)
                .then(|| (name.to_owned(), string(v, "provider").to_owned()))
        })
        .collect::<Vec<_>>();
    hits.sort_by_key(|(name, _)| !name.to_lowercase().starts_with(&query));
    hits
}
fn access(data: &Value, host: &str, repo: &str) -> (String, &'static str, String) {
    let conn = &data[host];
    if host == "gitlab" {
        let user = string(conn, "username");
        let server = string(conn, "host");
        if conn["enabled"] != true {
            return (
                "This server cannot connect to GitLab, so it cannot push there.".into(),
                "",
                String::new(),
            );
        }
        if conn["canWrite"] == true {
            return (format!("Pushes as {user} on {server}."), "", String::new());
        }
        let text = if user.is_empty() {
            format!("Connect GitLab on {server} to push.")
        } else {
            format!("{user} is connected to read only. Connect again to allow pushing.")
        };
        return (
            text,
            "Connect GitLab",
            string(conn, "writeAuthorizeUrl").into(),
        );
    }
    if conn["enabled"] != true {
        return (
            "This server has no GitHub App, so it cannot push to GitHub.".into(),
            "",
            String::new(),
        );
    }
    let accounts = list(conn, "installations")
        .iter()
        .map(|v| string(v, "account"))
        .collect::<Vec<_>>();
    let owner = repo.split('/').next().unwrap_or_default();
    let installed = if repo.is_empty() {
        !accounts.is_empty()
    } else {
        accounts.iter().any(|a| a.eq_ignore_ascii_case(owner))
    };
    let message=match (repo.is_empty(),installed){
        (true,true)=>format!("The GitHub App is on {}. Give it more repositories, or another owner, on GitHub.",accounts.join(", ")),
        (true,false)=>"Install the GitHub App on your account or organization, and give it the repositories to push to.".into(),
        (false,true)=>format!("Pushes through the GitHub App on {owner}. It needs permission to write contents."),
        (false,false)=>"Install the GitHub App on the repository's owner and give it the repository.".into()
    };
    (
        message,
        if installed {
            "Manage on GitHub"
        } else {
            "Connect GitHub"
        },
        string(conn, "installUrl").into(),
    )
}

#[test]
fn repo_selection_and_grants() {
    let mut data = json!({"github":{"enabled":true,"installations":[{"account":"Sky"}]},"gitlab":{"enabled":true,"username":"me","writeAuthorizeUrl":"https://example.org"},"enabled":true,"provider":"gitlab","repo":"other/name","repositories":[{"repo":"foo/sky","provider":"gitlab"},{"repo":"sky/a","provider":"github"}]});
    assert_eq!(provider(&data, "SKY/A", "sky/a", "gitlab"), "gitlab");
    assert_eq!(provider(&data, "foo/SKY", "sky/a", "github"), "gitlab");
    assert_eq!(provider(&data, "other/name", "", ""), "gitlab");
    assert_eq!(provider(&data, "a/b/c", "", ""), "gitlab");
    assert_eq!(provider(&data, "new/a", "", ""), "github");
    assert_eq!(matches(&data, "SKY")[0].0, "sky/a");
    assert!(matches(&data, "none").is_empty());
    assert_eq!(access(&data, "github", "sky/a").1, "Manage on GitHub");
    assert_eq!(access(&data, "github", "else/a").1, "Connect GitHub");
    assert_eq!(access(&data, "github", "").1, "Manage on GitHub");
    assert_eq!(access(&data, "gitlab", "").2, "https://example.org");
    data["gitlab"]["canWrite"] = json!(true);
    assert_eq!(access(&data, "gitlab", "").1, "");
    assert!(hosts(&Value::Null).is_empty());
    for host in ["github", "gitlab"] {
        assert!(access(&Value::Null, host, "").2.is_empty())
    }
}

pub(super) fn git(t: &mut Desktop, id: &str, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let enabled = data["enabled"] == true;
    let mut d=column().gap(px(16.)).child(caption("Git Sync",p))
        .child(hint("Push this workspace's skills and memory to a branch of your own repository. Every change is committed to its .agentrq/ folder within seconds, with a plugin.json that skill import reads, so the history shows what changed and the branch can be imported again.",p));
    if !enabled {
        d=d.child(column().border_1().border_color(rgb(p.line)).rounded(px(4.)).gap(px(4.)).p(px(12.))
            .child(hint("1. Connect GitHub or GitLab below, so AgentRQ can push for you.",p))
            .child(hint("2. Choose the repository: click the Repository field to list the ones your connections can reach, or type to search them.",p))
            .child(hint("3. Name a branch if you like; agentrq is used otherwise.",p))
            .child(hint("4. Choose Start syncing.",p)));
    }
    let input = t.field("Repository", string(data, "repo"), 1, p, cx);
    let repo = t.work.value("Repository", cx).trim().to_owned();
    let provider = provider(data, &repo, t.work.get("picked"), t.work.get("provider"));
    d=d.child(column().gap(px(6.)).child(caption("Repository",p))
        .child(div().on_mouse_down(gpui::MouseButton::Left,cx.listener(|t,_,_,cx|{t.work.set("repos-open","true");cx.notify()})).child(input))
        .child(hint("Pick one from the list, or type owner/name, like acme/agent-notes. A private repository works.",p)));
    if t.work.enabled("repos-open", false) {
        let hits = matches(data, &repo);
        let mut menu = column()
            .id("repositories")
            .max_h(px(200.))
            .overflow_y_scroll()
            .gap(px(4.));
        if hits.is_empty() {
            let hint_text = if !list(data, "repositories").is_empty() {
                "None of your repositories matches. A repository typed in full as owner/name works too."
            } else if data["github"]["enabled"] == true
                && list(&data["github"], "installations").is_empty()
            {
                "Nothing to list yet. Choose Connect GitHub below and give the GitHub App a repository."
            } else if data["gitlab"]["enabled"] == true && data["gitlab"]["canWrite"] != true {
                "Nothing to list yet. Choose Connect GitLab below to allow pushing."
            } else {
                "No repositories to list. On GitHub, give the GitHub App a repository with Manage on GitHub; on GitLab, you need Developer access to a project."
            };
            menu = menu.child(hint(hint_text, p));
        }
        let more = hits.len().saturating_sub(50);
        for (name, host) in hits.into_iter().take(50) {
            menu = menu.child(chip(
                format!(
                    "{} · {name}",
                    if host == "gitlab" { "GitLab" } else { "GitHub" }
                ),
                false,
                p,
                cx,
                move |t, _, cx| {
                    t.work.set("provider", &host);
                    t.work.set("picked", &name);
                    t.work.replace("Repository", &name, cx);
                    t.work.set("repos-open", "false")
                },
            ));
        }
        d = d.child(menu);
        if more > 0 {
            d = d.child(hint(
                format!("{more} more. Keep typing to narrow the list."),
                p,
            ));
        }
    }
    let branch = string(data, "branch");
    d=d.child(field_row(t,"Branch",if branch=="agentrq"{""}else{branch},1,p,cx))
        .child(hint("Created from the default branch when it does not exist. Only its .agentrq folder is written.",p));
    let available = hosts(data);
    let shown = if repo.is_empty() && !available.is_empty() {
        available
    } else {
        vec![provider.as_str()]
    };
    for host in shown {
        let (message, label, url) = access(data, host, &repo);
        d = d.child(actions().child(hint(message, p).min_w_0().flex_1()).when(
            url.starts_with("https://"),
            |d| {
                d.child(chip(label, false, p, cx, move |t, _, cx| {
                    t.open_account_page(url.clone(), cx)
                }))
            },
        ));
    }
    if enabled {
        let target = string(data, "repo");
        let mut status = format!("Pushing to {target} on {branch}.");
        if let Some(stamp) = data["lastSyncedAt"].as_str().filter(|s| !s.is_empty()) {
            status.push_str(&format!(" Last sync {stamp}."))
        }
        d = d.child(hint(status, p));
        let url = string(data, "lastUrl").to_owned();
        let sha = string(data, "lastCommit")
            .chars()
            .take(7)
            .collect::<String>();
        if !sha.is_empty() && url.starts_with("https://") {
            d = d.child(chip(
                format!("Last commit {sha}"),
                false,
                p,
                cx,
                move |_, _, cx| cx.open_url(&url),
            ))
        }
        if let Some(err) = data["lastError"].as_str().filter(|s| !s.is_empty()) {
            d = d.child(
                text(
                    format!("The last push failed: {err}"),
                    11.,
                    16.5,
                    if t.dark { 0xffa2a2 } else { 0xc10007 },
                )
                .id("last-push")
                .role(Role::Alert)
                .p(px(12.))
                .whitespace_normal(),
            );
        }
        let ws = id.to_owned();
        d = d.child(warning(
            t,
            "stop-sync",
            "Stop syncing",
            format!("Changes are no longer pushed to {target}. The branch keeps what it has."),
            p,
            cx,
            move |t, cx| {
                t.save(
                    call!(r::delete_workspaces_id_git_sync(&ws)),
                    |t, _, _| t.work.clear(),
                    cx,
                )
            },
        ));
    }
    let ws = id.to_owned();
    d.child(Action::Primary.render(
        "save-sync",
        if enabled { "Save" } else { "Start syncing" },
        p,
        t.work.saving || repo.is_empty(),
        cx.listener(move |t, _, _, cx| {
            let payload =
                json!({"provider":provider,"repo":repo,"branch":t.work.value("Branch",cx).trim()});
            t.save(
                call!(r::put_workspaces_id_git_sync(&ws, &Default::default()).json(&payload)),
                |t, _, _| {
                    t.work.clear();
                    t.toast = Some("Saved. Skills and memory are pushed within seconds.".into())
                },
                cx,
            )
        }),
    ))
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
    d = d.child(caption("Slack Not Connected", p));
    if channel["enabled"] != true {
        return d.child(caption("Slack Integration Disabled", p));
    }
    d=d.child(caption("Dynamic Workspace Authorization",p)).child(hint("Authorizing AgentRQ securely connects the AI agent to your Slack workspace. It will automatically provision a secure, private discussion channel and join it to sync task logs and permission approvals.",p));
    if slack_url(channel, false).is_ok() {
        let id = ws.clone();
        d = d.child(chip("Add to Slack", true, p, cx, move |t, _, cx| {
            connect_slack(t, &id, false, cx)
        }))
    } else {
        d = d.child(hint(SLACK_UNAVAILABLE, p));
    }
    let manual = t.work.enabled("manual", false);
    d = d.child(
        button(
            "manual",
            "Advanced Option: Link Slack Channel Manually",
            p,
            cx,
            move |t, _, _| t.work.set("manual", (!manual).to_string()),
        )
        .child(
            text(
                "Advanced Option: Link Slack Channel Manually",
                12.,
                18.,
                p.ink,
            )
            .whitespace_normal(),
        ),
    );
    if !manual {
        return d;
    }
    d.child(hint(r#"⚠️ Note: To link an existing channel manually, the Slack app must first be authorized. Please click "Add to Slack" above to install the app."#,p))
        .child(field_row(t,"Channel ID",string(channel,"channelId"),1,p,cx))
        .child(field_row(t,"Channel name",string(channel,"channelName"),1,p,cx))
        .child(Action::Primary.render("link-channel","Link Slack Channel",p,t.work.saving,cx.listener(move|t,_,_,cx|{
            let name=t.work.value("Channel name",cx);
            let id=t.work.value("Channel ID",cx);
            if name.trim().is_empty() || id.trim().is_empty(){
                t.work.error="Both Channel ID and Channel Name are required".into();
                cx.notify();
                return;
            }
            let payload=json!({"channelName":name.trim(),"channelId":id.trim()});
            t.save(call!(r::put_workspaces_id_slack(&ws,&Default::default()).json(&payload)),|t,_,_|{t.work.clear();t.toast=Some("Slack channel assigned successfully".into())},cx)
        })))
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
