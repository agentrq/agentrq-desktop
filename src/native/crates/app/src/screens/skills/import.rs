// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Repository discovery, selection and import requests.
use super::*;

use team_ui::import_error;
#[test]
fn repository_links_must_match_the_configured_host_and_tree() {
    for url in [
        "https://github.com/o/repo.git",
        "HTTPS://GitHub.com/o/r/tree/main/a/b/",
        "https://git.example:8080/org/group/p/-/tree/v1.0/dir",
    ] {
        assert_eq!(import_error(url, "git.example:8080"), None);
    }
    for url in [
        "https://github.com.example/o/r",
        "https://github.com/o/r/issues",
        "https://gitlab.com/org/p/-/blob/main",
        "http://github.com/o/r",
        "https://github.com/o/r/tree/",
    ] {
        assert!(
            import_error(url, "")
                .unwrap()
                .starts_with("Expected https://github.com/owner/repo or https://gitlab.com/")
        );
    }
    assert!(import_error("https://gitlab.com/g/p", "git.example").is_some());
    assert!(import_error("", "").unwrap().starts_with("Enter a link"));
}

fn import_body(
    ws: &str,
    url: &str,
    chosen: Option<(&[String], bool)>,
    overwrite: bool,
) -> Option<Value> {
    let mut body = json!({"url":url.trim(),"overwrite":overwrite});
    if !ws.is_empty() {
        body["workspaceIds"] = json!([ws]);
    }
    match chosen {
        None => body["list"] = json!(true),
        Some(([], _)) => return None,
        Some((_, true)) => {} // Whole archive, unless too large.
        Some((paths, false)) => body["skills"] = json!(paths),
    }
    Some(body)
}
fn import_workspace<'a>(board: &'a Board, id: &'a str) -> &'a str {
    board
        .space(id)
        .map(|w| w.parent.as_str())
        .filter(|p| !p.is_empty())
        .unwrap_or(id)
}

#[test]
fn imports_follow_the_parent_for_forks() {
    let mut board = Board::default();
    board.spaces.push(Space {
        id: "fork".into(),
        parent: "root".into(),
        ..Default::default()
    });
    assert_eq!(import_workspace(&board, "fork"), "root");
    assert_eq!(import_workspace(&board, "other"), "other");
}

