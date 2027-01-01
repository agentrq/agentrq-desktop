// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V028 • Task lists. Keep the scroll handle alive across route changes.
use super::*;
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

// The live cache is keyed by ID, independent of each filter's server ordering.
fn sort_rows(
    rows: &mut [usize],
    tasks: &[Task],
    filter: &str,
    status: &str,
    order: Option<&std::collections::HashMap<String, usize>>,
) {
    let now = chrono::Utc::now();
    match (filter, status) {
        (_, "cron") => rows.sort_by_cached_key(|&i| tasks[i].due(now)),
        ("notstarted", _) => rows.sort_by(|&i, &j| {
            tasks[i]
                .order
                .total_cmp(&tasks[j].order)
                .then_with(|| tasks[i].key.id.cmp(&tasks[j].key.id))
        }),
        ("pending", _) => rows.sort_by_key(|&i| tasks[i].created),
        _ => rows.sort_by(|&i, &j| {
            let time = |t: &Task| t.updated.or(t.created);
            time(&tasks[j]).cmp(&time(&tasks[i])).then_with(|| {
                let rank = |t: &Task| {
                    order
                        .and_then(|index| index.get(&t.key.id))
                        .copied()
                        .unwrap_or(usize::MAX)
                };
                rank(&tasks[i]).cmp(&rank(&tasks[j]))
            })
        }),
    }
}

pub(super) fn made_ago(task: &Task, narrow: bool, now: chrono::DateTime<chrono::Utc>) -> String {
    let age = if let Some(created) = task.created {
        let elapsed = now.signed_duration_since(created);
        if task.status == "cron" || elapsed.num_days() >= 7 {
            let date = created
                .with_timezone(&chrono::Local)
                .format("%b %-d")
                .to_string();
            return if narrow { date } else { date.to_uppercase() };
        }
        if elapsed.num_minutes() < 1 {
            return if narrow { "now" } else { "JUST NOW" }.into();
        }
        crate::records::relative(elapsed.num_seconds())
    } else {
        task.age.clone()
    };
    if narrow || age.is_empty() {
        age
    } else {
        format!("{} AGO", age.to_uppercase())
    }
}

pub(super) fn row_info(task: &Task, p: Palette) -> Div {
    let clock = if p.stage == theme::DARK.stage {
        p.muted
    } else {
        p.quiet
    };
    let mut info = row().gap(px(8.)).flex_none();
    if let Some(tip) = blocker_hint(task) {
        info = info.child(
            row()
                .id("waiting-on")
                .gap(px(4.))
                .tooltip(ui::tooltip::title(tip))
                .child(icon(icons::WAITING_ICON, 12., p.quiet))
                .child(text(
                    format!("Waiting on {}", task.waiting_on),
                    10.,
                    15.,
                    p.quiet,
                )),
        );
    }
    match task.status.as_str() {
        "cron" if !task.schedule.is_empty() => info.child(
            row()
                .gap(px(6.))
                .child(icon(
                    r#"<path stroke-width="2" d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z"/>"#,
                    12.,
                    clock,
                ))
                .child(text(task.run_label(), 9., 14., clock).font_weight(FontWeight::MEDIUM)),
        ),
        "paused" => info.child(text(
            "PAUSED",
            9.,
            14.,
            if p.stage == theme::DARK.stage {
                0xff8904
            } else {
                0xf54900
            },
        )),
        _ => info,
    }
}

#[derive(Clone, Copy)]
enum RowAction {
    Order(Option<f64>),
    Spin,
    Move,
    Edit,
    Delete,
}

