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
fn groups(data: &Value) -> Vec<(String, String)> {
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
        groups.push((id.to_string(), name.to_string()))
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
            out = json!(
                r::get_workspaces_id_skills_name(&s.ws, &s.name)
                    .send(&api)
                    .await?
            );
            out["file"] = json!(
                r::get_workspaces_id_skills_name_files_path(&s.ws, &s.name, file)
                    .send(&api)
                    .await?
                    .file
            )
        }
    } else {
        let choices = groups(&json!(
            r::get_teams_team_id_workspaces(&s.team).send(&api).await?
        ));
        out["groups"] = json!(choices);
        let Some((ws, group)) = choices
            .iter()
            .find(|(_, n)| n.eq_ignore_ascii_case(&s.group))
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
fn skill(t: &mut Desktop, s: &Scope, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let mut d = column().gap(px(12.)).child(
        actions()
            .child(link("‹ Skills", s.route("", ""), p, cx))
            .child(heading(s.name.clone(), true, p)),
    );
    let skill = &data["skill"];
    if !skill.is_object() {
        return d.child(hint("Skill not found.", p));
    }
    let id = string(skill, "id").to_string();
    let file = if s.file.is_empty() {
        "SKILL.md"
    } else {
        &s.file
    };
    let mut files = actions();
    for f in list(skill, "files") {
        let name = string(f, "path");
        files = files.child(link(name, s.route(&s.name, name), p, cx))
    }
    if !s.team.is_empty() {
        files = files.child(link("New file", s.route(&s.name, "+"), p, cx))
    }
    let content = string(&data["file"], "content");
    d = d.child(files).child(toggle(t, "Raw", false, p, cx));
    if file != "+" {
        d = d.child(document(content, t.work.enabled("Raw", false), p, cx))
    }
    if s.team.is_empty() {
        return d;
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
fn panel(t: &mut Desktop, mut s: Scope, p: Palette, cx: &mut Cx) -> Div {
    let scope = s.clone();
    let Some(data) = t.load(demo(&s), move |api| read(api, scope), cx) else {
        return t.pending(p);
    };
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
    let mut tools = actions().child(toggle(t, "Import", false, p, cx));
    if !s.team.is_empty() {
        tools = tools.child(toggle(t, "New skill", false, p, cx))
    }
    d = d.child(tools);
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
    if t.work.enabled("Import", false) {
        let scope = s.clone();
        d=d.child(field_row(t,"Repository URL","",1,p,cx)).child(field_row(t,"Skill names (optional)","",1,p,cx)).child(toggle(t,"Overwrite",false,p,cx))
            .child(chip("Import skills",true,p,cx,move|t,_,cx|{
                let mut body=json!({"url":t.work.value("Repository URL",cx),"overwrite":t.work.enabled("Overwrite",false),"skills":t.work.value("Skill names (optional)",cx).split_whitespace().collect::<Vec<_>>()});
                if scope.team.is_empty(){
                    body["workspaceIds"]=json!([scope.ws]);
                    t.save(call!(r::post_skills_import(&Default::default()).json(&body)),saved,cx)
                }else{t.save(call!(r::post_teams_team_id_team_workspaces_team_workspace_id_skills_import(&scope.team,&scope.ws,&Default::default()).json(&body)),saved,cx)}
            }))
    }
    d = d.child(field_row(t, "Search skills", "", 1, p, cx));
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
            tools = tools.child(chip(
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
            ));
            for team in list(&data["team"], "teamWorkspaces") {
                let (ws, n, id) = (
                    s.ws.clone(),
                    name.to_string(),
                    string(team, "id").to_owned(),
                );
                tools = tools.child(chip(
                    format!("Give to {}", string(team, "name")),
                    false,
                    p,
                    cx,
                    move |t, _, cx| {
                        t.save(
                            call!(
                                r::post_workspaces_id_skills_name_give(
                                    &ws,
                                    &n,
                                    &Default::default()
                                )
                                .json(&json!({"teamWorkspaceId":id}))
                            ),
                            saved,
                            cx,
                        )
                    },
                ))
            }
        }
        d = d.child(
            card(p)
                .id(name.to_string())
                .p(px(16.))
                .gap(px(8.))
                .child(tools)
                .child(hint(description.to_owned(), p)),
        )
    }
    for skill in list(&data["team"], "skills") {
        any = true;
        let (ws, id, on) = (
            s.ws.clone(),
            string(skill, "id").to_string(),
            skill["on"] == true,
        );
        d = d.child(chip(
            format!(
                "{} · {}",
                string(skill, "teamWorkspaceName"),
                string(skill, "name")
            ),
            on,
            p,
            cx,
            move |t, _, cx| {
                t.save(
                    call!(
                        r::put_workspaces_id_team_skills_skill_id(&ws, &id, &Default::default())
                            .json(&json!({"on":!on}))
                    ),
                    saved,
                    cx,
                )
            },
        ))
    }
    if !any {
        d = d.child(hint("No skills found.", p))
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
    let mut tools = actions();
    for (name, path) in [
        ("Tasks", "tasks/active"),
        ("Analytics", "analytics"),
        ("Settings", "settings"),
    ] {
        tools = tools.child(link(
            name,
            format!("/teams/{team}/{path}?workspace={group}"),
            p,
            cx,
        ))
    }
    column().size_full().child(
        scroll("team-skills")
            .p(px(16.))
            .gap(px(24.))
            .child(
                column()
                    .gap(px(6.))
                    .child(heading("Skills", small, p))
                    .child(hint("Each team workspace owns its own skills.", p))
                    .child(tools),
            )
            .child(panel(t, scope, p, cx)),
    )
}
#[test]
fn skill_scope() {
    let groups = groups(
        &json!({"workspaces":[{"teamWorkspaceId":"b","sharedName":"B"},{"teamWorkspaceId":"b","name":"duplicate"},{"teamWorkspaceId":"a","name":"A"},{"name":"missing"}]}),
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
