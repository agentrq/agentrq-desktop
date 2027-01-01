// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV017 · Shared agent instructions, skills, and repository sync.
use super::account::*;
use super::{missions::GROUPS, team_projects::control};
use gpui::{FontWeight, rgb};

fn apply_mission(p: &mut Page, text: &str, cx: &mut Ctx<Page>) {
    let current = p.fields["mission"].read(cx).value().to_owned();
    if current == text {
        return;
    }
    p.choices.insert("previous-mission".into(), current);
    p.choices.insert("applied-mission".into(), text.into());
    p.fields["mission"].update(cx, |e, cx| e.set_value(text, cx));
}
fn templates(p: &Page, cx: &mut Ctx<Page>) -> View {
    let current = p.value("mission", cx);
    let mut head = row()
        .child(line("Start from a template", 12., 16., p.p.button).font_weight(FontWeight::BOLD))
        .child(line("Optional", 11., 16., p.p.muted).font_weight(FontWeight::MEDIUM));
    if p.choices.get("applied-mission") == Some(&current) {
        head = head.child(
            control(p, "undo-template", "Undo", cx, |p, cx| {
                if let Some(text) = p.choices.remove("previous-mission") {
                    p.fields["mission"].update(cx, |e, cx| e.set_value(&text, cx));
                    p.choices.remove("applied-mission");
                }
            })
            .ml_auto()
            .child(p.help("Undo")),
        );
    }
    let mut chips = row().gap(px(6.));
    let category = p.choices.get("category").map(String::as_str);
    let chip = |name: &'static str, active: bool, mission: Option<&'static str>| {
        control(p, name, name, cx, move |p, cx| {
            if let Some(text) = mission {
                apply_mission(p, text, cx)
            } else {
                p.choices.insert("category".into(), name.into());
            }
        })
        .h(px(26.5))
        .px(px(10.))
        .border_1()
        .border_color(rgb(if active { p.p.accent } else { p.p.line }))
        .aria_selected(active)
        .when(active, |d| d.bg(rgb(p.p.accent)))
        .child(
            line(name, 11., 16.5, if active { p.p.stage } else { p.p.button })
                .font_weight(FontWeight::SEMIBOLD),
        )
    };
    if let Some(&(name, items)) = GROUPS.iter().find(|(name, items)| {
        items.len() > 1
            && category.map_or_else(
                || items.iter().any(|(_, text)| *text == current),
                |selected| selected == *name,
            )
    }) {
        chips = chips.child(
            control(p, "categories", "Back to all categories", cx, |p, _| {
                p.choices.insert("category".into(), "all".into());
            })
            .child(p.help(format!("‹  {name}"))),
        );
        for &(name, text) in items {
            chips = chips.child(chip(name, current == text, Some(text)))
        }
    } else {
        for &(name, items) in GROUPS {
            chips = chips.child(chip(
                name,
                items.iter().any(|(_, text)| *text == current),
                (items.len() == 1).then(|| items[0].1),
            ))
        }
    }
    col().gap(px(8.)).child(head).child(chips)
}
fn introduction(p: &Page, title: &str, description: &str) -> View {
    col()
        .pl(px(4.))
        .gap(px(4.))
        .child(ui::rows::tracked(
            &title.to_uppercase(),
            10.,
            1.,
            p.p.muted,
            FontWeight::BOLD,
        ))
        .child(line(description.to_owned(), 11., 16.5, p.p.quiet).font_weight(FontWeight::MEDIUM))
}
fn instructions(p: &mut Page, data: &Value, cx: &mut Ctx<Page>) -> View {
    let mut out=col().gap(px(20.)).child(introduction(p,"General","The mission and self-learning strategy this team workspace gives the agents of the workspaces shared into it."));
    for (key, title, rows) in [
        ("mission", "Mission Description", 8),
        ("note", "Self-Learning Strategy", 6),
    ] {
        let _ = p.input(
            key,
            title,
            s(&data[if key == "note" {
                "selfLearningLoopNote"
            } else {
                key
            }]),
            ui::editor::Mode::TextArea(rows),
            cx,
        );
        let field = &p.fields[key];
        field.update(cx, |e, _| {
            e.unframed();
            e.inline = Some(ui::editor::Inline {
                size: 14.,
                line: 20.,
                height: rows as f32 * 20.,
                weight: FontWeight::NORMAL,
            });
            e.placeholder = Some(if key == "mission" {
                "What are we building together?"
            } else {
                "Extract successful workarounds and record them in skills md files..."
            });
        });
        let ring = p.p.ring;
        let mut group = col()
            .gap(px(8.))
            .child(line(title, 12., 16., p.p.button).font_weight(FontWeight::BOLD));
        if key == "mission" {
            group = group.child(templates(p, cx).pb(px(4.)))
        } else {
            group = group.mt(px(18.))
        }
        group = group.child(
            gpui::div()
                .id(format!("team-{key}"))
                .border_1()
                .border_color(rgb(p.p.rail))
                .rounded(px(8.))
                .px(px(12.))
                .py(px(10.))
                .bg(rgb(if p.dark { 0x09090b } else { p.p.stage }))
                .in_focus(move |d| d.shadow(ui::theme::ring(ring, 2.)))
                .child(field.clone()),
        );
        out = out.child(group);
    }
    out.child(col().gap(px(8.)).mt(px(-12.)).child(p.help("Guidance for the agent to optimize its strategy over time."))
        .child(p.help(format!("Every workspace shared into {} gives its agent these in place of its own, unless its share keeps its own.",s(&data["name"])))))
}

pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let (team, ws) = (p.segment(2), p.segment(4));
    // Text and Git writes use the team's version, not the workspace timestamp.
    let Some(current) = p.read(
        "team",
        json!({"version":1}),
        request!(r::get_teams_team_id(&team)),
        cx,
    ) else {
        return p.wait(cx);
    };
    let Some(data) = p.read(
        "detail",
        json!({"name":"Studio","mission":"Design and ship the new dashboard.","version":1}),
        request!(r::get_teams_team_id_team_workspaces_team_workspace_id(
            &team, &ws
        )),
        cx,
    ) else {
        return p.wait(cx);
    };
    let Some(gh) = p.read(
        "github",
        json!({"enabled":true}),
        request!(r::get_github()),
        cx,
    ) else {
        return p.wait(cx);
    };
    let Some(gl) = p.read("gitlab", json!({}), request!(r::get_gitlab()), cx) else {
        return p.wait(cx);
    };
    let mut tabs = vec![("general", "General"), ("skills", "Skills")];
    if gh["enabled"] == true || gl["enabled"] == true {
        tabs.push(("git", "Git Sync"))
    }
    let tab = tabs
        .iter()
        .find(|t| t.0 == p.query("tab"))
        .map_or("general", |t| t.0);
    let v = current["version"].as_i64().unwrap_or_default();
    let mut body = col().gap(px(16.));
    match tab {
        "skills" => body = body.gap(px(20.)).child(introduction(p,"Skills","The skills this team workspace owns. Any member changes them, and every workspace shared into it gets them unless its owner opts it out.")).child(skills(p,&team,&ws,cx)),
        "git" => {
            use crate::shell::{git_access, git_hosts, git_matches, git_provider};
            let Some(mut git) = p.read(
                "sync",
                json!({"provider":"github","repo":"studio/design"}),
                request!(
                    r::get_teams_team_id_team_workspaces_team_workspace_id_git_sync(&team, &ws)
                        .query("repositories", true)
                ),
                cx,
            ) else {
                return p.wait(cx);
            };
            git["github"] = gh;
            git["gitlab"] = gl;
            let enabled = git["enabled"] == true;
            body=body.child(p.heading("Git Sync")).child(p.help("Push the team workspace’s skills to a repository using your connection. Any member can change the destination. Sync stops if the member who set it up leaves the team."))
                .child(p.field("repo","Repository",s(&git["repo"]),cx))
                .child(p.help("Choose a repository or enter owner/name."));
            let repo = p.value("repo", cx);
            let host = git_provider(
                &git,
                &repo,
                p.choices.get("picked").map_or("", String::as_str),
                p.choices.get("provider").map_or("", String::as_str),
            );
            let matches = git_matches(&git, &repo);
            if !matches.is_empty() && !p.choices.get("picked").is_some_and(|v| v == &repo) {
                let mut menu = col()
                    .id("git-repositories")
                    .max_h(px(180.))
                    .overflow_y_scroll();
                for (name, provider) in matches.into_iter().take(50) {
                    menu = menu.child(p.action(
                        ui::forms::Action::Cancel,
                        false,
                        &format!("{provider} · {name}"),
                        cx,
                        move |p, _, cx| {
                            p.choices.insert("picked".into(), name.clone());
                            p.choices.insert("provider".into(), provider.clone());
                            p.fields["repo"].update(cx, |e, cx| e.set_value(&name, cx));
                        },
                    ));
                }
                body = body.child(menu);
            }
            body = body
                .child(p.field("branch", "Branch", s(&git["branch"]), cx))
                .child(p.help("The default is agentrq. Only the .agentrq folder is written."));
            let hosts = if repo.is_empty() {
                git_hosts(&git)
            } else {
                vec![host.as_str()]
            };
            for provider in hosts {
                let (message, label, url) = git_access(&git, provider, &repo);
                body = body.child(p.help(message));
                if url.starts_with("https://") {
                    body = body.child(p.button(label, cx, move |_, _, cx| cx.open_url(&url)))
                }
            }
            if enabled {
                body = body.child(p.help(format!(
                    "Pushing to {} on {}. {}",
                    s(&git["repo"]),
                    s(&git["branch"]),
                    s(&git["lastSyncedAt"])
                )));
                let url = s(&git["lastUrl"]).to_owned();
                if url.starts_with("https://") {
                    body = body.child(p.button(
                        &format!(
                            "Last commit {}",
                            s(&git["lastCommit"]).chars().take(7).collect::<String>()
                        ),
                        cx,
                        move |_, _, cx| cx.open_url(&url),
                    ))
                }
                if let Some(error) = git["lastError"].as_str().filter(|s| !s.is_empty()) {
                    body = body.child(line(error.to_owned(), 12., 18., 0xef4444))
                }
            }
            body=body.child(p.action(ui::forms::Action::Primary,repo.is_empty()||v<1,if enabled{"Save"}else{"Start syncing"},cx,move|p,_,cx|{
                let patch=json!({"version":v,"provider":host,"repo":p.value("repo",cx),"branch":p.value("branch",cx)});
                p.run(request!(r::put_teams_team_id_team_workspaces_team_workspace_id_git_sync(&p.segment(2),&p.segment(4),&Default::default()).json(&patch)),Page::saved,cx)
            }));
            if git["enabled"] == true {
                body = body.child(p.confirm_with(
                    "Stop syncing",
                    "stop",
                    "Stop syncing",
                    format!(
                        "Changes are no longer pushed to {}. The branch keeps what it has.",
                        s(&git["repo"])
                    ),
                    cx,
                    move |p, cx| {
                        p.run(
                            request!(
                                r::delete_teams_team_id_team_workspaces_team_workspace_id_git_sync(
                                    &team, &ws
                                )
                                .query("version", v)
                            ),
                            Page::saved,
                            cx,
                        )
                    },
                ))
            }
        }
        _ => {
            body=instructions(p,&data,cx);
            let Some(spaces) = p.read(
                "spaces",
                json!({"workspaces":[]}),
                request!(r::get_teams_team_id_workspaces(&team)),
                cx,
            ) else {
                return p.wait(cx);
            };
            let mut choices=vec![(String::new(),"Copy from a workspace…".into())];
            for w in list(&spaces["workspaces"]).iter().filter(|w|w["teamWorkspaceId"]==ws && s(&w["forkOfId"]).is_empty()){
                choices.push((s(&w["id"]).into(),copy_label(w)));
            }
            if choices.len()>1{
                let id=p.choices.get("from").cloned().unwrap_or_default();
                body=body.child(row().child(super::team_project::form_choice(p,"from","",choices,cx).max_w(px(320.)))
                    .child(p.action(ui::forms::Action::Cancel,id.is_empty(),"Copy",cx,move|p,_,cx|{
                        let patch=json!({"version":v,"fromWorkspaceId":id});
                        p.run(request!(r::put_teams_team_id_team_workspaces_team_workspace_id(&p.segment(2),&p.segment(4),&Default::default()).json(&patch)),Page::saved,cx)
                    })));
            }
            body=body.child(row().justify_end().border_t_1().border_color(rgb(p.p.line)).pt(px(16.)).child(p.button("Save",cx,move|p,_,cx|{
                let patch=json!({"version":v,"mission":p.value("mission",cx),"selfLearningLoopNote":p.value("note",cx)});
                p.run(request!(r::put_teams_team_id_team_workspaces_team_workspace_id(&p.segment(2),&p.segment(4),&Default::default()).json(&patch)),Page::saved,cx)
            })));
        }
    }
    let subtitle = match s(&current["name"]) {
        "" => "Team workspace settings".to_owned(),
        name => format!("Team workspace settings · {name}"),
    };
    p.layout(s(&data["name"]), &subtitle, p.tabs(&tabs, tab, body, cx))
}
fn open_file(p: &mut Page, path: Option<String>, cx: &mut Ctx<Page>) {
    if p.edited("content", cx) || p.edited("path", cx) {
        p.choices.insert(
            "discard".into(),
            path.map_or_else(|| "back".into(), |s| format!("file:{s}")),
        );
        return;
    }
    p.fields.clear();
    match path {
        Some(path) => {
            p.choices.insert("path".into(), path);
        }
        None => {
            p.choices.clear();
            p.refresh()
        }
    }
}
// A reload must not replace the version behind a dirty editor until the
// user has actually confirmed discarding it.
pub(super) fn reload_file(p: &mut Page, cx: &mut Ctx<Page>) {
    if p.edited("content", cx) || p.edited("path", cx) {
        p.choices.insert("discard".into(), "reload".into());
        return;
    }
    p.fields.clear();
    p.reload_team();
}

