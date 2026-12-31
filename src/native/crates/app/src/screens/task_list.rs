// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V028 • Task lists. Keep the scroll handle alive across route changes.
use super::*;

const FILTERS: &str = r#"<path d="M3 6h12M3 11h8M3 16h6m8-7v11m-4-7 4-4 4 4"/>"#;
impl Desktop {
    pub(super) fn tasks(&mut self, p: Palette, narrow: bool, cx: &Context<Self>) -> Div {
        let filter = filter(&self.path);
        let heading = match filter {
            "active" | "completed" | "ongoing" => format!("{} Tasks", label(filter)),
            _ => label(filter).into(),
        };
        let mut toolbar = row().gap(px(8.));
        if narrow {
            for (id, svg, popup) in [
                ("Search", SEARCH, Popup::Find),
                ("Filters", FILTERS, Popup::Filters),
            ] {
                toolbar = toolbar.child(
                    button(id, id, p, cx, move |t, _, _| t.popup = Some(popup))
                        .size(px(32.))
                        .justify_center()
                        .bg(rgb(p.stage))
                        .shadow_sm()
                        .border_1()
                        .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                        .child(icon(svg, 14., p.quiet)),
                );
            }
        } else {
            let mut switch = bar(p);
            for (id, svg) in VIEWS {
                if !self.team().is_empty() && id == "pending" {
                    continue;
                }
                let path = if id == "kanban" {
                    format!("{}/kanban", self.team())
                } else {
                    format!("{}/tasks/{id}", self.team())
                };
                switch = switch.child(
                    button(
                        id,
                        if id == "kanban" {
                            "Kanban board"
                        } else {
                            label(id)
                        },
                        p,
                        cx,
                        move |t, _, _| t.visit(path.clone()),
                    )
                    .w(px(30.))
                    .h(px(28.))
                    .justify_center()
                    .when(id == filter, |d| {
                        d.bg(rgb(if self.dark { p.rail } else { p.stage }))
                            .shadow_sm()
                    })
                    .child(icon(
                        svg,
                        14.,
                        if id == filter { p.accent } else { p.quiet },
                    )),
                );
            }
            toolbar = toolbar.child(switch)
        }
        let ink = if self.dark { 0x09090b } else { 0xffffff };
        toolbar = toolbar
            .child(div().w(px(1.)).h(px(16.)).bg(rgb(p.line)))
            .child(
                button("new", "New task", p, cx, |t, _, _| {
                    t.popup = Some(Popup::New)
                })
                .w(px(if narrow { 38. } else { 107. }))
                .justify_center()
                .gap(px(8.))
                .h(px(32.))
                .bg(rgb(p.ink))
                .shadow_sm()
                .rounded(px(4.))
                .child(icon(PLUS, 16., ink))
                .when(!narrow, |d| {
                    d.child(caps("NEW TASK", ink).font_weight(FontWeight::BOLD))
                }),
            );
        let pad = if narrow { 24. } else { 16. };
        let mut items = Vec::new();
        let tasks = self.search_tasks();
        for &status in groups(filter) {
            let mut rows: Vec<_> = tasks
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    if status == "pending" {
                        t.pending
                    } else {
                        t.status == status
                    }
                })
                .filter(|(_, t)| {
                    !self.demo || self.team().is_empty() || matches!(t.key.id.as_str(), "t0" | "t1")
                })
                .map(|(i, _)| i)
                .collect();
            if matches!(status, "notstarted" | "ongoing" | "blocked") {
                rows.sort_by(|a, b| tasks[*a].order.total_cmp(&tasks[*b].order));
            }
            if rows.is_empty()
                && (matches!(status, "blocked" | "rejected")
                    || status == "cron" && filter != "scheduled")
            {
                continue;
            }
            items.push((status, rows.len(), None));
            items.extend(rows.into_iter().map(|i| (status, 0, Some(i))));
        }
        let next = self
            .team()
            .is_empty()
            .then(|| self.board.pages.get(filter).copied().flatten())
            .flatten();
        let count = items.len() + usize::from(next.is_some());
        let state = list_state(&mut self.lists, self.path.clone(), count);
        let list = list(
            state,
            cx.processor(move |this, index: usize, _, cx| {
                if index == items.len() {
                    let name = crate::model::filter(&this.path).to_owned();
                    return button("next-page", "Load More", p, cx, move |t, _, _| {
                        t.dispatch(Command::Page(name.clone(), next.unwrap()))
                    })
                    .mx(px(pad))
                    .mt(px(8.))
                    .h(px(29.))
                    .border_1()
                    .border_dashed()
                    .border_color(rgb(p.line))
                    .justify_center()
                    .child(text("Load More", 10., 15., p.quiet).font_weight(FontWeight::SEMIBOLD))
                    .into_any_element();
                }
                let (status, length, task) = items[index];
                let mut section = column()
                    .px(px(pad))
                    .when(narrow && index + 1 == count, |d| d.pb(px(80.)));
                if let Some(i) = task {
                    let filter = crate::model::filter(&this.path);
                    let task = &this.search_tasks()[i];
                    let space = this.board.space(&task.key.space);
                    let name = space.map_or(task.key.space.as_str(), |s| &s.name);
                    let fork = space.is_some_and(|s| !s.parent.is_empty());
                    let workspace = || {
                        row()
                            .gap(px(4.))
                            .when(fork, |d| {
                                d.child(icon(icons::FORK, if narrow { 12. } else { 10. }, p.quiet))
                            })
                            .when(!narrow, |d| {
                                d.w(px(160.))
                                    .px(px(6.))
                                    .h(px(19.))
                                    .rounded(px(4.))
                                    .bg(rgb(p.hover))
                                    .font_weight(FontWeight::MEDIUM)
                            })
                            .child(
                                (if narrow {
                                    text(name.to_owned(), 11., 16., p.quiet)
                                } else {
                                    ui::rows::tracked(
                                        &name.to_uppercase(),
                                        9.6,
                                        0.48,
                                        p.quiet,
                                        FontWeight::MEDIUM,
                                    )
                                })
                                .min_w_0()
                                .truncate(),
                            )
                    };
                    let path = task.key.path(&format!("{}/tasks/{filter}", this.team()));
                    let line = row()
                        .w_full()
                        .h(px(20.))
                        .gap(px(if narrow { 10. } else { 12. }))
                        .child(ui::rows::task_dot(task.tone(), p))
                        .when(!narrow, |d| d.child(workspace()))
                        .child(
                            text(
                                task.title.clone(),
                                13.,
                                20.,
                                if this.dark { 0xe4e4e7 } else { 0x364153 },
                            )
                            .font_weight(FontWeight::MEDIUM)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                        )
                        .when(!this.team().is_empty(), |d| {
                            d.child(text(task.owner.clone(), 11., 16., p.quiet))
                        })
                        .child(if narrow {
                            text(task.age.clone(), 11., 16., p.quiet)
                                .font_weight(FontWeight::MEDIUM)
                        } else {
                            let age = if task.age.is_empty() {
                                String::new()
                            } else {
                                format!("{} AGO", task.age.to_uppercase())
                            };
                            row().w(px(114.)).justify_end().child(ui::rows::tracked(
                                &age,
                                10.,
                                0.45,
                                p.quiet,
                                FontWeight::MEDIUM,
                            ))
                        });
                    let selected = task.key.clone();
                    let swipe = task.key.clone();
                    let menu_key = task.key.clone();
                    let review = task.key.clone();

                    section = section.child(
                        row()
                            .group("task-row")
                            .relative()
                            .flex_none()
                            .child(
                                button(path.clone(), task.title.clone(), p, cx, move |t, _, _| {
                                    t.visit(path.clone())
                                })
                                .flex_col()
                                .min_w_0()
                                .flex_1()
                                .when(this.team().is_empty(), |d| {
                                    d.on_scroll(cx.listener(
                                        move |t, e: &gpui::ScrollEvent, _, cx| {
                                            let delta = e.delta.pixel_delta(px(16.));
                                            if delta.x < px(-8.) && delta.x.abs() > delta.y.abs() {
                                                t.selected = swipe.clone();
                                                t.popup = Some(Popup::Task);
                                                cx.stop_propagation();
                                                cx.notify();
                                            }
                                        },
                                    ))
                                    .on_mouse_down(
                                        gpui::MouseButton::Right,
                                        cx.listener(move |t, _, _, cx| {
                                            t.selected = selected.clone();
                                            t.popup = Some(Popup::Task);
                                            cx.notify();
                                        }),
                                    )
                                })
                                .justify_center()
                                .h(px(if narrow { 48. } else { 40. }))
                                .child(line)
                                .when(narrow, |d| {
                                    d.child(workspace().w_full().h(px(16.)).pl(px(16.)))
                                }),
                            )
                            .when(status == "pending" && this.team().is_empty(), |d| {
                                d.child(
                                    button(
                                        format!("review-{}", task.key.id),
                                        "Review",
                                        p,
                                        cx,
                                        move |t, _, _| t.visit(review.path("/tasks/pending")),
                                    )
                                    .p(px(6.))
                                    .child("Review"),
                                )
                            })
                            .when(this.team().is_empty(), |d| {
                                d.child(
                                    button(
                                        format!("more-{}", task.key.id),
                                        "Task actions",
                                        p,
                                        cx,
                                        move |t, _, _| {
                                            t.selected = menu_key.clone();
                                            t.popup = Some(Popup::Task)
                                        },
                                    )
                                    .absolute()
                                    .right(px(if status == "pending" { 62. } else { 0. }))
                                    .size(px(24.))
                                    .bg(rgb(p.stage))
                                    .opacity(0.)
                                    .group_hover("task-row", |d| d.opacity(1.))
                                    .focus_visible(|d| d.opacity(1.))
                                    .justify_center()
                                    .child(icon(
                                        icons::MENU,
                                        16.,
                                        p.quiet,
                                    )),
                                )
                            }),
                    );
                    if status == "pending"
                        && this.team().is_empty()
                        && (task.proposal || task.permission.is_some())
                    {
                        let mut detail = column().gap(px(6.)).pl(px(18.)).pb(px(12.));
                        let mut actions = row().gap(px(8.));
                        let mut allow = true;
                        if let Some(prompt) = &task.permission {
                            let limit = if narrow { 32 } else { 80 };
                            let lines = prompt
                                .input
                                .split('\n')
                                .map(|s| s.chars().count().max(1).div_ceil(limit))
                                .sum::<usize>();
                            allow = prompt.whole && lines <= 4;
                            detail = detail.child(
                                text(prompt.tool.clone(), 12., 18., p.ink)
                                    .font_weight(FontWeight::SEMIBOLD),
                            );
                            if lines <= 4 {
                                detail = detail.child(
                                    text(prompt.input.clone(), 12., 18., p.button)
                                        .p(px(8.))
                                        .bg(rgb(p.hover)),
                                );
                            }
                            if !allow {
                                detail = detail.child(text(
                                    "Open the task to review the request.",
                                    12.,
                                    18.,
                                    p.pending,
                                ))
                            }
                        }
                        for (label, yes) in [("Allow", true), ("Deny", false)] {
                            if yes && !allow {
                                continue;
                            }
                            let k = task.key.clone();
                            let request = task
                                .permission
                                .as_ref()
                                .map(|q| (q.message.clone(), q.request.clone()));
                            actions = actions.child(
                                answer(
                                    format!("{label}-{}", k.id),
                                    label,
                                    p,
                                    cx,
                                    move |t, _, _| {
                                        if let Some((id, req)) = &request {
                                            t.dispatch(Command::Permission(
                                                k.clone(),
                                                id.clone(),
                                                req.clone(),
                                                yes,
                                            ))
                                        } else {
                                            t.dispatch(Command::Change(
                                                k.clone(),
                                                Change::Proposal(yes),
                                            ))
                                        }
                                    },
                                )
                                .px(px(12.))
                                .py(px(6.))
                                .bg(rgb(if yes { p.ink } else { 0xb42318 }))
                                .text_color(rgb(if yes { p.stage } else { 0xffffff }))
                                .child(label),
                            )
                        }
                        section = section.child(detail.child(actions))
                    }
                } else {
                    let title = if status == "pending" {
                        "Action Required"
                    } else {
                        label(status)
                    };
                    section = section.when(index > 0, |d| d.pt(px(16.))).child(
                        row()
                            .gap(px(12.))
                            .h(px(15.))
                            .relative()
                            .top(px(1.))
                            .mb(px(if narrow { 6. } else { 12. }))
                            .child(caps(title, p.quiet).font_weight(FontWeight::SEMIBOLD))
                            .child(badge(length, p)),
                    );
                    if length == 0 {
                        section = section.child(
                            text(
                                format!("No {} tasks found.", title.to_lowercase()),
                                11.,
                                17.,
                                if this.dark { p.muted } else { p.quiet },
                            )
                            .font_weight(FontWeight::MEDIUM)
                            .relative()
                            .px(px(17.))
                            .pt(px(16.))
                            .pb(px(18.))
                            .child(ui::rows::dashed_outline(p.line, 12.)),
                        );
                    }
                }
                section.into_any_element()
            }),
        )
        .min_h_0()
        .flex_1()
        .w_full();
        column()
            .size_full()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .px(px(pad))
                    .pt(px(if narrow { 24. } else { 16. }))
                    .pb(px(32.))
                    .gap(px(16.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(if narrow { 18. } else { 24. }))
                            .line_height(px(if narrow { 23. } else { 30. }))
                            .font_weight(FontWeight::BLACK)
                            .truncate()
                            .child(heading),
                    )
                    .child(toolbar),
            )
            .child(list)
    }
}
pub(super) const VIEWS: [(&str, &str); 6] = [
    (
        "active",
        r#"<path d="M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z"/>"#,
    ),
    (
        "notstarted",
        r#"<path d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2"/>"#,
    ),
    (
        "pending",
        r#"<path d="M10 9v6m4-6v6m7-3a9 9 0 11-18 0 9 9 0 0118 0z"/>"#,
    ),
    ("ongoing", r#"<path d="M13 10V3L4 14h7v7l9-11h-7z"/>"#),
    (
        "completed",
        r#"<path d="M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z"/>"#,
    ),
    (
        "kanban",
        r#"<path d="M4 5a1 1 0 011-1h3a1 1 0 011 1v14a1 1 0 01-1 1H5a1 1 0 01-1-1V5zM15 5a1 1 0 011-1h3a1 1 0 011 1v9a1 1 0 01-1 1h-3a1 1 0 01-1-1V5z"/>"#,
    ),
];
