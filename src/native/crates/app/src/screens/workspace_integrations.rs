// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Settings panels that save independently of the workspace form.
use super::*;
pub(super) async fn load(api: &Api, id: &str, tab: &str) -> ApiResult<Value> {
    Ok(match tab {
        "presets" => {
            let (presets, skills) = tokio::join!(
                r::get_workspaces_id_presets(id).send(api),
                r::get_workspaces_id_skills(id).send(api)
            );
            let mut result = json!(presets?);
            result["skills"] = json!(skills.ok().and_then(|s| s.skills));
            result
        }
        "git" => {
            let mut sync = json!(r::get_workspaces_id_git_sync(id).send(api).await?);
            sync["github"] = json!(r::get_github().send(api).await.ok());
            sync["gitlab"] = json!(r::get_gitlab().send(api).await.ok());
            sync["repositories"] = json!(
                r::get_workspaces_id_git_sync(id)
                    .query("repositories", true)
                    .send(api)
                    .await
                    .ok()
                    .and_then(|v| v.repositories)
            );
            sync
        }
        "sharing" => json!({"shares":r::get_workspaces_id_shares(id).send(api).await?.shares,
            "teams":r::get_teams().send(api).await?.teams,"peers":r::get_workspaces_id_teammate_memories(id).send(api).await.ok().and_then(|v|v.teammates)}),
        _ => Value::Null,
    })
}
fn save_preset(t: &mut Desktop, ws: &str, cx: &mut Cx) {
    if t.work.saving {
        return;
    }
    let ws = ws.to_owned();
    let name = workspace_form::slug(&t.work.value("Preset name", cx));
    let body = t.work.value("Preset text", cx);
    let old = t.work.get("editing").to_owned();
    if name.trim().is_empty() || body.trim().is_empty() {
        t.work.error = "Enter a name and text.".into();
        return;
    }
    let payload = json!({"name":name,"body":body});
    let done = |t: &mut Desktop, _, _: &mut Cx| t.work.clear();
    if old.is_empty() {
        t.save(
            call!(r::post_workspaces_id_presets(&ws, &Default::default()).json(&payload)),
            done,
            cx,
        )
    } else {
        t.save(
            call!(r::put_workspaces_id_presets_name(&ws, &old, &Default::default()).json(&payload)),
            done,
            cx,
        )
    }
}
pub(super) fn presets(t: &mut Desktop, id: &str, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let mut d=column().gap(px(16.))
        .child(row().justify_between().child(section_title("Presets",p)).child(text(format!("{} SAVED",list(data,"presets").len()),9.,14.,p.quiet).font_weight(FontWeight::BOLD).px(px(8.)).py(px(2.)).border_1().border_color(rgb(p.line)).bg(rgb(p.hover)).rounded(px(4.))))
        .child(code_help(&[("Type ",false), ("\u{2009}#\u{2009}",true), (" and a preset's name in a task or reply, and its message takes the name's place.",false)],11.,18.,p).ml(px(4.)).whitespace_normal());
    if list(data, "presets").is_empty() {
        d = d.child(
            column()
                .items_center()
                .gap(px(8.))
                .py(px(40.))
                .px(px(32.))
                .border_dashed()
                .border_2()
                .border_color(rgb(p.line))
                .child(caption("No presets yet", p))
                .child(hint(
                    r#"Add one below, like #pull-n-push for "pull latest main, tag and push"."#,
                    p,
                )),
        )
    }
    for preset in list(data, "presets") {
        let name = string(preset, "name").to_owned();
        let body = string(preset, "body").to_owned();
        let (ws, old) = (id.to_string(), name.clone());
        d = d.child(
            row().items_start().gap(px(16.)).p(px(16.)).border_1().border_color(rgb(if t.dark{p.line}else{0xf3f4f6})).bg(rgb(if t.dark{0x202023}else{0xf9fafb})).rounded(px(4.)).shadow(ui::theme::shadow_sm())
                .child(column().min_w_0().flex_1().gap(px(4.)).child(text(format!("#{name}"),12.,16.,p.ink).font_family(ui::fonts::system_mono()).font_weight(FontWeight::BOLD)).child(text(body.clone(),11.,17.,p.quiet).font_weight(FontWeight::MEDIUM).whitespace_normal()))
                .child(button(format!("edit-{name}"),format!("Edit #{name}"),p,cx,move|t,w,cx|{
                    t.work.error.clear();
                    t.work.set("editing",&name);
                    t.work.replace("Preset name",&name,cx);
                    t.work.replace("Preset text",&body,cx);
                    if let Some(editor)=t.work.fields.get(&t.work.key("Preset text")) {w.focus(&editor.focus_handle(cx),cx)}
                }).child(icon(r#"<path stroke-width="2" d="M15.232 5.232l3.536 3.536M9 13l6.232-6.232a2.5 2.5 0 113.536 3.536L12.536 16.536 8 18l1.464-4.536z"/>"#,16.,ui::theme::LIGHT.rail)))
                .child(button(format!("remove-{old}"),format!("Remove #{old}"),p,cx,move|t,_,cx|{
                    if !t.work.saving {
                        let removed = old.clone();
                        t.save(call!(r::delete_workspaces_id_presets_name(&ws,&old)), move |t, value, cx| {
                            if t.work.get("editing") == removed {
                                t.work.clear();
                            }
                            saved(t, value, cx);
                        },cx)
                    }
                }).child(icon(r#"<path stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16"/>"#,16.,ui::theme::LIGHT.rail)))
        )
    }
    let ws = id.to_string();
    let editing = t.work.get("editing").to_owned();
    let name = t.field("Preset name", "", 1, p, cx);
    let msg = t.field("Preset text", "", 4, p, cx);
    let preset_ws = ws.clone();
    let skills = list(data, "skills")
        .iter()
        .filter(|v| v["enabled"] != false && !string(v, "name").is_empty())
        .map(|v| format!("/{}", string(v, "name")))
        .collect::<Vec<_>>();
    if msg.read(cx).candidates != skills {
        msg.update(cx, |e, cx| {
            e.candidates = skills;
            cx.notify();
        });
    }
    let disabled = t.work.saving
        || workspace_form::slug(name.read(cx).value()).is_empty()
        || msg.read(cx).value().trim().is_empty();
    let title = if editing.is_empty() {
        "Add a Preset".into()
    } else {
        format!("Edit #{editing}")
    };
    d.child(section(p).child(section_title(&title, p)))
        .child(
            column()
                .gap(px(8.))
                .child(caption("Name", p))
                .child(
                    div()
                        .capture_key_down(cx.listener(move |t, e: &gpui::KeyDownEvent, _, cx| {
                            if e.keystroke.key == "enter" {
                                if !disabled {
                                    save_preset(t, &preset_ws, cx);
                                }
                                cx.stop_propagation();
                                cx.notify();
                            }
                        }))
                        .child(name),
                )
                .child(hint(
                    "Lowercase letters and digits joined by hyphens, like skills.",
                    p,
                )),
        )
        .child(
            column()
                .gap(px(8.))
                .child(caption("Message", p))
                .child(msg)
                .pb(px(6.)),
        )
        .child(
            actions()
                .justify_end()
                .when(!editing.is_empty(), |d| {
                    d.child(chip("Cancel", false, p, cx, |t, _, _| t.work.clear()))
                })
                .child(Action::Primary.render(
                    "save-preset",
                    if editing.is_empty() {
                        "Add Preset"
                    } else {
                        "Save Preset"
                    },
                    p,
                    disabled,
                    cx.listener(move |t, _, _, cx| {
                        save_preset(t, &ws, cx);
                    }),
                )),
        )
}
pub(crate) fn hosts(data: &Value) -> Vec<&'static str> {
    ["github", "gitlab"]
        .into_iter()
        .filter(|&h| data[h]["enabled"] == true || data["enabled"] == true && data["provider"] == h)
        .collect()
}
pub(crate) fn provider(data: &Value, repo: &str, picked: &str, host: &str) -> String {
    let same = |name: &str| name.eq_ignore_ascii_case(repo);
    if !host.is_empty() && same(picked) {
        return host.into();
    }
    if let Some(row) = list(data, "repositories")
        .iter()
        .find(|v| same(string(v, "repo")))
    {
        return string(row, "provider").into();
    }
    if data["enabled"] == true && same(string(data, "repo")) {
        return string(data, "provider").into();
    }
    let hosts = hosts(data);
    if repo.matches('/').count() > 1 && hosts.contains(&"gitlab") {
        return "gitlab".into();
    }
    hosts.first().copied().unwrap_or("github").into()
}
pub(crate) fn matches(data: &Value, repo: &str) -> Vec<(String, String)> {
    let query = repo.trim().to_lowercase();
    let mut hits = list(data, "repositories")
        .iter()
        .filter_map(|v| {
            let name = string(v, "repo");
            name.to_lowercase()
                .contains(&query)
                .then(|| (name.to_owned(), string(v, "provider").to_owned()))
        })
        .collect::<Vec<_>>();
    hits.sort_by_key(|(name, _)| !name.to_lowercase().starts_with(&query));
    hits
}
pub(crate) fn access(data: &Value, host: &str, repo: &str) -> (String, &'static str, String) {
    let (message, label, url, _) = push_access(data, host, repo);
    (message, label, url)
}

fn push_access(data: &Value, host: &str, repo: &str) -> (String, &'static str, String, bool) {
    let conn = &data[host];
    if host == "gitlab" {
        let user = string(conn, "username");
        let server = string(conn, "host");
        if conn["enabled"] != true {
            return (
                "This server cannot connect to GitLab, so it cannot push there.".into(),
                "",
                String::new(),
                true,
            );
        }
        if conn["canWrite"] == true {
            return (
                format!("Pushes as {user} on {server}."),
                "",
                String::new(),
                false,
            );
        }
        let text = if user.is_empty() {
            format!("Connect GitLab on {server} to push.")
        } else {
            format!("{user} is connected to read only. Connect again to allow pushing.")
        };
        return (
            text,
            "Connect GitLab",
            string(conn, "writeAuthorizeUrl").into(),
            true,
        );
    }
    if conn["enabled"] != true {
        return (
            "This server has no GitHub App, so it cannot push to GitHub.".into(),
            "",
            String::new(),
            true,
        );
    }
    let accounts = list(conn, "installations")
        .iter()
        .map(|v| string(v, "account"))
        .collect::<Vec<_>>();
    let owner = repo.split('/').next().unwrap_or_default();
    let installed = if repo.is_empty() {
        !accounts.is_empty()
    } else {
        accounts.iter().any(|a| a.eq_ignore_ascii_case(owner))
    };
    let message=match (repo.is_empty(),installed){
        (true,true)=>format!("The GitHub App is on {}. Give it more repositories, or another owner, on GitHub.",accounts.join(", ")),
        (true,false)=>"Install the GitHub App on your account or organization, and give it the repositories to push to.".into(),
        (false,true)=>format!("Pushes through the GitHub App on {owner}. It needs permission to write contents."),
        (false,false)=>"Install the GitHub App on the repository's owner and give it the repository.".into()
    };
    (
        message,
        if installed {
            "Manage on GitHub"
        } else {
            "Connect GitHub"
        },
        string(conn, "installUrl").into(),
        !installed,
    )
}

#[test]
fn repo_selection_and_grants() {
    let mut data = json!({"github":{"enabled":true,"installations":[{"account":"Sky"}]},"gitlab":{"enabled":true,"username":"me","writeAuthorizeUrl":"https://example.org"},"enabled":true,"provider":"gitlab","repo":"other/name","repositories":[{"repo":"foo/sky","provider":"gitlab"},{"repo":"sky/a","provider":"github"}]});
    assert_eq!(provider(&data, "SKY/A", "sky/a", "gitlab"), "gitlab");
    assert_eq!(provider(&data, "foo/SKY", "sky/a", "github"), "gitlab");
    assert_eq!(provider(&data, "other/name", "", ""), "gitlab");
    assert_eq!(provider(&data, "a/b/c", "", ""), "gitlab");
    assert_eq!(provider(&data, "new/a", "", ""), "github");
    assert_eq!(matches(&data, "SKY")[0].0, "sky/a");
    assert!(matches(&data, "none").is_empty());
    assert_eq!(access(&data, "github", "sky/a").1, "Manage on GitHub");
    assert_eq!(access(&data, "github", "else/a").1, "Connect GitHub");
    assert_eq!(access(&data, "github", "").1, "Manage on GitHub");
    assert_eq!(access(&data, "gitlab", "").2, "https://example.org");
    assert!(!push_access(&data, "github", "sky/a").3);
    assert!(push_access(&data, "github", "else/a").3);
    assert!(push_access(&data, "gitlab", "").3);
    data["gitlab"]["canWrite"] = json!(true);
    assert!(!push_access(&data, "gitlab", "").3);
    assert_eq!(access(&data, "gitlab", "").1, "");
    assert!(hosts(&Value::Null).is_empty());
    for host in ["github", "gitlab"] {
        assert!(push_access(&Value::Null, host, "").3);
        assert!(access(&Value::Null, host, "").2.is_empty())
    }
}

// Treat the repository and branch as one target. A background change must
// never pair a branch being edited with a different remote repository.
fn changed_target(work: &mut Pages, repo: &str, branch: &str, draft: (&str, &str)) -> bool {
    let previous = (work.get("synced-repo"), work.get("synced-branch"));
    if previous == (repo, branch) {
        return false;
    }
    let untouched = previous == draft;
    work.set("synced-repo", repo);
    work.set("synced-branch", branch);
    untouched
}

#[test]
fn git_target_follows_remote_edits_unless_either_field_has_a_draft() {
    let mut work = Pages::default();
    assert!(!changed_target(&mut work, "", "", ("", "")));
    assert!(changed_target(&mut work, "qa/one", "a", ("", "")));
    assert!(!changed_target(&mut work, "qa/one", "a", ("qa/one", "a")));
    assert!(!changed_target(
        &mut work,
        "qa/two",
        "b",
        ("qa/one", "draft")
    ));
    assert!(!changed_target(
        &mut work,
        "qa/three",
        "c",
        ("qa/draft", "b")
    ));
    assert!(changed_target(&mut work, "", "", ("qa/three", "c")));
}

// The provider marks from the pinned GitRepoInput, rendered as native masks.
pub(in super::super) fn host_mark(host: &str) -> &'static str {
    if host == "gitlab" {
        r#"<path stroke="none" fill="black" d="m23.6 9.593-.034-.086L20.3.981a.851.851 0 0 0-.336-.405.875.875 0 0 0-1 .054.875.875 0 0 0-.29.44l-2.206 6.748H7.538L5.332.97a.857.857 0 0 0-.29-.441.875.875 0 0 0-1-.054.859.859 0 0 0-.336.405L.433 9.502l-.032.086a6.066 6.066 0 0 0 2.012 7.01l.011.009.03.021 4.976 3.727 2.462 1.863 1.5 1.132a1.009 1.009 0 0 0 1.219 0l1.5-1.132 2.461-1.863 5.006-3.749.013-.01a6.068 6.068 0 0 0 2.009-7.003z"/>"#
    } else {
        r#"<path stroke="none" fill="black" d="M12 2C6.477 2 2 6.484 2 12.017c0 4.425 2.865 8.18 6.839 9.504.5.092.682-.217.682-.483 0-.237-.008-.868-.013-1.703-2.782.605-3.369-1.343-3.369-1.343-.454-1.158-1.11-1.466-1.11-1.466-.908-.62.069-.608.069-.608 1.003.07 1.531 1.032 1.531 1.032.892 1.53 2.341 1.088 2.91.832.092-.647.35-1.088.636-1.338-2.22-.253-4.555-1.113-4.555-4.951 0-1.093.39-1.988 1.029-2.688-.103-.253-.446-1.272.098-2.65 0 0 .84-.27 2.75 1.026A9.564 9.564 0 0112 6.844c.85.004 1.705.115 2.504.337 1.909-1.296 2.747-1.027 2.747-1.027.546 1.379.202 2.398.1 2.651.64.7 1.028 1.595 1.028 2.688 0 3.848-2.339 4.695-4.566 4.943.359.309.678.92.678 1.855 0 1.338-.012 2.419-.012 2.747 0 .268.18.58.688.482A10.019 10.019 0 0022 12.017C22 6.484 17.522 2 12 2z"/>"#
    }
}

fn choose_repo(t: &mut Desktop, name: &str, host: &str, cx: &mut Cx) {
    t.work.set("provider", host);
    t.work.set("picked", name);
    t.work.replace("Repository", name, cx);
    t.work.set("repos-open", "false");
    t.work.set("repo-index", "0");
}
fn repo_step(current: usize, n: usize, down: bool) -> usize {
    if n == 0 {
        0
    } else if down {
        (current + 1) % n
    } else {
        (current + n - 1) % n
    }
}
#[test]
fn repository_selection_wraps_even_after_filtering() {
    assert_eq!(repo_step(0, 0, true), 0);
    assert_eq!(repo_step(0, 3, false), 2);
    assert_eq!(repo_step(2, 3, true), 0);
    assert_eq!(repo_step(1, 3, false), 0);
}
pub(super) fn git(t: &mut Desktop, id: &str, data: &Value, p: Palette, cx: &mut Cx) -> Div {
    let enabled = data["enabled"] == true;
    let mut d=column().gap(px(24.)).child(column().gap(px(4.)).child(section_title("Git Sync",p))
        .child(code_help(&[("Push this workspace's skills and memory to a branch of your own repository. Every change is committed to its ",false), ("\u{2009}.agentrq/\u{2009}",true), (" folder within seconds, with a ",false), ("\u{2009}plugin.json\u{2009}",true), (" that skill import reads, so the history shows what changed and the branch can be imported again.",false)],11.,18.,p).ml(px(4.)).line_height(px(18.))));
    if !enabled {
        d=d.child(column().border_1().border_color(rgb(p.line)).rounded(px(4.)).gap(px(5.)).p(px(12.))
            .child(hint("1. Connect GitHub or GitLab below, so AgentRQ can push for you.",p))
            .child(hint("2. Choose the repository: click the Repository field to list the ones your connections can reach, or type to search them.",p))
            .child(hint("3. Name a branch if you like; agentrq is used otherwise.",p))
            .child(hint("4. Choose Start syncing.",p)));
    }
    let remote = string(data, "repo");
    let branch = match string(data, "branch") {
        "agentrq" => "",
        other => other,
    };
    let current = t.work.value("Repository", cx);
    let local = t.work.value("Branch", cx);
    if changed_target(&mut t.work, remote, branch, (&current, &local)) {
        t.work.replace("Repository", remote, cx);
        t.work.replace("Branch", branch, cx);
        t.work.set("picked", remote);
        t.work.set("provider", string(data, "provider"));
    }
    let input = t.field("Repository", remote, 1, p, cx);
    let repo = t.work.value("Repository", cx).trim().to_owned();
    let provider = provider(data, &repo, t.work.get("picked"), t.work.get("provider"));
    let expanded = t.work.enabled("repos-open", false);
    let hits = if expanded {
        matches(data, &repo)
    } else {
        vec![]
    };
    let count = hits.len();
    let index = t
        .work
        .get("repo-index")
        .parse::<usize>()
        .unwrap_or(0)
        .min(count.saturating_sub(1));
    let selected = hits.get(index).cloned();
    let repo_input = div().relative().id("repo-input");
    #[cfg(test)]
    let repo_input = ui::rows::watch_target(repo_input, "Repository");
    let mut repository=column().id("repo-picker").role(Role::ComboBox).aria_label("Repository").aria_expanded(expanded)
        .on_mouse_down_out(cx.listener(|t,_,_,cx|{
            if t.work.enabled("repos-open",false) { t.work.set("repos-open","false");cx.notify(); }
        }))
        .capture_key_down(cx.listener(move |t,e:&gpui::KeyDownEvent,_,cx|{
            match e.keystroke.key.as_str(){
                "up"|"down"=>{
                    let next=if expanded {repo_step(index,count,e.keystroke.key=="down")}else{0};
                    t.work.set("repos-open","true");
                    t.work.set("repo-index",next.to_string());
                    if let Some(scroll)=t.scrolls.get("git-repos"){scroll.scroll_to_item(next);}
                }
                "enter" if expanded=>if let Some((name,host))=&selected{choose_repo(t,name,host,cx)},
                "escape" if expanded=>t.work.set("repos-open","false"),
                "tab" if expanded=>{t.work.set("repos-open","false");cx.notify();return;}
                _=>return,
            }
            cx.stop_propagation();
            cx.notify();
        })).gap(px(6.)).min_w_0().child(row().gap(px(4.)).child(caption("Repository",p)).child(text("*",12.,16.,0xfb2c36).font_weight(FontWeight::BOLD)))
        .child(repo_input.debug_selector(|| "Repository".to_owned()).editable_opener(expanded,cx.listener(|t,_,_,cx|{t.work.set("repos-open","false");cx.notify()})).on_click(cx.listener(|t,_,_,cx|{t.work.set("repos-open","true");cx.notify()})).child(input)
            .child(icon(host_mark(&provider),16.,p.quiet).absolute().left(px(12.)).top(px(13.))))
        .child(hint(format!("Pick one from the list, or type owner/name, like acme/agent-notes; a GitLab project's path on {} can have subgroups. A private repository works.",data["gitlab"]["host"].as_str().unwrap_or("GitLab")),p));
    if expanded {
        let mut menu = column()
            .id("repositories")
            .role(Role::ListBox)
            .aria_label("Repositories")
            .track_scroll(t.scrolls.entry("git-repos".to_owned()).or_default())
            .max_h(px(256.))
            .overflow_y_scroll()
            .gap_0();
        if hits.is_empty() {
            let hint_text = if !list(data, "repositories").is_empty() {
                "None of your repositories matches. A repository typed in full as owner/name works too."
            } else if data["github"]["enabled"] == true
                && list(&data["github"], "installations").is_empty()
            {
                "Nothing to list yet. Choose Connect GitHub below and give the GitHub App a repository."
            } else if data["gitlab"]["enabled"] == true && data["gitlab"]["canWrite"] != true {
                "Nothing to list yet. Choose Connect GitLab below to allow pushing."
            } else {
                "No repositories to list. On GitHub, give the GitHub App a repository with Manage on GitHub; on GitLab, you need Developer access to a project."
            };
            menu = menu.child(hint(hint_text, p));
        }
        for (i, (name, host)) in hits.into_iter().enumerate() {
            let label = format!(
                "{} · {name}",
                if host == "gitlab" { "GitLab" } else { "GitHub" }
            );
            let mark = host_mark(&host);
            let repo_name = name.clone();
            menu = menu.child(
                button(
                    format!("repo-{i}"),
                    label.clone(),
                    p,
                    cx,
                    move |t, _, cx| choose_repo(t, &name, &host, cx),
                )
                .role(Role::ListBoxOption)
                .aria_selected(i == index)
                .px(px(8.))
                .h(px(28.))
                .flex_none()
                .when(i == index, |d| d.bg(rgb(p.hover)))
                .gap(px(8.))
                .on_mouse_move(cx.listener(move |t, _, _, cx| {
                    if index != i {
                        t.work.set("repo-index", i.to_string());
                        cx.notify();
                    }
                }))
                .child(icon(mark, 14., p.quiet))
                .child(
                    text(repo_name, 12., 16., p.button)
                        .font_family(ui::fonts::system_mono())
                        .truncate(),
                ),
            );
        }
        repository = repository.child(menu);
    }
    let branch_field=column().min_w_0().gap(px(6.)).child(row().justify_between().child(caption("Branch",p)).child(hint("Optional",p).text_color(rgb(p.muted))))
        .child(t.field("Branch",branch,1,p,cx))
        .child(hint("Created from the default branch when it does not exist. Only its .agentrq folder is written.",p));
    d = d.child(
        div()
            .flex()
            .gap(px(24.))
            .when(t.work.narrow, |d| d.flex_col())
            .when(!t.work.narrow, |d| d.items_start())
            .child(repository.when(!t.work.narrow, |d| d.flex_1()))
            .child(branch_field.when(!t.work.narrow, |d| d.w(gpui::relative(0.31)))),
    );
    let available = hosts(data);
    let shown = if repo.is_empty() && !available.is_empty() {
        available
    } else {
        vec![provider.as_str()]
    };
    for host in shown {
        let (message, label, url, warning) = push_access(data, host, &repo);
        let (ink, edge, fill) = match (warning, t.dark) {
            (true, false) => (0x7b3306, 0xfee685, 0xfffbeb),
            (true, true) => (0xfee685, 0x5c3f1c, 0x2f2517),
            (false, _) => (p.quiet, p.line, p.stage),
        };
        d = d.child(
            div()
                .flex()
                .gap(px(if t.work.compact { 8. } else { 12. }))
                .when_else(
                    t.work.compact,
                    |d| d.flex_col().items_start(),
                    |d| d.items_center(),
                )
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(edge))
                .bg(rgb(fill))
                .p(px(12.))
                .child(
                    row()
                        .gap(px(8.))
                        .min_w_0()
                        .when(!t.work.compact, |d| d.flex_1())
                        .child(icon(host_mark(host), 14., ink))
                        .child(text(message, 11., 16.5, ink).min_w_0().whitespace_normal()),
                )
                .when(url.starts_with("https://"), |d| {
                    d.child(
                        button(format!("connect-{host}"), label, p, cx, move |t, _, cx| {
                            t.open_account_page(url.clone(), cx)
                        })
                        .flex_none()
                        .rounded(px(4.))
                        .px(px(12.))
                        .h(px(30.5))
                        .border_1()
                        .border_color(rgb(if t.dark { p.rail } else { p.line }))
                        .bg(rgb(p.stage))
                        .child(ui::rows::tracked(
                            &label.to_uppercase(),
                            11.,
                            1.1,
                            p.button,
                            FontWeight::BLACK,
                        )),
                    )
                }),
        );
    }
    if enabled {
        let target = string(data, "repo");
        let branch = string(data, "branch");
        let mut status = format!("Pushing to {target} on {branch}.");
        if let Some(stamp) = data["lastSyncedAt"].as_str().filter(|s| !s.is_empty()) {
            status.push_str(&format!(" Last sync {stamp}."))
        }
        d = d.child(hint(status, p));
        let url = string(data, "lastUrl").to_owned();
        let sha = string(data, "lastCommit")
            .chars()
            .take(7)
            .collect::<String>();
        if !sha.is_empty() && url.starts_with("https://") {
            d = d.child(chip(
                format!("Last commit {sha}"),
                false,
                p,
                cx,
                move |_, _, cx| system::open::url(cx, &url),
            ))
        }
        if let Some(err) = data["lastError"].as_str().filter(|s| !s.is_empty()) {
            d = d.child(
                text(
                    format!("The last push failed: {err}"),
                    11.,
                    16.5,
                    if t.dark { 0xffa2a2 } else { 0xc10007 },
                )
                .id("last-push")
                .role(Role::Alert)
                .p(px(12.))
                .whitespace_normal(),
            );
        }
        let ws = id.to_owned();
        d = d.child(warning(
            t,
            "stop-sync",
            "Stop syncing",
            format!("Changes are no longer pushed to {target}. The branch keeps what it has."),
            p,
            cx,
            move |t, cx| {
                t.save(
                    call!(r::delete_workspaces_id_git_sync(&ws)),
                    |t, _, _| t.work.clear(),
                    cx,
                )
            },
        ));
    }
    let ws = id.to_owned();
    let pad = if t.work.compact { 16. } else { 32. };
    d.child(actions().justify_end().mt(px(8.)).mx(px(-pad)).mb(px(-pad)).px(px(20.)).py(px(12.)).border_t_1().border_color(rgb(p.line)).bg(rgb(p.hover)).child(Action::Primary.render(
        "save-sync",
        if enabled { "Save" } else { "Start syncing" },
        p,
        t.work.saving || repo.is_empty(),
        cx.listener(move |t, _, _, cx| {
            let payload =
                json!({"provider":provider,"repo":repo,"branch":t.work.value("Branch",cx).trim()});
            t.save(
                call!(r::put_workspaces_id_git_sync(&ws, &Default::default()).json(&payload)),
                |t, _, _| {
                    t.work.clear();
                    t.toast = Some("Saved. Skills and memory are pushed within seconds.".into())
                },
                cx,
            )
        }),
    )))
}
const SLACK_UNAVAILABLE: &str = "Slack is not available on this server right now.";
const NO_FILE_SCOPE: &str =
    "This server cannot ask Slack to read files right now. Try again in a few minutes.";

fn slack_url(channel: &Value, files: bool) -> Result<&str, &'static str> {
    let url = string(channel, "authUrl");
    if !url.starts_with("https://") {
        return Err(SLACK_UNAVAILABLE);
    }
    if files && !decode(url).contains("files:read") {
        return Err(NO_FILE_SCOPE);
    }
    Ok(url)
}

fn connect_slack(t: &mut Desktop, id: &str, files: bool, cx: &mut Cx) {
    // OAuth URLs expire and are single use. Recheck the grant at click time.
    let id = id.to_owned();
    t.look_up(
        move |api| async move { Ok(json!(r::read_workspace(&api, &id).await?)) },
        move |t, data, cx| match slack_url(&data["workspace"]["slack"], files) {
            Ok(url) => t.open_account_page(url.into(), cx),
            Err(message) => t.toast = Some(message.into()),
        },
        cx,
    )
}

#[test]
fn slack_requires_a_fresh_file_grant() {
    for scope in ["files:read", "files%3Aread", "files%3aread"] {
        let url = format!("https://slack.com/oauth?scope=chat:write,{scope}");
        assert_eq!(slack_url(&json!({"authUrl":url}), true), Ok(url.as_str()));
    }
    let limited = json!({"authUrl":"https://slack.com/oauth?scope=chat:write"});
    assert!(slack_url(&limited, false).is_ok());
    assert_eq!(slack_url(&limited, true), Err(NO_FILE_SCOPE));
    assert_eq!(slack_url(&Value::Null, true), Err(SLACK_UNAVAILABLE));
    assert_eq!(
        slack_url(&json!({"authUrl":"http://example.org/files:read"}), true),
        Err(SLACK_UNAVAILABLE)
    );
}

pub(super) fn slack(t: &mut Desktop, id: &str, channel: &Value, p: Palette, cx: &mut Cx) -> Div {
    let ws = id.to_owned();
    let dark = t.dark;
    let logo = row()
        .size(px(54.))
        .flex_none()
        .justify_center()
        .border_1()
        .rounded(px(4.))
        .shadow(ui::theme::shadow_sm())
        .border_color(rgb(if dark { 0x333337 } else { 0xf3f4f6 }))
        .bg(rgb(if dark { 0x27272a } else { 0xf9fafb }))
        .child(icon(ui::icons::SLACK, 32., 0x101828));
    let description = text(
        "Provision or assign a dedicated channel to sync conversations with your agent.",
        11.,
        16.5,
        p.quiet,
    )
    .font_weight(FontWeight::MEDIUM)
    .whitespace_normal();
    let mut d = column().gap(px(24.)).child(
        row().gap(px(16.)).child(logo).child(
            column()
                .flex_1()
                .min_w_0()
                .child(text("Slack Connection", 16., 24., p.ink).font_weight(FontWeight::BOLD))
                .child(description),
        ),
    );
    if channel["installed"] == true {
        let mut buttons = if t.work.narrow {
            column().w_full()
        } else {
            row().flex_wrap()
        };
        buttons = buttons.gap(px(8.));
        for (files, name) in [(true, "Add to Slack again"), (false, "Disconnect Channel")] {
            if files && slack_url(channel, true).is_err() {
                continue;
            }
            let id = ws.clone();
            let name = if !files && t.work.saving {
                "Unlinking..."
            } else {
                name
            };
            let (border, ink) = match (files, dark) {
                (true, true) => (0x3f3f46, 0xf4f4f5),
                (true, false) => (0xe5e7eb, 0x1f2937),
                (false, true) => (0x541b20, 0xff6467),
                (false, false) => (0xfecaca, 0xe7000b),
            };
            buttons = buttons.child(
                button(name, name, p, cx, move |t, _, cx| {
                    if files {
                        connect_slack(t, &id, true, cx)
                    } else {
                        t.save(
                            call!(r::delete_workspaces_id_slack(&id)),
                            |t, _, _| t.toast = Some("Slack channel unlinked successfully".into()),
                            cx,
                        )
                    }
                })
                .justify_center()
                .h(px(38.))
                .px(px(if files { 20. } else { 19.5 }))
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(border))
                .bg(rgb(if dark { 0x18181b } else { 0xffffff }))
                .child(ui::rows::tracked(
                    &name.to_uppercase(),
                    11.,
                    1.1,
                    ink,
                    FontWeight::BLACK,
                )),
            );
        }
        let status = row()
            .h(px(16.))
            .gap(px(12.))
            .child(div().size(px(10.)).rounded_full().bg(rgb(0x00c950)))
            .child(ui::rows::tracked(
                "LINKED TO SLACK",
                12.,
                0.6,
                if dark { 0x05df72 } else { 0x016630 },
                FontWeight::BOLD,
            ));
        let mut details = if t.work.narrow {
            column()
        } else {
            row().items_start()
        };
        for (label, value) in [
            (
                "SLACK CHANNEL",
                format!("#{}", string(channel, "channelName")),
            ),
            ("CHANNEL ID", string(channel, "channelId").into()),
            (
                "PROVISION TYPE",
                if channel["autoCreated"] == true {
                    "AUTO-CREATED PRIVATE CHANNEL"
                } else {
                    "MANUALLY LINKED CHANNEL"
                }
                .into(),
            ),
        ] {
            details = details.child(
                column()
                    .when(!t.work.narrow, |d| d.flex_1())
                    .gap(px(4.))
                    .child(ui::rows::tracked(label, 9., 0.9, p.muted, FontWeight::BOLD))
                    .child(
                        text(value, 12., 16., p.button)
                            .font_weight(FontWeight::BOLD)
                            .when(label != "PROVISION TYPE", |d| {
                                d.font_family(ui::fonts::system_mono())
                            }),
                    ),
            );
        }
        return d
            .child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .p(px(24.))
                    .gap(px(24.))
                    .border_1()
                    .border_color(rgb(if dark { 0x152f22 } else { 0xdcfce7 }))
                    .rounded(px(4.))
                    .bg(rgb(if dark { 0x171b1a } else { 0xfcfffd }))
                    .shadow(ui::theme::shadow_sm())
                    .child(status)
                    .child(buttons),
            )
            .child(
                details
                    .p(px(24.))
                    .gap(px(24.))
                    .border_1()
                    .rounded(px(4.))
                    .border_color(rgb(p.line))
                    .bg(rgb(if dark { 0x202023 } else { 0xf9fafb })),
            );
    }
    d = d.child(
        row()
            .gap(px(12.))
            .p(px(24.))
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(p.line))
            .shadow(ui::theme::shadow_sm())
            .bg(rgb(if dark { 0x202023 } else { 0xfcfcfd }))
            .child(div().size(px(10.)).rounded_full().bg(rgb(p.muted)))
            .child(
                ui::rows::tracked("SLACK NOT CONNECTED", 12., 0.6, p.quiet, FontWeight::BOLD)
                    .line_height(px(16.)),
            ),
    );
    if channel["enabled"] != true {
        return d.child(column().p(px(32.)).items_center().rounded(px(4.)).border_1().border_color(rgb(if dark{p.line}else{0xf3f4f6})).bg(rgb(p.hover))
            .child(row().size(px(56.)).rounded_full().justify_center().bg(rgb(if dark{0x3f3f46}else{0xf3f4f6})).child(icon(ui::icons::SLACK,32.,if dark{p.muted}else{p.rail})))
            .child(ui::rows::tracked("SLACK INTEGRATION DISABLED",12.,0.6,p.ink,FontWeight::BOLD).mt(px(16.)).line_height(px(16.)))
            .child(code_help(&[("To enable Slack integration for your environment, please set the environment variable ",false), ("\u{2009}AGENTRQ_SLACK_ENABLED=true\u{2009}",true), (" in your backend environment configuration and restart the server.",false)],12.,19.5,p).mt(px(8.)).max_w(px(448.)).font_weight(FontWeight::MEDIUM).text_center().whitespace_normal()));
    }
    d=d.child(caption("Dynamic Workspace Authorization",p)).child(hint("Authorizing AgentRQ securely connects the AI agent to your Slack workspace. It will automatically provision a secure, private discussion channel and join it to sync task logs and permission approvals.",p));
    if slack_url(channel, false).is_ok() {
        let id = ws.clone();
        d = d.child(chip("Add to Slack", true, p, cx, move |t, _, cx| {
            connect_slack(t, &id, false, cx)
        }))
    } else {
        d = d.child(hint(SLACK_UNAVAILABLE, p));
    }
    let manual = t.work.enabled("manual", false);
    d = d.child(
        button(
            "manual",
            "Advanced Option: Link Slack Channel Manually",
            p,
            cx,
            move |t, _, _| t.work.set("manual", (!manual).to_string()),
        )
        .aria_expanded(manual)
        .gap(px(6.))
        .child(icon(
            if manual {
                r#"<path stroke-width="2" d="M5 9l7 7 7-7"/>"#
            } else {
                r#"<path stroke-width="2" d="M9 5l7 7-7 7"/>"#
            },
            14.,
            p.quiet,
        ))
        .child(
            text(
                "Advanced Option: Link Slack Channel Manually",
                12.,
                18.,
                p.ink,
            )
            .whitespace_normal(),
        ),
    );
    if !manual {
        return d;
    }
    d.child(hint(r#"⚠️ Note: To link an existing channel manually, the Slack app must first be authorized. Please click "Add to Slack" above to install the app."#,p))
        .child(field_row(t,"Channel ID",string(channel,"channelId"),1,p,cx))
        .child(field_row(t,"Channel name",string(channel,"channelName"),1,p,cx))
        .child(Action::Primary.render("link-channel","Link Slack Channel",p,t.work.saving,cx.listener(move|t,_,_,cx|{
            let name=t.work.value("Channel name",cx);
            let id=t.work.value("Channel ID",cx);
            if name.trim().is_empty() || id.trim().is_empty(){
                t.work.error="Both Channel ID and Channel Name are required".into();
                cx.notify();
                return;
            }
            let payload=json!({"channelName":name.trim(),"channelId":id.trim()});
            t.save(call!(r::put_workspaces_id_slack(&ws,&Default::default()).json(&payload)),|t,_,_|{t.work.clear();t.toast=Some("Slack channel assigned successfully".into())},cx)
        })))
}
