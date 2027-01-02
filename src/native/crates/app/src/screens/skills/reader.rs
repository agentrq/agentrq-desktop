// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Skill file navigation, local links and detail view.
use super::*;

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
fn file_name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, leaf)| leaf)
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
            sort.push((1, file_name(dir).to_lowercase(), dir));
            rows.insert(sort.clone(), (dir.to_owned(), None));
            if collapsed.contains(dir) {
                hidden = true;
                break;
            }
        }
        if !hidden {
            sort.push((
                if path == "SKILL.md" { 0 } else { 2 },
                file_name(path).to_lowercase(),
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
pub(super) fn open(t: &mut Desktop, ws: String, target: (String, String), push: bool, cx: &mut Cx) {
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
    let Some((name, file)) = &reader.current else {
        return div();
    };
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
            let label = file_name(&path).to_owned();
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
    let mut prefix = String::with_capacity(name.len() + file.len() + 3);
    prefix.push_str(name);
    let mut parts = file.split('/');
    let last = parts.next_back().unwrap_or_default().to_owned();
    for directory in parts {
        prefix.push_str(" / ");
        prefix.push_str(directory);
    }
    prefix.push_str(" /");
    head = head
        .child(text(prefix, 10., 15., p.quiet).font_family(ui::fonts::system_mono()))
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
        body.child(ui::loading::pending(file, p))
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
                        system::open::url(cx, &path)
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
pub(super) fn skill(t: &mut Desktop, s: &Scope, data: &Value, p: Palette, cx: &mut Cx) -> Div {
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
    d = d.child(area.child(team_ui::field(editor.clone(), 16, p, cx).flex_none()));
    // What the text started from. It moves on with the file until the person
    // has typed something of their own, and then only when they say so.
    let saved = json!({"content":content,"version":data["file"]["version"]});
    let opened = t.work.originals.get(&key).cloned();
    let clash = match opened_file(opened.as_ref(), &saved, editor.read(cx).value()) {
        Opened::Current => false,
        Opened::Follow => {
            editor.update(cx, |e, cx| {
                if e.value() != content {
                    e.set_value(content, cx)
                }
            });
            t.work.originals.insert(key.clone(), saved.clone());
            false
        }
        Opened::Clash => true,
    };
    let previous = t.work.originals[&key]["version"].clone();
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
                        t.forget_file(&name);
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
            let name=format!("{} / {} / {}",scope.ws,scope.name,scope.file);
            t.save(call!(r::delete_teams_team_id_team_workspaces_team_workspace_id_skills_skill_id_files_path(&scope.team,&scope.ws,&sid,&scope.file)),move|t,_,_|{t.forget_file(&name);t.visit(dest)},cx)
        }))
    }
    if clash {
        let name = format!("{} / {} / {file}", s.ws, s.name);
        let mine = saved.clone();
        let keep = name.clone();
        d = d.child(
            actions()
                .child(hint(
                    "Somebody else saved this file meanwhile. Saving yours replaces that.",
                    p,
                ))
                .child(chip("Use the saved one", false, p, cx, move |t, _, _| {
                    t.forget_file(&name);
                    t.work.error.clear();
                }))
                .child(chip("Keep mine", false, p, cx, move |t, _, _| {
                    t.work.originals.insert(keep.clone(), mine.clone());
                    t.work.error.clear();
                })),
        );
    }
    d.child(tools)
}
#[derive(Debug, PartialEq)]
enum Opened {
    Current,
    Follow,
    Clash,
}
/// How an open editor stands to the file as it is now saved.
fn opened_file(opened: Option<&Value>, saved: &Value, text: &str) -> Opened {
    match opened {
        Some(opened) if opened == saved => Opened::Current,
        Some(opened) if opened["content"] != text && saved["content"] != text => Opened::Clash,
        _ => Opened::Follow,
    }
}
#[test]
fn an_open_file_follows_what_is_saved_until_it_is_edited() {
    let at = |content: &str, version: u32| json!({"content":content,"version":version});
    let one = at("one", 1);
    for (opened, saved, text, expected) in [
        (None, at("one", 1), "one", Opened::Follow),
        (Some(&one), at("one", 1), "mine", Opened::Current),
        // Nothing typed, or exactly what was typed is now saved.
        (Some(&one), at("two", 2), "one", Opened::Follow),
        (Some(&one), at("mine", 2), "mine", Opened::Follow),
        (Some(&one), at("two", 2), "mine", Opened::Clash),
        // Deleted and made again: another file with the same version.
        (Some(&one), at("new", 1), "one", Opened::Follow),
        (Some(&one), at("new", 1), "mine", Opened::Clash),
    ] {
        assert_eq!(
            opened_file(opened, &saved, text),
            expected,
            "{saved} {text}"
        );
    }
}
impl Desktop {
    fn forget_file(&mut self, name: &str) {
        self.work.originals.remove(name);
        self.work.fields.retain(|(_, k), _| k != name);
    }
}
