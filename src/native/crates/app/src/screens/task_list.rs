// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V028 • Task lists. Keep the scroll handle alive across route changes.
use super::*;
#[path = "task_list/groups.rs"]
mod grouping;
#[path = "task_list/rows.rs"]
mod rows;
pub(in crate::shell) use grouping::sections;
use rows::answers_here;
#[cfg(test)]
use rows::made_ago;
pub(super) use rows::{
    answer_row, blocker_hint, permission_preview, review_permission, row_actions, task_line,
};
use std::rc::Rc;
use ui::tooltip::{Hint, Side};

pub(super) fn status_dot(task: &Task, waiting: bool, dark: bool, p: Palette) -> Div {
    if waiting || task.pending {
        return ui::rows::task_dot(Tone::Pending, p);
    }
    let color = match task.status.as_str() {
        "cron" => 0x53eafd,
        "paused" if dark => 0xff8904,
        "paused" => 0xffb86a,
        "rejected" => 0xfb2c36,
        _ => return ui::rows::task_dot(task.tone(), p),
    };
    ui::rows::task_dot(Tone::Idle, p)
        .bg(rgb(color))
        .when(task.status == "cron", |d| {
            d.shadow(vec![
                gpui::BoxShadow::new(px(0.), px(0.), rgba(0x67e8f966).into()).blur_radius(px(4.)),
            ])
        })
}

