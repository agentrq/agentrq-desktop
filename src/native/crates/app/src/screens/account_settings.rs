// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V005 · Account-wide preferences and server-provided settings tabs.
use super::{account::*, account_delete, account_notifications, account_organization, billing};
use crate::shell::AccountClock;
use gpui::{FontWeight, Role, div, rgb};
const ORG: &str = "addon-authn-organization";
const BILLING: &str = "addon-stripe-billing";
fn tabs(user: &Value, connections: bool, member: bool) -> Vec<(&'static str, &'static str)> {
    let mut tabs = vec![("general", "General"), ("notifications", "Notifications")];
    if user["closed"].is_null() {
        tabs.push(("presets", "Presets"))
    }
    if connections {
        tabs.push(("connections", "Connections"))
    }
    tabs.push(("profile", "Profile"));
    if has(user, "authn") {
        tabs.push((ORG, "Organization"))
    }
    if has(user, "stripe") && !member {
        tabs.push((BILLING, "Billing"))
    }
    tabs.push(("danger", "Danger Zone"));
    tabs
}
fn general(p: &Page, cx: &Ctx<Page>) -> View {
    let format = s(&p.data["settings"]["settings"]["display"]["timeFormat"]);
    let mut track = row()
        .gap(px(0.))
        .p(px(4.))
        .h(px(39.))
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(p.p.line))
        .bg(rgb(if p.dark { 0x09090b } else { 0xf3f4f6 }));
    for (key, name, width) in [
        ("browser", "Browser", 82.),
        ("12h", "12h", 59.),
        ("24h", "24h", 61.),
    ] {
        let on = key == format || format.is_empty() && key == "browser";
        track = track.child(
            div()
                .id(key)
                .role(Role::Button)
                .aria_label(name)
                .focusable()
                .tab_stop(true)
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .w(px(width))
                .h(px(29.))
                .rounded(px(6.))
                .when(on, |d| {
                    d.bg(rgb(if p.dark { 0x27272a } else { p.p.stage }))
                        .border_1()
                        .border_color(rgb(if p.dark { 0x3f3f46 } else { p.p.line }))
                        .shadow(ui::theme::shadow_sm())
                })
                .child(
                    line(
                        name,
                        10.,
                        15.,
                        if on {
                            p.p.ink
                        } else if p.dark {
                            0x71717b
                        } else {
                            p.p.quiet
                        },
                    )
                    .font_weight(FontWeight::SEMIBOLD),
                )
                .on_click(cx.listener(move |p, _, _, cx| {
                    let patch = json!({"display":{"timeFormat":key}});
                    if p.demo {
                        p.data["settings"]["settings"]["display"] = patch["display"].clone();
                        cx.set_global(AccountClock::new(key))
                    } else {
                        p.run(
                            request!(r::put_account_settings(&Default::default()).json(&patch)),
                            move |p, v, cx| {
                                p.data["settings"] = v;
                                cx.set_global(AccountClock::new(key));
                            },
                            cx,
                        )
                    }
                    cx.notify()
                })),
        )
    }
    let clock = chrono::Local::now()
        .format(if AccountClock::new(format).0 {
            "%H:%M"
        } else {
            "%I:%M %p"
        })
        .to_string();
    col()
        .gap(px(8.))
        .child(line("Time Format", 12., 16., p.p.button).font_weight(FontWeight::BOLD))
        .child(row().child(track))
        .child(
            row()
                .gap(px(3.))
                .font_weight(FontWeight::MEDIUM)
                .child(line(
                    "Every time in the app is shown this way. It is now",
                    11.,
                    16.,
                    p.p.quiet,
                ))
                .child(line(format!("{clock}."), 11., 16., p.p.ink)),
        )
}
fn presets(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let Some(data) = p.read(
        "presets",
        json!({"presets":[{"name":"review","body":"Review the changes and run tests."}]}),
        request!(r::get_account_presets()),
        cx,
    ) else {
        return p.wait(cx);
    };
    let mut b = col()
        .gap(px(12.))
        .child(p.heading("Presets"))
        .child(p.help("Type # and a preset's name in a task or reply, and its message takes the name's place. These are offered in every workspace; where a workspace has its own preset of the same name, that one is used."));
    let mut edit = Value::Null;
    if list(&data["presets"]).is_empty() {
        b = b.child(p.help(r#"No presets yet. Add one below, like #pull-n-push for "pull latest main, tag and push"."#))
    }
    for preset in list(&data["presets"]) {
        let name = s(&preset["name"]).to_owned();
        let mode = format!("edit-{name}");
        if p.mode == mode {
            edit = preset.clone()
        }
        b = b.child(
            row()
                .child(p.heading(format!("#{name}")))
                .child(p.help(s(&preset["body"]).to_owned()).flex_1())
                .child(p.choose("Edit", &mode, cx))
                .child(
                    p.confirm("Remove", &format!("remove-{name}"), cx, move |p, cx| {
                        p.run(
                            request!(r::delete_account_presets_name(&name)),
                            Page::saved,
                            cx,
                        )
                    }),
                ),
        );
    }
    let editing = edit.is_object();
    let name = p.field("name", "Name", s(&edit["name"]), cx);
    let message = p.area("body", "Message", s(&edit["body"]), cx);
    for (key, hint) in [
        ("name", "pull-n-push"),
        ("body", "pull latest main, tag and push"),
    ] {
        if p.fields[key].read(cx).placeholder.is_none() {
            p.fields[key].update(cx, |e, _| e.placeholder = Some(hint));
        }
    }
    let blank = ["body", "name"]
        .iter()
        .any(|key| p.fields[*key].read(cx).value().trim().is_empty());
    b.child(p.heading(if editing {
        format!("Edit #{}", s(&edit["name"]))
    } else {
        "Add a Preset".into()
    }))
    .child(name)
    .child(p.help("Lowercase letters and digits joined by hyphens, like skills."))
    .child(message)
    .child(
        row()
            .when(editing, |d| d.child(p.choose("Cancel", "", cx)))
            .child(p.action(
                ui::forms::Action::Primary,
                blank || p.busy,
                if editing { "Save Preset" } else { "Add Preset" },
                cx,
                move |p, _, cx| {
                    let Some(name) = p.required("name", cx) else {
                        return;
                    };
                    let Some(body) = p.required("body", cx) else {
                        return;
                    };
                    let patch = json!({"name":name.trim_start_matches('#'),"body":body});
                    if editing {
                        p.run(
                            request!(
                                r::put_account_presets_name(s(&edit["name"]), &Default::default())
                                    .json(&patch)
                            ),
                            Page::saved,
                            cx,
                        )
                    } else {
                        p.run(
                            request!(r::post_account_presets(&Default::default()).json(&patch)),
                            Page::saved,
                            cx,
                        )
                    }
                },
            )),
    )
}
fn connections(p: &Page, cx: &Ctx<Page>) -> View {
    let mut body = col()
        .gap(px(18.))
        .child(p.help("Private repositories skills are imported from, in every workspace."));
    for (key, name) in [("github", "GitHub"), ("gitlab", "GitLab")] {
        let data = &p.data[key];
        if data["enabled"] != true {
            continue;
        }
        body = body.child(p.heading(name));
        let installations = list(&data["installations"]);
        let connected = !s(&data["username"]).is_empty();
        if key == "github" {
            body = body.child(p.help(if installations.is_empty() {
                "Connect GitHub to import from repositories you choose."
            } else {
                "Connected GitHub accounts"
            }));
        } else if !connected {
            body = body.child(p.help(format!(
                "Connect GitLab to import from your projects on {}.",
                s(&data["host"])
            )));
        }
        for install in installations {
            let id = install["installationId"].to_string();
            if p.mode == format!("disconnect-{id}") {
                body=body.child(p.help(format!("Private repositories of {} can no longer be imported. Skills already imported stay. The app stays installed on GitHub until you uninstall it there.",s(&install["account"]))));
            }
            body = body.child(
                row()
                    .child(p.heading(s(&install["account"]).to_owned()))
                    .child(p.confirm(
                        "Disconnect",
                        &format!("disconnect-{id}"),
                        cx,
                        move |p, cx| {
                            p.run(
                                request!(r::delete_github_installations_id(&id)),
                                Page::saved,
                                cx,
                            )
                        },
                    )),
            )
        }
        if let Some(user) = data["username"].as_str().filter(|s| !s.is_empty()) {
            if p.mode == "disconnect-gitlab" {
                body=body.child(p.help(format!("Private projects of {user} can no longer be imported. Skills already imported stay. AgentRQ asks GitLab to revoke its access.")));
            }
            body = body.child(
                row()
                    .child(p.heading(format!("{user} {}", s(&data["host"]))))
                    .child(p.confirm("Disconnect", "disconnect-gitlab", cx, |p, cx| {
                        p.run(request!(r::delete_gitlab_connection()), Page::saved, cx)
                    })),
            )
        }
        for (field, label) in [
            (
                "installUrl",
                if installations.is_empty() {
                    "Connect GitHub"
                } else {
                    "Manage on GitHub"
                },
            ),
            ("authorizeUrl", "Connect GitLab"),
            ("writeAuthorizeUrl", "Allow write access"),
        ] {
            if field == "authorizeUrl" && connected
                || field == "writeAuthorizeUrl" && (!connected || data["canWrite"] == true)
            {
                continue;
            }
            if let Some(url) = data[field].as_str().filter(|v| v.starts_with("https://")) {
                let url = url.to_owned();
                body = body.child(p.button(label, cx, move |p, _, cx| p.panel(&url, cx)))
            }
        }
    }
    body.child(p.button("Refresh", cx, |p, _, _| p.refresh()))
}
fn profile(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let user = &p.data["user"];
    let mut b = col().gap(px(12.));
    for (label, val) in [
        ("Name", &user["name"]),
        ("Email", &user["email"]),
        ("Region", &user["region"]["name"]),
    ] {
        if let Some(value) = val.as_str() {
            b = b.child(p.heading(label)).child(
                line(value.to_owned(), 14., 20., p.p.ink)
                    .id(label)
                    .when(label == "Region", |d| {
                        d.tooltip(ui::tooltip::title(value.to_owned()))
                    })
                    .p(px(10.))
                    .bg(rgb(p.p.hover))
                    .rounded(px(8.)),
            )
        }
    }
    if user["region"].is_object() {
        b = b.child(p.help(
            "Your account and its data stay in this region. They can't be moved to another.",
        ));
    }
    b=b.child(p.help("As your sign-in provider gives them.")).child(p.heading("Your Data"))
 .child(p.help("A gzipped JSON file of your account's settings, presets, workspaces (archived ones too), memories, Pano docs, skills, events with their triggers and workflows, and every task with its conversation."));
    if let Some(name) = user["organizationName"].as_str() {
        b = b.child(p.help(format!(
            "It is of {name}, the organization you are working in."
        )))
    }
    b = b.child(p.export(None, cx));
    let open = p.checked("left-behind", false);
    b = b.child(p.toggle(
        "left-behind",
        "What does not come along, and what to do about it",
        open,
        cx,
    ));
    if open {
        for (title, body) in [
            (
                "Before you leave the old server",
                "Custom agents of your machines: open each machine’s page and write down the id, name and command of every custom agent, the ACP gateway if you set one, and your agents’ keys. They are kept on the machine only, and enrolling it on another server removes them.\nAttachments and files of Pano docs: are not in the file, which has a link to each. The new server fetches them from here after the import, if the people who run it allow that, and tells you which did not come. So keep this server running until then. Keep the file private: whoever has it can open those links.\nTeams and their projects: are not in this file. Export each team on its own page, and import it there on the new server. One person does it for all.",
            ),
            (
                "Set up again on the new server",
                "Machines: connect each machine to the new server by hand and add its custom agents, then choose machine and agent for each workspace again. Nothing in the file points to a machine.\nHooks: add them again and enter their inputs. Each gets a new URL and token, so change the address in the service that calls it.\nConnections: connect GitHub, GitLab, Slack, shared websites and browser notifications again, then Git Sync.\nAllowed tools and Allow all commands: turn them on again where you want them. A file never turns them on, but the import names the workspaces that had them.",
            ),
            (
                "Stays behind",
                "History: tool calls, plans, cards in messages, comments on Pano docs, which person wrote a message, the order you gave tasks by hand, and statistics.",
            ),
        ] {
            b = b.child(p.heading(title)).child(p.help(body))
        }
    }
    if user["closed"].is_null() {
        b = b.child(p.import(false, cx))
    }
    b
}
pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let user = p.data["user"].clone();
    if p.data["removed"].is_string() || super::account::membership_closed(&user) {
        return account_delete::recovery(p, cx);
    }
    if (has(&user, "authn") || has(&user, "stripe")) && p.accounts(cx).is_none() {
        return p.wait(cx);
    }
    let connected = p.query("demo") != "core";
    let Some(gh) = p.read(
        "github",
        json!({"enabled":connected,"installations":[{"account":"Studio","installationId":33}]}),
        |api, _| async move {
            Ok(serde_json::to_value(
                r::get_github().send(&api).await.unwrap_or_default(),
            )?)
        },
        cx,
    ) else {
        return p.wait(cx);
    };
    let Some(gl) = p.read(
        "gitlab",
        json!({"enabled":connected,"username":"kai"}),
        |api, _| async move {
            Ok(serde_json::to_value(
                r::get_gitlab().send(&api).await.unwrap_or_default(),
            )?)
        },
        cx,
    ) else {
        return p.wait(cx);
    };
    let member = p.member();
    let nav = tabs(
        &user,
        gh["enabled"] == true || gl["enabled"] == true,
        member,
    );
    let asked = p.query("tab");
    if asked == BILLING && member && has(&user, "stripe") {
        return billing::render(p, cx);
    }
    let tab = nav.iter().find(|t| t.0 == asked).map_or("general", |t| t.0);
    if matches!(tab, "general" | "notifications")
        && p.read(
            "settings",
            json!({"settings":{"display":{"timeFormat":"browser"}}}),
            request!(r::get_account_settings()),
            cx,
        )
        .is_none()
        && tab == "general"
    {
        return p.wait(cx);
    }
    let body = match tab {
        "notifications" => account_notifications::render(p, cx),
        "presets" => presets(p, cx),
        "profile" => profile(p, cx),
        "connections" => connections(p, cx),
        ORG => account_organization::render(p, cx),
        BILLING => billing::panel(p, cx),
        "danger" if p.mode == "delete" => account_delete::render(p, None, cx),
        "danger" => col()
            .gap(px(12.))
            .p(px(24.))
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(if p.dark { 0x82181a } else { 0xffc9c9 }))
            .bg(rgb(if p.dark { 0x27191b } else { 0xfef2f2 }))
            .child(line("Delete Account", 14., 20., 0xe7000b).font_weight(FontWeight::BOLD))
            .child(p.help(
                "Permanently delete your account and all of its data. This action is irreversible.",
            ))
            .when(
                !list(&user["exportsOff"]).iter().any(|v| v == "account"),
                |d| d.child(row().flex_wrap().child(p.help("If you want a copy, export your data from")).child(p.link("Profile", "/settings?tab=profile", cx)).child(p.help("first.")))
                    .when(!s(&user["accountId"]).is_empty(),|d|d.child(p.help("That export is of the account you are working on, not your own: switch to your own account to export that one too."))),
            )
            .child(p.choose("Delete my account", "delete", cx)),
        _ => general(p, cx),
    };
    p.layout(
        "Settings",
        "Account settings · these hold in every workspace",
        p.tabs(&nav, tab, body, cx),
    )
}
#[test]
fn closed_member_and_core_tabs() {
    let keys = |u: &Value, c, m| tabs(u, c, m).into_iter().map(|t| t.0).collect::<Vec<_>>();
    assert_eq!(
        keys(&Value::Null, false, false),
        ["general", "notifications", "presets", "profile", "danger"]
    );
    let mut u = json!({"addons":["authn","stripe"],"closed":{}});
    assert_eq!(
        keys(&u, true, true),
        [
            "general",
            "notifications",
            "connections",
            "profile",
            ORG,
            "danger"
        ]
    );
    u["closed"] = Value::Null;
    assert!(keys(&u, true, false).contains(&BILLING))
}