fn discard(p: &mut Page, target: &str, cx: &mut Ctx<Page>) {
    p.choices.remove("discard");
    p.fields.clear();
    if target == "reload" {
        reload_file(p, cx);
    } else {
        open_file(p, target.strip_prefix("file:").map(str::to_string), cx)
    }
}

// A confirmation overlays the current editor. Changing Page mode would reset
// all fields, even when the user cancels or the server refuses the delete.
fn delete_button(p: &Page, path: &str, cx: &Ctx<Page>) -> View {
    let label = if path.is_empty() {
        "Delete skill"
    } else {
        "Delete file"
    };
    let path = path.to_owned();
    p.action(
        ui::forms::Action::QuietDanger,
        false,
        label,
        cx,
        move |p, _, _| {
            p.choices.insert("skill-delete".into(), path.clone());
        },
    )
}

fn file_deleted(p: &mut Page, skill: &str, path: &str, reply: Value) {
    p.choices.remove("skill-delete");
    if p.choices.get("path").is_some_and(|current| current == path) {
        p.choices.remove("path");
        p.fields.clear();
    }
    let data = p.data.as_object_mut().unwrap();
    data.remove(&format!("file-{skill}-{path}"));
    let key = format!("skill-{skill}");
    if reply["skill"].is_object() {
        data.insert(key, reply);
    } else {
        data.remove(&key);
    }
    p.message = format!("Deleted {path}");
}

