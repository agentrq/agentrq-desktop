// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Read-only checks against the isolated Pro QA fixture. The two login
//! cookies come from the local QA provider, never a real browser profile.
use super::*;
use crate::screens::{self, Outlet};

#[test]
#[ignore = "needs a disposable localhost Pro QA server with a shared team, project and issue"]
fn pinned_pro_screens() -> client::api::Result<()> {
    let root = std::path::PathBuf::from(std::env::var("AGENTRQ_PRO_QA_DIR").unwrap());
    for role in ["owner", "member"] {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let dir = root.join(format!("qa-{role}-{}", std::process::id()));
        let mut profiles = client::session::Profiles::open(dir.clone())?;
        let cookies: Vec<String> =
            serde_json::from_slice(&std::fs::read(root.join(format!("{role}.json")))?)?;
        let port = std::env::var("AGENTRQ_PRO_QA_PORT")
            .unwrap_or_else(|_| "3100".into())
            .parse::<u16>()
            .unwrap();
        runtime.block_on(profiles.choose(&format!("http://localhost:{port}")))?;
        let session = profiles.active()?;
        let user = runtime.block_on(
            session.start_sign_in()?.finish(
                cookies
                    .into_iter()
                    .map(|cookie| client::sign_in::Cookie::parse(cookie).unwrap().into_owned())
                    .collect(),
            ),
        )?;
        let api = session
            .api
            .for_account(user.additional.get("accountId").and_then(Value::as_str));
        macro_rules! get {
            ($r:expr) => {
                serde_json::to_value(runtime.block_on($r.send(&api))?)?
            };
        }
        let teams = get!(r::get_teams());
        let team = teams["teams"][0]["id"].as_str().unwrap().to_owned();
        let shared =
            get!(r::get_teams_team_id_workspaces(&team))["workspaces"][0]["teamWorkspaceId"]
                .as_str()
                .unwrap()
                .to_owned();
        let workspace = get!(r::get_workspaces())["workspaces"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let project = get!(r::get_teams_team_projects(&team))["projects"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let issues = get!(r::get_teams_team_issues(&team).query("project", &project));
        let issue = issues["issues"][0]["identifier"].as_str().unwrap();
        let mut routes = vec![
            ("/settings?tab=general".into(), "settings"),
            ("/settings?tab=notifications".into(), "settings"),
            ("/settings?tab=presets".into(), "presets"),
            ("/settings?tab=profile".into(), "gitlab"),
            ("/settings?tab=connections".into(), "gitlab"),
            ("/settings?tab=danger".into(), "gitlab"),
            ("/invitations".to_string(), "invitations"),
            (format!("/teams/{team}/settings?tab=danger"), "team"),
            (format!("/teams/{team}/settings?tab=data"), "team"),
            ("/team/new".to_string(), "import"),
            (format!("/teams/{team}/issues/{issue}"), "possible-projects"),
            (
                format!("/workspaces/{workspace}/settings?tab=addon-webhook-webhooks"),
                "types",
            ),
            ("/settings?tab=addon-authn-organization".into(), "incoming"),
            (format!("/teams/{team}/settings"), "members"),
            (format!("/teams/{team}/settings?tab=invitations"), "pending"),
            (format!("/teams/{team}/settings?tab=activity"), "log"),
            (format!("/teams/{team}/settings?tab=workspaces"), "shared"),
            (
                format!("/teams/{team}/team-workspaces/{shared}/settings"),
                "spaces",
            ),
            (
                format!("/teams/{team}/team-workspaces/{shared}/settings?tab=skills"),
                "skills",
            ),
            (format!("/teams/{team}/projects"), "projects"),
            (format!("/teams/{team}/projects"), "key"),
            (format!("/teams/{team}/projects/{project}"), "roster"),
            (
                format!("/teams/{team}/projects/{project}?edit=milestone"),
                "issues",
            ),
            (format!("/teams/{team}/projects/{project}"), "issues"),
            (format!("/teams/{team}/issues/{issue}"), "history"),
            (
                format!("/workspaces/{workspace}/settings?tab=addon-webhook-webhooks"),
                "hooks",
            ),
        ];
        for other in list(&teams["teams"]).iter().skip(1) {
            let id = s(&other["id"]);
            routes.push((format!("/teams/{id}/settings"), "members"));
            routes.push((format!("/teams/{id}/projects"), "projects"));
        }
        if user.addons.iter().flatten().any(|a| a == "stripe") {
            if role == "owner" {
                routes.push(("/billing".into(), "billing"));
            } else {
                assert!(matches!(
                    runtime.block_on(r::get_billing().send(&api)),
                    Err(Error::Http(403, _))
                ));
            }
        }
        // Release the bootstrap runtime's connection pool before GPUI starts.
        drop(runtime);
        let mut cx = ui::headless::context();
        let win = cx
            .open_window(gpui::size(px(1050.), px(720.)), |_, cx| {
                cx.set_global(terminal::SessionClient(api.clone()));
                let desktop = cx.new(|_| Desktop::new("/".into(), true, false));
                cx.new(|_| {
                    Page::new(
                        desktop.downgrade(),
                        screens::invitations::render,
                        "/invitations",
                        role,
                        false,
                        false,
                    )
                })
            })
            .unwrap();
        for (path, key) in routes {
            eprintln!("{role} {path}");
            let draw = match screens::renderer(crate::router::resolve(&path).main) {
                _ if screens::webhooks::selected(&path) => screens::webhooks::render,
                Outlet::Account(draw) => draw,
                _ => panic!("not an account screen"),
            };
            win.update(&mut cx, |p, _, cx| {
                *p = Page::new(p.desktop.clone(), draw, &path, role, false, false);
                if key == "key" {
                    p.set_mode("create");
                }
                if key == "roster" {
                    p.set_mode("edit");
                }
                if path.ends_with("?edit=milestone") {
                    p.set_mode("milestone");
                }
                if key == "types" {
                    p.set_mode("add");
                }
                if key == "possible-projects" {
                    p.set_mode("edit");
                }
                cx.notify();
            })
            .unwrap();
            for _ in 0..14 {
                cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                    .unwrap();
                cx.run_until_parked();
                if win
                    .update(&mut cx, |p, _, _| {
                        !p.error.is_empty() || (!p.busy && p.data.get(key).is_some())
                    })
                    .unwrap()
                {
                    break;
                }
            }
            cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                .unwrap();
            cx.run_until_parked();
            win.update(&mut cx, |p, _, _| {
                assert!(!p.busy);
                assert!(p.error.is_empty(), "{path} {}", p.error);
                assert!(p.data.get(key).is_some(), "missing {key}");
                if key == "types" {
                    assert!(!list(&p.data[key]["eventTypes"]).is_empty());
                }
                if key == "spaces" {
                    assert!(p.data["team"]["version"].is_number());
                }
                if key == "possible-projects" {
                    assert!(p.data.get(&format!("parents-{project}")).is_some());
                }
                if key == "incoming" {
                    assert_eq!(p.member(), role == "member");
                    assert_eq!(p.data.get("invited").is_some(), role == "owner")
                }
            })
            .unwrap();
            // Exercise the common failed-write path with the actual mounted
            // editors. Never send the test drafts to the server.
            let drafts = win
                .update(&mut cx, |p, _, cx| {
                    let fields = p
                        .fields
                        .keys()
                        .filter(|k| k.as_str() != "q")
                        .cloned()
                        .collect::<Vec<_>>();
                    for key in &fields {
                        p.fields[key].update(cx, |e, cx| e.set_value("Unsent draft", cx));
                    }
                    fields
                })
                .unwrap();
            if !drafts.is_empty() {
                eprintln!("checking drafts {drafts:?}");
                for error in [
                    Error::Network("offline".into()),
                    Error::Http(400, json!({"error":"Rejected"})),
                ] {
                    win.update(&mut cx, |p, _, cx| {
                        p.failed(error);
                        cx.notify();
                    })
                    .unwrap();
                    cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                        .unwrap();
                    cx.run_until_parked();
                    win.update(&mut cx, |p, _, cx| {
                        assert!(!p.error.is_empty());
                        for key in &drafts {
                            assert_eq!(p.value(key, cx), "Unsent draft", "{path} {key}");
                        }
                    })
                    .unwrap();
                }
            }
        }
        drop(cx);
        drop(profiles);
        std::fs::remove_dir_all(dir)?;
    }
    Ok(())
}
