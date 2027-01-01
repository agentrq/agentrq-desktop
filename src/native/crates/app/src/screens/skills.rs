// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV011 and workspace Settings → Skills.
use super::*;
#[derive(Clone, Default)]
struct Scope {
    team: String,
    ws: String,
    group: String,
    name: String,
    file: String,
}
impl Scope {
    fn route(&self, name: &str, file: &str) -> String {
        let mut url = if self.team.is_empty() {
            if name.is_empty() {
                format!("/workspaces/{}/settings?tab=skills", self.ws)
            } else {
                format!("/workspaces/{}/settings/skills/{}", self.ws, encode(name))
            }
        } else {
            format!(
                "/teams/{}/skills{}?workspace={}",
                self.team,
                if name.is_empty() {
                    String::new()
                } else {
                    format!("/{}", encode(name))
                },
                encode(&self.group)
            )
        };
        if !file.is_empty() {
            url.push(if url.contains('?') { '&' } else { '?' });
            url += &format!("file={}", encode(file))
        }
        url
    }
}
pub(super) fn groups(data: &Value) -> Vec<(String, String)> {
    let mut groups = Vec::new();
    for w in list(data, "workspaces") {
        let id = string(w, "teamWorkspaceId");
        if id.is_empty() || groups.iter().any(|(key, _)| key == id) {
            continue;
        }
        let name = w["sharedName"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(string(w, "name"));
        groups.push((id.to_string(), name.trim().to_string()))
    }
    groups.sort_by_key(|(_, n)| n.to_lowercase());
    groups
}
fn demo(s: &Scope) -> Value {
    let mut data = json!({"groups":[["tw0","Observatory"]],"workspace":"tw0","skills":[{"id":"review","name":"review","description":"Review observations before publication.","workspaceEnabled":true,"files":[{"path":"SKILL.md"}]}]});
    if !s.name.is_empty() {
        data["skill"] = data["skills"][0].clone();
        data["file"] = json!({"content":"# Review\n\nCheck the calibration log and compare readings.","version":1})
    }
    data
}
async fn read(api: Api, s: Scope) -> ApiResult<Value> {
    let mut out = json!({});
    let file = if s.file.is_empty() {
        "SKILL.md"
    } else {
        &s.file
    };
    if s.team.is_empty() {
        if s.name.is_empty() {
            out = json!(r::get_workspaces_id_skills(&s.ws).send(&api).await?);
            out["team"] = json!(
                r::get_workspaces_id_team_skills(&s.ws)
                    .send(&api)
                    .await
                    .ok()
            );
        } else {
            out = match r::get_workspaces_id_skills_name(&s.ws, &s.name)
                .send(&api)
                .await
            {
                Err(client::api::Error::Http(404, _)) => return Ok(out),
                other => json!(other?),
            };
            if list(&out["skill"], "files")
                .iter()
                .any(|f| f["path"] == file)
            {
                match r::get_workspaces_id_skills_name_files_path(&s.ws, &s.name, file)
                    .send(&api)
                    .await
                {
                    Ok(response) => out["file"] = json!(response.file),
                    Err(client::api::Error::Http(404, _)) => {}
                    Err(e) => out["fileError"] = json!(failure(e)),
                }
            }
        }
    } else {
        let choices = groups(&json!(
            r::get_teams_team_id_workspaces(&s.team).send(&api).await?
        ));
        out["groups"] = json!(choices);
        let Some((ws, group)) = choices
            .iter()
            .find(|(_, n)| n.to_lowercase() == s.group.trim().to_lowercase())
            .or_else(|| choices.first())
        else {
            return Ok(out);
        };
        out["workspace"] = json!(ws);
        out["group"] = json!(group);
        out["skills"] = json!(
            r::get_teams_team_id_team_workspaces_team_workspace_id_skills(&s.team, ws)
                .send(&api)
                .await?
                .skills
        );
        if !s.name.is_empty()
            && let Some(skill) = list(&out, "skills")
                .iter()
                .find(|v| string(v, "name") == s.name || string(v, "id") == s.name)
        {
            let id = string(skill, "id").to_string();
            out["skill"] = json!(
                r::get_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id(
                    &s.team, ws, &id
                )
                .send(&api)
                .await?
                .skill
            );
            if file != "+" {
                out["file"]=json!(r::get_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(&s.team,ws,&id,file).send(&api).await?.file)
            }
        }
    }
    Ok(out)
}
fn fullness(bytes: u64) -> u64 {
    const LIMIT: u64 = 96 * 1024;
    (bytes.min(LIMIT) * 100 + LIMIT / 2) / LIMIT
}

fn skill_body(content: &str) -> &str {
    let Some((first, rest)) = content.split_once('\n') else {
        return content;
    };
    if first.trim_end_matches('\r') != "---" {
        return content;
    }
    let mut rest = rest;
    for line in rest.split_inclusive('\n') {
        rest = &rest[line.len()..];
        if line.trim_end() == "---" {
            return rest;
        }
    }
    content
}

#[test]
fn skill_size_and_front_matter() {
    for (n, percent) in [
        (0, 0),
        (491, 0),
        (492, 1),
        (49152, 50),
        (98304, 100),
        (u64::MAX, 100),
    ] {
        assert_eq!(fullness(n), percent);
    }
    assert_eq!(skill_body("---\r\nname: a\r\n---  \r\nBody"), "Body");
    for raw in ["text", "title\n---", "---\nmissing end"] {
        assert_eq!(skill_body(raw), raw)
    }
}

fn access(t: &Desktop, s: &Scope, skill: &Value, p: Palette, cx: &Cx) -> Div {
    let name = s.name.clone();
    let back = s.route("", "");
    let mut body=column().gap(px(12.))
        .child(hint(string(skill,"description").to_owned(),p))
        .when(skill["locallyModified"]==true,|d|d.child(caption("Modified locally",p)))
        .child(warning(t,"delete-skill","Delete",format!("Delete the skill '{name}' and all its files? Every workspace loses it. This cannot be undone."),p,cx,move|t,cx|{
            let dest=back.clone();
            let notice=format!("Deleted {name}");
            t.save(call!(r::delete_skills_name(&name)),move|t,_,_|{t.visit(dest);t.toast=Some(notice)},cx);
        }));
    let name = s.name.clone();
    let on = skill["enabled"] != false;
    let control = ui::forms::Toggle::Switch.render(
        "available",
        "Available to agents",
        on,
        p,
        cx.processor(move |t, next: bool, _, cx| {
            let notice = if next {
                format!("{name} is available to agents again")
            } else {
                format!("{name} is now hidden from agents")
            };
            t.save(
                call!(r::patch_skills_name(
                    &name,
                    &r::PatchSkillsNameBody {
                        enabled: Some(next),
                        ..Default::default()
                    }
                )),
                move |t, _, _| t.toast = Some(notice),
                cx,
            );
        }),
    );
    body=body.child(control).child(hint(if on{"On: agents find it with searchSkills in the workspaces it is on in, and load it when a task needs it."}else{"Off: kept, but no agent finds or loads it, whichever workspaces it is on in."},p));
    let mut choices = actions();
    let mut any = false;
    for w in t.board.spaces.iter().filter(|w| w.parent.is_empty()) {
        any = true;
        let id = w.id.clone();
        let title = w.name.clone();
        let name = s.name.clone();
        let enabled = list(skill, "workspaceIds").iter().any(|v| *v == id);
        choices = choices.child(
            ui::forms::Toggle::CheckBox
                .render(
                    format!("skill-{id}"),
                    &w.name,
                    enabled,
                    p,
                    cx.processor(move |t, next: bool, _, cx| {
                        let notice =
                            format!("{name} is {} in {title}", if next { "on" } else { "off" });
                        t.save(
                            call!(r::patch_workspaces_id_skills_name(
                                &id,
                                &name,
                                &r::PatchWorkspacesIdSkillsNameBody {
                                    enabled: Some(next),
                                    ..Default::default()
                                }
                            )),
                            move |t, _, _| t.toast = Some(notice),
                            cx,
                        );
                    }),
                )
                .aria_label(format!("Turn on in {}", w.name)),
        );
    }
    body.when(any, |d| d.child(caption("Workspaces", p)).child(choices))
        .when(t.work.saving, |d| d.opacity(0.5))
}

fn skill(t: &mut Desktop, s: &Scope, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let mut d = column().gap(px(12.)).child(
        actions()
            .child(link("‹ Skills", s.route("", ""), p, cx))
            .child(heading(s.name.clone(), true, p)),
    );
    let skill = &data["skill"];
    if !skill.is_object() {
        return d.child(hint(format!("There is no skill called {}.", s.name), p));
    }
    let id = string(skill, "id").to_string();
    let file = if s.file.is_empty() {
        "SKILL.md"
    } else {
        &s.file
    };
    if s.team.is_empty() {
        d = d.child(access(t, s, skill, p, cx));
    }
    let mut files = actions();
    for f in list(skill, "files") {
        let name = string(f, "path");
        files = files.child(link(name, s.route(&s.name, name), p, cx))
    }
    if !s.team.is_empty() {
        files = files.child(link("New file", s.route(&s.name, "+"), p, cx))
    }
    let content = string(&data["file"], "content");
    if t.work.compact && s.team.is_empty() {
        d = d.child(toggle(t, "Files", false, p, cx));
    }
    if !t.work.compact || !s.team.is_empty() || t.work.enabled("Files", false) {
        d = d.child(files);
    }
    if s.team.is_empty() {
        if let Some(message) = data["fileError"].as_str() {
            return d.child(hint(message.to_owned(), p)).child(chip(
                "Retry",
                false,
                p,
                cx,
                |t, _, _| t.work.refresh(),
            ));
        }
        if !data["file"].is_object() {
            return d.child(hint(
                format!("There is no {file} in the skill {}.", s.name),
                p,
            ));
        }
        let bytes = list(skill, "files")
            .iter()
            .find(|f| f["path"] == file)
            .and_then(|f| f["sizeBytes"].as_u64())
            .unwrap_or(content.len() as u64);
        d = d.child(caption(file.to_owned(), p));
        if file == "SKILL.md" && bytes > 0 {
            d = d.child(hint(format!("{}% of the 96 KB limit", fullness(bytes)), p));
        }
        let markdown = matches!(
            file.rsplit('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
            "md" | "markdown"
        );
        let raw = !markdown || t.work.enabled("Raw", false);
        if markdown {
            d = d.child(toggle(t, "Raw", false, p, cx));
        }
        return d.child(document(
            if !raw && file == "SKILL.md" {
                skill_body(content)
            } else {
                content
            },
            raw,
            p,
            cx,
        ));
    }
    d = d.child(toggle(t, "Raw", false, p, cx));
    if file != "+" {
        d = d.child(document(content, t.work.enabled("Raw", false), p, cx))
    }
    let key = format!("{} / {} / {file}", s.ws, s.name);
    if file == "+" {
        d = d.child(field_row(t, "File path", "", 1, p, cx))
    }
    d = d.child(field_row(t, &key, content, 12, p, cx));
    let version = data["file"]["version"].clone();
    let previous = t
        .work
        .originals
        .entry(key.clone())
        .or_insert(version)
        .clone();
    let scope = s.clone();
    let skill_id = id.clone();
    let mut tools = actions().child(chip("Save file", true, p, cx, move |t, _, cx| {
        let path = match scope.file.as_str() {
            "+" => t.work.value("File path", cx),
            "" => "SKILL.md".into(),
            v => v.into(),
        };
        if path.is_empty() || path.split('/').any(|part| part == ".." || part.is_empty()) {
            t.work.error = "Enter a relative file path.".into();
            return;
        }
        let mut payload = json!({"content":t.work.value(&key,cx)});
        if !previous.is_null() {
            payload["version"] = previous.clone()
        }
        let dest = scope.route(&scope.name, &path);
        let name = key.clone();
        t.save(
            call!(
                r::put_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(
                    &scope.team,
                    &scope.ws,
                    &skill_id,
                    &path,
                    &Default::default()
                )
                .json(&payload)
            ),
            move |t, _, _| {
                t.work.originals.remove(&name);
                t.work.fields.remove(&t.work.key(&name));
                t.visit(dest)
            },
            cx,
        )
    }));
    if !matches!(file, "+" | "SKILL.md") {
        let scope = s.clone();
        let sid = id.clone();
        tools=tools.child(confirm(t,"remove-file","Delete file",p,cx,move|t,cx|{
            let dest=scope.route(&scope.name,"");
            t.save(call!(r::delete_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(&scope.team,&scope.ws,&sid,&scope.file)),move|t,_,_|t.visit(dest),cx)
        }))
    }
    let scope = s.clone();
    d.child(tools.child(confirm(
        t,
        "remove-skill",
        "Delete skill",
        p,
        cx,
        move |t, cx| {
            let dest = scope.route("", "");
            t.save(
                call!(
                    r::delete_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id(
                        &scope.team,
                        &scope.ws,
                        &id
                    )
                ),
                move |t, _, _| t.visit(dest),
                cx,
            )
        },
    )))
}
fn import_body(ws: &str, url: &str, chosen: Option<&[String]>, overwrite: bool) -> Option<Value> {
    let mut body = json!({"url":url.trim(),"overwrite":overwrite});
    if !ws.is_empty() {
        body["workspaceIds"] = json!([ws]);
    }
    match chosen {
        None => body["list"] = json!(true),
        Some([]) => return None,
        Some(paths) => body["skills"] = json!(paths),
    }
    Some(body)
}
fn overwrite_label(scope: &Scope) -> &'static str {
    if scope.team.is_empty() {
        "Overwrite skills you already have"
    } else {
        "Overwrite team skills of the same name"
    }
}
fn request_import(t: &mut Desktop, s: &Scope, chosen: Option<&[String]>, cx: &mut Cx) {
    let url = t.work.value("Repository URL", cx).trim().to_owned();
    if !url.starts_with("https://") || url[8..].split('/').filter(|v| !v.is_empty()).count() < 3 {
        t.work.error = "Enter a link to a GitHub or GitLab repository.".into();
        return;
    }
    let personal = s.team.is_empty();
    let Some(body) = import_body(
        if personal { &s.ws } else { "" },
        &url,
        chosen,
        t.work.enabled(overwrite_label(s), false),
    ) else {
        t.work.error = "Choose at least one skill.".into();
        return;
    };
    let (team, ws) = (s.team.clone(), s.ws.clone());
    t.save(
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
        move |t, report, _| {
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
fn import_form(t: &mut Desktop, s: &Scope, p: Palette, cx: &mut Cx) -> Div {
    let field = t.field("Repository URL", "", 1, p, cx);
    let scope = s.clone();
    let mut panel = column()
        .gap(px(6.))
        .when(!t.work.compact, |d| {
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
            row()
                .gap(px(8.))
                .child(workspace_form::placeholder(
                    field,
                    "https://github.com/obra/superpowers",
                    p,
                    cx,
                ))
                .child(
                    chip(
                        if t.work.saving {
                            "Discovering…"
                        } else {
                            "Discover"
                        },
                        true,
                        p,
                        cx,
                        move |t, _, cx| request_import(t, &scope, None, cx),
                    )
                    .h(px(36.)),
                ),
        )
        .child(hint(
            "A repository, or one folder of it. Its skills are listed for you to choose from.",
            p,
        ));
    if t.work.value("Repository URL", cx).trim() != t.work.get("discovered") {
        return panel;
    }
    let Ok(report) = serde_json::from_str::<Value>(t.work.get("import-report")) else {
        return panel;
    };
    let mut candidates = list(&report, "candidates").iter().collect::<Vec<_>>();
    if candidates.is_empty() {
        panel = panel.child(caption(
            format!(
                "Imported {} from {}",
                list(&report, "imported").len(),
                string(&report, "sourceRepo")
            ),
            p,
        ));
        for skip in list(&report, "skipped") {
            panel = panel.child(hint(
                format!("{} — {}", string(skip, "path"), string(skip, "reason")),
                p,
            ));
        }
        return panel;
    }
    candidates.sort_by_key(|v| {
        (
            !string(v, "reason").is_empty(),
            string(v, "name").to_lowercase(),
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
    panel = panel.child(
        row()
            .justify_between()
            .child(hint(format!("{selected} of {} on", keys.len()), p))
            .child(
                chip("All", all, p, cx, move |t, _, _| {
                    if !t.work.saving {
                        for k in &keys {
                            t.work.set(k, (!all).to_string());
                        }
                    }
                })
                .when(
                    locked || candidates.iter().all(|v| !string(v, "reason").is_empty()),
                    |d| d.opacity(0.5).cursor_default(),
                ),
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
        if !reason.is_empty() {
            choices = choices.child(hint(format!("{path} — {reason}"), p));
            continue;
        }
        let key = format!("candidate:{path}");
        let on = t.work.enabled(&key, report["tooLarge"] != true);
        if on {
            chosen.push(path.to_owned());
        }
        let label = format!(
            "{} {} · {path}",
            if on { "✓" } else { "○" },
            string(candidate, "name")
        );
        choices = choices.child(
            button(key.clone(), label.clone(), p, cx, move |t, _, _| {
                if !t.work.saving {
                    t.work.set(&key, (!on).to_string())
                }
            })
            .py(px(6.))
            .child(caption(label, p).truncate()),
        );
    }
    let scope = s.clone();
    let disabled = locked || chosen.is_empty();
    panel.child(choices).child(
        actions()
            .when(!locked, |d| {
                d.child(toggle(t, overwrite_label(s), false, p, cx))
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
                            request_import(t, &scope, Some(&chosen), cx)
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
    assert!(import_body("w", "repo", Some(&[]), true).is_none());
    assert_eq!(
        import_body("", "repo", Some(&["a/b".into()]), true).unwrap(),
        json!({"url":"repo","skills":["a/b"],"overwrite":true})
    );
}
fn panel(t: &mut Desktop, mut s: Scope, p: Palette, cx: &mut Cx) -> Div {
    let scope = s.clone();
    let Some(data) = t.load(demo(&s), move |api| read(api, scope), cx) else {
        if !t.work.error.is_empty() && s.team.is_empty() && s.name.is_empty() {
            return column()
                .gap(px(8.))
                .child(text(
                    if s.ws.is_empty() {
                        "Could not load your skills."
                    } else {
                        "Could not load this workspace's skills."
                    },
                    11.,
                    16.5,
                    0xdc2626,
                ))
                .child(chip("Try again", false, p, cx, |t, _, _| t.work.refresh()));
        }
        return t.pending(p);
    };
    let giving = t.work.get("give-skill").to_string();
    let teams = list(&data["team"], "teamWorkspaces");
    if !giving.is_empty()
        && !teams.is_empty()
        && list(&data, "skills")
            .iter()
            .any(|skill| skill["name"] == giving)
    {
        let selected = t
            .work
            .or("give-target", string(&teams[0], "id"))
            .to_string();
        let mut dialog=card(p).id("give-skill").role(Role::Dialog).aria_label("Give to team").w_full().max_w(px(480.)).gap(px(16.)).p(px(24.))
            .child(caption("Give to team",p)).child(hint(format!("{giving} moves out of your skills and belongs to the team workspace. Every teammate can then read and change it."),p));
        for team in teams {
            let id = string(team, "id").to_owned();
            let title = format!("{} · {}", string(team, "name"), string(team, "teamName"));
            dialog = dialog.child(chip(title, id == selected, p, cx, move |t, _, _| {
                t.work.set("give-target", &id)
            }));
        }
        let ws = s.ws.clone();
        return column().items_center().child(
            dialog.child(
                actions()
                    .child(chip("Cancel", false, p, cx, |t, _, _| {
                        t.work.set("give-skill", "")
                    }))
                    .child(chip("Give", true, p, cx, move |t, _, cx| {
                        if selected.is_empty() {
                            return;
                        }
                        t.save(
                            call!(
                                r::post_workspaces_id_skills_name_give(
                                    &ws,
                                    &giving,
                                    &Default::default()
                                )
                                .json(&json!({"teamWorkspaceId":selected}))
                            ),
                            |t, _, _| {
                                t.work.set("give-skill", "");
                                t.toast = Some("Skill given to the team.".into())
                            },
                            cx,
                        )
                    })),
            ),
        );
    }
    let mut d = column().gap(px(16.)).flex_shrink_0();
    if !s.team.is_empty() {
        s.ws = string(&data, "workspace").into();
        s.group = data["group"].as_str().unwrap_or(&s.group).to_string();
        let mut options = actions();
        for group in list(&data, "groups") {
            let name = group[1].as_str().unwrap_or_default();
            options = options.child(link(
                name,
                format!("/teams/{}/skills?workspace={}", s.team, encode(name)),
                p,
                cx,
            ))
        }
        d = d.child(options);
        if s.ws.is_empty() {
            return d.child(hint("No team workspaces yet.", p));
        }
    }
    if !s.name.is_empty() {
        return d.child(skill(t, &s, &data, p, cx));
    }
    d = d.gap(px(24.));
    if s.team.is_empty() {
        d=d.child(column().gap(px(4.)).ml(px(4.)).child(caps("Workspace Skills",p.muted))
            .child(hint("Playbooks agents load when a task matches one: a SKILL.md and the files it points to. Agents find them with searchSkills and read them with loadSkill. Skills belong to your account: turn one on here for this workspace's agents to see it.",p)));
    } else {
        d = d.child(actions().child(toggle(t, "New skill", false, p, cx)))
    }
    d = d.child(import_form(t, &s, p, cx));
    if t.work.enabled("New skill", false) && !s.team.is_empty() {
        let scope = s.clone();
        d = d
            .child(field_row(
                t,
                "SKILL.md",
                "---\nname: \ndescription: \n---\n",
                8,
                p,
                cx,
            ))
            .child(chip("Create skill", true, p, cx, move |t, _, cx| {
                let content = t.work.value("SKILL.md", cx);
                t.save(
                    call!(
                        r::post_teams_team_id_team_workspaces_team_workspace_id_skills(
                            &scope.team,
                            &scope.ws,
                            &Default::default()
                        )
                        .json(&json!({"content":content}))
                    ),
                    saved,
                    cx,
                )
            }))
    }
    if !list(&data, "skills").is_empty() {
        d = d.child(field_row(t, "Search skills", "", 1, p, cx));
    }
    let filter = t.work.value("Search skills", cx).to_lowercase();
    let mut any = false;
    for skill in list(&data, "skills") {
        let name = string(skill, "name");
        let description = string(skill, "description");
        if !format!("{name} {description}")
            .to_lowercase()
            .contains(&filter)
        {
            continue;
        }
        any = true;
        let mut tools = actions().child(link(name, s.route(name, ""), p, cx));
        if s.team.is_empty() {
            let enabled = skill["workspaceEnabled"] == true;
            let (ws, n) = (s.ws.clone(), name.to_string());
            if skill["enabled"] == false {
                tools = tools.child(
                    hint("Off for all workspaces", p)
                        .id(format!("off-{name}"))
                        .tooltip(ui::tooltip::title(
                            "Turned off for the whole account, so no agent sees it",
                        )),
                );
            }
            let title = if enabled {
                "On: this workspace's agents can find and load it"
            } else {
                "Off: this workspace's agents do not see it"
            };
            tools = tools.child(
                chip(
                    if enabled { "Enabled" } else { "Disabled" },
                    enabled,
                    p,
                    cx,
                    move |t, _, cx| {
                        t.save(
                            call!(
                                r::patch_workspaces_id_skills_name(&ws, &n, &Default::default())
                                    .json(&json!({"enabled":!enabled}))
                            ),
                            saved,
                            cx,
                        )
                    },
                )
                .aria_label(format!("On in this workspace: {name}"))
                .opacity(if t.work.saving { 0.3 } else { 1. })
                .tooltip(ui::tooltip::title(title)),
            );
            let teams = list(&data["team"], "teamWorkspaces");
            if !teams.is_empty() {
                let name = name.to_owned();
                tools = tools.child(chip("Give to team", false, p, cx, move |t, _, _| {
                    t.work.set("give-skill", &name);
                    t.work.set("give-target", "");
                }));
            }
        }
        d = d.child(
            card(p)
                .id(name.to_string())
                .p(px(16.))
                .gap(px(8.))
                .child(tools)
                .child(hint(description.to_owned(), p).when(
                    skill["enabled"] == false || skill["workspaceEnabled"] == false,
                    |d| d.opacity(0.55),
                )),
        )
    }
    let shared = list(&data["team"], "skills");
    if !list(&data["team"], "teamWorkspaces").is_empty() {
        d=d.child(column().gap(px(4.)).child(caps("Team skills",p.muted)).child(hint("Skills the team owns. Turn one on for this workspace's agents to see and improve it.",p)));
        if shared.is_empty() {
            d = d.child(hint("No team skills yet.", p))
        }
    }
    for skill in shared {
        let name = string(skill, "name").to_string();
        let description = string(skill, "description");
        if !format!("{name} {description}")
            .to_lowercase()
            .contains(&filter)
        {
            continue;
        }
        any = true;
        let (ws, id, on) = (
            s.ws.clone(),
            string(skill, "id").to_string(),
            skill["on"] == true,
        );
        let switch = ui::forms::Toggle::Switch
            .render(
                format!("team-skill-{id}"),
                &name,
                on,
                p,
                cx.processor(move |t, next: bool, _, cx| {
                    t.save(
                        call!(
                            r::put_workspaces_id_team_skills_skill_id(
                                &ws,
                                &id,
                                &Default::default()
                            )
                            .json(&json!({"on":next}))
                        ),
                        saved,
                        cx,
                    )
                }),
            )
            .aria_label(format!("On in this workspace: {name}"));
        let mut item = column()
            .id(format!("team-{}", string(skill, "id")))
            .py(px(12.))
            .gap(px(6.))
            .border_t_1()
            .border_color(rgb(p.line))
            .child(
                row()
                    .justify_between()
                    .child(switch)
                    .child(hint(string(skill, "teamWorkspaceName").to_owned(), p)),
            )
            .child(hint(description.to_owned(), p));
        if skill["clash"] == true {
            let ws = s.ws.clone();
            item = item.child(
                actions()
                    .child(
                        hint(format!("Your own skill {name} is used instead."), p)
                            .text_color(rgb(0xd97706)),
                    )
                    .when(on, |d| {
                        d.child(chip("Use the team’s", false, p, cx, move |t, _, cx| {
                            t.save(
                                call!(
                                    r::patch_workspaces_id_skills_name(
                                        &ws,
                                        &name,
                                        &Default::default()
                                    )
                                    .json(&json!({"enabled":false}))
                                ),
                                saved,
                                cx,
                            )
                        }))
                    }),
            );
        }
        d = d.child(item)
    }
    if !any {
        d = d.child(column().gap(px(4.)).p(px(24.)).bg(if t.dark{rgba(0x27272a80)}else{rgb(0xf9fafb)}).border_1().border_color(rgb(p.line)).rounded(px(4.)).text_center()
            .child(caption(if filter.is_empty(){"No skills yet."}else{"No skills found."},p))
            .when(filter.is_empty(),|d|d.child(hint("Import some from GitHub or GitLab above, or let an agent write one with saveSkill.",p))))
    }
    d
}
pub(super) fn workspace(t: &mut Desktop, id: &str, p: Palette, cx: &mut Cx) -> Div {
    panel(
        t,
        Scope {
            ws: id.into(),
            name: decode(&segment(&t.path, "skills")),
            file: decode(query(&t.path, "file")),
            ..Default::default()
        },
        p,
        cx,
    )
}
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    let team = segment(&t.path, "teams");
    let group = query(&t.path, "workspace").to_owned();
    let scope = Scope {
        team: team.clone(),
        group: decode(&group),
        name: decode(&segment(&t.path, "skills")),
        file: decode(query(&t.path, "file")),
        ..Default::default()
    };
    let body = panel(t, scope, p, cx);
    column().size_full().child(
        scroll("team-skills")
            .p(px(if small { 24. } else { 16. }))
            .gap(px(32.))
            .child(team_analytics::header(t, "Skills", p, small, cx))
            .child(body),
    )
}
#[test]
fn skill_scope() {
    let groups = groups(
        &json!({"workspaces":[{"teamWorkspaceId":"b","sharedName":" B "},{"teamWorkspaceId":"b","name":"duplicate"},{"teamWorkspaceId":"a","name":"A"},{"name":"missing"}]}),
    );
    assert_eq!(
        groups,
        vec![("a".into(), "A".into()), ("b".into(), "B".into())]
    );
    let scope = Scope {
        team: "t".into(),
        group: "Sky lab".into(),
        ..Default::default()
    };
    assert_eq!(
        scope.route("check", "src/x"),
        "/teams/t/skills/check?workspace=Sky%20lab&file=src%2Fx"
    )
}