fn deletion(p: &Page, skill: &str, name: &str, cx: &Ctx<Page>) {
    use ui::confirmation::{Confirmation, Variant};
    let Some(path) = p.choices.get("skill-delete").cloned() else {
        return;
    };
    let (title, message) = team_skill_delete_prompt(name, &path);
    let skill = skill.to_owned();
    let prompt = Confirmation::new(Variant::Danger, title, p.p, p.tight);
    let body = prompt.prompt(message, "Delete", p.busy, cx, super::account_delete::dismiss, move |p, cx| {
        if p.busy || p.choices.get("skill-delete") != Some(&path) || p.choices.get("skill") != Some(&skill) {
            return;
        }
        if path.is_empty() {
            p.run(request!(r::delete_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id(
                &p.segment(2), &p.segment(4), &skill
            )), done, cx);
        } else {
            let (skill,path) = (skill.clone(),path.clone());
            p.run(request!(r::delete_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(
                &p.segment(2), &p.segment(4), &skill, &path
            )), move |p, reply, _| file_deleted(p, &skill, &path, reply), cx);
        }
    });
    p.question.set(Some((title, body)));
}

fn skills(p: &mut Page, team: &str, ws: &str, cx: &mut Ctx<Page>) -> View {
    let mut b = col().gap(px(12.));
    if let Some(target) = p.choices.get("discard").cloned() {
        use ui::{
            confirmation::{Confirmation, Variant},
            forms::Action,
        };
        let prompt = Confirmation::new(Variant::Danger, "Discard changes?", p.p, p.tight);
        let footer = prompt
            .footer()
            .child(
                p.action(Action::Cancel, false, "Keep editing", cx, |p, _, _| {
                    p.choices.remove("discard");
                }),
            )
            .child(p.action(
                Action::Danger,
                false,
                "Discard changes",
                cx,
                move |p, _, cx| discard(p, &target, cx),
            ));
        p.question.set(Some((
            "Discard changes?",
            prompt.render(
                "Your changes to the current file have not been saved.",
                footer,
                cx.listener(|p, _, _, cx| {
                    p.choices.remove("discard");
                    cx.notify()
                }),
            ),
        )));
    }
    if let Some(skill) = p.choices.get("skill").cloned() {
        let Some(data) = p.read(
            &format!("skill-{skill}"),
            json!({"skill":{"name":"review","files":[{"path":"SKILL.md"}]}}),
            request!(
                r::get_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id(
                    team, ws, &skill
                )
            ),
            cx,
        ) else {
            return p.wait(cx);
        };
        b = b
            .child(p.button("Back", cx, |p, _, cx| open_file(p, None, cx)))
            .child(p.heading(s(&data["skill"]["name"]).to_owned()));
        deletion(p, &skill, s(&data["skill"]["name"]), cx);
        for f in list(&data["skill"]["files"]) {
            let path = s(&f["path"]);
            let open = path.to_owned();
            b = b.child(
                row()
                    .child(p.button(path, cx, move |p, _, cx| {
                        open_file(p, Some(open.clone()), cx)
                    }))
                    .when(!path.is_empty() && path != "SKILL.md", |d| {
                        d.child(delete_button(p, path, cx))
                    }),
            );
        }
        b = b.child(p.button("Add file", cx, |p, _, cx| {
            open_file(p, Some(String::new()), cx)
        }));
        if let Some(path) = p.choices.get("path").cloned() {
            let file = if path.is_empty() {
                Value::Null
            } else {
                let Some(file)=p.read(&format!("file-{skill}-{path}"),json!({"file":{"content":"# Review"}}),request!(r::get_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(team,ws,&skill,&path)),cx)else{return p.wait(cx)};
                file["file"].clone()
            };
            let skill = skill.clone();
            // A file keeps its path: another one here would write a second file.
            let new = path.is_empty();
            b = b
                .child(if new {
                    p.field("path", "File path", "", cx)
                } else {
                    p.heading(path.clone())
                })
                .child(p.input(
                    "content",
                    "Contents",
                    s(&file["content"]),
                    ui::editor::Mode::TextArea(16),
                    cx,
                ));
            let changed = new || p.edited("content", cx);
            b = b.child(
                row()
                    .child(p.button("Cancel", cx, |p, _, cx| open_file(p, None, cx)))
                    .child(p.button("Reload", cx, |p, _, cx| {
                        reload_file(p,cx)
                    }))
                    .child(p.action(
                        ui::forms::Action::Primary,
                        !changed,
                        "Save",
                        cx,
                        move |p, _, cx| {
                            let path = if new {
                                let Some(path) = p.required("path", cx) else {
                                    return;
                                };
                                path
                            } else {
                                path.clone()
                            };
                            let mut body = json!({"content":p.fields["content"].read(cx).value()});
                            if file["path"] == path {
                                body["version"] = file["version"].clone()
                            }
                            p.run(request!(r::put_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(&p.segment(2),&p.segment(4),&skill,&path,&Default::default()).json(&body)),done,cx)
                        },
                    )),
            );
        }
        return b.child(delete_button(p, "", cx));
    }
    let Some(data) = p.read(
        "skills",
        json!({"skills":[{"name":"review","id":"review"}]}),
        request!(r::get_teams_team_id_team_workspaces_team_workspace_id_skills(team, ws)),
        cx,
    ) else {
        return p.wait(cx);
    };
    b=b.child(p.heading(format!("Team skills · {}",list(&data["skills"]).len()))).child(p.help("Everyone in this team can read and change these skills. Each workspace chooses which ones its agents use."));
    if list(&data["skills"]).is_empty() {
        b = b.child(p.help("No skills yet."))
    }
    for item in list(&data["skills"]) {
        let id = s(&item["id"]).to_owned();
        let files = item["fileCount"].as_u64().unwrap_or_default();
        let size = item["totalBytes"].as_u64().unwrap_or_default();
        b = b.child(
            col()
                .gap(px(6.))
                .py(px(12.))
                .border_t_1()
                .border_color(gpui::rgb(p.p.line))
                .child(
                    row()
                        .justify_between()
                        .child(p.button(s(&item["name"]), cx, move |p, _, _| {
                            p.set_mode("");
                            p.choices.insert("skill".into(), id.clone());
                            p.choices.insert("path".into(), "SKILL.md".into());
                        }))
                        .child(p.help(format!(
                            "{files} {} · {size} bytes",
                            if files == 1 { "file" } else { "files" }
                        ))),
                )
                .child(p.help(s(&item["description"]).to_owned())),
        )
    }
    b = b.child(
        row()
            .child(p.choose("New skill", "create", cx))
            .child(p.choose("Import", "import", cx)),
    );
    match p.mode.as_str() {
        "create" => b
            .child(p.area("content", "SKILL.md", "", cx))
            .child(p.button("Create", cx, |p, _, cx| {
                p.run(
                    request!(
                        r::post_teams_team_id_team_workspaces_team_workspace_id_skills(
                            &p.segment(2),
                            &p.segment(4),
                            &Default::default()
                        )
                        .json(&json!({"content":p.value("content",cx)}))
                    ),
                    done,
                    cx,
                )
            }))
            .child(p.choose("Cancel", "", cx)),
        "import" => b.child(import_skills(p, cx)),
        _ => b,
    }
}
fn candidate_paths(report: &Value, enabled: impl Fn(&str, bool) -> bool) -> Vec<String> {
    list(&report["candidates"])
        .iter()
        .filter(|v| s(&v["reason"]).is_empty())
        .map(|v| s(&v["path"]))
        .filter(|path| enabled(path, report["tooLarge"] != true))
        .map(str::to_owned)
        .collect()
}