/// A disposable local server only. Exercises the authenticated client, including
/// the optional fields not present in the core schema.
#[tokio::test]
#[ignore = "requires a fresh loopback test server and AGENTRQ_ACCOUNT_TEST_TOKEN"]
async fn pinned_account() -> client::api::Result<()> {
    let token = std::env::var("AGENTRQ_ACCOUNT_TEST_TOKEN").unwrap();
    let dir = std::env::temp_dir().join(format!("account-test-{}", std::process::id()));
    let mut profiles = client::session::Profiles::open(dir.clone())?;
    let config = profiles.choose("http://localhost:3000").await?;
    assert_eq!(config.root_login_enabled, Some(true));
    let session = profiles.active()?;
    let user = serde_json::to_value(session.password(&token).await?)?;
    let api = &session.api;
    let before = serde_json::to_value(r::get_account_settings().send(api).await?)?;
    let patch = json!({"display":{"timeFormat":"24h"},"email":{"news":"on"}});
    let saved = serde_json::to_value(
        r::put_account_settings(&Default::default())
            .json(&patch)
            .send(api)
            .await?,
    )?;
    assert_eq!(saved["settings"]["display"]["timeFormat"], "24h");
    assert_eq!(saved["settings"]["email"]["news"], "on");
    r::put_account_settings(&Default::default())
        .json(&before["settings"])
        .send(api)
        .await?;
    let name = format!("test{}", std::process::id());
    r::post_account_presets(&Default::default())
        .json(&json!({"name":name,"body":"Test account"}))
        .send(api)
        .await?;
    let presets = r::get_account_presets().send(api).await?;
    assert!(
        presets
            .presets
            .unwrap_or_default()
            .iter()
            .any(|p| p.name.as_ref() == Some(&name))
    );
    r::put_account_presets_name(&name, &Default::default())
        .json(&json!({"name":name,"body":"Updated"}))
        .send(api)
        .await?;
    r::delete_account_presets_name(&name).send(api).await?;
    let github = r::get_github().send(api).await?;
    let gitlab = r::get_gitlab().send(api).await?;
    assert_eq!(github.enabled, Some(false));
    assert_eq!(gitlab.enabled, Some(false));
    for addon in ["authn", "teams", "stripe", "projects", "webhook"] {
        assert!(!has(&user, addon));
    }
    assert_eq!(tabs(&user, false, false).len(), 5);
    assert!(matches!(
        r::get_teams().send(api).await,
        Err(Error::Http(404, _))
    ));
    assert!(r::get_account_import().send(api).await?.max_bytes.is_some());
    let file = r::get_account_export().send(api).await?;
    assert!(file.starts_with(&[31, 139]));
    let preview = r::post_account_import(file.clone())
        .send(api)
        .await?
        .import
        .unwrap();
    assert_eq!(preview.status.as_deref(), Some("checked"));
    let confirmed = r::post_account_import(file)
        .query("confirm", true)
        .query("approval", preview.approval.unwrap_or_default())
        .send(api)
        .await?;
    assert_eq!(confirmed.import.unwrap().status.as_deref(), Some("queued"));
    for attempt in 0..50 {
        let status = r::get_account_import()
            .send(api)
            .await?
            .import
            .unwrap()
            .status
            .unwrap();
        if !matches!(status.as_str(), "queued" | "running") {
            assert_eq!(status, "done");
            break;
        }
        assert!(attempt < 49, "import still pending");
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    session.sign_out().await?;
    drop(profiles);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
