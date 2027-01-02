// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Team navigation, switching and shared workspace rows.
use super::*;

impl Desktop {
    pub(in crate::shell) fn has_addon(&self, name: &str) -> bool {
        self.connection.addons.iter().any(|a| a == name)
    }
    pub(in crate::shell) fn team_page_enabled(&self) -> bool {
        let team = self.team();
        if team.is_empty() {
            return !matches!(
                self.path.split(['?', '#']).next(),
                Some("/team/new" | "/invitations")
            ) || self.has_addon("teams");
        }
        self.has_addon("teams")
            && (!project_section(&self.path[team.len()..]) || self.has_addon("projects"))
    }
    pub(in crate::shell) fn next_team(&self) -> Option<&(String, String)> {
        let teams = &self.connection.teams;
        let id = self
            .team()
            .strip_prefix("/teams/")
            .unwrap_or(&self.connection.last_team);
        teams
            .iter()
            .find(|(key, _)| key == id)
            .or_else(|| teams.first())
    }
    pub(in crate::shell) fn remember_mode(&mut self) {
        if !self.team_page_enabled()
            || matches!(
                router::resolve(&self.path).main,
                "V002" | "V015" | "V016" | "AV009" | "V019"
            )
        {
            return;
        }
        let id = self.team().trim_start_matches("/teams/").to_owned();
        self.connection.last_pages.insert(id, self.path.clone());
    }
    pub(in crate::shell) fn team_name_control(
        &self,
        sidebar: bool,
        name: &str,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let id = self.team().trim_start_matches("/teams/");
        if let Some((team, side, editor)) = &self.connection.team_name_field
            && *side == sidebar
            && id == team
        {
            return div()
                .min_w_0()
                .w(px(155.))
                .px(px(4.))
                .border_1()
                .border_color(rgb(if self.dark { 0xffffff } else { p.ink }))
                .rounded(px(4.))
                .child(editor.clone())
                .capture_key_down(cx.listener(|t, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" {
                        t.connection.team_name_field = None;
                        w.blur(cx);
                        cx.stop_propagation();
                        cx.notify();
                    }
                }));
        }
        let text = text(
            name.to_owned(),
            11.,
            16.5,
            if self.dark { p.accent } else { p.ink },
        )
        .truncate()
        .font_weight(FontWeight::SEMIBOLD);
        let Some(&version) = self.connection.team_versions.get(id) else {
            return text;
        };
        let before = name.to_owned();
        let key = id.to_owned();
        div().min_w_0().child(
            button(
                if sidebar {
                    "sidebar-team-name"
                } else {
                    "bar-team-name"
                },
                format!("Rename {name}"),
                p,
                cx,
                move |t, w, cx| {
                    use gpui::Focusable;
                    use ui::editor::{Editor, EditorEvent, Inline, Mode};
                    let field = cx.new(|cx| {
                        let mut editor = Editor::new(Mode::Field, "Team name", p, cx);
                        editor.inline = Some(Inline {
                            size: 11.,
                            line: 16.,
                            height: 20.,
                            weight: FontWeight::SEMIBOLD,
                        });
                        editor.set_value(&before, cx);
                        editor.select_all(cx);
                        editor
                    });
                    let handle = field.focus_handle(cx);
                    let token = field.entity_id();
                    cx.on_blur(&handle, w, move |t, _, cx| {
                        if t.connection
                            .team_name_field
                            .as_ref()
                            .is_some_and(|(_, _, editor)| editor.entity_id() == token)
                        {
                            t.connection.team_name_field = None;
                            cx.notify();
                        }
                    })
                    .detach();
                    let original = before.clone();
                    let team = key.clone();
                    cx.subscribe(&field, move |t, _, event, cx| {
                        let EditorEvent::Submit(value) = event else {
                            return;
                        };
                        if !t
                            .connection
                            .team_name_field
                            .as_ref()
                            .is_some_and(|(_, _, e)| e.entity_id() == token)
                        {
                            return;
                        }
                        let name = value.trim().to_owned();
                        if name.chars().count() > 128 {
                            t.toast = Some("Use up to 128 characters for the team name.".into());
                            cx.notify();
                            return;
                        }
                        t.connection.team_name_field = None;
                        cx.notify();
                        if name.is_empty() || name == original {
                            return;
                        }
                        let id = team.clone();
                        boards::run(
                            t.profile.clone(),
                            cx,
                            move |api| async move {
                                client::routes::patch_teams_team_id(
                                    &id,
                                    &client::routes::TeamNameRequest {
                                        name: Some(name),
                                        version: Some(version),
                                        ..Default::default()
                                    },
                                )
                                .send(&api)
                                .await
                            },
                            move |t, res, cx| {
                                t.dispatch(Command::Teams);
                                t.toast = Some(match res {
                                    Ok(_) => "Team renamed".into(),
                                    Err(e) => e.to_string(),
                                });
                                cx.notify()
                            },
                        );
                    })
                    .detach();
                    t.connection.team_name_field = Some((key.clone(), sidebar, field));
                    w.focus(&handle, cx);
                },
            )
            .min_w_0()
            .max_w_full()
            .child(text),
        )
    }
    pub(super) fn open_team_menu(&mut self, cx: &mut Context<Self>) {
        self.popup = Some(Popup::More);
        if self.demo || !self.connection.signed {
            return;
        }
        let user = self.connection.user.clone();
        boards::run(
            self.profile.clone(),
            cx,
            move |api| async move { client::routes::get_invitations().send(&api).await },
            move |t, reply, cx| {
                if t.popup == Some(Popup::More)
                    && t.connection.user == user
                    && let Ok(data) = reply
                {
                    t.connection.pending_invitations =
                        Some(data.invitations.unwrap_or_default().len());
                    cx.notify();
                }
            },
        );
    }
    pub(in crate::shell) fn team_switcher(
        &self,
        panel: Stateful<Div>,
        chrome: gpui::Pixels,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let p = p.on(theme::Interaction::Menu);
        let folded = self.collapsed && !self.menu;
        let width = px(if self.menu { 264. } else { 240. });
        let edge = if self.dark { p.line } else { 0xf3f4f6 };
        let mut panel = panel
            .role(Role::Menu)
            .p(px(4.))
            .gap_0()
            .rounded(px(12.))
            .shadow(theme::shadow_lg())
            .border_color(rgb(edge))
            .on_key_down(cx.listener(|t, e: &KeyDownEvent, w, cx| {
                if matches!(e.keystroke.key.as_str(), "up" | "down") {
                    t.navigation.step(e.keystroke.key == "up", w, cx);
                    cx.stop_propagation();
                }
            }));
        let check = |selected| {
            div().size(px(14.)).flex_none().when(selected, |d| {
                d.child(icon(
                    r#"<path stroke-width="2.5" d="M5 13l4 4L19 7"/>"#,
                    14.,
                    p.ink,
                ))
            })
        };
        let rule = || div().mx(px(4.)).my(px(4.)).h(px(1.)).bg(rgb(edge));
        if !self.connection.teams.is_empty() {
            panel = panel.child(
                text("Your teams", 10., 15., p.muted)
                    .font_weight(FontWeight::MEDIUM)
                    .px(px(8.))
                    .pt(px(6.))
                    .pb(px(4.)),
            );
            for (id, name) in &self.connection.teams {
                let selected = self.team().strip_prefix("/teams/") == Some(id.as_str());
                let key = id.clone();
                panel = panel.child(
                    button(
                        format!("switch-team-{id}"),
                        name.clone(),
                        p,
                        cx,
                        move |t, _, cx| t.choose_team(key.clone(), cx),
                    )
                    .role(Role::MenuItem)
                    .aria_selected(selected)
                    .flex_none()
                    .h(px(28.))
                    .px(px(8.))
                    .gap(px(8.))
                    .child(check(selected))
                    .child(
                        text(name.clone(), 12., 16., p.ink)
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .when_some(
                        self.connection.team_sizes.get(id).filter(|n| **n > 0),
                        |d, count| {
                            d.child(text(
                                format!(
                                    "{count} {}",
                                    if *count == 1 { "member" } else { "members" }
                                ),
                                10.,
                                15.,
                                p.muted,
                            ))
                        },
                    ),
                );
            }
            panel = panel.child(rule());
        }
        let link = |name: &'static str, path: String, svg: &'static str| {
            let label = match (name, self.connection.pending_invitations) {
                ("Invitations", Some(n)) => format!("Invitations ({n})"),
                _ => name.to_owned(),
            };
            button(path.clone(), name, p, cx, move |t, _, _| {
                t.visit(path.clone())
            })
            .role(Role::MenuItem)
            .flex_none()
            .h(px(28.))
            .px(px(8.))
            .gap(px(8.))
            .when_else(
                svg.is_empty(),
                |d| d.child(check(self.team().is_empty())),
                |d| d.child(icon(svg, 14., p.button)),
            )
            .child(text(label, 12., 16., p.button))
        };
        panel=panel.child(link("Create team","/team/new".into(),ui::icons::ADD))
            .child(link("Invitations","/invitations".into(),r#"<path stroke-width="2" d="M3 8l9 6 9-6M5 5h14a2 2 0 012 2v10a2 2 0 01-2 2H5a2 2 0 01-2-2V7a2 2 0 012-2z"/>"#));
        if let Some((id, _)) = self.next_team() {
            panel = panel.child(link(
                "Manage team",
                format!("/teams/{id}/settings"),
                ui::icons::SETTINGS,
            ));
        }
        if folded {
            panel = panel
                .child(rule())
                .child(link("Me", self.switch_target(""), ""));
        }
        div()
            .debug_selector(|| "team-menu".into())
            .absolute()
            .left(px(if folded { 64. } else { 8. }))
            .top(chrome + px(self.sidebar_top() + if folded { 52. } else { 93. }))
            .bottom(px(8.))
            .child(ui::overlay::menu(panel, width))
    }
    pub(in crate::shell) fn choose_team(&mut self, id: String, cx: &mut Context<Self>) {
        self.dismiss();
        if self.team().strip_prefix("/teams/") == Some(id.as_str()) {
            return;
        }
        let on_workspace = self.path.starts_with("/workspaces/")
            || !screens::account::query(&self.path, "workspace").is_empty();
        if !on_workspace
            || self.demo
            || self.connection.shares.contains_key(&id)
            || !self.connection.signed
        {
            self.visit(self.switch_target(&id));
            return;
        }
        self.request += 1;
        let request = self.request;
        let team = id.clone();
        boards::run(
            self.profile.clone(),
            cx,
            move |api| async move {
                client::routes::get_teams_team_id_workspaces(&team)
                    .send(&api)
                    .await
            },
            move |t, result, cx| {
                if request != t.request {
                    return;
                }
                if let Ok(answer) = result {
                    t.connection
                        .shares
                        .insert(id.clone(), answer.workspaces.unwrap_or_default());
                }
                t.visit(t.switch_target(&id));
                cx.notify()
            },
        );
    }
    pub(in crate::shell) fn switch_target(&self, id: &str) -> String {
        let team = self.team();
        let path = self.path[team.len()..]
            .split(['?', '#'])
            .next()
            .unwrap_or_default();
        let prefix = if id.is_empty() {
            String::new()
        } else {
            format!("/teams/{id}")
        };
        match path.split('/').nth(1) {
            Some("pano") => return format!("{prefix}/pano"),
            Some("kanban") => return format!("{prefix}/kanban"),
            _ if !id.is_empty() && project_section(path) && self.has_addon("projects") => {
                return format!("{prefix}/projects");
            }
            _ => {}
        }
        let ws = path
            .strip_prefix("/workspaces/")
            .and_then(|rest| self.board.space(rest.split('/').next()?));
        let name = if team.is_empty() {
            ws.map(|s| s.name.clone()).unwrap_or_default()
        } else {
            screens::account::query(&self.path, "workspace")
        };
        let normalized = name.trim().to_lowercase();
        if id.is_empty() {
            if let Some(w) = ws.or_else(|| {
                self.board.spaces.iter().find(|w| {
                    !name.is_empty()
                        && w.parent.is_empty()
                        && !self.board.archived.contains(&w.id)
                        && w.name.trim().to_lowercase() == normalized
                })
            }) {
                return format!("/workspaces/{}", w.id);
            }
        } else if !name.is_empty()
            && let Some(w) = self
                .connection
                .shares
                .get(id)
                .into_iter()
                .flatten()
                .find(|w| shared_name(w).to_lowercase() == normalized)
        {
            return format!("{prefix}/tasks/active{}", workspace_query(shared_name(w)));
        }
        if name.is_empty() && path.starts_with("/tasks/") {
            return format!("{prefix}{path}");
        }
        self.connection
            .last_pages
            .get(id)
            .cloned()
            .unwrap_or_else(|| format!("{prefix}/tasks/active"))
    }
    pub(in crate::shell) fn team_shares(&self) -> &[client::routes::TeamWorkspace] {
        self.connection
            .shares
            .get(self.team().trim_start_matches("/teams/"))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    pub(super) fn shared_workspaces(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut groups = std::collections::BTreeMap::new();
        for share in self.team_shares() {
            groups
                .entry(shared_name(share).to_lowercase())
                .or_insert_with(Vec::new)
                .push(share);
        }
        let mut nav = column().gap(px(1.));
        if groups.is_empty()
            && (self.demo
                || self
                    .connection
                    .shares
                    .contains_key(self.team().trim_start_matches("/teams/")))
        {
            return nav.child(text("Nothing shared yet.", 11., 16., p.muted).px(px(8.)));
        }
        let selected = screens::account::query(&self.path, "workspace");
        let spaces: std::collections::HashMap<_, _> = self
            .connection
            .team_spaces
            .iter()
            .map(|s| (&s.id, s))
            .collect();
        let parents: HashSet<_> = spaces.values().map(|s| &s.parent).collect();
        for (_, shares) in groups {
            let name = shared_name(shares[0]);
            let suffix = workspace_query(name);
            let base = format!("{}/tasks/active", self.team());
            let path = format!("{base}{suffix}");
            let settings = shares
                .iter()
                .find_map(|s| s.team_workspace_id.as_ref())
                .map(|id| format!("{}/team-workspaces/{id}/settings", self.team()));
            let mut current = vec![];
            let mut workspaces = vec![];
            let mut owners = HashSet::new();
            let mut avatars = row();
            for share in &shares {
                let owner = share.owner.as_ref();
                let label = owner
                    .and_then(|o| {
                        o.name
                            .as_deref()
                            .filter(|n| !n.is_empty())
                            .or(o.additional.get("email").and_then(|v| v.as_str()))
                    })
                    .unwrap_or_default();
                if let Some(o) = owner
                    && owners.insert(&o.user_id)
                    && owners.len() <= 3
                {
                    avatars = avatars.child(
                        div().id(("group-owner", owners.len())).ml(px(-4.)).child(
                            ui::rows::avatar(
                                label,
                                p,
                                16.,
                                o.picture.as_deref().and_then(|url| self.picture(url)),
                            )
                            .tooltip(ui::tooltip::title(label.to_owned())),
                        ),
                    );
                }
                let task = self
                    .search_tasks()
                    .iter()
                    .filter(|t| {
                        Some(&t.key.space) == share.id.as_ref()
                            && matches!(t.status.as_str(), "ongoing" | "blocked")
                            && (!self.demo || matches!(t.key.id.as_str(), "t0" | "t1"))
                    })
                    .min_by_key(|t| t.status != "ongoing");
                if let Some(task) = task {
                    current.push((label, task));
                }
                // The group heading filters tasks. Keep a direct route to the
                // parent and to forks that have no task row of their own.
                if let Some(&space) = share.id.as_ref().and_then(|id| spaces.get(id))
                    && ((!space.parent.is_empty() && task.is_none()) || parents.contains(&space.id))
                {
                    workspaces.push((space, task.map_or(Tone::Idle, Task::tone)));
                }
            }
            if owners.len() > 3 {
                avatars = avatars.child(text(format!("+{}", owners.len() - 3), 9., 12., p.muted));
            }
            let folded = self.folded.contains(&path);
            let fold_key = path.clone();
            let heading = WorkspaceRow {
                name,
                working: current
                    .iter()
                    .filter(|(_, t)| t.status == "ongoing")
                    .count(),
                total: shares.len(),
                queued: 0,
                open: (selected == name && router::resolve(&self.path).main != "V026")
                    || settings
                        .as_ref()
                        .is_some_and(|target| section(&self.path, target)),
            }
            .render(
                path.clone(),
                p,
                icon(VIEWS_ICON, 12., p.muted),
                cx.listener(move |this, _, _, cx| {
                    this.visit(path.clone());
                    cx.notify()
                }),
            )
            .flex_1()
            .min_w_0()
            .child(avatars);
            nav = nav.child(
                row()
                    .group("team-share")
                    .pr(px(8.))
                    .child(heading)
                    .when_some(settings, |d, url| {
                        d.child(
                            button(
                                url.clone(),
                                format!("{name} settings"),
                                p,
                                cx,
                                move |t, _, _| t.visit(url.clone()),
                            )
                            .tooltip(ui::tooltip::title("Settings"))
                            .when(!self.menu, |d| {
                                d.opacity(0.).group_hover("team-share", |d| d.opacity(1.))
                            })
                            .focus_visible(|d| d.opacity(1.))
                            .child(icon(icons::SETTINGS, 14., p.quiet)),
                        )
                    })
                    .when(!current.is_empty() || !workspaces.is_empty(), |d| {
                        d.child(
                            button(
                                format!("fold-{fold_key}"),
                                format!("Toggle {name}"),
                                p,
                                cx,
                                move |t, _, _| {
                                    if !t.folded.remove(&fold_key) {
                                        t.folded.insert(fold_key.clone());
                                    }
                                },
                            )
                            .aria_expanded(!folded)
                            .tooltip(ui::tooltip::title(if folded {
                                "Show tasks"
                            } else {
                                "Hide tasks"
                            }))
                            .child(icon(
                                if folded {
                                    r#"<path stroke-width="2" d="M15.5 19l-7-7 7-7"/>"#
                                } else {
                                    DOWN
                                },
                                14.,
                                p.quiet,
                            )),
                        )
                    }),
            );
            if folded {
                continue;
            }
            for (i, &(space, tone)) in workspaces.iter().enumerate() {
                let path = format!("{}/workspaces/{}", self.team(), space.id);
                nav = nav.child(
                    MemberRow {
                        name: &space.name,
                        task: "",
                        tone,
                        queued: 0,
                        first: i == 0,
                        last: i + 1 == workspaces.len() && current.is_empty(),
                        open: section(&self.path, &path),
                    }
                    .render(
                        path.clone(),
                        p,
                        workspace_icon(space, !space.parent.is_empty(), 10., p),
                        agent_status(space, tone, p),
                        cx.listener(move |t, _, _, cx| {
                            t.visit(path.clone());
                            cx.notify()
                        }),
                    ),
                );
            }
            for (i, (owner, task)) in current.iter().enumerate() {
                let dest = task.key.path(&base);
                let open = section(&self.path, &dest);
                let path = format!("{dest}{suffix}");
                nav = nav.child(
                    MemberRow {
                        name: owner,
                        task: &task.title,
                        tone: task.tone(),
                        queued: 0,
                        first: i == 0 && workspaces.is_empty(),
                        last: i + 1 == current.len(),
                        open,
                    }
                    .render(
                        path.clone(),
                        p,
                        ui::rows::avatar(owner, p, 16., self.picture(&task.owner_picture)),
                        member_mark(&task.key.space, task.tone(), p),
                        cx.listener(move |t, _, _, cx| {
                            t.visit(path.clone());
                            cx.notify()
                        }),
                    ),
                );
            }
        }
        nav
    }
}