fn import_skills(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    let new = !p.fields.contains_key("url");
    let mut body = col()
        .gap(px(8.))
        .child(p.field("url", "Import from GitHub or GitLab", "", cx));
    if new {
        cx.subscribe(&p.fields["url"], |p, _, event, cx| {
            if matches!(event, ui::editor::EditorEvent::Changed) {
                p.data["skillDiscovery"] = Value::Null;
                p.choices.retain(|k, _| !k.starts_with("candidate:"));
                cx.notify();
            }
        })
        .detach();
    }
    p.fields["url"].update(cx, |e, _| {
        e.placeholder = Some("https://github.com/obra/superpowers")
    });
    let url = p.value("url", cx);
    let report = &p.data["skillDiscovery"];
    let choosing = report["url"] == url && !list(&report["candidates"]).is_empty();
    let mut selection = Vec::new();
    if choosing {
        let repo = s(&report["sourceRepo"]);
        body = body.child(p.heading(if report["tooLarge"] == true {
            format!("{repo} is too large to import whole. Choose the skills to import:")
        } else {
            format!("Choose the skills to import from {repo}:")
        }));
        let paths = candidate_paths(report, |_, _| true);
        selection = candidate_paths(report, |path, default| {
            p.checked(&format!("candidate:{path}"), default)
        });
        let all = !paths.is_empty() && paths.len() == selection.len();
        body = body.child(p.action(
            ui::forms::Action::Primary,
            paths.is_empty(),
            &format!("All · {} of {} on", selection.len(), paths.len()),
            cx,
            move |p, _, _| {
                for path in &paths {
                    p.choices
                        .insert(format!("candidate:{path}"), (!all).to_string());
                }
            },
        ));
        for v in list(&report["candidates"]) {
            let path = s(&v["path"]);
            let key = format!("candidate:{path}");
            let reason = s(&v["reason"]);
            body = if reason.is_empty() {
                body.child(p.toggle(&key, path, p.checked(&key, report["tooLarge"] != true), cx))
            } else {
                body.child(p.help(format!("{path} — {reason}")))
            };
        }
        body = body.child(p.toggle(
            "overwrite",
            "Overwrite team skills of the same name",
            p.checked("overwrite", false),
            cx,
        ));
    }
    let label = if choosing {
        if p.busy {
            "Importing…".into()
        } else {
            format!("Import {}", selection.len())
        }
    } else if p.busy {
        "Discovering…".into()
    } else {
        "Discover".into()
    };
    body.child(row().child(p.choose("Cancel", "", cx)).child(p.action(
        ui::forms::Action::Primary,
        url.is_empty() || (choosing && selection.is_empty()),
        &label,
        cx,
        move |p, _, cx| {
            if p.value("url", cx) != url {
                return;
            }
            let mut payload =
                json!({"url":url,"overwrite":choosing && p.checked("overwrite",false)});
            if choosing {
                if selection.is_empty() {
                    return;
                }
                payload["skills"] = json!(selection);
            } else {
                payload["list"] = json!(true);
            }
            let url = url.clone();
            p.run(
                request!(
                    r::post_teams_team_id_team_workspaces_team_workspace_id_skills_import(
                        &p.segment(2),
                        &p.segment(4),
                        &Default::default()
                    )
                    .json(&payload)
                ),
                move |p, mut v, cx| {
                    if list(&v["candidates"]).is_empty() {
                        let mut msg = format!(
                            "Imported {} from {}",
                            list(&v["imported"]).len(),
                            s(&v["sourceRepo"])
                        );
                        for skip in list(&v["skipped"]) {
                            msg.push_str(&format!(
                                "\n{} — {}",
                                s(&skip["path"]),
                                s(&skip["reason"])
                            ));
                        }
                        done(p, v, cx);
                        p.message = msg;
                    } else {
                        p.choices.retain(|k, _| !k.starts_with("candidate:"));
                        v["url"] = json!(url);
                        p.data["skillDiscovery"] = v;
                    }
                },
                cx,
            )
        },
    )))
}

