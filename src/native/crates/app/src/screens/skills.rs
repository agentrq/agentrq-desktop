// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV011 and workspace Settings → Skills.
use super::*;
#[path = "skills/import.rs"]
mod import;
#[path = "skills/reader.rs"]
mod reader;
use crate::screens::team_skill_controls as team_ui;
use import::import_form;
#[cfg(test)]
use reader::open;
use reader::skill;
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
    let mut data = json!({"groups":[["tw0","Observatory"]],"workspace":"tw0","skills":[{"id":"review","name":"review","description":"Review observations before publication.","workspaceEnabled":true,"workspaceIds":["w0"],"totalBytes":1460,"fileCount":3,"files":[{"path":"SKILL.md","sizeBytes":70},{"path":"references/log.md","sizeBytes":1250},{"path":"check.txt","sizeBytes":140}]}]});
    if !s.name.is_empty() {
        data["skill"] = data["skills"][0].clone();
        data["skill"]["name"] = json!(s.name);
        if !s.team.is_empty() {
            data["skill"]["files"] = json!([{"path":"SKILL.md"}]);
        }
        data["file"] = json!({"content":"# Review\n\nCheck the [calibration log](references/log.md) and compare readings.","version":1});
        if s.file == "references/log.md" {
            data["file"]["content"] =
                json!("# Calibration log\n\nSee [review](../SKILL.md) or `check.txt`.")
        }
        if s.file == "check.txt" {
            data["file"]["content"] = json!("Check the exposure.")
        }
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
            if !s.file.is_empty() && file != "+" {
                out["file"]=json!(r::get_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(&s.team,ws,&id,file).send(&api).await?.file)
            }
        }
    }
    if s.name.is_empty() {
        out["github"] = json!(r::get_github().send(&api).await.ok());
        out["gitlab"] = json!(r::get_gitlab().send(&api).await.ok());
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

fn access(t: &mut Desktop, s: &Scope, skill: &Value, p: Palette, cx: &Cx) -> Div {
    let name = s.name.clone();
    let back = s.route("", "");
    let count = skill["fileCount"]
        .as_u64()
        .unwrap_or(list(skill, "files").len() as u64);
    let message = format!(
        "Delete the skill '{name}' and all its files? Every workspace loses it. This cannot be undone."
    );
    let delete = warning(t, "delete-skill", "Delete", message, p, cx, move |t, cx| {
        let dest = back.clone();
        let notice = format!("Deleted {name}");
        t.save(
            call!(r::delete_skills_name(&name)),
            move |t, _, _| {
                t.visit(dest);
                t.toast = Some(notice)
            },
            cx,
        );
    });

    let mut body = column()
        .gap(px(8.))
        .child(
            row()
                .items_start()
                .gap(px(8.))
                .child(
                    text(s.name.clone(), 16., 24., p.ink)
                        .font_weight(FontWeight::BOLD)
                        .font_family(ui::fonts::system_mono())
                        .min_w_0()
                        .truncate()
                        .flex_1(),
                )
                .when(skill["locallyModified"] == true, |d| {
                    d.child(caption("Modified locally", p))
                })
                .child(delete.min_w_0()),
        )
        .when(!string(skill, "description").is_empty(), |d| {
            d.child(text(
                string(skill, "description").to_owned(),
                12.,
                18.,
                p.quiet,
            ))
        })
        .child(
            text(
                format!(
                    "{} · {count} file{} · {}",
                    size_label(&skill["totalBytes"]),
                    if count == 1 { "" } else { "s" },
                    source_label(skill)
                ),
                10.,
                15.,
                p.muted,
            )
            .mb(px(12.)),
        );
    let name = s.name.clone();
    let on = skill["enabled"] != false;
    let control = ui::forms::Toggle::Switch.render(
        "available",
        "",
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
    let label = |name: &'static str| ui::rows::tracked(name, 9., 0.9, p.muted, FontWeight::BLACK);
    let explanation = if on {
        "On: agents find it with searchSkills in the workspaces it is on in, and load it when a task needs it."
    } else {
        "Off: kept, but no agent finds or loads it, whichever workspaces it is on in."
    };
    body = body.child(
        row()
            .items_start()
            .gap(px(16.))
            .mb(px(12.))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(label("AVAILABLE TO AGENTS"))
                    .child(text(explanation, 11., 16.5, p.quiet)),
            )
            .child(control.aria_label("Available to agents").gap_0()),
    );
    let mut choices = actions();
    let mut any = false;
    for group in t.families.groups(&t.board) {
        let (w, _, _) = t.board.member(group[0]);
        if !w.parent.is_empty() {
            continue;
        }
        any = true;
        let id = w.id.clone();
        let title = w.name.clone();
        let name = s.name.clone();
        let enabled = list(skill, "workspaceIds").iter().any(|v| *v == id);
        choices = choices.child(
            ui::forms::Toggle::CheckBox
                .render(
                    format!("skill-{id}"),
                    "",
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
                .aria_label(format!("Turn on in {}", w.name))
                .px(px(8.))
                .py(px(4.))
                .rounded(px(2.))
                .gap(px(4.))
                .border_1()
                .border_color(rgb(if enabled { p.ink } else { p.line }))
                .child(
                    text(
                        w.name.clone(),
                        11.,
                        16.5,
                        if enabled { p.ink } else { p.quiet },
                    )
                    .truncate(),
                ),
        );
    }
    body.when(any, |d| {
        d.child(label("WORKSPACES")).child(choices.mt(px(-4.)))
    })
    .when(t.work.saving, |d| d.opacity(0.5))
}

#[derive(Default)]
pub(super) struct Reader {
    collapsed: HashSet<String>,
    expanded: bool,
    raw: bool,
    history: Vec<(String, String)>,
    current: Option<(String, String)>,
    loaded: Option<Value>,
    request: Rc<()>,
    loading: bool,
}
fn size_label(n: &Value) -> String {
    match n.as_u64() {
        None => String::new(),
        Some(1) => "1 byte".into(),
        Some(n) if n < 1024 => format!("{n} bytes"),
        Some(n) => format!("{:.1} KB", n as f64 / 1024.),
    }
}
fn source_label(skill: &Value) -> String {
    let host = match string(skill, "sourceType") {
        "github" => "GitHub",
        "gitlab" => "GitLab",
        _ => return "manual".into(),
    };
    let repo = string(skill, "sourceRepo");
    if repo.is_empty() {
        return "manual".into();
    }
    let mut at = string(skill, "sourceCommit")
        .chars()
        .take(7)
        .collect::<String>();
    if at.is_empty() {
        at = string(skill, "sourceRef").to_owned()
    }
    if !at.is_empty() {
        at.insert(0, '@')
    }
    format!("{host} {repo}{at}")
}
pub(in crate::shell) struct Gift {
    skill: String,
    workspace: String,
    target: Entity<ui::forms::Select>,
    single: Option<String>,
}
fn targets(teams: &[Value]) -> Vec<ui::forms::Choice> {
    teams
        .iter()
        .filter_map(|t| {
            let id = t["id"].as_str().filter(|id| !id.is_empty())?.to_owned();
            let name = format!("{} · {}", string(t, "name"), string(t, "teamName"));
            Some(ui::forms::Choice {
                id,
                name,
                detail: String::new(),
            })
        })
        .collect()
}
impl Gift {
    fn new(
        skill: String,
        workspace: String,
        teams: &[Value],
        p: Palette,
        cx: &mut Cx,
    ) -> Option<Self> {
        let items = targets(teams);
        let id = items.first()?.id.clone();
        let single = (items.len() == 1).then(|| items[0].name.replacen(" · ", " in ", 1));
        let target = cx.new(|cx| {
            ui::forms::Select::new(
                ui::forms::SelectKind::Select,
                "Team workspace",
                items,
                &id,
                p,
                cx,
            )
        });
        Some(Self {
            skill,
            workspace,
            target,
            single,
        })
    }
}
impl Desktop {
    pub(in crate::shell) fn choosing_skill_target(&self, cx: &Cx) -> bool {
        self.work
            .gift
            .as_ref()
            .is_some_and(|gift| gift.target.read(cx).is_open())
    }
    pub(in crate::shell) fn give_skill_form(&self, p: Palette, cx: &Cx) -> Div {
        let Some(gift) = &self.work.gift else {
            return column();
        };
        let destination = gift
            .single
            .as_ref()
            .map(|n| format!(" {n}"))
            .unwrap_or_default();
        column().gap(px(16.)).p(px(12.))
            .child(text("Give to team",16.,22.,p.ink).font_weight(gpui::FontWeight::BOLD))
            .child(hint(format!("{} moves out of your skills and belongs to the team workspace{destination}. Every teammate can then read and change it.",gift.skill),p))
            .when(gift.single.is_none(),|d|d.child(caption("Team workspace",p)).child(gift.target.clone()))
            .when(!self.work.error.is_empty(),|d|d.child(text(self.work.error.clone(),12.,18.,0xdc2626).id("give-error").role(Role::Alert)))
            .child(actions().justify_end().child(chip("Cancel",false,p,cx,|t,_,_|t.dismiss()))
                .child(chip(if self.work.saving{"Giving…"}else{"Give"},true,p,cx,|t,_,cx|{
                    let Some(gift)=&t.work.gift else{return};
                    let Some(choice)=gift.target.read(cx).selected() else{return};
                    let team=choice.id.clone();
                    let request=r::post_workspaces_id_skills_name_give(&gift.workspace,&gift.skill,&Default::default()).json(&json!({"teamWorkspaceId":team}));
                    t.save(call!(request),|t,_,_|{
                        if t.popup==Some(Popup::GiveSkill){t.dismiss()}
                        t.toast=Some("Skill given to the team.".into())
                    },cx)
                })))
    }
}
#[test]
fn team_skill_destinations_use_ids_and_skip_incomplete_rows() {
    let choices = targets(&[
        json!({"id":"a","name":"API","teamName":"Sky"}),
        json!({"id":"b","name":"API","teamName":"Lab"}),
        json!({"name":"No destination"}),
    ]);
    assert_eq!(choices.len(), 2);
    assert_eq!(choices[0].id, "a");
    assert_eq!(choices[1].name, "API · Lab");
}

pub(super) fn columns(width: f32) -> usize {
    if width >= 1280. {
        3
    } else if width >= 640. {
        2
    } else {
        1
    }
}

#[test]
fn skill_grid_breakpoints() {
    assert_eq!(
        [420., 639., 640., 1279., 1280.].map(columns),
        [1, 1, 2, 2, 3]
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
        if !s.name.is_empty() && s.team.is_empty() {
            let d = column()
                .gap(px(20.))
                .child(link("← Skills", s.route("", ""), p, cx));
            if t.work.error.is_empty() {
                return d.child(hint("Loading skill…", p));
            }
            return d.child(chip("Try again", false, p, cx, |t, _, _| t.work.refresh()));
        }
        return t.pending(p);
    };
    let mut d = column().gap(px(16.)).flex_shrink_0();
    if !s.team.is_empty() {
        s.ws = string(&data, "workspace").into();
        s.group = data["group"].as_str().unwrap_or(&s.group).to_string();
        if s.ws.is_empty() {
            return team_ui::empty(true, p);
        }
        let groups = list(&data, "groups");
        let mut options = actions().gap(px(0.)).child(ui::rows::tracked(
            if groups.len() == 1 {
                "TEAM WORKSPACE · "
            } else {
                "TEAM WORKSPACE"
            },
            9.,
            0.9,
            p.muted,
            FontWeight::BLACK,
        ));
        if groups.len() == 1 {
            options = options.child(ui::rows::tracked(
                &s.group.to_uppercase(),
                9.,
                0.9,
                p.button,
                FontWeight::BLACK,
            ));
        } else {
            let cache = format!("{}:{}:{}:{}", s.team, s.group, t.dark, data["groups"]);
            if t.work
                .team_picker
                .as_ref()
                .is_none_or(|(id, _)| id != &cache)
            {
                let items = groups
                    .iter()
                    .map(|group| {
                        let name = group[1].as_str().unwrap_or_default().to_owned();
                        ui::forms::Choice {
                            id: name.clone(),
                            name,
                            detail: String::new(),
                        }
                    })
                    .collect();
                let picker = cx.new(|cx| {
                    ui::forms::Select::new(
                        ui::forms::SelectKind::Select,
                        "Team workspace",
                        items,
                        &s.group,
                        p,
                        cx,
                    )
                });
                let team = s.team.clone();
                cx.subscribe(&picker, move |t, _, pick: &ui::forms::Picked, cx| {
                    t.visit(format!(
                        "/teams/{team}/skills?workspace={}",
                        encode(&pick.0)
                    ));
                    cx.notify();
                })
                .detach();
                t.work.team_picker = Some((cache, picker));
            }
            if let Some((_, picker)) = &t.work.team_picker {
                options = options
                    .gap(px(8.))
                    .child(div().w(px(200.)).child(picker.clone()));
            }
        }
        d = d.gap(px(20.)).child(options);
    }
    if !s.name.is_empty() {
        return d.child(skill(t, &s, &data, p, cx));
    }
    if s.team.is_empty() {
        d = d.gap(px(24.));
        d=d.child(column().gap(px(4.)).ml(px(4.)).child(caps("Workspace Skills",p.muted))
            .child(hint("Playbooks agents load when a task matches one: a SKILL.md and the files it points to. Agents find them with searchSkills and read them with loadSkill. Skills belong to your account: turn one on here for this workspace's agents to see it.",p)));
    } else {
        let create = t.work.enabled("New skill", false);
        d = d.child(actions().child(team_ui::primary(
            button("team-new-skill", "New skill", p, cx, move |t, _, _| {
                t.work.set("New skill", (!create).to_string())
            }),
            "New skill",
            p,
        )))
    }
    if t.work.enabled("New skill", false) && !s.team.is_empty() {
        let scope = s.clone();
        let input = t.field("SKILL.md", team_ui::TEMPLATE, 12, p, cx);
        let busy = t.work.saving;
        let disabled = busy || input.read(cx).value().trim().is_empty();
        let create = ui::forms::Action::Primary.render(
            "create-team-skill",
            if busy { "Creating…" } else { "Create" },
            p,
            disabled,
            cx.listener(move |t, _, _, cx| {
                let content = t.work.value("SKILL.md", cx);
                let destination = scope.clone();
                t.save(
                    call!(
                        r::post_teams_team_id_team_workspaces_team_workspace_id_skills(
                            &scope.team,
                            &scope.ws,
                            &Default::default()
                        )
                        .json(&json!({"content":content}))
                    ),
                    move |t, data, cx| {
                        t.work.set("New skill", "false");
                        t.work.fields.remove(&t.work.key("SKILL.md"));
                        let name = string(&data["skill"], "name");
                        if !name.is_empty() {
                            t.visit(destination.route(name, "SKILL.md"));
                        } else {
                            saved(t, data, cx);
                        }
                    },
                    cx,
                )
            }),
        );
        let cancel = ui::forms::Action::Cancel.render(
            "cancel-team-skill",
            "Cancel",
            p,
            busy,
            cx.listener(|t, _, _, cx| {
                t.work.set("New skill", "false");
                cx.notify()
            }),
        );
        d = d.child(
            column()
                .gap(px(8.))
                .when(!t.work.compact, |d| {
                    d.p(px(16.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(rgb(p.line))
                        .bg(rgb(p.hover))
                })
                .child(ui::rows::tracked(
                    "SKILL.MD",
                    9.,
                    0.9,
                    p.muted,
                    FontWeight::BLACK,
                ))
                .child(team_ui::field(input, 12, p, cx).flex_none())
                .child(text(team_ui::FRONTMATTER, 10., 15., p.quiet).whitespace_normal())
                .child(actions().justify_end().child(cancel).child(create)),
        );
    }
    d = d.child(import_form(t, &s, &data, p, cx));
    if s.team.is_empty() {
        let id = s.ws.clone();
        watch_list(
            t,
            cx,
            move |api| async move {
                let own = r::get_workspaces_id_skills(&id).send(&api).await?;
                let team = match r::get_workspaces_id_team_skills(&id).send(&api).await {
                    Ok(reply) => Some(json!(reply)),
                    Err(client::api::Error::Http(403 | 404, _)) => Some(Value::Null),
                    Err(_) => None,
                };
                Ok((own.skills, team))
            },
            |work, (skills, team)| {
                if let Some(data) = &mut work.data {
                    data["skills"] = json!(skills);
                    if let Some(team) = team {
                        data["team"] = team
                    }
                }
            },
        );
    }
    let mut rows = list(&data, "skills").iter().collect::<Vec<_>>();
    rows.sort_by_key(|skill| string(skill, "name"));
    if !s.team.is_empty() {
        if rows.is_empty() {
            return d.child(team_ui::empty(false, p));
        }
        let mut entries = column().border_t_1().border_color(rgb(p.line));
        for skill in rows {
            let name = string(skill, "name");
            let dest = s.route(name, "SKILL.md");
            let open = button(
                format!("skill-{name}"),
                name.to_owned(),
                p,
                cx,
                move |t, _, _| t.visit(dest.clone()),
            );
            entries = entries.child(team_ui::entry(open, skill, p));
        }
        return d.child(entries);
    }
    let mut any = false;
    let columns = t.work.skill_columns.max(1);
    let mut grid = column().gap(px(if t.work.compact { 0. } else { 8. }));
    let mut line = row().items_stretch().gap(px(8.));
    let count = rows.len();
    for (i, skill) in rows.into_iter().enumerate() {
        let name = string(skill, "name");
        let description = string(skill, "description");
        any = true;
        let dest = s.route(name, "");
        // Each card has a Give button with the same label. Scope its input
        // state to this skill so a later card can receive the click too.
        let actions_id = format!("skill-actions-{name}");
        let mut tools = actions()
            .id(actions_id.clone())
            .debug_selector(move || actions_id.clone())
            .gap(px(8.));
        let mut off = false;
        if s.team.is_empty() {
            let enabled = skill["workspaceEnabled"] == true;
            off = !enabled || skill["enabled"] == false;
            let (ws, n) = (s.ws.clone(), name.to_string());
            let title = if enabled {
                "On: this workspace's agents can find and load it"
            } else {
                "Off: this workspace's agents do not see it"
            };
            let teams = list(&data["team"], "teamWorkspaces");
            if !teams.is_empty() {
                let name = name.to_owned();
                let targets = teams.to_vec();
                let workspace = s.ws.clone();
                tools = tools.child(
                    button(
                        "Give to team",
                        format!("Give {name} to the team"),
                        p,
                        cx,
                        move |t, _, cx| {
                            if let Some(gift) =
                                Gift::new(name.clone(), workspace.clone(), &targets, p, cx)
                            {
                                t.work.gift = Some(gift);
                                t.work.error.clear();
                                t.popup = Some(Popup::GiveSkill);
                            }
                        },
                    )
                    .px(px(8.))
                    .h(px(22.))
                    .border_1()
                    .border_color(rgb(p.rail))
                    .rounded(px(8.))
                    .child(ui::rows::tracked(
                        "GIVE TO TEAM",
                        8.,
                        0.8,
                        p.quiet,
                        FontWeight::BLACK,
                    )),
                );
            }
            tools = tools.child(
                ui::forms::Toggle::Switch
                    .render(
                        format!("enable-{name}"),
                        "",
                        enabled,
                        p,
                        cx.processor(move |t, next: bool, _, cx| {
                            t.save(
                                call!(
                                    r::patch_workspaces_id_skills_name(
                                        &ws,
                                        &n,
                                        &Default::default()
                                    )
                                    .json(&json!({"enabled":next}))
                                ),
                                saved,
                                cx,
                            )
                        }),
                    )
                    .gap_0()
                    .aria_label(format!("On in this workspace: {name}"))
                    .opacity(if t.work.saving { 0.3 } else { 1. })
                    .tooltip(ui::tooltip::title(title)),
            );
        }
        let subtitle = if skill["enabled"] == false {
            "Off for all workspaces".into()
        } else if skill["locallyModified"] == true {
            "Modified".into()
        } else {
            source_label(skill)
        };
        let meta = format!("{} · {subtitle}", size_label(&skill["totalBytes"]));
        let pad = if t.work.compact { 0. } else { 12. };
        let actions_width = if s.team.is_empty() {
            if list(&data["team"], "teamWorkspaces").is_empty() {
                48.
            } else {
                126.
            }
        } else {
            0.
        };
        let entry = button(
            format!("skill-{name}"),
            name.to_owned(),
            p,
            cx,
            move |t, _, _| t.visit(dest.clone()),
        )
        .flex_col()
        .items_start()
        .w_full()
        .min_w_0()
        .gap(px(6.))
        .py(px(12.))
        .px(px(pad))
        .rounded(px(4.))
        .when(!t.work.compact, |d| {
            d.border_1()
                .border_color(rgb(if t.dark { 0x27272a } else { 0xf3f4f6 }))
                .bg(if t.dark {
                    rgba(0x27272a80)
                } else {
                    rgb(0xf9fafb)
                })
        })
        .child(
            text(name.to_owned(), 12., 24., if off { p.muted } else { p.ink })
                .font_family(ui::fonts::system_mono())
                .font_weight(FontWeight::BOLD)
                .w_full()
                .pr(px(actions_width))
                .truncate(),
        )
        .child(
            text(
                description.to_owned(),
                11.,
                15.,
                if off { p.muted } else { p.quiet },
            )
            .h(px(30.))
            .w_full()
            .whitespace_normal()
            .overflow_hidden(),
        )
        .child(
            text(meta.clone(), 10., 15., p.muted)
                .w_full()
                .truncate()
                .id(format!("meta-{name}"))
                .tooltip(ui::tooltip::title(meta)),
        );
        line = line.child(
            column()
                .relative()
                .flex_1()
                .min_w_0()
                .child(entry)
                .when(s.team.is_empty(), |d| {
                    d.child(tools.absolute().top(px(12.)).right(px(pad)).occlude())
                }),
        );
        if (i + 1) % columns == 0 || i + 1 == count {
            for _ in (i % columns + 1)..columns {
                line = line.child(div().flex_1().min_w_0());
            }
            grid = grid.child(line);
            line = row().items_stretch().gap(px(8.));
        }
    }
    let shared = list(&data["team"], "skills");
    let has_team = !list(&data["team"], "teamWorkspaces").is_empty();
    if has_team {
        d=d.child(column().gap(px(4.)).px(px(4.)).mb(px(-12.)).child(caps("Team skills",p.muted)).child(hint("Skills the team owns. Turn one on for this workspace's agents to see and improve it.",p)));
        if shared.is_empty() {
            d = d.child(hint("No team skills yet.", p))
        }
    }
    for skill in shared {
        let name = string(skill, "name").to_string();
        let description = string(skill, "description");
        let (ws, id, on) = (
            s.ws.clone(),
            string(skill, "id").to_string(),
            skill["on"] == true,
        );
        let switch = ui::forms::Toggle::Switch
            .render(
                format!("team-skill-{id}"),
                "",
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
            .gap_0()
            .aria_label(format!("On in this workspace: {name}"));
        let mut item = column()
            .id(format!("team-{}", string(skill, "id")))
            .py(px(12.))
            .gap(px(4.))
            .border_t_1()
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                row()
                    .items_start()
                    .gap(px(12.))
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .gap(px(4.))
                            .child(
                                row()
                                    .gap(px(8.))
                                    .child(
                                        text(
                                            name.clone(),
                                            12.,
                                            16.,
                                            if skill["clash"] == true {
                                                p.muted
                                            } else {
                                                p.ink
                                            },
                                        )
                                        .font_family(ui::fonts::system_mono())
                                        .font_weight(FontWeight::BOLD)
                                        .min_w_0()
                                        .truncate(),
                                    )
                                    .child(
                                        text(
                                            string(skill, "teamWorkspaceName").to_owned(),
                                            10.,
                                            15.,
                                            p.muted,
                                        )
                                        .truncate(),
                                    ),
                            )
                            .child(hint(description.to_owned(), p)),
                    )
                    .child(switch),
            );
        if skill["clash"] == true {
            let ws = s.ws.clone();
            item = item.child(
                actions()
                    .child(
                        hint(format!("Your own skill {name} is used instead."), p)
                            .text_color(rgb(0xd97706)),
                    )
                    .when(on, |d| {
                        d.child(
                            button(
                                format!("use-team-{name}"),
                                "Use the team's instead",
                                p,
                                cx,
                                move |t, _, cx| {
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
                                },
                            )
                            .px(px(10.))
                            .h(px(23.))
                            .border_1()
                            .border_color(rgb(0xfbbf24))
                            .rounded(px(8.))
                            .child(ui::rows::tracked(
                                "USE THE TEAM'S INSTEAD",
                                9.,
                                0.9,
                                if t.dark { 0xfbbf24 } else { 0xb45309 },
                                FontWeight::BLACK,
                            )),
                        )
                    }),
            );
        }
        d = d.child(item)
    }
    if has_team {
        d = d.child(caps("Your skills", p.muted).ml(px(4.)));
    }
    if any {
        d = d.child(grid);
    } else {
        d = d.child(column().gap(px(4.)).p(px(24.)).bg(if t.dark{rgba(0x27272a80)}else{rgb(0xf9fafb)}).border_1().border_color(rgb(p.line)).rounded(px(4.)).text_center()
            .child(caption("No skills yet.",p))
            .child(hint("Import some from GitHub or GitLab above, or let an agent write one with saveSkill.",p)))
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

#[gpui::test]
fn back_retraces_nested_files(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| {
        Desktop::new("/workspaces/w0/settings/skills/review".into(), true, false)
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |t, cx| {
            for path in ["references/log.md", "check.txt", "check.txt"] {
                open(t, "w0".into(), ("review".into(), path.into()), true, cx)
            }
            assert_eq!(t.work.reader.history.len(), 2);
            let previous = t.work.reader.history.pop().unwrap();
            open(t, "w0".into(), previous, false, cx);
            assert_eq!(
                t.work.reader.current.as_ref().unwrap().1,
                "references/log.md"
            );
            assert!(
                t.work.reader.loaded.as_ref().unwrap()["file"]["content"]
                    .as_str()
                    .unwrap()
                    .contains("Calibration log")
            );
            assert_eq!(t.work.reader.history.len(), 1)
        })
    });
}

#[gpui::test]
fn give_opens_for_the_clicked_skill_without_opening_the_file(cx: &mut gpui::TestAppContext) {
    let path = "/workspaces/w0/settings?tab=skills";
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new(path.into(), true, false));
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        app.update(cx, |t, cx| {
            t.demo = false;
            t.connection.signed = true;
            t.work.git_enabled = Some(false);
            t.work.data = Some(json!({
                "skills":[{"name":"first"},{"name":"second"}],
                "team":{"teamWorkspaces":[{"id":"tw","name":"Lab","teamName":"QA"}]}
            }));
            cx.notify();
        });
        w.draw(cx).clear(cx);
    });
    for (name, id) in [
        ("second", "skill-actions-second"),
        ("first", "skill-actions-first"),
    ] {
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let tools = cx.debug_bounds(id).unwrap();
        cx.simulate_click(
            gpui::point(tools.left() + px(32.), tools.center().y),
            Default::default(),
        );
        cx.update(|_, cx| {
            app.update(cx, |t, _| {
                assert_eq!(t.path, path);
                assert!(t.popup == Some(Popup::GiveSkill));
                assert_eq!(t.work.gift.as_ref().unwrap().skill, name);
                t.dismiss();
            })
        });
    }
}
