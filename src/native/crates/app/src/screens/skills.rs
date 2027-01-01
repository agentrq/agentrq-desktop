// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! AV011 and workspace Settings → Skills.
use super::*;
use crate::screens::team_skill_controls as team_ui;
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
fn from_dir(dir: &str, rel: &str) -> Option<String> {
    let mut stack = vec![];
    for part in dir.split('/').chain(rel.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                stack.pop()?;
            }
            _ if part.starts_with('.') || part.contains(['\\', '\0']) => return None,
            _ => stack.push(part),
        }
    }
    (!stack.is_empty()).then(|| stack.join("/"))
}
fn skill_uri(href: &str) -> Option<(String, String)> {
    let (prefix, path) = href.trim().split_once(':')?;
    if !prefix.eq_ignore_ascii_case("skill") {
        return None;
    }
    let root = path
        .strip_prefix("//")
        .or_else(|| path.strip_prefix('/'))
        .unwrap_or(path);
    let (name, tail) = root.split_once('/').unwrap_or((root, ""));
    if !name
        .split('-')
        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        return None;
    }
    Some((
        name.to_ascii_lowercase(),
        if tail.trim_matches('/').is_empty() {
            "SKILL.md".into()
        } else {
            from_dir("", tail)?
        },
    ))
}
fn local_link(raw: &str, inline: bool, skill: &str, file: &str, files: &[Value]) -> Option<String> {
    let raw = raw.trim();
    let dir = file.rsplit_once('/').map_or("", |pair| pair.0);
    let path = if inline {
        if raw.contains(char::is_whitespace) {
            return None;
        }
        let mut choices = vec![];
        if let Some((name, path)) = skill_uri(raw) {
            if name != skill {
                return None;
            }
            choices.push(Some(path));
        } else if !raw.contains(':') {
            choices.extend([from_dir(dir, raw), from_dir("", raw)]);
            if let Some((_, tail)) = format!("/{raw}").rsplit_once(&format!("/{skill}/")) {
                choices.push(from_dir("", tail))
            }
        }
        choices
            .into_iter()
            .flatten()
            .find(|path| files.iter().any(|f| f["path"] == *path))?
    } else {
        if raw.is_empty() || raw.starts_with(['/', '#']) || raw.contains(':') {
            return None;
        }
        let rel = raw.split(['?', '#']).next()?;
        let rel = decode(&rel.replace('+', "%2B"));
        if rel.contains('%') && !raw.to_ascii_lowercase().contains("%25") {
            return None;
        }
        from_dir(dir, &rel)?
    };
    Some(format!("skill://{skill}/{path}"))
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
fn tree(files: &[Value], collapsed: &HashSet<String>) -> Vec<(String, Option<String>)> {
    use std::collections::BTreeMap;
    let mut rows = BTreeMap::new();
    for f in files {
        let path = string(f, "path");
        let mut sort = vec![];
        let mut hidden = false;
        for (end, _) in path.match_indices('/') {
            let dir = &path[..end];
            sort.push((1, dir.rsplit('/').next().unwrap().to_lowercase(), dir));
            rows.insert(sort.clone(), (dir.to_owned(), None));
            if collapsed.contains(dir) {
                hidden = true;
                break;
            }
        }
        if !hidden {
            sort.push((
                if path == "SKILL.md" { 0 } else { 2 },
                path.rsplit('/').next().unwrap().to_lowercase(),
                path,
            ));
            rows.insert(sort, (path.to_owned(), Some(size_label(&f["sizeBytes"]))));
        }
    }
    rows.into_values().collect()
}
#[test]
fn tree_links_and_sizes() {
    let files = json!([{"path":"z.txt"},{"path":"b/log.md"},{"path":"b/a/x"},{"path":"SKILL.md"}]);
    let files = files.as_array().unwrap();
    let paths = |set: HashSet<_>| {
        tree(files, &set)
            .into_iter()
            .map(|v| v.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        paths(Default::default()),
        ["SKILL.md", "b", "b/a", "b/a/x", "b/log.md", "z.txt"]
    );
    assert_eq!(
        paths(HashSet::from(["b".into()])),
        ["SKILL.md", "b", "z.txt"]
    );
    let link = |s, code| local_link(s, code, "review", "b/log.md", files);
    assert_eq!(
        link("../z.txt#here", false).as_deref(),
        Some("skill://review/z.txt")
    );
    assert_eq!(
        link("a%20b+v.md", false).as_deref(),
        Some("skill://review/b/a b+v.md")
    );
    for raw in [
        "../..",
        "%2E%2E/../oops",
        "/tmp",
        ".config",
        "%zz",
        "javascript:x",
        "#here",
    ] {
        assert!(link(raw, false).is_none())
    }
    for raw in [
        "a/x",
        "b/a/x",
        "skills/review/b/a/x",
        "skill://review/b/a/x",
    ] {
        assert_eq!(link(raw, true).as_deref(), Some("skill://review/b/a/x"))
    }
    assert!(link("not here", true).is_none());
    assert_eq!(
        skill_uri("skill:Other-skill"),
        Some(("other-skill".into(), "SKILL.md".into()))
    );
    assert!(skill_uri("skill://bad--name/file").is_none());
    assert_eq!(size_label(&json!(1)), "1 byte");
    assert_eq!(size_label(&json!(1536)), "1.5 KB");
    assert_eq!(
        source_label(
            &json!({"sourceType":"gitlab","sourceRepo":"org/r","sourceCommit":"012345678"})
        ),
        "GitLab org/r@0123456"
    )
}
fn open(t: &mut Desktop, ws: String, target: (String, String), push: bool, cx: &mut Cx) {
    let reader = &mut t.work.reader;
    reader.expanded = false;
    if push && reader.current.as_ref() == Some(&target) {
        return;
    }
    if let Some(old) = reader.current.replace(target.clone())
        && push
    {
        reader.history.push(old)
    }
    let scope = Scope {
        ws,
        name: target.0,
        file: target.1,
        ..Default::default()
    };
    reader.request = Rc::new(());
    let request = reader.request.clone();
    reader.loaded = None;
    reader.loading = !t.demo;
    if t.demo {
        reader.loaded = Some(demo(&scope));
        return;
    }
    boards::run(
        t.profile.clone(),
        cx,
        move |api| read(api, scope),
        move |t, res, _| {
            let reader = &mut t.work.reader;
            if Rc::ptr_eq(&reader.request, &request) {
                reader.loading = false;
                reader.loaded = Some(res.unwrap_or_else(|e| json!({"fileError":failure(e)})));
            }
        },
    )
}
fn viewer(
    t: &Desktop,
    s: &Scope,
    skill: &Value,
    base_data: &Value,
    p: Palette,
    cx: &mut Cx,
) -> Div {
    let reader = &t.work.reader;
    let (name, file) = reader.current.as_ref().unwrap();
    let small = t.work.narrow;
    let files = list(skill, "files");
    let tag = |s: &str| ui::rows::tracked(s, 9., 0.9, p.muted, FontWeight::BLACK);
    let mut nav = column()
        .gap(px(6.))
        .when(!small, |d| d.w(px(224.)).flex_none());
    if small {
        nav = nav.child(
            button("file-tree", "Files", p, cx, |t, _, _| {
                t.work.reader.expanded = !t.work.reader.expanded
            })
            .child(tag(&format!(
                "FILES ({}) {}",
                files.len(),
                if reader.expanded { "⌄" } else { "›" }
            ))),
        );
    } else {
        nav = nav.child(tag("FILES"))
    }
    if !small || reader.expanded {
        let mut rows = column()
            .id("skill-tree")
            .gap(px(1.))
            .when(small, |d| d.max_h(px(240.)).overflow_y_scroll());
        for (path, size) in tree(files, &reader.collapsed) {
            let depth = path.matches('/').count();
            let label = path.rsplit('/').next().unwrap().to_owned();
            let selected = name == &s.name && file == &path;
            let key = path.clone();
            let ws = s.ws.clone();
            let root = s.name.clone();
            let dir = size.is_none();
            let folded = reader.collapsed.contains(&path);
            let mut item = button(
                format!("file-{path}"),
                path.clone(),
                p,
                cx,
                move |t, _, cx| {
                    if dir {
                        let set = &mut t.work.reader.collapsed;
                        if !set.remove(&key) {
                            set.insert(key.clone());
                        }
                    } else {
                        open(t, ws.clone(), (root.clone(), key.clone()), true, cx)
                    }
                },
            )
            .w_full()
            .h(px(24.5))
            .flex_none()
            .rounded(px(2.))
            .gap(px(8.))
            .pl(px(8.
                + depth as f32 * 13.
                + if depth > 0 && !dir { 16. } else { 0. }))
            .pr(px(8.))
            .tooltip(ui::tooltip::title(path))
            .when(selected, |d| {
                d.bg(rgb(if t.dark { 0x27272a } else { 0xf3f4f6 }))
            });
            if dir {
                item = item.child(text(if folded { "›" } else { "⌄" }, 12., 16., p.quiet))
            }
            item = item.child(
                text(
                    if dir { format!("{label}/") } else { label },
                    11.,
                    16.5,
                    if selected { p.ink } else { p.quiet },
                )
                .font_family(ui::fonts::system_mono())
                .when(selected, |d| d.font_weight(FontWeight::BOLD))
                .flex_1()
                .min_w_0()
                .truncate(),
            );
            if let Some(size) = size {
                item = item.child(text(size, 9., 13.5, p.muted))
            }
            rows = rows.child(item)
        }
        nav = nav.child(rows)
    }
    let mut head = actions().gap(px(8.));
    if !reader.history.is_empty() {
        let ws = s.ws.clone();
        head = head.child(
            button("reader-back", "Back", p, cx, move |t, _, cx| {
                if let Some(dest) = t.work.reader.history.pop() {
                    open(t, ws.clone(), dest, false, cx)
                }
            })
            .child(tag("← BACK")),
        )
    }
    let mut parts = vec![name.as_str()];
    parts.extend(file.split('/'));
    let last = parts.pop().unwrap().to_string();
    head = head
        .child(
            text(format!("{} /", parts.join(" / ")), 10., 15., p.quiet)
                .font_family(ui::fonts::system_mono()),
        )
        .child(
            text(last, 10., 15., p.ink)
                .font_family(ui::fonts::system_mono())
                .font_weight(FontWeight::BOLD),
        )
        .child(div().flex_1());
    let data = reader.loaded.as_ref().unwrap_or(base_data);
    let current_files = list(&data["skill"], "files");
    if file == "SKILL.md"
        && let Some(n) = current_files
            .iter()
            .find(|f| f["path"] == *file)
            .and_then(|v| v["sizeBytes"].as_u64())
            .filter(|n| *n > 0)
    {
        head = head.child(tag(&format!("{}% OF THE 96 KB LIMIT", fullness(n))))
    }
    head = head.child(
        button("reader-raw", "Raw", p, cx, |t, _, _| {
            t.work.reader.raw = !t.work.reader.raw
        })
        .child(ui::rows::tracked(
            "RAW",
            8.,
            0.4,
            if reader.raw { p.button } else { p.muted },
            FontWeight::BLACK,
        )),
    );
    let mut body = column()
        .gap(px(12.))
        .min_w_0()
        .when(!small, |d| d.flex_1())
        .child(head);
    let content = string(&data["file"], "content");
    body = if reader.loading {
        body.child(hint("Loading…", p))
    } else if let Some(message) = data["fileError"].as_str() {
        body.child(text(message.to_owned(), 11., 16.5, 0xe7000b))
    } else if data["skill"].is_null() {
        body.child(text(
            format!("There is no skill called {name}."),
            11.,
            16.5,
            0xd97706,
        ))
    } else if !data["file"].is_object() {
        body.child(text(
            format!("There is no {file} in the skill {name}."),
            11.,
            16.5,
            0xd97706,
        ))
    } else if reader.raw
        || !matches!(
            file.rsplit('.')
                .next()
                .unwrap_or_default()
                .to_lowercase()
                .as_str(),
            "md" | "markdown"
        )
    {
        body.child(
            text(content.to_owned(), 12., 18., p.button)
                .font_family(ui::fonts::system_mono())
                .whitespace_normal(),
        )
    } else {
        let doc = content::Document::with_local_links(
            if file == "SKILL.md" {
                skill_body(content)
            } else {
                content
            },
            |v, code| local_link(v, code, name, file, current_files),
        );
        let desktop = cx.weak_entity();
        let ws = s.ws.clone();
        let mut view = content::View::new(
            p,
            Rc::new(move |action, _, cx| {
                if let content::Action::Link(path) = action {
                    if let Some(dest) = skill_uri(&path) {
                        let _ = desktop.update(cx, |t, cx| {
                            open(t, ws.clone(), dest, true, cx);
                            cx.notify()
                        });
                    } else if path.starts_with("http://") || path.starts_with("https://") {
                        cx.open_url(&path)
                    }
                }
            }),
            cx,
        );
        view.workspace_document = true;
        inline_image::install(&mut view, cx, vec![]);
        body.child(doc.view(&view))
    };
    div()
        .flex()
        .min_w_0()
        .pt(px(16.))
        .border_t_1()
        .border_color(rgb(p.line))
        .gap(px(if small { 16. } else { 24. }))
        .when(small, |d| d.flex_col())
        .child(nav)
        .child(body)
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
        t.work
            .reader
            .current
            .get_or_insert_with(|| (s.name.clone(), file.to_string()));
        return column()
            .gap(px(20.))
            .child(
                button("back-skills", "Skills", p, cx, {
                    let path = s.route("", "");
                    move |t, _, _| t.visit(path.clone())
                })
                .h(px(20.))
                .child(ui::rows::tracked(
                    "← SKILLS",
                    9.,
                    0.9,
                    p.quiet,
                    FontWeight::BLACK,
                )),
            )
            .child(access(t, s, skill, p, cx))
            .child(viewer(t, s, skill, data, p, cx).mt(px(-3.)));
    }
    let back = s.route("", "");
    let scope = s.clone();
    let (_, message) = crate::screens::account::team_skill_delete_prompt(string(skill, "name"), "");
    let skill_id = id.clone();
    let delete = warning(
        t,
        "confirm-remove-skill",
        "Delete skill",
        message,
        p,
        cx,
        move |t, cx| {
            let dest = scope.route("", "");
            t.save(
                call!(
                    r::delete_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id(
                        &scope.team,
                        &scope.ws,
                        &skill_id
                    )
                ),
                move |t, _, _| t.visit(dest),
                cx,
            )
        },
    );
    let mut files = column().border_t_1().border_color(rgb(p.line));
    for f in list(skill, "files") {
        let name = string(f, "path");
        let dest = s.route(&s.name, name);
        files = files.child(
            row()
                .gap(px(12.))
                .py(px(8.))
                .border_b_1()
                .border_color(rgb(p.line))
                .child(
                    button(
                        format!("file-{name}"),
                        name.to_owned(),
                        p,
                        cx,
                        move |t, _, _| t.visit(dest.clone()),
                    )
                    .min_w_0()
                    .flex_1()
                    .child(
                        text(name.to_owned(), 12., 16., p.ink)
                            .font_family(ui::fonts::system_mono())
                            .when(name == s.file, |d| d.font_weight(FontWeight::BOLD)),
                    ),
                )
                .child(text(size_label(&f["sizeBytes"]), 10., 15., p.muted)),
        );
    }
    d = column()
        .gap(px(16.))
        .child(
            row().h(px(24.)).items_end().child(
                button("team-skills-back", "Team skills", p, cx, move |t, _, _| {
                    t.visit(back.clone())
                })
                .child(ui::rows::tracked(
                    "← TEAM SKILLS",
                    9.,
                    0.9,
                    p.quiet,
                    FontWeight::BLACK,
                )),
            ),
        )
        .child(
            actions()
                .items_start()
                .justify_between()
                .child(
                    column()
                        .min_w_0()
                        .child(
                            text(string(skill, "name").to_owned(), 14., 20., p.ink)
                                .font_family(ui::fonts::system_mono())
                                .font_weight(FontWeight::BOLD),
                        )
                        .child(
                            text(string(skill, "description").to_owned(), 12., 18., p.quiet)
                                .whitespace_normal(),
                        ),
                )
                .child(
                    actions()
                        .when(s.file.is_empty(), |d| {
                            d.child(link("Add a file", s.route(&s.name, "+"), p, cx))
                        })
                        .child(delete),
                ),
        )
        .child(files);
    if s.file.is_empty() {
        return d;
    }
    let content = string(&data["file"], "content");
    let key = format!("{} / {} / {file}", s.ws, s.name);
    let editor = t.field(&key, content, 16, p, cx);
    let mut area = column().gap(px(8.));
    if file == "+" {
        area = area.child(field_row(t, "File path", "", 1, p, cx));
    } else {
        area = area.child(ui::rows::tracked(
            &file.to_uppercase(),
            9.,
            0.9,
            p.muted,
            FontWeight::BLACK,
        ));
    }
    d = d.child(area.child(team_ui::field(editor, 16, p, cx).flex_none()));
    let version = data["file"]["version"].clone();
    let previous = t
        .work
        .originals
        .entry(key.clone())
        .or_insert(version)
        .clone();
    let scope = s.clone();
    let skill_id = id.clone();
    let dest = s.route(&s.name, "");
    let disabled = if file == "+" {
        t.work.value("File path", cx).trim().is_empty()
    } else {
        t.work.value(&key, cx) == content
    };
    let mut tools = actions()
        .justify_end()
        .child(ui::forms::Action::Cancel.render(
            "close-team-file",
            "Close",
            p,
            false,
            cx.listener(move |t, _, _, _| t.visit(dest.clone())),
        ))
        .child(ui::forms::Action::Primary.render(
            "save-team-file",
            if file == "+" { "Add file" } else { "Save" },
            p,
            disabled || t.work.saving,
            cx.listener(move |t, _, _, cx| {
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
            }),
        ));
    if !matches!(file, "+" | "SKILL.md") {
        let scope = s.clone();
        let sid = id.clone();
        let (_, message) =
            crate::screens::account::team_skill_delete_prompt(string(skill, "name"), file);
        tools=tools.child(warning(t,"confirm-remove-file","Delete file",message,p,cx,move|t,cx|{
            let dest=scope.route(&scope.name,"");
            t.save(call!(r::delete_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(&scope.team,&scope.ws,&sid,&scope.file)),move|t,_,_|t.visit(dest),cx)
        }))
    }
    d.child(tools)
}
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

fn import_form(t: &mut Desktop, s: &Scope, data: &Value, p: Palette, cx: &mut Cx) -> Div {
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
                        .render(
                            key.clone(),
                            "",
                            on,
                            p,
                            cx.processor(move |t, next: bool, _, cx| {
                                if !disabled && !t.work.saving {
                                    t.work.set(&key, next.to_string());
                                    cx.notify();
                                }
                            }),
                        )
                        .gap_0()
                        .aria_label(format!("Import {name}")),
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