pub(super) fn row_actions(
    task: &Task,
    queue: &[&Task],
    spin: bool,
    revealed: bool,
    group: &'static str,
    p: Palette,
    cx: &Context<Desktop>,
) -> Div {
    let mut bar = Vec::new();
    let mut add = |title: &'static str, path: &'static str, action: RowAction| {
        let picked = task.clone();
        let weight = if matches!(action, RowAction::Order(_)) {
            3
        } else {
            2
        };
        let svg = format!(r#"<path stroke-width="{weight}" d="{path}"/>"#);
        let label = match action {
            RowAction::Order(_) if title == "Move Up" => "Up",
            RowAction::Order(_) => "Down",
            RowAction::Spin => "Spin up",
            RowAction::Move => "Move",
            RowAction::Edit => "Edit",
            RowAction::Delete => "Delete",
        };
        let dark = p.stage == theme::DARK.stage;
        let ink = match (dark, action) {
            (true, RowAction::Delete) => 0xf87171,
            (false, RowAction::Delete) => 0xef4444,
            (true, _) => 0xe4e4e7,
            (false, _) => 0x374151,
        };
        let palette = if matches!(action, RowAction::Delete) {
            p.on(theme::Interaction::Danger)
        } else {
            p
        };
        bar.push(
            button(title, title, palette, cx, move |t, w, cx| {
                cx.stop_propagation();
                if revealed {
                    t.work.close_row();
                }
                let key = picked.key.clone();
                match action {
                    RowAction::Order(Some(order)) => {
                        t.dispatch(Command::Change(key, Change::Order(order)))
                    }
                    RowAction::Order(None) => {}
                    RowAction::Spin => t.spin(key, picked.title.clone(), p, cx),
                    RowAction::Edit => {
                        t.visit(format!("/workspaces/{}/tasks/{}/edit", key.space, key.id))
                    }
                    RowAction::Move | RowAction::Delete => {
                        t.selected = key;
                        t.picked = Some(picked.clone());
                        if matches!(action, RowAction::Move) {
                            t.move_dialog(false, p, w, cx);
                        } else {
                            t.popup = Some(Popup::Delete);
                        }
                    }
                }
            })
            .justify_center()
            .when(revealed, |d| {
                d.w(px(56.))
                    .min_w_0()
                    .h_full()
                    .flex_col()
                    .gap(px(4.))
                    .rounded_none()
                    .bg(rgb(if dark { 0x27272a } else { 0xf3f4f6 }))
                    .child(icon(&svg, 16., ink))
                    .child(text(label, 10., 15., ink).font_weight(FontWeight::MEDIUM))
            })
            .when(!revealed, |d| {
                d.size(px(22.))
                    .opacity(0.)
                    .group_hover(group, |d| d.opacity(1.))
                    .child(icon(&svg, 14., p.quiet))
            })
            .focus_visible(move |d| d.opacity(1.).bg(rgb(p.stage)))
            .tooltip(ui::tooltip::title(title)),
        );
    };
    if queue.len() > 1 {
        add(
            "Move Up",
            "M5 15l7-7 7 7",
            RowAction::Order(actions::step(queue, &task.key, -1)),
        );
        add(
            "Move Down",
            "M19 9l-7 7-7-7",
            RowAction::Order(actions::step(queue, &task.key, 1)),
        );
    }
    if spin {
        add(
            "Spin up in a fork",
            "M13 10V3L4 14h7v7l9-11h-7z",
            RowAction::Spin,
        );
    }
    add(
        "Move Task",
        "M7.5 21L3 16.5m0 0L7.5 12M3 16.5h13.5m0-13.5L21 7.5m0 0L16.5 12M21 7.5H7.5",
        RowAction::Move,
    );
    if matches!(task.status.as_str(), "notstarted" | "cron") {
        add(
            "Edit Task",
            "M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z",
            RowAction::Edit,
        );
    }
    add(
        "Delete Task",
        "M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16",
        RowAction::Delete,
    );
    if revealed {
        row()
            .h_full()
            .w(px(56. * bar.len() as f32))
            .max_w_full()
            .gap(px(1.))
            .bg(rgb(p.stage))
            .children(bar)
    } else {
        row().flex_none().gap(px(4.)).children(bar)
    }
}

fn compact_input(input: &str) -> (String, bool) {
    let mut column = 0;
    let mut row = 1;
    for (i, c) in input.char_indices() {
        if c == '\n' {
            row += 1;
            column = 0;
        } else {
            column += 1;
            if column > 80 {
                row += 1;
                column = 1;
            }
        }
        if row > 4 {
            return (format!("{}…", &input[..i]), false);
        }
    }
    (input.to_owned(), true)
}
#[test]
fn permission_preview_never_approves_a_hidden_tail() {
    assert!(compact_input(&"é".repeat(320)).1);
    assert!(!compact_input(&"é".repeat(321)).1);
    assert_eq!(
        compact_input("1\n2\n3\n4\n5"),
        ("1\n2\n3\n4…".into(), false)
    );
    assert!(compact_input("one\ntwo").1);
}

pub(super) fn permission_preview(prompt: &Permission, p: Palette) -> (Div, bool) {
    let (input, fits) = compact_input(&prompt.input);
    let allow = prompt.whole && fits && !input.is_empty();
    let mut detail = column()
        .min_w_0()
        .gap(px(6.))
        .child(text(prompt.tool.clone(), 10., 15., p.ink).font_weight(FontWeight::SEMIBOLD));
    if !input.is_empty() {
        detail = detail.child(
            text(input, 10., 15., p.button)
                .font_family(ui::fonts::system_mono())
                .p(px(8.))
                .bg(rgb(p.hover)),
        )
    }
    if !allow {
        detail = detail.child(text(
            if prompt.input.is_empty() {
                "The agent did not send what it will do. Open the task to decide."
            } else {
                "This is not all of it. Open the task to read the rest."
            },
            10.,
            15.,
            if p.stage == theme::DARK.stage {
                0xfe9a00
            } else {
                0xbb4d00
            },
        ));
    }
    if !prompt.description.is_empty() {
        detail = detail.child(text(
            format!("The agent's own words: {}", prompt.description),
            10.,
            15.,
            p.quiet,
        ))
    }
    (detail, allow)
}

pub(super) fn review_permission(
    task: &Task,
    path: String,
    p: Palette,
    cx: &Context<Desktop>,
) -> Stateful<Div> {
    button(
        format!("review-permission-{}", task.key.id),
        "Open to review",
        p,
        cx,
        move |t, _, cx| {
            cx.stop_propagation();
            t.visit(path.clone())
        },
    )
    .px(px(8.))
    .py(px(4.))
    .child(text("Open to review", 11., 16., p.ink))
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
                || share.is_some_and(|s| {
                    sidebar::shared_name(s).to_lowercase() == workspace.trim().to_lowercase()
                }))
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
                Workspace => sidebar::shared_name(share).to_lowercase() != key.to_lowercase(),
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
        .aria_expanded(matches!(self.popup,Some(Popup::TeamFilter(current,_)) if current==by))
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
                button(("team-filter", i), name.clone(), p, cx, move |t, _, _| {
                    t.visit(path.clone());
                    t.dismiss();
                })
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
                    if id == filter { p.accent } else { p.quiet },
                )),
            );
        }
        switch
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
        let mut toolbar = row().gap(px(8.));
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
                            d.aria_expanded(self.popup == Some(popup))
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
            let switch = self.task_switcher(&suffix, true, p, cx);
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
                            .filter(|w| sidebar::shared_name(w).eq_ignore_ascii_case(&shared))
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
                let selected = if by == Workspace {
                    shared.as_str()
                } else {
                    member.as_str()
                };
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
        let pad = if narrow { 24. } else { 16. };
        let mut items = Vec::new();
        let mut position = 0;
        let tasks = if team && !self.demo {
            &self.connection.team_tasks
        } else {
            &self.board.tasks
        };
        let mut left = TEAM_PAGE + self.team_extra;
        let mut more = false;
        let order = if team {
            None
        } else {
            self.board.page_order.get(filter).map(|v| v.as_ref())
        };
        for &status in groups(filter) {
            let mut rows: Vec<_> = tasks
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    if status == "pending" {
                        // A human assignment also has a yellow dot. Only the
                        // pending-approval window tells us it has a card.
                        t.pending
                            && (t.status != "notstarted"
                                || !t.human
                                || order.is_none_or(|page| page.contains_key(&t.key.id)))
                    } else {
                        work::listed_as(&t.status, &t.schedule) == status
                    }
                })
                .filter(|(_, t)| {
                    !team
                        || (self.team_matches(t, &member, &shared)
                            && (!self.demo || matches!(t.key.id.as_str(), "t0" | "t1")))
                })
                .map(|(i, _)| i)
                .collect();
            sort_rows(&mut rows, tasks, filter, status, order);
            if team {
                more |= page_rows(&mut rows, &mut left);
            }
            if rows.is_empty()
                && (matches!(status, "blocked" | "rejected")
                    || status == "cron" && filter != "scheduled")
            {
                continue;
            }
            items.push((status, rows.len(), None));
            items.extend(rows.into_iter().map(|i| {
                position += 1;
                (status, position, Some(i))
            }));
        }
        let next = self
            .team()
            .is_empty()
            .then(|| self.board.pages.get(filter).copied().flatten())
            .flatten()
            .or_else(|| more.then_some(0));
        let count = items.len() + usize::from(next.is_some());
        let base = format!("{}/tasks/{}", self.team(), crate::model::filter(&self.path));
        let total = position;
        // Share the display order with keyboard handlers. Build a link only when
        // painting a task or moving focus to an offscreen destination.
        let items = std::rc::Rc::new(items);
        let paths = std::rc::Rc::new((base, suffix));
        let names = items
            .iter()
            .map(|(status, _, task)| match task {
                Some(i) => RowKey::task(&tasks[*i].key),
                None => RowKey::Label(status),
            })
            .chain(next.map(|_| RowKey::Label("next-page")));
        let state = keyed_list_state(
            &mut self.lists,
            &mut self.list_rows,
            self.path.clone(),
            names,
        );
        let motion = self.list_rows[&self.path].motion.clone();
        let leaving = motion.frame(cx, p, pad + 16.);
        let list = list(
            state,
            cx.processor(move |this, index: usize, w, cx| {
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
                                } else {
                                    t.dispatch(Command::Page(name.clone(), next.unwrap()))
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
                    .px(px(pad))
                    .when(narrow && index + 1 == count, |d| d.pb(px(80.)));
                if let Some(i) = task {
                    let filter = crate::model::filter(&this.path);
                    let task = &this.search_tasks()[i];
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
                                    .bg(if this.dark {
                                        rgba(0x27272a80)
                                    } else {
                                        rgba(0xf9fafbff)
                                    })
                                    .group_hover("task-row", move |d| {
                                        d.bg(rgb(if p.stage == theme::DARK.stage {
                                            p.rail
                                        } else {
                                            0xf3f4f6
                                        }))
                                    })
                                    .font_weight(FontWeight::MEDIUM)
                            })
                            .child(
                                (if narrow {
                                    text(name.to_owned(), 11., 16., p.quiet)
                                } else {
                                    ui::typography::Style::Workspace
                                        .text(name.to_uppercase(), p)
                                        .group_hover("task-row", move |d| {
                                            d.text_color(rgb(p.accent))
                                        })
                                })
                                .min_w_0()
                                .truncate()
                                .id("workspace-name")
                                .tooltip(ui::tooltip::title(name.to_owned())),
                            )
                    };
                    let path = list_path(task, &paths.0, &paths.1);
                    let waiting =
                        space.is_some_and(|s| s.asking) && task.status == "ongoing" && !task.human;
                    let activity = if waiting {
                        "Waiting for you in its terminal"
                    } else {
                        label(status)
                    };
                    let age = made_ago(task, narrow, chrono::Utc::now());
                    let dot = status_dot(task, waiting, this.dark, p);
                    let writable = !team && !this.board.archived.contains(&task.key.space);
                    let line = row()
                        .w_full()
                        .h(px(20.))
                        .gap(px(if narrow { 10. } else { 12. }))
                        .child(dot)
                        .when(!narrow, |d| d.child(workspace()))
                        .child(
                            ui::typography::Style::Task
                                .text(task.title.clone(), p)
                                .when(task.status == "completed", |d| {
                                    d.text_color(rgb(if this.dark { p.muted } else { p.quiet }))
                                })
                                .when(task.status != "completed", |d| {
                                    d.group_hover("task-row", move |d| d.text_color(rgb(p.accent)))
                                })
                                .flex_1()
                                .min_w_0()
                                .truncate(),
                        )
                        .when(!narrow && writable, |d| {
                            let queue = if filter == "notstarted" {
                                items
                                    .iter()
                                    .filter_map(|(_, _, i)| i.map(|i| &this.search_tasks()[i]))
                                    .collect()
                            } else {
                                Vec::new()
                            };
                            d.child(row_actions(task, &queue, false, false, "task-row", p, cx))
                        })
                        .when(
                            !narrow
                                && (task.waiting_on > 0
                                    || matches!(task.status.as_str(), "paused" | "cron")),
                            |d| d.child(row_info(task, p)),
                        )
                        .when(!this.team().is_empty(), |d| {
                            let owner = task.owner.clone();
                            d.child(
                                row()
                                    .id("owner")
                                    .tooltip(ui::tooltip::title(owner.clone()))
                                    .flex_none()
                                    .gap(px(4.))
                                    .child(ui::rows::avatar(
                                        &task.owner,
                                        p,
                                        16.,
                                        this.connection.picture(&this.profile, &task.owner_picture),
                                    ))
                                    .when(!narrow, |d| {
                                        d.max_w(px(96.)).child(
                                            text(task.owner.clone(), 10., 15., p.quiet).truncate(),
                                        )
                                    }),
                            )
                        })
                        .child(if narrow {
                            text(age.clone(), 11., 16., p.quiet)
                                .flex_none()
                                .font(ui::theme::tabular(500))
                        } else {
                            row()
                                .flex_none()
                                .w(px(56.))
                                .justify_end()
                                .font(ui::theme::tabular(500))
                                .child(ui::rows::tracked(
                                    &age,
                                    10.,
                                    0.45,
                                    p.quiet,
                                    FontWeight::MEDIUM,
                                ))
                        });
                    let selected = task.key.clone();
                    let context = selected.clone();
                    let swipe = task.key.clone();
                    let menu_key = task.key.clone();
                    let can_review =
                        status == "pending" && !team && space.is_some_and(|s| s.connected);
                    let review = task.key.clone();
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
                                .h(px(if narrow { 48. } else { 40. }))
                                .child(line)
                                .when(narrow, |d| {
                                    d.child(
                                        row()
                                            .gap(px(8.))
                                            .w_full()
                                            .h(px(16.))
                                            .pl(px(16.))
                                            .child(workspace().min_w_0())
                                            .child(row_info(task, p)),
                                    )
                                }),
                            )
                            .when(can_review, |d| {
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
                                    .absolute()
                                    .right(px(if can_review { 62. } else { 0. }))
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
                        && answers_here(&this.board, task)
                    {
                        section =
                            section.child(answer_row(task, task.key.path("/tasks/pending"), p, cx))
                    }
                } else {
                    let title = if status == "pending" {
                        "Action Required"
                    } else {
                        label(status)
                    };
                    section = section.when(index > 0, |d| d.pt(px(16.))).child(
                        row()
                            .id(("group-heading", index))
                            .role(Role::Heading)
                            .aria_level(2)
                            .aria_label(format!("{title}, {length}"))
                            .gap(px(12.))
                            .h(px(15.))
                            .relative()
                            .top(px(1.))
                            .mb(px(if narrow { 6. } else { 12. }))
                            .child(ui::rows::tracked(
                                &title.to_uppercase(),
                                10.,
                                1.,
                                p.quiet,
                                FontWeight::SEMIBOLD,
                            ))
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
                let label = task.map_or("", |i| this.search_tasks()[i].title.as_str());
                motion.row(index, label, section, w, cx)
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
                .pt(px(if narrow { 24. } else { 16. }))
                .pb(px(32.))
                .gap(px(16.))
                .when(team && narrow, |d| d.flex_col().gap(px(12.)))
                .child(
                    ui::typography::page_title(heading, narrow, false, p)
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
                return header.child(notice.child(text("Loading tasks…", 12., 18., p.quiet)));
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
                .child(list)
                .children(leaving),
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

pub(super) fn blocker_hint(t: &Task) -> Option<String> {
    if !matches!(t.status.as_str(), "notstarted" | "cron" | "paused") || t.waiting_on <= 0 {
        return None;
    }
    Some(if t.waiting_on == 1 {
        "No agent is given it until the task it waits on is completed".to_owned()
    } else {
        format!(
            "No agent is given it until the {} tasks it waits on are completed",
            t.waiting_on
        )
    })
}
#[test]
fn only_waitable_tasks_show_blockers() {
    let mut t = Task {
        status: "cron".into(),
        ..Default::default()
    };
    assert_eq!(blocker_hint(&t), None);
    t.waiting_on = 1;
    assert!(blocker_hint(&t).unwrap().ends_with("is completed"));
    t.waiting_on = 2;
    assert!(blocker_hint(&t).unwrap().contains("2 tasks"));
    t.status = "completed".into();
    assert_eq!(blocker_hint(&t), None);
}

/// Whether a row takes the answer itself. One to an agent that is away would
/// not reach it.
fn answers_here(board: &Board, task: &Task) -> bool {
    (task.proposal || task.permission.is_some())
        && board.space(&task.key.space).is_some_and(|w| w.connected)
}
#[test]
fn rows_answer_only_for_an_agent_that_is_there() {
    let mut board = Board::demo();
    board.spaces[0].connected = true;
    let mut task = board.tasks[0].clone();
    task.key.space = board.spaces[0].id.clone();
    task.proposal = false;
    task.permission = None;
    assert!(!answers_here(&board, &task));
    task.proposal = true;
    assert!(answers_here(&board, &task));
    board.spaces[0].connected = false;
    assert!(!answers_here(&board, &task));
}

pub(super) fn answer_row(task: &Task, path: String, p: Palette, cx: &Context<Desktop>) -> Div {
    let mut detail = column().gap(px(6.)).pl(px(18.)).pb(px(12.));
    let mut actions = row().gap(px(8.));
    let mut allow = true;
    if let Some(prompt) = &task.permission {
        let (preview, can_allow) = permission_preview(prompt, p);
        allow = can_allow;
        detail = detail.child(preview);
        if !allow {
            actions = actions.child(review_permission(task, path, p, cx));
        }
    }
    for (label, yes) in [
        (
            if task.permission.is_some() {
                "Allow"
            } else {
                "Assign to agent"
            },
            true,
        ),
        ("Deny", false),
    ] {
        if yes && !allow {
            continue;
        }
        let k = task.key.clone();
        let request = task
            .permission
            .as_ref()
            .map(|q| (q.message.clone(), q.request.clone()));
        actions = actions.child(
            answer(format!("{label}-{}", k.id), label, p, cx, move |t, _, _| {
                if let Some((id, req)) = &request {
                    t.dispatch(Command::Permission(k.clone(), id.clone(), req.clone(), yes))
                } else {
                    t.dispatch(Command::Change(k.clone(), Change::Proposal(yes)))
                }
            })
            .px(px(12.))
            .py(px(6.))
            .bg(rgb(if yes { p.ink } else { 0xb42318 }))
            .text_color(rgb(if yes { p.stage } else { 0xffffff }))
            .child(label),
        )
    }
    detail.child(actions)
}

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
    sort_rows(&mut rows, &tasks, "active", "cron", None);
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
    let order =
        std::collections::HashMap::from([("a".into(), 0), ("c".into(), 1), ("b".into(), 2)]);
    let mut rows = [0, 1, 2, 3];
    sort_rows(&mut rows, &tasks, "active", "ongoing", Some(&order));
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
    let mut rows = [0, 1, 2];
    for (filter, expected) in [
        ("active", [2, 0, 1]),
        ("notstarted", [1, 0, 2]),
        ("pending", [2, 1, 0]),
    ] {
        sort_rows(&mut rows, &tasks, filter, "notstarted", None);
        assert_eq!(rows, expected);
    }
    for (i, narrow, expected) in [
        (0, false, "JUST NOW"),
        (0, true, "now"),
        (1, false, "1H AGO"),
        (2, true, "2h"),
    ] {
        assert_eq!(made_ago(&tasks[i], narrow, now), expected);
    }
    let date = now
        .with_timezone(&chrono::Local)
        .format("%b %-d")
        .to_string();
    assert_eq!(
        made_ago(&tasks[0], true, now + chrono::Duration::days(7)),
        date
    );
    let scheduled = Task {
        status: "cron".into(),
        ..tasks[0].clone()
    };
    assert_eq!(made_ago(&scheduled, false, now), date.to_uppercase());
    assert_eq!(made_ago(&Task::default(), false, now), "");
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