fn overwrite_label(scope: &Scope) -> &'static str {
    if scope.team.is_empty() {
        "Overwrite skills you already have"
    } else {
        "Overwrite team skills of the same name"
    }
}
fn request_import(t: &mut Desktop, s: &Scope, chosen: Option<(&[String], bool)>, cx: &mut Cx) {
    let url = t.work.value("Repository URL", cx).trim().to_owned();
    if t.work.saving {
        return;
    }
    let host = t
        .work
        .data
        .as_ref()
        .and_then(|v| v["gitlab"]["host"].as_str())
        .unwrap_or_default();
    if let Some(message) = import_error(&url, host) {
        t.work.set("url-error", message);
        return;
    }
    let personal = s.team.is_empty();
    t.work.set("url-error", "");
    if chosen.is_some() && url != t.work.get("discovered") {
        return;
    }
    let Some(body) = import_body(
        if personal {
            import_workspace(&t.board, &s.ws)
        } else {
            ""
        },
        &url,
        chosen,
        t.work.enabled(overwrite_label(s), false),
    ) else {
        t.work.error = "Choose at least one skill.".into();
        return;
    };
    if chosen.is_none() {
        t.work.set("import-report", "");
    }
    t.work.set("importing", chosen.is_some().to_string());
    let (team, ws) = (s.team.clone(), s.ws.clone());
    let ask = if chosen.is_some() {
        super::Ask::Write
    } else {
        super::Ask::Question
    };
    t.submit(
        move |api| async move {
            if personal {
                Ok(json!(
                    r::post_skills_import(&Default::default())
                        .json(&body)
                        .send(&api)
                        .await?
                ))
            } else {
                Ok(json!(
                    r::post_teams_team_id_team_workspaces_team_workspace_id_skills_import(
                        &team,
                        &ws,
                        &Default::default()
                    )
                    .json(&body)
                    .send(&api)
                    .await?
                ))
            }
        },
        ask,
        move |t, report, cx| {
            if t.work.value("Repository URL", cx).trim() != url {
                return;
            }
            let scope = t.work.scope();
            t.work
                .values
                .retain(|(path, k), _| *path != scope || !k.starts_with("candidate:"));
            t.work.set("discovered", &url);
            t.work.set("import-report", report.to_string());
        },
        cx,
    );
}
fn connections(mut panel: Div, t: &Desktop, data: &Value, p: Palette, cx: &Cx) -> Div {
    for host in ["github", "gitlab"] {
        let conn = &data[host];
        if conn["enabled"] != true {
            continue;
        }
        let mark = workspace_settings::host_mark(host);
        let private = if host == "github" {
            "PRIVATE REPOSITORIES"
        } else {
            "PRIVATE PROJECTS"
        };
        let block = row()
            .mt(px(6.))
            .pt(px(12.))
            .border_t_1()
            .border_color(rgb(p.line))
            .gap(px(if t.work.compact { 8. } else { 12. }))
            .when(t.work.compact, |d| d.flex_col().items_start());
        let mut line = actions()
            .gap(px(8.))
            .min_w_0()
            .when_else(t.work.compact, |d| d.w_full(), |d| d.flex_1())
            .child(
                row()
                    .gap(px(8.))
                    .flex_none()
                    .child(icon(mark, 14., p.ink))
                    .child(ui::rows::tracked(
                        private,
                        9.,
                        0.9,
                        p.muted,
                        FontWeight::BLACK,
                    )),
            );
        let (field, label) = if host == "github" {
            let installs = list(conn, "installations");
            for install in installs {
                let Some(id) = install["installationId"].as_i64() else {
                    continue;
                };
                let account = string(install, "account");
                let message = format!(
                    "Private repositories of {account} can no longer be imported. Skills already imported stay. The app stays installed on GitHub until you uninstall it there."
                );
                line = line.child(caption(account.to_owned(), p)).child(warning(
                    t,
                    format!("disconnect-github-{id}"),
                    "Disconnect",
                    message,
                    p,
                    cx,
                    move |t, cx| {
                        t.save(
                            call!(r::delete_github_installations_id(&id.to_string())),
                            saved,
                            cx,
                        )
                    },
                ));
            }
            if installs.is_empty() {
                line = line.child(hint(
                    "Connect GitHub to import from repositories you choose.",
                    p,
                ));
                ("installUrl", "Connect GitHub")
            } else {
                ("installUrl", "Manage on GitHub")
            }
        } else {
            let user = string(conn, "username");
            let host = string(conn, "host");
            if !user.is_empty() {
                let message = format!(
                    "Private projects of {user} can no longer be imported. Skills already imported stay. AgentRQ asks GitLab to revoke its access."
                );
                panel = panel.child(
                    block.child(
                        line.child(caption(format!("{user} {host}"), p))
                            .child(warning(
                                t,
                                "disconnect-gitlab",
                                "Disconnect",
                                message,
                                p,
                                cx,
                                |t, cx| t.save(call!(r::delete_gitlab_connection()), saved, cx),
                            )),
                    ),
                );
                continue;
            }
            line = line.child(hint(
                format!("Connect GitLab to import from your projects on {host}."),
                p,
            ));
            ("authorizeUrl", "Connect GitLab")
        };
        let url = string(conn, field).to_owned();
        let mut block = block.child(line);
        if url.starts_with("https://") {
            block = block.child(
                button(format!("connect-{host}"), label, p, cx, move |t, _, cx| {
                    t.open_account_page(url.clone(), cx)
                })
                .flex_none()
                .border_1()
                .border_color(rgb(p.line))
                .bg(rgb(p.stage))
                .rounded(px(8.))
                .h(px(30.))
                .gap(px(8.))
                .px(px(12.))
                .child(icon(mark, 14., p.ink))
                .child(ui::rows::tracked(
                    &label.to_uppercase(),
                    11.,
                    1.1,
                    p.ink,
                    FontWeight::BLACK,
                )),
            );
        }
        panel = panel.child(block);
    }
    panel
}

