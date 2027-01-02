// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV017 · Shared agent instructions, skills, and repository sync.
use super::account::*;
use super::{missions::GROUPS, team_projects::control, team_skill_controls as team_ui};
use gpui::{FontWeight, rgb};

fn sync_time(raw: &str, clock24: bool) -> String {
    let stamp = super::team_issue::moment(raw, clock24);
    if stamp.is_empty() {
        String::new()
    } else {
        format!("Last sync {stamp}.")
    }
}
#[test]
fn git_sync_hides_invalid_timestamps() {
    assert!(sync_time("", false).is_empty());
    assert!(sync_time("2025-01-10T08:12:00Z", true).starts_with("Last sync Jan "));
}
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
        let value = s(&data[if key == "note" {
            "selfLearningLoopNote"
        } else {
            key
        }]);
        let (field, conflict) =
            p.input_editor(key, title, value, ui::editor::Mode::TextArea(rows), cx);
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
                .child(field.clone())
                .map(|d| ui::editor::Frame(d, field, ui::editor::Feedback::Field(p.dark))),
        );
        out = out
            .child(group)
            .children(conflict.then(|| p.server_value(value)));
    }
    out.child(col().gap(px(8.)).mt(px(-12.)).child(p.help("Guidance for the agent to optimize its strategy over time."))
        .child(p.help(format!("Every workspace shared into {} gives its agent these in place of its own, unless its share keeps its own.",s(&data["name"])))))
}

pub(super) fn render(p: &mut Page, cx: &mut Ctx<Page>) -> View {
    settings(p, cx).unwrap_or_else(|| {
        let data = &p.data["detail"];
        if data.is_null() {
            return p.wait(cx);
        }
        let tabs = tabs(&p.data["github"], &p.data["gitlab"]);
        layout(
            p,
            &p.data["team"],
            data,
            &tabs,
            &p.query("tab"),
            p.wait(cx),
            cx,
        )
    })
}