#[test]
fn rejected_skills_stay_off_even_when_selecting_all() {
    let mut report = json!({"candidates":[{"path":"a"},{"path":"b","reason":"invalid"}]});
    assert_eq!(candidate_paths(&report, |_, initial| initial), ["a"]);
    report["tooLarge"] = json!(true);
    assert!(candidate_paths(&report, |_, initial| initial).is_empty());
    assert_eq!(candidate_paths(&report, |_, _| true), ["a"]);
}

fn done(p: &mut Page, _: Value, _: &mut Ctx<Page>) {
    p.choices.clear();
    p.refresh()
}

fn copy_label(w: &Value) -> String {
    let name = s(&w["name"]);
    match s(&w["owner"]["name"]) {
        "" => name.to_owned(),
        owner => format!("{owner}'s {name}"),
    }
}
#[test]
fn distinguish_instructions_with_the_same_shared_name() {
    assert_eq!(
        copy_label(&json!({"name":"Design","owner":{"name":"Ada"}})),
        "Ada's Design"
    );
    assert_eq!(copy_label(&json!({"name":"Design"})), "Design");
}

#[gpui::test]
fn skill_delete_only_closes_the_deleted_file(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let page = cx.new(|_| {
        Page::new(
            gpui::WeakEntity::new_invalid(),
            render,
            "/teams/t/team-workspaces/w/settings?tab=skills",
            "test",
            false,
            false,
        )
    });
    page.update(cx, |p, cx| {
        p.data = json!({"file-s-notes":{"file":{"content":"old"}}});
        p.choices.insert("skill".into(), "s".into());
        p.choices.insert("path".into(), "notes".into());
        p.area("content", "Contents", "old", cx);
        p.fields["content"].update(cx, |e, cx| e.set_value("draft", cx));
        reload_file(p, cx);
        assert_eq!(p.choices["discard"], "reload");
        super::account_delete::dismiss(p, cx);
        assert_eq!(p.data["file-s-notes"]["file"]["content"], "old");
        assert_eq!(p.value("content", cx), "draft");
        for path in ["", "notes", "other"] {
            p.choices.insert("skill-delete".into(), path.into());
            deletion(p, "s", "review", cx);
            let title = p.question.take().unwrap().0;
            assert_eq!(
                title,
                if path.is_empty() {
                    "Delete team skill"
                } else {
                    "Delete file"
                }
            );
            super::account_delete::dismiss(p, cx);
            assert!(!p.choices.contains_key("skill-delete"));
            assert_eq!(p.value("content", cx), "draft");
        }
        file_deleted(p, "s", "other", json!({"skill":{"name":"review"}}));
        assert_eq!(p.data["skill-s"]["skill"]["name"], "review");
        assert!(p.edited("content", cx));
        assert_eq!(p.value("content", cx), "draft");
        file_deleted(p, "s", "notes", Value::Null);
        assert!(!p.choices.contains_key("path"));
        assert_eq!(p.choices["skill"], "s");
        assert!(p.fields.is_empty());
        assert!(p.data.get("file-s-notes").is_none());
        assert!(p.data.get("skill-s").is_none());
        p.choices.insert("path".into(), "SKILL.md".into());
        p.area("content", "Contents", "old", cx);
        p.fields["content"].update(cx, |e, cx| e.set_value("draft", cx));
        open_file(p, Some("next".into()), cx);
        assert_eq!(p.choices["discard"], "file:next");
        discard(p, "file:next", cx);
        assert_eq!(p.choices["path"], "next");
        p.data["file-s-next"] = json!({"file":{"version":2}});
        discard(p, "reload", cx);
        assert_eq!(p.choices["path"], "next");
        assert!(p.data.get("file-s-next").is_none());
    });
}

#[test]
fn deletion_identifies_the_file_or_the_whole_team() {
    assert_eq!(
        team_skill_delete_prompt("review", "notes.md"),
        ("Delete file", "Deletes notes.md from review.".into())
    );
    assert_eq!(
        team_skill_delete_prompt("review", ""),
        (
            "Delete team skill",
            "Deletes review for every workspace in the team.".into()
        )
    );
    assert_eq!(
        team_skill_delete_prompt("", "a").1,
        "Deletes a from the skill."
    );
    assert_eq!(
        team_skill_delete_prompt("", "").1,
        "Deletes it for every workspace in the team."
    );
}