pub(super) fn import_form(
    t: &mut Desktop,
    s: &Scope,
    data: &Value,
    p: Palette,
    cx: &mut Cx,
) -> Div {
    let field = t.field("Repository URL", "", 1, p, cx);
    let scope = s.clone();
    let team = !s.team.is_empty();
    let url = team_ui::field(field, 1, p, cx);
    let mut panel = column()
        .when(!team, |d| d.mt(px(3.)))
        .gap(px(6.))
        .when(!team && !t.work.compact, |d| {
            d.p(px(16.))
                .border_1()
                .border_color(rgb(p.line))
                .rounded(px(4.))
                .bg(if t.dark {
                    rgba(0x27272a80)
                } else {
                    rgb(0xf9fafb)
                })
        })
        .child(caption("Import from GitHub or GitLab", p))
        .child(
            row().gap(px(8.)).child(url).child(
                chip(
                    if t.work.saving && !t.work.enabled("importing", false) {
                        "Discovering…"
                    } else {
                        "Discover"
                    },
                    true,
                    p,
                    cx,
                    move |t, _, cx| request_import(t, &scope, None, cx),
                )
                .h(px(36.))
                .min_w(px(85.))
                .rounded(px(4.)),
            ),
        )
        .child(hint(
            "A repository, or one folder of it. Its skills are listed for you to choose from.",
            p,
        ));
    if !t.work.get("url-error").is_empty() {
        panel = panel.child(
            text(t.work.get("url-error").to_owned(), 11., 16., 0xdc2626)
                .id("import-url-error")
                .role(Role::Alert)
                .whitespace_normal(),
        );
    }
    panel = connections(panel, t, data, p, cx);
    if t.work.value("Repository URL", cx).trim() != t.work.get("discovered") {
        return panel;
    }
    let Ok(report) = serde_json::from_str::<Value>(t.work.get("import-report")) else {
        return panel;
    };
    let mut candidates = list(&report, "candidates").iter().collect::<Vec<_>>();
    if candidates.is_empty() {
        let count = list(&report, "imported").len();
        let sha = string(&report, "sourceCommit");
        let suffix = if sha.is_empty() {
            String::new()
        } else {
            format!("@{}", sha.chars().take(7).collect::<String>())
        };
        panel = panel.child(caption(
            format!(
                "Imported {count} {} from {}{suffix}.",
                if count == 1 { "skill" } else { "skills" },
                string(&report, "sourceRepo")
            ),
            p,
        ));
        let skipped = list(&report, "skipped");
        if !skipped.is_empty() {
            panel = panel.child(caps(&format!("Skipped ({})", skipped.len()), p.muted));
        }
        for skip in skipped {
            let path = string(skip, "path");
            panel = panel.child(hint(
                format!(
                    "{} — {}",
                    if path.is_empty() {
                        string(skip, "name")
                    } else {
                        path
                    },
                    string(skip, "reason")
                ),
                p,
            ));
        }
        return panel;
    }
    candidates.sort_by_key(|v| {
        (
            !string(v, "reason").is_empty(),
            crate::model::natural_name(string(v, "name")),
            crate::model::natural_name(string(v, "path")),
        )
    });
    let repo = string(&report, "sourceRepo");
    panel = panel.child(caption(
        if report["tooLarge"] == true {
            format!("{repo} is too large to import whole. Choose the skills to import:")
        } else {
            format!("Choose the skills to import from {repo}:")
        },
        p,
    ));
    let keys = candidates
        .iter()
        .filter(|v| string(v, "reason").is_empty())
        .map(|v| format!("candidate:{}", string(v, "path")))
        .collect::<Vec<_>>();
    let selected = keys
        .iter()
        .filter(|k| t.work.enabled(k, report["tooLarge"] != true))
        .count();
    let all = selected > 0 && selected == keys.len();
    let locked = t.work.saving;
    let disabled = locked || keys.is_empty();
    panel = panel.child(
        row()
            .justify_between()
            .child(hint(format!("{selected} of {} on", keys.len()), p))
            .child(
                ui::forms::Toggle::Switch
                    .render(
                        "all-candidates",
                        "All",
                        all,
                        p,
                        cx.processor(move |t, next: bool, _, cx| {
                            if !disabled && !t.work.saving {
                                for k in &keys {
                                    t.work.set(k, next.to_string());
                                }
                                cx.notify();
                            }
                        }),
                    )
                    .aria_label("Import all")
                    .when(disabled, |d| d.opacity(0.5).cursor_default()),
            ),
    );
    let mut chosen = vec![];
    let mut choices = column()
        .id("skill-candidates")
        .max_h(px(288.))
        .overflow_y_scroll();
    for candidate in candidates {
        let path = string(candidate, "path");
        let reason = string(candidate, "reason");
        let key = format!("candidate:{path}");
        let on = reason.is_empty() && t.work.enabled(&key, report["tooLarge"] != true);
        if on {
            chosen.push(path.to_owned());
        }
        let name = string(candidate, "name");
        let mut meta =
            actions().child(caption(name.to_owned(), p).font_family(ui::fonts::system_mono()));
        if candidate["sizeBytes"].as_u64().unwrap_or_default() > 0 {
            meta = meta.child(hint(size_label(&candidate["sizeBytes"]), p));
        }
        if !path.is_empty() && path != name {
            meta = meta.child(hint(path.to_owned(), p));
        }
        let disabled = locked || !reason.is_empty();
        choices = choices.child(
            row()
                .gap(px(12.))
                .px(px(12.))
                .py(px(8.))
                .when(disabled, |d| d.opacity(0.5))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(meta)
                        .when(!reason.is_empty(), |d| {
                            d.child(hint(reason.to_owned(), p).text_color(rgb(0xd97706)))
                        }),
                )
                .child(
                    ui::forms::Toggle::Switch
                        .control(
                            key.clone(),
                            &format!("Import {name}"),
                            on,
                            p,
                            cx.processor(move |t, next: bool, _, cx| {
                                if !disabled && !t.work.saving {
                                    t.work.set(&key, next.to_string());
                                    cx.notify();
                                }
                            }),
                        )
                        .gap_0(),
                ),
        );
    }
    let whole = all && report["tooLarge"] != true;
    let scope = s.clone();
    let disabled = locked || chosen.is_empty();
    panel.child(choices).child(
        actions()
            .when(!locked, |d| {
                let key = overwrite_label(s);
                d.child(ui::forms::Toggle::CheckBox.render(
                    "import-overwrite",
                    key,
                    t.work.enabled(key, false),
                    p,
                    cx.processor(move |t, next: bool, _, cx| {
                        t.work.set(key, next.to_string());
                        cx.notify();
                    }),
                ))
            })
            .child(chip("Cancel", false, p, cx, |t, _, _| {
                if !t.work.saving {
                    t.work.set("import-report", "")
                }
            }))
            .child(
                chip(
                    if locked {
                        "Importing…".into()
                    } else {
                        format!("Import {}", chosen.len())
                    },
                    true,
                    p,
                    cx,
                    move |t, _, cx| {
                        if !disabled {
                            request_import(t, &scope, Some((&chosen, whole)), cx)
                        }
                    },
                )
                .when(disabled, |d| d.opacity(0.5).cursor_default()),
            ),
    )
}
#[test]
fn discovering_never_imports_and_empty_selection_never_means_all() {
    let list = import_body("w", " repo ", None, false).unwrap();
    assert_eq!(
        list,
        json!({"workspaceIds":["w"],"url":"repo","overwrite":false,"list":true})
    );
    assert!(import_body("w", "repo", Some((&[], true)), true).is_none());
    assert_eq!(
        import_body("", "repo", Some((&["a/b".into()], false)), true).unwrap(),
        json!({"url":"repo","skills":["a/b"],"overwrite":true})
    );
}
#[tokio::test]
async fn workspace_skill_list_file_discovery_and_import() {
    use test_server::{TestServer, reply};
    let server=TestServer::start(|r|{
        let body=match (r.method.as_str(), r.target.as_str()) {
            ("GET","/api/v1/workspaces/w/skills") => r#"{"skills":[{"name":"check","workspaceEnabled":true}]}"#,
            ("GET","/api/v1/workspaces/w/team-skills")=>r#"{"skills":[]}"#,
            ("GET","/api/v1/github")=>r#"{"enabled":true,"installations":[{"account":"tools","installationId":5}]}"#,
            ("GET","/api/v1/gitlab")=>r#"{"enabled":true,"host":"git.example"}"#,
            ("GET","/api/v1/workspaces/w/skills/check")=>r#"{"skill":{"files":[{"path":"docs/a b.md"}]}}"#,
            ("GET","/api/v1/workspaces/w/skills/check/files/docs/a%20b.md")=>r#"{"file":{"content":"guide"}}"#,
            ("POST","/api/v1/skills/import")=>{
                let body:Value=serde_json::from_slice(&r.body).unwrap();
                assert_eq!(body["workspaceIds"],json!(["w"]));
                assert_eq!(body["url"],"https://git.example/g/p");
                if body["list"]==true {
                    assert!(body["skills"].is_null());
                    r#"{"tooLarge":true,"candidates":[{"path":"docs","name":"check","sizeBytes":312}]}"#
                }else{
                    assert_eq!(body["skills"],json!(["docs"]));
                    assert_eq!(body["overwrite"],true);
                    r#"{"imported":[{"name":"check"}],"sourceCommit":"1234567890"}"#
                }
            }
            _ =>return reply("404 Not Found",&[],"{}"),
        };
        reply("200 OK",&["content-type: application/json"],body)
    }).await;
    let api = Api::new(&server.url).unwrap();
    let mut scope = Scope {
        ws: "w".into(),
        ..Default::default()
    };
    let data = read(api.clone(), scope.clone()).await.unwrap();
    assert_eq!(data["skills"][0]["workspaceEnabled"], true);
    assert_eq!(data["github"]["installations"][0]["installationId"], 5);
    assert_eq!(data["gitlab"]["host"], "git.example");
    scope.name = "check".into();
    scope.file = "docs/a b.md".into();
    let doc = read(api.clone(), scope).await.unwrap();
    assert_eq!(doc["file"]["content"], "guide");
    let url = "https://git.example/g/p";
    let post = |body: Value| r::post_skills_import(&Default::default()).json(&body);
    let report = post(import_body("w", url, None, false).unwrap())
        .send(&api)
        .await
        .unwrap();
    assert_eq!(report.additional["tooLarge"], true);
    assert_eq!(report.candidates.unwrap()[0].size_bytes, Some(312));
    let paths = vec!["docs".to_owned()];
    let report = post(import_body("w", url, Some((&paths, false)), true).unwrap())
        .send(&api)
        .await
        .unwrap();
    assert_eq!(report.imported.unwrap()[0].name.as_deref(), Some("check"));
    let whole = import_body("w", url, Some((&paths, true)), false).unwrap();
    assert_eq!(
        whole,
        json!({"url":url,"workspaceIds":["w"],"overwrite":false})
    );
    assert_eq!(server.requests().len(), 8);
}