fn settings(p: &mut Page, cx: &mut Ctx<Page>) -> Option<View> {
    let (team, ws) = (p.segment(2), p.segment(4));
    // Text and Git writes use the team's version, not the workspace timestamp.
    let current = p.read(
        "team",
        json!({"version":1}),
        request!(r::get_teams_team_id(&team)),
        cx,
    )?;
    let data = p.read(
        "detail",
        json!({"name":"Studio","mission":"Design and ship the new dashboard.","version":1}),
        request!(r::get_teams_team_id_team_workspaces_team_workspace_id(
            &team, &ws
        )),
        cx,
    )?;
    let gh = p.read(
        "github",
        json!({"enabled":true}),
        request!(r::get_github()),
        cx,
    )?;
    let gl = p.read("gitlab", json!({}), request!(r::get_gitlab()), cx)?;
    let tabs = tabs(&gh, &gl);
    let selected = p.query("tab");
    let tab = tabs
        .iter()
        .find(|t| t.0 == selected)
        .map_or("general", |t| t.0);
    let v = current["version"].as_i64().unwrap_or_default();
    let mut body = col().gap(px(16.));
    match tab {
        "skills" => body = body.gap(px(20.)).child(introduction(p,"Skills","The skills this team workspace owns. Any member changes them, and every workspace shared into it gets them unless its owner opts it out.")).child(skills(p,&team,&ws,cx)),
        "git" => {
            use crate::shell::{git_access, git_hosts, git_matches, git_provider};
            let mut git = p.read(
                "sync",
                json!({"provider":"github","repo":"studio/design"}),
                request!(
                    r::get_teams_team_id_team_workspaces_team_workspace_id_git_sync(&team, &ws)
                        .query("repositories", true)
                ),
                cx,
            )?;
            git["github"] = gh;
            git["gitlab"] = gl;
            let enabled = git["enabled"] == true;
            body=body.child(introduction(p,"Git Sync","Push this team workspace's skills to a branch of a repository, with your own connection. Any member can change it, and it stops pushing if the member who set it leaves the team. Every change to the skills is committed to its .agentrq/ folder within seconds, with a plugin.json that skill import reads."))
                .when(!enabled,|d|d.child(col().gap(px(4.)).p(px(12.)).rounded(px(4.)).border_1().border_color(rgb(p.p.line))
                    .children(["Connect GitHub or GitLab below, so AgentRQ can push for you.","Choose the repository. Click the Repository field to see the ones your connections can reach, or type to search them.","Name a branch if you like. The default is agentrq.","Choose Start syncing."].into_iter().enumerate().map(|(i,step)|line(format!("{}. {step}",i+1),11.,16.5,p.p.button)))))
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
                for (name, provider) in matches {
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
                    body = body.child(p.button(label, cx, move |_, _, cx| system::open::url(cx, &url)))
                }
            }
            if enabled {
                body = body.child(p.help(format!(
                    "Pushing to {} on {}. {}",
                    s(&git["repo"]),
                    s(&git["branch"]),
                    sync_time(s(&git["lastSyncedAt"]),cx.try_global::<crate::shell::AccountClock>().is_some_and(|clock|clock.0))
                )));
                let url = s(&git["lastUrl"]).to_owned();
                if url.starts_with("https://") {
                    body = body.child(p.button(
                        &format!(
                            "Last commit {}",
                            s(&git["lastCommit"]).chars().take(7).collect::<String>()
                        ),
                        cx,
                        move |_, _, cx| system::open::url(cx, &url),
                    ))
                }
                if let Some(error) = git["lastError"].as_str().filter(|s| !s.is_empty()) {
                    body = body.child(line(format!("The last push failed. {error}"), 12., 18., 0xef4444))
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
            let spaces = p.read(
                "spaces",
                json!({"workspaces":[]}),
                request!(r::get_teams_team_id_workspaces(&team)),
                cx,
            )?;
            let mut choices=vec![(String::new(),"Copy from a workspace…".into())];
            for w in list(&spaces["workspaces"]).iter().filter(|w|w["teamWorkspaceId"]==ws && s(&w["forkOfId"]).is_empty()){
                choices.push((s(&w["id"]).into(),copy_label(w)));
            }
            if choices.len()>1{
                let id=p.choices.get("from").cloned().unwrap_or_default();
                body=body.child(row().child(super::team_project::form_choice(p,"from","",choices,cx).max_w(px(320.)))
                    .child(p.action(ui::forms::Action::Cancel,id.is_empty(),"Copy",cx,move|p,_,cx|{
                        let patch=json!({"version":v,"fromWorkspaceId":id});
                        save_instructions(p, &patch, cx)
                    })));
            }
            body=body.child(row().justify_end().border_t_1().border_color(rgb(p.p.line)).pt(px(16.)).child(p.button("Save",cx,move|p,_,cx|{
                let patch=json!({"version":v,"mission":p.value("mission",cx),"selfLearningLoopNote":p.value("note",cx)});
                save_instructions(p, &patch, cx)
            })));
        }
    }
    Some(layout(p, &current, &data, &tabs, tab, body, cx))
}
fn tabs(gh: &Value, gl: &Value) -> Vec<(&'static str, &'static str)> {
    let mut tabs = vec![("general", "General"), ("skills", "Skills")];
    if gh["enabled"] == true || gl["enabled"] == true {
        tabs.push(("git", "Git Sync"))
    }
    tabs
}
fn layout(
    p: &Page,
    current: &Value,
    data: &Value,
    tabs: &[(&str, &str)],
    tab: &str,
    body: View,
    cx: &Ctx<Page>,
) -> View {
    let subtitle = match s(&current["name"]) {
        "" => "Team workspace settings".to_owned(),
        name => format!("Team workspace settings · {name}"),
    };
    p.layout(s(&data["name"]), &subtitle, p.tabs(tabs, tab, body, cx))
}
fn save_instructions(p: &mut Page, patch: &Value, cx: &mut Ctx<Page>) {
    let req = r::put_teams_team_id_team_workspaces_team_workspace_id(
        &p.segment(2),
        &p.segment(4),
        &Default::default(),
    );
    p.run(request!(req.json(patch)), Page::saved, cx)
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
    p.invalidate(&format!("file-{skill}-{path}"));
    let key = format!("skill-{skill}");
    if reply["skill"].is_object() {
        p.data[key] = reply;
    } else {
        p.invalidate(&key);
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
            let (_, conflict) = p.input_editor(
                "content",
                "Contents",
                s(&file["content"]),
                ui::editor::Mode::TextArea(16),
                cx,
            );
            b = b
                .child(if new {
                    p.field("path", "File path", "", cx)
                } else {
                    p.heading(path.clone())
                })
                .child(team_ui::field(p.fields["content"].clone(), 16, p.p, cx).flex_none())
                .children(conflict.then(|| p.server_value(s(&file["content"]))));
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
    let toggle = control(p, "team-new-skill", "New skill", cx, |p, _| {
        p.set_mode(if p.mode == "create" { "" } else { "create" });
    });
    b = b
        .gap(px(20.))
        .child(row().child(team_ui::primary(toggle, "New skill", p.p)));
    b = match p.mode.as_str() {
        "create" => {
            let (editor, _) = p.input_editor(
                "content",
                "SKILL.md",
                team_ui::TEMPLATE,
                ui::editor::Mode::TextArea(12),
                cx,
            );
            let disabled = editor.read(cx).value().trim().is_empty();
            let create = p.action(
                ui::forms::Action::Primary,
                disabled,
                if p.busy { "Creating…" } else { "Create" },
                cx,
                |p, _, cx| {
                    p.run(
                        request!(
                            r::post_teams_team_id_team_workspaces_team_workspace_id_skills(
                                &p.segment(2),
                                &p.segment(4),
                                &Default::default()
                            )
                            .json(&json!({"content":p.fields["content"].read(cx).value()}))
                        ),
                        |p, data, cx| {
                            done(p, Value::Null, cx);
                            if let Some(id) = data["skill"]["id"].as_str() {
                                p.choices.insert("skill".into(), id.into());
                                p.choices.insert("path".into(), "SKILL.md".into());
                            }
                        },
                        cx,
                    )
                },
            );
            b.child(
                col()
                    .gap(px(8.))
                    .child(ui::rows::tracked(
                        "SKILL.MD",
                        9.,
                        0.9,
                        p.p.muted,
                        FontWeight::BLACK,
                    ))
                    .child(team_ui::field(editor, 12, p.p, cx).flex_none())
                    .child(line(team_ui::FRONTMATTER, 10., 15., p.p.quiet))
                    .child(
                        row()
                            .justify_end()
                            .child(p.choose("Cancel", "", cx))
                            .child(create),
                    ),
            )
        }
        _ => b,
    };
    b = b.child(import_skills(p, cx));
    if list(&data["skills"]).is_empty() {
        return b.child(team_ui::empty(false, p.p));
    }
    let mut entries = col().border_t_1().border_color(rgb(p.p.line));
    for item in list(&data["skills"]) {
        let id = s(&item["id"]).to_owned();
        let open = control(
            p,
            format!("open-{id}"),
            s(&item["name"]),
            cx,
            move |p, _| {
                p.set_mode("");
                p.choices.insert("skill".into(), id.clone());
                p.choices.insert("path".into(), "SKILL.md".into());
            },
        );
        entries = entries.child(team_ui::entry(open, item, p.p));
    }
    b.child(entries)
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
    p.field("url", "Import from GitHub or GitLab", "", cx);
    let mut body = col().gap(px(8.));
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
    let input = team_ui::field(p.fields["url"].clone(), 1, p.p, cx);
    let url = p.value("url", cx);
    let report = &p.data["skillDiscovery"];
    let choosing = report["url"] == url && !list(&report["candidates"]).is_empty();
    let checkbox = |key: String, label: &str, on: bool| {
        ui::forms::Toggle::CheckBox.render(
            key.clone(),
            label,
            on,
            p.p,
            cx.processor(move |p, next: bool, _, cx| {
                p.choices.insert(key.clone(), next.to_string());
                cx.notify();
            }),
        )
    };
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
        body = body.child(ui::forms::Toggle::CheckBox.render(
            "all-team-skills",
            &format!("All · {} of {} on", selection.len(), paths.len()),
            all,
            p.p,
            cx.processor(move |p, next: bool, _, cx| {
                for path in &paths {
                    p.choices
                        .insert(format!("candidate:{path}"), next.to_string());
                }
                cx.notify();
            }),
        ));
        let mut candidates = list(&report["candidates"]).iter().collect::<Vec<_>>();
        candidates.sort_by_key(|v| s(&v["path"]));
        for v in candidates {
            let path = s(&v["path"]);
            let key = format!("candidate:{path}");
            let reason = s(&v["reason"]);
            body = if reason.is_empty() {
                let on = p.checked(&key, report["tooLarge"] != true);
                body.child(
                    row()
                        .child(checkbox(key, path, on))
                        .when_some(v["totalBytes"].as_u64(), |d, n| {
                            d.child(p.help(format!("{n} bytes")))
                        }),
                )
            } else {
                body.child(p.help(format!("{path} — {reason}")))
            };
        }
        body = body.child(checkbox(
            "overwrite".into(),
            "Overwrite team skills of the same name",
            p.checked("overwrite", false),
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
    let has_url = !url.is_empty();
    let invalid = team_ui::import_error(&url, s(&p.data["gitlab"]["host"]));
    let disabled = invalid.is_some() || p.busy || (choosing && selection.is_empty());
    let submit = control(p, "discover-skill", label.clone(), cx, move |p, cx| {
        if disabled || url.trim().is_empty() {
            return;
        }
        if p.value("url", cx) != url {
            return;
        }
        let mut payload = json!({"url":url,"overwrite":choosing && p.checked("overwrite",false)});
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
                        msg.push_str(&format!("\n{} — {}", s(&skip["path"]), s(&skip["reason"])));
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
    })
    .bg(rgb(p.p.accent))
    .justify_center()
    .h(px(36.))
    .min_w(px(85.))
    .px(px(12.))
    .child(line(label, 10., 15., p.p.stage).font_weight(FontWeight::SEMIBOLD));
    let mut input_row = row().gap(px(8.)).child(input);
    if choosing {
        body = body.child(row().child(submit));
    } else {
        input_row = input_row.child(submit);
    }
    let form = col()
        .gap(px(6.))
        .child(
            line("Import from GitHub or GitLab", 12., 16., p.p.button)
                .font_weight(FontWeight::BOLD),
        )
        .child(input_row)
        .child(line(
            "A repository, or one folder of it. Its skills are listed for you to choose from.",
            11.,
            16.5,
            p.p.quiet,
        ));
    let mut form = form.when(has_url, |d| {
        d.when_some(invalid, |d, msg| d.child(line(msg, 11., 16., 0xdc2626)))
    });
    for (host, field, label) in [
        ("github", "installUrl", "Connect GitHub"),
        ("gitlab", "authorizeUrl", "Connect GitLab"),
    ] {
        let conn = &p.data[host];
        let url = s(&conn[field]).to_owned();
        if conn["enabled"] == true
            && url.starts_with("https://")
            && (host != "gitlab" || s(&conn["username"]).is_empty())
        {
            let label = if host == "github" && !list(&conn["installations"]).is_empty() {
                "Manage on GitHub"
            } else {
                label
            };
            form = form.child(row().child(p.action(
                ui::forms::Action::Secondary,
                false,
                label,
                cx,
                move |_, _, cx| system::open::url(cx, &url),
            )));
        }
    }
    form.when(choosing, |d| d.child(body))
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