#[cfg(test)]
thread_local! {
    static PATHS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn list_path(task: &Task, base: &str, suffix: &str) -> String {
    #[cfg(test)]
    PATHS_BUILT.set(PATHS_BUILT.get() + 1);
    let mut path = task.key.path(base);
    if base.starts_with("/tasks/") && work::listed_as(&task.status, &task.schedule) == "cron" {
        path.push_str("/instances");
    }
    path + suffix
}

// A header has no task index. Load More, when present, follows the last row.
type ListItem = (&'static str, usize, Option<usize>);

/// Cache indices, never task content or handlers. A new board, a structural
/// patch, folding or the next clock minute invalidates the personal list.
/// Team filters use a separate feed and do not share this snapshot.
#[derive(Clone)]
pub(super) struct Layout {
    filter: String,
    minute: i64,
    size: usize,
    items: Rc<Vec<ListItem>>,
    parts: Rc<HashMap<usize, (String, String)>>,
    headings: Rc<HashMap<usize, &'static str>>,
    total: usize,
    more: bool,
    bare: bool,
}

pub(super) fn same_position(a: &Task, b: &Task) -> bool {
    a.key == b.key
        && a.status == b.status
        && a.pending == b.pending
        && a.human == b.human
        && a.asks == b.asks
        && a.updated == b.updated
        && a.last_word == b.last_word
        && a.order == b.order
        && a.schedule == b.schedule
        && a.missed_at == b.missed_at
}

fn destination(items: &[ListItem], count: usize, from: usize, key: &str) -> Option<usize> {
    let stop = |&i: &usize| i == items.len() || items[i].2.is_some();
    match key {
        "home" => (0..count).find(stop),
        "end" => (0..count).rfind(stop),
        "up" => (0..from).rfind(stop).or(Some(from)),
        "down" => (from + 1..count).find(stop).or(Some(from)),
        _ => None,
    }
}

#[test]
fn navigation_skips_headers_and_includes_the_page_button() {
    let header = ("ongoing", 1, None);
    let items = [
        header,
        ("ongoing", 1, Some(5)),
        header,
        ("blocked", 2, Some(0)),
        header,
    ];
    for (from, key, to) in [
        (1, "up", 1),
        (1, "down", 3),
        (3, "up", 1),
        (3, "down", 3),
        (1, "end", 3),
        (3, "home", 1),
    ] {
        assert_eq!(destination(&items, 5, from, key), Some(to));
    }
    assert_eq!(destination(&items, 6, 3, "down"), Some(5));
    assert_eq!(destination(&items, 6, 5, "up"), Some(3));
    assert_eq!(destination(&items, 6, 1, "end"), Some(5));
    assert_eq!(destination(&items, 6, 1, "enter"), None);
}

pub(in crate::shell) fn section_heading(
    id: &'static str,
    title: &'static str,
    count: usize,
    folded: bool,
    p: Palette,
    cx: &Context<Desktop>,
) -> Stateful<Div> {
    let tone = match id {
        "needs" => Some(Tone::Pending),
        "stuck" => Some(Tone::Blocked),
        "ongoing" => Some(Tone::Ongoing),
        "notstarted" => Some(Tone::NotStarted),
        "recent" => Some(Tone::Completed),
        _ => None,
    };
    let toggle = button(format!("section-{id}"), title, p, cx, move |t, _, _| {
        t.task_layout = None;
        t.connection.drafts.toggle_section(id);
    })
    .aria_expanded(!folded)
    .px(px(8.))
    .gap(px(8.)).h(px(32.))
    .when_some(tone, |d,tone| d.child(row().size(px(20.)).child(icons::mark(tone,p,0,false))))
    .when(id=="cron",|d|{
        let clock = r#"<circle cx="12" cy="12" r="9" stroke-width="2"/><path d="M12 7v5l3 2" stroke-width="2"/>"#;
        d.child(row().size(px(20.)).child(icon(clock,16.,if p.stage==theme::DARK.stage{0x00d3f2}else{0x00b8db})))
    })
    .child(ui::rows::tracked(&title.to_uppercase(),10.,1.,p.quiet,FontWeight::SEMIBOLD))
    .child(badge(count,p))
    .when(folded,|d|d.child(icon(r#"<path d="M9 6l6 6-6 6" stroke-width="2"/>"#,12.,p.quiet)));
    row()
        .id(format!("heading-{id}"))
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(format!("{title}, {count}"))
        .gap(px(8.))
        .when(!folded, |d| d.mb(px(2.)))
        .child(toggle)
        .when(id == "stuck", |d| {
            d.child(text("Blocked, or the agent is offline", 11., 16., p.muted).truncate())
        })
}

pub(in crate::shell) fn empty_label(filter: &str) -> &'static str {
    match filter {
        "scheduled" => "No scheduled tasks configured.",
        "pending" => "No tasks pending your attention.",
        "notstarted" => "No tasks waiting to start.",
        "completed" => "No completed tasks found.",
        "ongoing" => "No tasks currently in progress.",
        _ => "No active tasks found (includes not started and ongoing).",
    }
}

use ui::icons::FILTERS;
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Dimension {
    Member,
    Workspace,
}
use Dimension::*;
impl Dimension {
    pub(super) fn all(self) -> &'static str {
        match self {
            Member => "All members",
            Workspace => "All workspaces",
        }
    }
    fn query(self) -> &'static str {
        match self {
            Member => "member",
            Workspace => "workspace",
        }
    }
}

fn with_filter(path: &str, by: Dimension, value: &str) -> String {
    let (page, hash) = path.split_at(path.find('#').unwrap_or(path.len()));
    let (page, query) = page.split_once('?').unwrap_or((page, ""));
    let mut fields = url::form_urlencoded::Serializer::new(String::new());
    for (name, val) in url::form_urlencoded::parse(query.as_bytes()) {
        if name != by.query() {
            fields.append_pair(&name, &val);
        }
    }
    if !value.is_empty() {
        fields.append_pair(by.query(), value);
    }
    let query = fields.finish();
    if query.is_empty() {
        format!("{page}{hash}")
    } else {
        format!("{page}?{query}{hash}")
    }
}

const TEAM_PAGE: usize = 10;
fn page_rows(rows: &mut Vec<usize>, left: &mut usize) -> bool {
    let more = rows.len() > *left;
    rows.truncate(*left);
    *left -= rows.len();
    more
}

#[test]
fn team_filters_preserve_each_other_and_the_current_view() {
    let path = "/teams/a/kanban?member=42&workspace=Lab#card";
    let edit = with_filter(path, Workspace, "A & B");
    assert_eq!(edit, "/teams/a/kanban?member=42&workspace=A+%26+B#card");
    assert_eq!(
        with_filter(&edit, Member, ""),
        "/teams/a/kanban?workspace=A+%26+B#card"
    );
    assert_eq!(
        with_filter("/teams/a/tasks/active?member=42", Member, ""),
        "/teams/a/tasks/active"
    );
    let mut left = TEAM_PAGE;
    assert!(!page_rows(&mut vec![0; 7], &mut left));
    let mut rows = vec![1, 2, 3, 4];
    assert!(page_rows(&mut rows, &mut left));
    assert_eq!(rows, [1, 2, 3]);
    assert_eq!(left, 0);
}
fn owner_label(owner: &client::routes::TeamOwner) -> &str {
    owner
        .name
        .as_deref()
        .filter(|v| !v.is_empty())
        .or(owner.additional.get("email").and_then(|v| v.as_str()))
        .or(owner.user_id.as_deref())
        .unwrap_or_default()
}
#[gpui::test]
fn team_filters_distinguish_namesakes_and_include_idle_owners(_cx: &mut gpui::TestAppContext) {
    let mut app = Desktop::new("/teams/red/tasks/active".into(), true, false);
    let spaces = app.connection.shares.get_mut("red").unwrap();
    spaces[1].owner.as_mut().unwrap().name = Some("Kai Patel".into());
    spaces[1].shared_name = Some(" observatory ".into());
    let mut empty = spaces[1].clone();
    empty.id = Some("idle".into());
    empty.name = Some("Studio".into());
    empty.shared_name = None;
    spaces.push(empty);
    assert_eq!(app.team_choices(Member).len(), 3);
    assert_eq!(app.team_choices(Workspace), ["", "Observatory", "Studio"]);
    assert_eq!(app.team_label(Member, "u1"), "Kai Patel");
    assert!(app.team_matches(&app.search_tasks()[0], "u0", "OBSERVATORY"));
    assert!(!app.team_matches(&app.search_tasks()[1], "u0", ""));
    assert!(!app.team_matches(&app.search_tasks()[0], "", "Studio"));
    for by in [Member, Workspace] {
        assert!(app.filter_avatar(by, "", theme::LIGHT).is_none());
        assert!(app.filter_avatar(by, "missing", theme::LIGHT).is_none());
        assert!(
            app.filter_avatar(by, app.team_choices(by)[1], theme::LIGHT)
                .is_some()
        );
    }
}

impl Desktop {
    fn team_matches(&self, task: &Task, member: &str, workspace: &str) -> bool {
        if member.is_empty() && workspace.is_empty() {
            return true;
        }
        let share = self
            .team_shares()
            .iter()
            .find(|s| s.id.as_ref() == Some(&task.key.space));
        let owner = if task.owner_id.is_empty() {
            share
                .and_then(|s| s.owner.as_ref()?.user_id.as_deref())
                .unwrap_or_default()
        } else {
            &task.owner_id
        };
        (member.is_empty() || member == owner)
            && (workspace.is_empty()
                || share
                    .is_some_and(|s| sidebar::same_name(sidebar::shared_name(s), workspace.trim())))
    }
    fn team_choices(&self, by: Dimension) -> Vec<&str> {
        let mut seen = std::collections::HashSet::new();
        let mut choices: Vec<_> = self
            .team_shares()
            .iter()
            .filter_map(|s| match by {
                Member => s.owner.as_ref()?.user_id.as_deref(),
                Workspace => Some(sidebar::shared_name(s)),
            })
            .filter(|key| {
                !key.is_empty()
                    && seen.insert(if by == Workspace {
                        key.to_lowercase()
                    } else {
                        key.to_string()
                    })
            })
            .collect();
        choices.sort_by_cached_key(|key| self.team_label(by, key).to_lowercase());
        choices.insert(0, "");
        choices
    }
    pub(super) fn team_label<'a>(&'a self, by: Dimension, key: &'a str) -> &'a str {
        if key.is_empty() {
            by.all()
        } else if by == Member {
            self.team_shares()
                .iter()
                .filter_map(|s| s.owner.as_ref())
                .find(|o| o.user_id.as_deref() == Some(key))
                .map(owner_label)
                .unwrap_or(key)
        } else {
            key
        }
    }
    pub(super) fn filter_avatar(&self, by: Dimension, key: &str, p: Palette) -> Option<Div> {
        if key.is_empty() {
            return None;
        }
        let mut seen = std::collections::HashSet::new();
        let mut stack = row();
        for share in self.team_shares() {
            let Some(owner) = &share.owner else { continue };
            if match by {
                Member => owner.user_id.as_deref() != Some(key),
                Workspace => !sidebar::same_name(sidebar::shared_name(share), key),
            } || !seen.insert(&owner.user_id)
            {
                continue;
            }
            if seen.len() <= 3 {
                stack = stack.child(
                    div()
                        .id(("filter-person", seen.len()))
                        .when(seen.len() > 1, |d| d.ml(px(-4.)))
                        .child(ui::rows::avatar(
                            owner_label(owner),
                            p,
                            16.,
                            owner.picture.as_deref().and_then(|url| self.picture(url)),
                        )),
                );
            }
        }
        if seen.len() > 3 {
            stack = stack.child(text(format!("+{}", seen.len() - 3), 10., 14., p.quiet))
        }
        (!seen.is_empty()).then_some(stack)
    }
    pub(super) fn team_filter_button(
        &self,
        by: Dimension,
        label: String,
        p: Palette,
        cx: &Context<Self>,
    ) -> gpui::Stateful<Div> {
        let anchor = std::rc::Rc::new(std::cell::Cell::new(gpui::Point::<gpui::Pixels>::default()));
        let point = anchor.clone();
        button(by.all(), label, p, cx, move |t, _, _| {
            t.popup = Some(Popup::TeamFilter(by, point.get()));
        })
        .opener(
            matches!(self.popup,Some(Popup::TeamFilter(current,_)) if current==by),
            cx.listener(Desktop::close_menu),
        )
        .relative()
        .child(
            gpui::canvas(
                move |bounds, _, _| anchor.set(bounds.bottom_right()),
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0(),
        )
    }
    pub(super) fn team_options(&self, by: Dimension, p: Palette, cx: &Context<Self>) -> Div {
        let selected = screens::account::query(&self.path, by.query());
        let mut options = column();
        for (i, key) in self.team_choices(by).into_iter().enumerate() {
            let name = self.team_label(by, key).to_owned();
            let path = with_filter(&self.path, by, key);
            options = options.child(
                button(
                    ("team-filter", i),
                    name.clone(),
                    p.selectable(key == selected, theme::Interaction::Row),
                    cx,
                    move |t, _, _| {
                        t.visit(path.clone());
                        t.dismiss();
                    },
                )
                .role(Role::MenuItem)
                .aria_selected(key == selected)
                .min_h(px(28.))
                .px(px(8.))
                .gap(px(8.))
                .when(key == selected, |d| d.bg(rgb(p.hover)))
                .child(div().size(px(14.)).when(key == selected, |d| {
                    d.child(icon(
                        r#"<path stroke-width="2.5" d="M5 13l4 4L19 7"/>"#,
                        14.,
                        p.ink,
                    ))
                }))
                .when(by == Member, |d| {
                    d.child(div().size(px(16.)).children(self.filter_avatar(by, key, p)))
                })
                .child(
                    text(name, 12., 16., p.ink)
                        .truncate()
                        .font_weight(if key == selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        }),
                )
                .when(by == Workspace, |d| {
                    d.child(div().flex_1())
                        .children(self.filter_avatar(by, key, p))
                }),
            );
        }
        options
    }

    pub(super) fn task_switcher(
        &self,
        suffix: &str,
        board: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let team = !self.team().is_empty();
        let filter = filter(&self.path);
        let mut switch = bar(p)
            .id("views")
            .role(Role::TabList)
            .aria_label("Task views");
        for (index, (id, svg)) in VIEWS
            .into_iter()
            .filter(|(id, _)| (!team || *id != "pending") && (board || *id != "kanban"))
            .enumerate()
        {
            let path = if id == "kanban" {
                format!("{}/kanban{suffix}", self.team())
            } else {
                format!("{}/tasks/{id}{suffix}", self.team())
            };
            switch = switch.child(
                button(
                    id,
                    if id == "kanban" {
                        "Kanban board"
                    } else {
                        label(id)
                    },
                    p.on(if id == filter {
                        theme::Interaction::Selected
                    } else {
                        theme::Interaction::Tab
                    }),
                    cx,
                    move |t, _, _| t.pick_task_view(id, path.clone()),
                )
                .role(Role::Tab)
                .aria_selected(id == filter)
                .hint(
                    if id == "kanban" {
                        "Kanban board"
                    } else {
                        label(id)
                    },
                    Side::Bottom,
                    p,
                )
                .on_key_down(ui::rows::tab_arrows(
                    index,
                    VIEWS.len() - usize::from(team) - usize::from(!board),
                ))
                .w(px(30.))
                .rounded(px(4.))
                .h(px(28.))
                .justify_center()
                .when(id == filter, |d| {
                    d.bg(rgb(if self.dark { p.rail } else { p.stage }))
                        .shadow(ui::theme::shadow_sm())
                })
                .child(icon(
                    svg,
                    14.,
                    if id == filter {
                        p.accent
                    } else {
                        p.control_text()
                    },
                )),
            );
        }
        switch
    }

    fn task_toolbar(
        &self,
        shared: &str,
        member: &str,
        suffix: &str,
        narrow: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let team = !self.team().is_empty();
        let mut toolbar = row().gap(px(8.)).debug_selector(|| "task-tools".into());
        if team && !shared.is_empty() && !narrow {
            toolbar = toolbar.child(work::search_hint(p));
        }
        if narrow {
            for (id, svg, popup) in [
                ("Search Tasks", SEARCH, Popup::Find),
                ("Filters", FILTERS, Popup::Filters),
            ] {
                toolbar = toolbar.child(
                    button(id, id, p, cx, move |t, _, _| t.popup = Some(popup))
                        .when(self.popup.is_none(), |d| d.tooltip(ui::tooltip::title(id)))
                        .when(popup == Popup::Filters, |d| {
                            d.opener(self.popup == Some(popup), cx.listener(Desktop::close_menu))
                        })
                        .size(px(32.))
                        .rounded(px(8.))
                        .justify_center()
                        .bg(rgb(p.stage))
                        .shadow(ui::theme::shadow_sm())
                        .border_1()
                        .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                        .when(self.popup == Some(popup), |d| {
                            d.bg(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                                .border_color(rgb(p.accent))
                        })
                        .child(icon(
                            svg,
                            14.,
                            if self.popup == Some(popup) {
                                p.accent
                            } else {
                                p.quiet
                            },
                        )),
                );
            }
        } else {
            let switch = self.task_switcher(suffix, true, p, cx);
            toolbar = toolbar.child(switch)
        }
        if team {
            let path = format!("{}/analytics{suffix}", self.team());
            toolbar = toolbar
                .child(
                    button("team-analytics", "Team analytics", p, cx, move |t, _, _| {
                        t.visit(path.clone())
                    })
                    .size(px(32.))
                    .rounded(px(8.))
                    .justify_center()
                    .bg(rgb(p.stage))
                    .border_1()
                    .border_color(rgb(p.line))
                    .shadow(ui::theme::shadow_sm())
                    .child(icon(ui::icons::ANALYTICS, 14., p.quiet)),
                )
                .when(!shared.is_empty(), |d| {
                    let skills = format!("{}/skills{suffix}", self.team());
                    d.child(
                        button("team-skills", "Skills", p, cx, move |t, _, _| {
                            t.visit(skills.clone())
                        })
                        .size(px(32.))
                        .justify_center()
                        .rounded(px(8.))
                        .bg(rgb(p.stage))
                        .border_1()
                        .border_color(rgb(p.line))
                        .shadow(ui::theme::shadow_sm())
                        .child(icon(icons::SKILLS, 14., p.quiet)),
                    )
                    .when_some(
                        self.team_shares()
                            .iter()
                            .filter(|w| sidebar::shared_name(w).eq_ignore_ascii_case(shared))
                            .find_map(|w| w.team_workspace_id.as_ref()),
                        |d, id| {
                            let dest = format!("{}/team-workspaces/{id}/settings", self.team());
                            d.child(
                                button(
                                    "team-settings",
                                    "Workspace Settings",
                                    p,
                                    cx,
                                    move |t, _, _| t.visit(dest.clone()),
                                )
                                .size(px(32.))
                                .rounded(px(8.))
                                .justify_center()
                                .bg(rgb(p.stage))
                                .border_1()
                                .border_color(rgb(p.line))
                                .shadow(ui::theme::shadow_sm())
                                .child(icon(
                                    ui::icons::SETTINGS,
                                    14.,
                                    p.quiet,
                                )),
                            )
                        },
                    )
                })
                .child(div().w(px(1.)).h(px(16.)).bg(rgb(p.line)));
            for by in [Member, Workspace] {
                let selected = if by == Workspace { shared } else { member };
                let label = self.team_label(by, selected);
                toolbar = toolbar.child(
                    self.team_filter_button(by,if selected.is_empty(){label.to_owned()}else{format!("{}, {label}",by.all())},p,cx)
                    .h(px(32.))
                    .px(px(8.))
                    .gap(px(6.))
                    .justify_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(if selected.is_empty() {
                        p.line
                    } else {
                        p.accent
                    }))
                    .when(narrow, |d| {
                        let d = d.w(px(32.)).px_0().bg(rgb(p.stage));
                        if let Some(avatar) = self.filter_avatar(by, selected, p) {
                            return d.border_color(rgb(p.line)).child(avatar);
                        }
                        d.child(icon(
                            if by == Member {
                                ui::icons::PERSON
                            } else {
                                r#"<path stroke-width="2" d="M3 7a2 2 0 012-2h4l2 2h8a2 2 0 012 2v8a2 2 0 01-2 2H5a2 2 0 01-2-2V7z"/>"#
                            },
                            16.,
                            p.quiet,
                        ))
                    })
                    .when(!narrow, |d| {
                        d.max_w(px(155.))
                            .children(self.filter_avatar(by,selected,p))
                            .child(
                                text(label.to_owned(), 12., 16., p.button)
                                    .min_w_0()
                                    .truncate(),
                            )
                            .child(icon(
                                r#"<path stroke-width="2" d="M19 9l-7 7-7-7"/>"#,
                                12.,
                                p.muted,
                            ))
                    }),
                );
            }
        } else {
            let ink = if self.dark { 0x09090b } else { 0xffffff };
            toolbar = toolbar
                .child(div().w(px(1.)).h(px(16.)).bg(rgb(p.line)))
                .child(
                    button(
                        "new",
                        "New task",
                        Palette {
                            hover: if self.dark { 0xe4e4e7 } else { 0x1e2939 },
                            ..p
                        },
                        cx,
                        |t, _, _| t.popup = Some(Popup::New),
                    )
                    .w(px(if narrow { 38. } else { 107. }))
                    .justify_center()
                    .gap(px(8.))
                    .h(px(32.))
                    .bg(rgb(p.ink))
                    .shadow(ui::theme::shadow_sm())
                    .rounded(px(4.))
                    .child(icon(ui::icons::ADD, 14., ink))
                    .when(!narrow, |d| {
                        d.child(ui::rows::tracked(
                            "NEW TASK",
                            10.,
                            1.,
                            ink,
                            FontWeight::BOLD,
                        ))
                    }),
                );
        }
        toolbar
    }

    pub(super) fn tasks(&mut self, p: Palette, narrow: bool, cx: &Context<Self>) -> Div {
        let team = !self.team().is_empty();
        let member = screens::account::query(&self.path, "member");
        let shared = if team {
            screens::account::query(&self.path, "workspace")
        } else {
            String::new()
        };
        let suffix = if team {
            with_filter(&sidebar::workspace_query(&shared), Member, &member)
        } else {
            String::new()
        };
        let filter = filter(&self.path);
        let heading = match filter {
            _ if !shared.is_empty() => shared.clone(),
            "active" | "completed" | "ongoing" => format!("{} Tasks", label(filter)),
            _ => label(filter).into(),
        };
        let toolbar = self.task_toolbar(&shared, &member, &suffix, narrow, p, cx);
        let pad = if narrow { 24. } else { 16. };
        let tasks = if team && !self.demo {
            &self.connection.team_tasks
        } else {
            &self.board.tasks
        };
        let now = chrono::Utc::now();
        let minute = now.timestamp().div_euclid(60);
        let cached = self
            .task_layout
            .as_ref()
            .filter(|l| !team && l.filter == filter && l.minute == minute && l.size == tasks.len());
        let layout = if let Some(layout) = cached {
            layout.clone()
        } else {
            let mut items = Vec::new();
            let mut position = 0;
            let mut left = TEAM_PAGE + self.team_extra;
            let mut more = false;
            let order = if team {
                None
            } else {
                self.board.page_order.get(filter).map(|v| v.as_ref())
            };
            let spaces = if team && !self.demo {
                &self.connection.team_spaces
            } else {
                &self.board.spaces
            };
            let candidates = (0..tasks.len()).filter(|&i| {
                let t = &tasks[i];
                // The server's pending page can exclude an assignment without a card.
                if filter == "pending"
                    && t.status == "notstarted"
                    && t.human
                    && order.is_some_and(|o| !o.contains_key(&t.key.id))
                {
                    return false;
                }
                !team
                    || (self.team_matches(t, &member, &shared)
                        && (!self.demo || matches!(t.key.id.as_str(), "t0" | "t1")))
            });
            let mut indices: Vec<_> = candidates.collect();
            if let Some(order) = order {
                indices.sort_by_cached_key(|&i| {
                    order.get(&tasks[i].key.id).copied().unwrap_or(usize::MAX)
                });
            }
            let groups = sections(tasks, spaces, filter, indices, false, team, now);
            let bare = groups.len() == 1
                && matches!(
                    (filter, groups[0].id),
                    ("pending", "needs") | ("scheduled", "cron") | ("notstarted", "notstarted")
                );
            let mut headings = HashMap::new();
            let mut parts = HashMap::new();
            let parents: HashMap<_, _> = spaces
                .iter()
                .map(|s| (s.id.as_str(), s.parent.as_str()))
                .collect();
            for mut group in groups {
                if team {
                    more |= page_rows(&mut group.rows, &mut left);
                }
                if group.rows.is_empty() {
                    continue;
                }
                if !bare {
                    headings.insert(items.len(), group.title);
                    items.push((group.id, group.rows.len(), None));
                    if self.connection.drafts.section_folded(group.id) {
                        continue;
                    }
                }
                let mut prev = None;
                for i in group.rows {
                    let id = tasks[i].key.space.as_str();
                    let root = parents
                        .get(id)
                        .copied()
                        .filter(|s| parents.contains_key(s))
                        .unwrap_or(id);
                    if shared.is_empty() && prev != Some(root) {
                        parts.insert(
                            items.len(),
                            (format!("{}:{root}", group.id), root.to_owned()),
                        );
                        items.push((group.id, 0, None));
                        prev = Some(root);
                    }
                    position += 1;
                    items.push((group.id, position, Some(i)));
                }
            }
            if items.is_empty() {
                headings.insert(0, empty_label(filter));
                items.push(("empty", 0, None));
            }
            let layout = Layout {
                filter: filter.to_owned(),
                minute,
                size: tasks.len(),
                items: Rc::new(items),
                parts: Rc::new(parts),
                headings: Rc::new(headings),
                total: position,
                more,
                bare,
            };
            if !team {
                self.task_layout = Some(layout.clone());
            }
            layout
        };
        let Layout {
            items,
            parts,
            headings,
            total,
            more,
            bare,
            ..
        } = layout;
        let next = self
            .team()
            .is_empty()
            .then(|| self.board.pages.get(filter).copied().flatten())
            .flatten()
            .or_else(|| more.then_some(0));
        let count = items.len() + usize::from(next.is_some());
        let base = format!("{}/tasks/{}", self.team(), crate::model::filter(&self.path));
        // Share the display order with keyboard handlers. Build a link only when
        // painting a task or moving focus to an offscreen destination.
        let paths = std::rc::Rc::new((base, suffix));
        let names = items
            .iter()
            .enumerate()
            .map(|(index, (status, _, task))| match task {
                Some(i) => RowKey::task(&tasks[*i].key),
                None => RowKey::Label(parts.get(&index).map_or(*status, |v| v.0.as_str())),
            })
            .chain(next.map(|_| RowKey::Label("next-page")));
        let state = keyed_list_state(
            &mut self.lists,
            &mut self.list_rows,
            self.path.clone(),
            names,
        );

        let list = list(
            state,
            cx.processor(move |this, index: usize, _, cx| {
                let order = items.clone();
                let links = paths.clone();
                let navigate = cx.listener(move |t, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.modifiers != gpui::Modifiers::default() {
                        return;
                    }
                    let Some(row) = destination(&order, count, index, &e.keystroke.key) else {
                        return;
                    };
                    if row != index {
                        let item = if row == order.len() {
                            "next-page".into()
                        } else {
                            let Some(task) = order[row].2.and_then(|i| t.search_tasks().get(i))
                            else {
                                return;
                            };
                            list_path(task, &links.0, &links.1)
                        };
                        t.reveal(t.path.clone(), row, item, w, cx);
                    }
                    cx.stop_propagation();
                });
                if index == items.len() {
                    let name = crate::model::filter(&this.path).to_owned();
                    return column()
                        .w_full()
                        .px(px(pad))
                        .pt(px(8.))
                        .when(narrow, |d| d.pb(px(80.)))
                        .child(
                            button("next-page", "Load More", p, cx, move |t, _, _| {
                                if team {
                                    t.team_extra += TEAM_PAGE;
                                } else if let Some(page) = next {
                                    t.dispatch(Command::Page(name.clone(), page))
                                }
                            })
                            .when_some(this.navigation.target("next-page"), |d, h| d.track_focus(h))
                            .on_key_down(navigate)
                            .h(px(29.))
                            .border_1()
                            .border_dashed()
                            .border_color(rgb(p.line))
                            .justify_center()
                            .child(
                                text("Load More", 10., 15., p.quiet)
                                    .font_weight(FontWeight::SEMIBOLD),
                            ),
                        )
                        .into_any_element();
                }
                let (status, length, task) = items[index];
                let mut section = column()
                    .w_full()
                    .min_w_0()
                    .px(px(pad - 8.))
                    .when(narrow && index + 1 == count, |d| d.pb(px(80.)));
                if let Some(i) = task {
                    let filter = crate::model::filter(&this.path);
                    let Some(task) = this.search_tasks().get(i) else {
                        return section.into_any_element();
                    };
                    let space = if team {
                        this.connection
                            .team_spaces
                            .iter()
                            .find(|s| s.id == task.key.space)
                    } else {
                        this.board.space(&task.key.space)
                    };
                    let name = if team {
                        this.team_shares()
                            .iter()
                            .find(|w| w.id.as_ref() == Some(&task.key.space))
                            .map(sidebar::shared_name)
                            .or_else(|| space.map(|s| s.name.as_str()))
                            .unwrap_or("Workspace")
                    } else {
                        space.map_or(task.key.space.as_str(), |s| &s.name)
                    };
                    let path = list_path(task, &paths.0, &paths.1);
                    let waiting =
                        space.is_some_and(|s| s.asking) && task.status == "ongoing" && !task.human;
                    let activity = if waiting {
                        "Waiting for you in its terminal"
                    } else {
                        label(&task.status)
                    };
                    let writable = !team && !this.board.archived.contains(&task.key.space);
                    let actions = (!narrow && writable).then(|| {
                        let queue = if filter == "notstarted" && status == "notstarted" {
                            items
                                .iter()
                                .filter(|v| v.0 == status)
                                .filter_map(|v| v.2.map(|i| &this.search_tasks()[i]))
                                .filter(|other| other.key.space == task.key.space)
                                .collect()
                        } else {
                            Vec::new()
                        };
                        row_actions(task, &queue, false, false, "task-row", p, cx)
                    });
                    let spaces = if team && !this.demo {
                        &this.connection.team_spaces
                    } else {
                        &this.board.spaces
                    };
                    let forks = !team
                        && space.is_some_and(|s| {
                            !s.parent.is_empty() || spaces.iter().any(|w| w.parent == s.id)
                        });
                    let line = task_line(this, task, space, narrow, false, forks, actions, p);
                    let selected = task.key.clone();
                    let context = selected.clone();
                    let swipe = task.key.clone();
                    let menu_key = task.key.clone();
                    let can_review = filter == "pending"
                        && writable
                        && !this.connection.offline
                        && space.is_some_and(|s| s.connected)
                        && !answers_here(&this.board, task);
                    let row_focus = this.navigation.target(&path).cloned();

                    section = section.child(
                        row()
                            // Its task, so focus and a click begun on it
                            // stay with it when the list moves.
                            .id(gpui::SharedString::from(format!("task-row{path}")))
                            .role(Role::ListItem)
                            .aria_label(format!("{}, {}, {}", task.title, name, activity))
                            .aria_size_of_set(total)
                            .aria_position_in_set(length)
                            .group("task-row")
                            .relative()
                            .flex_none()
                            .child(
                                button(
                                    path.clone(),
                                    task.title.clone(),
                                    p.on(theme::Interaction::TaskRow),
                                    cx,
                                    move |t, _, _| t.visit(path.clone()),
                                )
                                .when_some(row_focus, |d, h| d.track_focus(&h))
                                .aria_description(format!("{name}, {activity}"))
                                .on_key_down(navigate)
                                .flex_col()
                                .min_w_0()
                                .flex_1()
                                .when(writable, |d| {
                                    d.on_key_down(cx.listener(move |t, e: &KeyDownEvent, _, cx| {
                                        if e.keystroke.key == "f10"
                                            && e.keystroke.modifiers
                                                == (gpui::Modifiers {
                                                    shift: true,
                                                    ..Default::default()
                                                })
                                        {
                                            t.selected = context.clone();
                                            t.popup = Some(Popup::Task);
                                            cx.stop_propagation();
                                            cx.notify();
                                        }
                                    }))
                                    .on_scroll(cx.listener(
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
                                        cx.listener(move |t, e: &gpui::MouseDownEvent, _, cx| {
                                            t.selected = selected.clone();
                                            t.picked = None;
                                            t.popup = Some(Popup::TaskContext(e.position));
                                            cx.notify();
                                        }),
                                    )
                                })
                                .justify_center()
                                .child(line),
                            )
                            .when(can_review, |d| {
                                d.child(
                                    answer_row(task, task.key.path("/tasks/pending"), p, cx)
                                        .w_auto()
                                        .mr(px(8.)),
                                )
                            })
                            .when(narrow && writable, |d| {
                                d.child(
                                    button(
                                        format!("more-{}", task.key.id),
                                        "Task actions",
                                        p,
                                        cx,
                                        move |t, _, cx| {
                                            cx.stop_propagation();
                                            t.selected = menu_key.clone();
                                            t.popup = Some(Popup::Task)
                                        },
                                    )
                                    .opener(
                                        this.popup == Some(Popup::Task)
                                            && this.selected == task.key,
                                        cx.listener(Desktop::close_menu),
                                    )
                                    .absolute()
                                    .right(px(if can_review { 70. } else { 8. }))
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
                    if filter == "pending"
                        && writable
                        && !this.connection.offline
                        && answers_here(&this.board, task)
                    {
                        section =
                            section.child(answer_row(task, task.key.path("/tasks/pending"), p, cx))
                    }
                } else {
                    if let Some((id, root)) = parts.get(&index) {
                        let space = if team && !this.demo {
                            this.connection.team_spaces.iter().find(|s| s.id == *root)
                        } else {
                            this.board.space(root)
                        };
                        let name = this
                            .team_shares()
                            .iter()
                            .find(|s| team && s.id.as_ref() == Some(root))
                            .map(sidebar::shared_name)
                            .unwrap_or_else(|| space.map_or(root.as_str(), |s| s.name.as_str()));
                        let path = format!("/workspaces/{root}/tasks/new");
                        if bare && index == 0 {
                            section = section.pt(px(2.));
                        }
                        if index > 0 && items[index - 1].2.is_some() {
                            section = section.pt(px(4.));
                        }
                        let mut part = row()
                            .id(id.clone())
                            .group("workspace-heading")
                            .px(px(8.))
                            .child(row().size(px(20.)).child(icon(
                                icons::WORKSPACE_ICON,
                                16.,
                                p.quiet,
                            )))
                            .h(px(28.))
                            .gap(px(8.))
                            .child(
                                text(name.to_string(), 12., 16., p.button)
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate(),
                            )
                            .child(div().flex_1());
                        if !team && space.is_some() && !this.board.archived.contains(root) {
                            let label = format!("New task in {name}");
                            part = part.child(
                                button(
                                    format!("new-{id}"),
                                    label.clone(),
                                    p,
                                    cx,
                                    move |t, _, _| t.visit(path.clone()),
                                )
                                .size(px(28.))
                                .justify_center()
                                .opacity(0.)
                                .group_hover("workspace-heading", |d| d.opacity(1.))
                                .focus_visible(|d| d.opacity(1.))
                                .tooltip(ui::tooltip::title(label))
                                .child(icon(
                                    r#"<path stroke-width="2" d="M12 5v14M5 12h14"/>"#,
                                    16.,
                                    p.quiet,
                                )),
                            );
                        }
                        section = section.child(part);
                    } else if status == "empty" {
                        section = section.child(
                            text(
                                if this.connection.offline {
                                    "Server is offline."
                                } else {
                                    headings[&index]
                                },
                                12.,
                                16.,
                                p.quiet,
                            )
                            .text_center()
                            .py(px(64.)),
                        );
                    } else {
                        section =
                            section
                                .when(index > 0, |d| d.pt(px(16.)))
                                .child(section_heading(
                                    status,
                                    headings[&index],
                                    length,
                                    this.connection.drafts.section_folded(status),
                                    p,
                                    cx,
                                ));
                    }
                }
                section.into_any_element()
            }),
        )
        .min_h_0()
        .flex_1()
        .w_full();
        let header = column().size_full().min_w_0().child(
            div()
                .flex()
                .flex_shrink_0()
                .px(px(pad))
                .pt(crate::screens::page_top(32.))
                .when(!team || !narrow, |d| d.items_center())
                .pb(px(32.))
                .gap(px(16.))
                .when(team && narrow, |d| d.flex_col().gap(px(12.)))
                .child(
                    ui::typography::page_title(heading, narrow, false, p)
                        .when(team && narrow, |d| d.line_height(px(32.)))
                        .when(!team || !narrow, |d| d.flex_1())
                        .min_w_0()
                        .truncate(),
                )
                .child(toolbar),
        );
        if team && !self.demo {
            let notice = column()
                .gap(px(12.))
                .mx(px(pad))
                .p(px(16.))
                .border_1()
                .border_dashed()
                .border_color(rgb(p.line))
                .rounded(px(12.));
            if !self.connection.team_error.is_empty() {
                return header.child(
                    notice
                        .child(text(self.connection.team_error.clone(), 12., 18., p.ink))
                        .child(
                            button("retry-team", "Retry", p, cx, |t, _, _| {
                                t.connection.team_error.clear();
                                t.dispatch(Command::Team(t.connection.team_id.clone()))
                            })
                            .child("Retry"),
                        ),
                );
            }
            if !self.connection.team_loaded {
                return header.child(ui::loading::pending(&self.path, p));
            }
            if self.team_shares().is_empty() && self.search_tasks().is_empty() {
                return header.child(
                    notice
                        .py(px(24.))
                        .child(text(
                            "Nothing shared yet. Members choose which workspaces to share.",
                            12.,
                            18.,
                            p.quiet,
                        ))
                        .child(
                            button(
                                "share-workspaces",
                                "Share your workspaces",
                                p,
                                cx,
                                |t, _, _| t.visit(format!("{}/settings?tab=workspaces", t.team())),
                            )
                            .bg(rgb(p.accent))
                            .px(px(11.))
                            .rounded(px(4.))
                            .h(px(25.))
                            .child(ui::rows::tracked(
                                "SHARE YOUR WORKSPACES",
                                10.,
                                1.,
                                p.stage,
                                FontWeight::BOLD,
                            )),
                        ),
                );
            }
        }
        header.child(
            column()
                .id("task-list")
                .role(Role::List)
                .aria_label(format!("Tasks, {total}"))
                .flex_1()
                .min_h_0()
                .relative()
                .child(list),
        )
    }
}
pub(super) const VIEWS: [(&str, &str); 6] = [
    (
        "active",
        r#"<path stroke-width="2" d="M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z"/>"#,
    ),
    (
        "notstarted",
        r#"<path stroke-width="2" d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2"/>"#,
    ),
    (
        "pending",
        r#"<path stroke-width="2" d="M10 9v6m4-6v6m7-3a9 9 0 11-18 0 9 9 0 0118 0z"/>"#,
    ),
    (
        "ongoing",
        r#"<path stroke-width="2" d="M13 10V3L4 14h7v7l9-11h-7z"/>"#,
    ),
    (
        "completed",
        r#"<path stroke-width="2" d="M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z"/>"#,
    ),
    (
        "kanban",
        r#"<path stroke-width="2" d="M4 5a1 1 0 011-1h3a1 1 0 011 1v14a1 1 0 01-1 1H5a1 1 0 01-1-1V5zM15 5a1 1 0 011-1h3a1 1 0 011 1v9a1 1 0 01-1 1h-3a1 1 0 01-1-1V5z"/>"#,
    ),
];

#[tokio::test]
async fn scheduled_rows_keep_their_owner_missed_runs_and_destination() {
    use super::actions::test_server::{TestServer, reply};
    let server = TestServer::start(|_| reply("200 OK", &[], r#"{"tasks":[
        {"workspaceId":"w","id":"a","status":"cron","cronSchedule":"invalid"},
        {"workspaceId":"w","id":"b","status":"paused","cronSchedule":"0 * * * *"},
        {"workspaceId":"f","id":"c","status":"cron","cronSchedule":"0 * * * *","missedAt":"2020-01-02T04:05:00Z"},
        {"workspaceId":"f","id":"d","status":"paused"}
    ]}"#)).await;
    let api = client::api::Api::new(&server.url).unwrap();
    let tasks: Vec<_> = client::routes::get_tasks()
        .query("status", "cron")
        .send(&api)
        .await
        .unwrap()
        .tasks
        .unwrap()
        .into_iter()
        .filter_map(crate::records::summary)
        .collect();
    assert_eq!(server.requests()[0].target, "/api/v1/tasks?status=cron");
    let mut rows: Vec<_> = (0..tasks.len())
        .filter(|&i| work::listed_as(&tasks[i].status, &tasks[i].schedule) == "cron")
        .collect();
    rows = sections(
        &tasks,
        &[],
        "scheduled",
        rows,
        true,
        false,
        chrono::Utc::now(),
    )
    .remove(0)
    .rows;
    assert_eq!(rows, [2, 1, 0]);
    assert!(tasks[2].run_label().starts_with("MISSED "));
    assert_eq!(
        list_path(&tasks[2], "/tasks/active", ""),
        "/tasks/active/f/c/instances"
    );
    assert_eq!(
        list_path(&tasks[1], "/tasks/scheduled", ""),
        "/tasks/scheduled/w/b/instances"
    );
    assert_eq!(
        list_path(&tasks[1], "/teams/t/tasks/active", "?member=m"),
        "/teams/t/tasks/active/w/b?member=m"
    );
    assert_eq!(
        list_path(&tasks[3], "/tasks/notstarted", ""),
        "/tasks/notstarted/f/d"
    );
}

#[test]
fn identical_update_times_keep_server_order_across_pages() {
    let now = chrono::Utc::now().fixed_offset();
    let tasks = ["c", "b", "a", "new"].map(|id| Task {
        key: Key {
            space: "w".into(),
            id: id.into(),
        },
        updated: Some(if id == "new" {
            now + chrono::Duration::seconds(1)
        } else {
            now
        }),
        ..Default::default()
    });
    let order: HashMap<String, usize> =
        std::collections::HashMap::from([("a".into(), 0), ("c".into(), 1), ("b".into(), 2)]);
    let mut rows = [0, 1, 2, 3];
    rows.sort_by_key(|&i| order.get(&tasks[i].key.id).copied().unwrap_or(usize::MAX));
    rows.sort_by_key(|&i| std::cmp::Reverse(tasks[i].updated));
    assert_eq!(rows, [3, 2, 0, 1]);
}
#[test]
fn lists_use_queue_order_only_for_the_queue_and_refresh_relative_times() {
    let now = chrono::Utc::now();
    let tasks = [0, 1, 2].map(|i| Task {
        order: [2., 1., 3.][i],
        created: Some((now - chrono::Duration::hours(i as i64)).fixed_offset()),
        updated: Some((now - chrono::Duration::minutes([1, 2, 0][i])).fixed_offset()),
        ..Default::default()
    });
    let mut queue = tasks.clone();
    for t in &mut queue {
        t.status = "notstarted".into();
    }
    assert_eq!(
        sections(&queue, &[], "notstarted", 0..3, false, false, now)[0].rows,
        [1, 0, 2]
    );
    for (i, expected) in [(0, "1m"), (1, "2m"), (2, "now")] {
        assert_eq!(made_ago(&tasks[i], now), expected);
    }
    assert_eq!(made_ago(&queue[1], now), "1h");
    queue[1].last_word = Some((now - chrono::Duration::minutes(5)).fixed_offset());
    assert_eq!(made_ago(&queue[1], now), "5m");
    assert_eq!(made_ago(&Task::default(), now), "");
}

#[gpui::test]
fn scrolling_builds_task_links_only_for_the_viewport(cx: &mut gpui::TestAppContext) {
    let route = "/tasks/active";
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut desktop = Desktop::new(route.into(), true, false);
        desktop.board.tasks = (0..5000)
            .map(|i| Task {
                key: Key {
                    space: "w0".into(),
                    id: i.to_string(),
                },
                status: "ongoing".into(),
                title: format!("Task {i}"),
                ..Default::default()
            })
            .collect();
        desktop
    });
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        for index in [100, 2500, 4900] {
            app.update(cx, |d, cx| {
                d.lists[route].scroll_to(gpui::ListOffset {
                    item_ix: index,
                    offset_in_item: px(0.),
                });
                cx.notify();
            });
            PATHS_BUILT.set(0);
            w.draw(cx).clear(cx);
            // 40px rows plus overscan and a second layout pass fit comfortably.
            let built = PATHS_BUILT.get();
            assert!((1..=64).contains(&built), "{built} links at row {index}");
        }
    });
}

#[gpui::test]
fn scroll_and_patch_across_sixty_workspaces(cx: &mut gpui::TestAppContext) {
    let route = "/tasks/active";
    let (app, cx) = cx.add_window_view(|_, _| {
        let mut desktop = Desktop::new(route.into(), true, false);
        desktop.board.spaces = (0..60)
            .map(|i| Space {
                id: format!("w{i}"),
                name: format!("Workspace {i}"),
                connected: true,
                ..Default::default()
            })
            .collect();
        desktop.board.tasks = (0..3000)
            .rev()
            .map(|i| Task {
                key: Key {
                    space: format!("w{}", i % 60),
                    id: format!("{i:04}"),
                },
                status: "ongoing".into(),
                title: format!("Task {i}"),
                ..Default::default()
            })
            .collect();
        desktop
    });
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        for scroll in [true, false] {
            let start = std::time::Instant::now();
            let mut links = 0;
            for i in 0..40 {
                app.update(cx, |d, cx| {
                    if scroll {
                        d.lists[route].scroll_to(gpui::ListOffset {
                            item_ix: i * 70,
                            offset_in_item: px(0.),
                        });
                    } else {
                        let mut task = d.board.tasks[100].clone();
                        task.title = format!("Live {i}");
                        d.stream_update(
                            crate::worker::Update::Patch(vec![("2899".into(), Some(task))]),
                            cx,
                        );
                    }
                    cx.notify();
                });
                PATHS_BUILT.set(0);
                w.draw(cx).clear(cx);
                links += PATHS_BUILT.get();
            }
            eprintln!(
                "scroll={scroll} {:?}/frame, {} links/frame",
                start.elapsed() / 40,
                links / 40
            );
            assert!((40..=40 * 80).contains(&links));
        }
    });
}

#[test]
fn cached_order_depends_only_on_membership_and_sort_fields() {
    let old = Task::default();
    let mut t = Task {
        title: "changed".into(),
        agent: "runner".into(),
        ..Default::default()
    };
    assert!(same_position(&old, &t));
    for update in [
        |t: &mut Task| t.key.space = "fork".into(),
        |t: &mut Task| t.status = "completed".into(),
        |t: &mut Task| t.pending = true,
        |t: &mut Task| t.human = true,
        |t: &mut Task| t.asks = true,
        |t: &mut Task| t.updated = Some(chrono::Utc::now().fixed_offset()),
        |t: &mut Task| t.last_word = Some(chrono::Utc::now().fixed_offset()),
        |t: &mut Task| t.order = 3.,
        |t: &mut Task| t.schedule = "0 * * * *".into(),
        |t: &mut Task| t.missed_at = "today".into(),
    ] {
        t.clone_from(&old);
        update(&mut t);
        assert!(!same_position(&old, &t));
    }
}
