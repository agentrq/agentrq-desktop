// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Board navigation and workspace activity indicators.
use super::*;

fn workspace_color(board: &Board, id: &str, p: Palette) -> u32 {
    let space = board.space(id);
    let connected = space.is_some_and(|s| s.connected);
    let mut active = false;
    let mut blocked = false;
    if space.is_some_and(|s| s.asking) {
        return p.pending;
    }
    for task in board.tasks.iter().filter(|t| t.key.space == id) {
        if task.pending {
            return p.pending;
        }
        active |= task.status == "ongoing";
        blocked |= task.status == "blocked";
    }
    if blocked || active && !connected {
        0xfb2c36
    } else if connected {
        0x00c950
    } else {
        p.rail
    }
}
#[test]
fn workspace_dot_prioritizes_requests_then_blockers() {
    let mut b = Board::demo();
    let p = theme::LIGHT;
    let id = b.tasks[0].key.space.clone();
    b.tasks.truncate(1);
    let i = b.spaces.iter().position(|s| s.id == id).unwrap();
    b.spaces[i].asking = false;
    b.spaces[i].connected = false;
    b.tasks[0].pending = false;
    b.tasks[0].status = "ongoing".into();
    assert_eq!(workspace_color(&b, &id, p), 0xfb2c36);
    b.spaces[i].connected = true;
    assert_eq!(workspace_color(&b, &id, p), 0x00c950);
    b.tasks[0].status = "blocked".into();
    assert_eq!(workspace_color(&b, &id, p), 0xfb2c36);
    b.tasks[0].pending = true;
    assert_eq!(workspace_color(&b, &id, p), p.pending);
    b.spaces[i].asking = true;
    assert_eq!(workspace_color(&b, &id, p), p.pending);
    assert_eq!(workspace_color(&b, "other", p), p.rail);
}
impl Desktop {
    pub(in crate::shell::boards) fn board_header(
        &self,
        id: &str,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let global = id.is_empty();
        let ws = format!("/workspaces/{id}");
        let mut head = row()
            .w_full()
            .flex_none()
            .items_start()
            .px(px(16.))
            .pt(crate::screens::page_top(32.))
            .gap(px(8.))
            .h(crate::screens::page_top(32.) + px(if global { 56. } else { 64. }));
        let narrow = self.pages.narrow_board && !global;
        let mut menu = vec![];
        let mut group = bar(p)
            .id("board-tabs")
            .debug_selector(|| "page-tabs".into())
            .role(Role::TabList)
            .aria_label("Task views");
        let team = !self.team().is_empty();
        for (index, (key, svg)) in task_list::VIEWS
            .into_iter()
            .filter(|(key, _)| !team || *key != "pending")
            .enumerate()
        {
            let path = if global {
                if key == "kanban" {
                    format!("{}/kanban{}", self.team(), suffix(&self.path))
                } else {
                    format!("{}/tasks/{key}{}", self.team(), suffix(&self.path))
                }
            } else if key == "kanban" {
                format!("{ws}/board")
            } else {
                format!("{ws}?filter={key}")
            };
            if narrow {
                if key != "kanban" {
                    menu.push((label(key).to_string(), path));
                }
                continue;
            }
            group = group.child(
                button(
                    key,
                    if key == "kanban" {
                        "Kanban board"
                    } else {
                        label(key)
                    },
                    p,
                    cx,
                    move |t, _, _| t.pick_task_view(key, path.clone()),
                )
                .role(Role::Tab)
                .aria_selected(key == "kanban")
                .on_key_down(ui::rows::tab_arrows(
                    index,
                    task_list::VIEWS.len() - usize::from(team),
                ))
                .w(px(30.))
                .h(px(28.))
                .justify_center()
                .when(key == "kanban", |d| {
                    d.bg(rgb(if self.dark { p.rail } else { p.stage }))
                        .shadow(ui::theme::shadow_sm())
                })
                .child(icon(
                    svg,
                    14.,
                    if key == "kanban" { p.accent } else { p.quiet },
                )),
            )
        }
        if narrow {
            group = row().id("board-tabs-compact").child(
                button("board-switch", "Task views", p, cx, move |t, w, cx| {
                    let paths = menu.iter().map(|v| v.1.clone()).collect::<Vec<_>>();
                    t.choose(
                        "Task views",
                        menu.iter().map(|v| v.0.clone()).collect(),
                        None,
                        p,
                        w,
                        cx,
                        move |t, i, _, _| t.pick_task_view("list", paths[i].clone()),
                    )
                })
                .size(px(32.))
                .justify_center()
                .border_1()
                .border_color(rgb(p.line))
                .child(icon(ui::icons::FILTERS, 14., p.quiet)),
            );
        }
        if global {
            head = head
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(
                            text("Kanban", 24., 32., p.button)
                                .truncate()
                                .debug_selector(|| "page-heading".into())
                                .font_weight(FontWeight::BLACK),
                        )
                        .child(
                            text(
                                if team {
                                    "Every shared workspace's tasks on one board."
                                } else {
                                    "Every workspace's tasks on one board."
                                },
                                12.,
                                16.,
                                p.quiet,
                            )
                            .truncate(),
                        ),
                )
                .child(group)
        } else {
            let space = self.board.space(id);
            let path = ws.clone();
            let name = space
                .map_or(id, |s| s.name.as_str())
                .to_lowercase()
                .replace(' ', "-");
            head = head
                .child(
                    button("to-list", "Back to the task list", p, cx, move |t, _, _| {
                        t.visit(path.clone())
                    })
                    .flex_1()
                    .h(px(32.))
                    .gap(px(12.))
                    .min_w_0()
                    .child(
                        div()
                            .flex_none()
                            .size(px(if narrow { 8. } else { 10. }))
                            .rounded_full()
                            .bg(rgb(workspace_color(&self.board, id, p)))
                            .id("board-workspace-status")
                            .debug_selector(|| "page-dot".into())
                            .role(Role::Status)
                            .aria_label(if space.is_some_and(|s| s.asking) {
                                "Waiting for you in its terminal"
                            } else if space.is_some_and(|s| s.connected) {
                                "Agent Online"
                            } else {
                                "Agent Offline"
                            }),
                    )
                    .child(
                        text(
                            format!("{name} / Board"),
                            if narrow { 18. } else { 24. },
                            if narrow { 22.5 } else { 30. },
                            p.muted,
                        )
                        .font_weight(FontWeight::BLACK)
                        .debug_selector(|| "page-heading".into())
                        .truncate(),
                    ),
                )
                .when(narrow || self.pages.board_hint, |d| {
                    d.child(
                        button("board-search", "Search tasks", p, cx, |t, _, _| {
                            t.popup = Some(Popup::Find)
                        })
                        .h(px(32.))
                        .when(narrow, |s| {
                            s.w(px(32.))
                                .justify_center()
                                .border_1()
                                .border_color(rgb(p.line))
                                .child(icon(SEARCH, 14., p.quiet))
                        })
                        .when(!narrow, |s| {
                            s.gap(px(6.))
                                .child(
                                    text(shortcut_hint!("", "K", ""), 10., 16., p.quiet)
                                        .border_1()
                                        .border_color(rgb(p.rail))
                                        .rounded(px(4.))
                                        .px(px(6.)),
                                )
                                .child(text("Search tasks", 10., 15., p.quiet))
                        }),
                    )
                })
                .child(group.mr(px(8.)));
            for (label, part, svg) in [
                ("Analytics", "analytics", ui::icons::ANALYTICS),
                ("Skills", "settings?tab=skills", ui::icons::SKILLS),
                ("Settings", "settings", ui::icons::SETTINGS),
            ] {
                let path = format!("{ws}/{part}");
                head = head.child(
                    button(label, label, p, cx, move |t, _, _| t.visit(path.clone()))
                        .size(px(32.))
                        .border_1()
                        .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                        .bg(rgb(p.stage))
                        .rounded(px(8.))
                        .shadow(theme::shadow_sm())
                        .tooltip(ui::tooltip::title(label))
                        .justify_center()
                        .child(icon(svg, 14., p.quiet)),
                )
            }
        }
        if global && !self.team().is_empty() {
            use task_list::Dimension::*;
            let shared = screens::account::query(&self.path, "workspace");
            let member = screens::account::query(&self.path, "member");
            for by in [Member, Workspace] {
                let value = if by == Workspace {
                    shared.as_str()
                } else {
                    member.as_str()
                };
                let name = self.team_label(by, value).to_owned();
                head = head.child(
                    self.team_filter_button(by, name.clone(), p, cx)
                        .h(px(32.))
                        .max_w(px(if self.pages.narrow_board { 92. } else { 144. }))
                        .px(px(8.))
                        .border_1()
                        .border_color(rgb(p.line))
                        .rounded(px(8.))
                        .gap(px(6.))
                        .children(self.filter_avatar(by, value, p))
                        .child(text(name, 12., 16., p.button).truncate())
                        .child(icon(
                            r#"<path stroke-width="2" d="M19 9l-7 7-7-7"/>"#,
                            12.,
                            p.muted,
                        )),
                );
            }
            return head;
        }
        let ink = if self.dark { 0x09090b } else { 0xffffff };
        head.child(div().mt(px(8.)).w(px(1.)).h(px(16.)).bg(rgb(p.line)))
            .child(
                button("new", "New task", p, cx, move |t, _, _| {
                    if global {
                        t.popup = Some(Popup::New)
                    } else {
                        t.visit(format!("{ws}/tasks/new"))
                    }
                })
                .w(px(if self.pages.narrow_board { 38. } else { 107. }))
                .shadow(theme::shadow_sm())
                .h(px(32.))
                .gap(px(8.))
                .justify_center()
                .bg(rgb(p.ink))
                .rounded(px(4.))
                .child(icon(ui::icons::ADD, 14., ink))
                .when(!self.pages.narrow_board, |d| {
                    d.child(ui::rows::tracked(
                        "NEW TASK",
                        10.,
                        1.,
                        ink,
                        FontWeight::BOLD,
                    ))
                }),
            )
    }
}
