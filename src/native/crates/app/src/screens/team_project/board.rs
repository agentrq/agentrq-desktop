// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Issue groups, board cards, filters and keyboard navigation.

use super::*;
use std::rc::Rc;
use ui::popover::Opener;

pub(in crate::screens) fn project_issues() -> Value {
    let mut out = vec![];
    for (i, title) in [
        "Review navigation",
        "Show recent workspaces",
        "Connect data sources",
        "Improve contrast",
        "Test keyboard navigation",
        "Polish empty state",
    ]
    .iter()
    .enumerate()
    {
        let mut issue = issue_example();
        issue["id"] = json!(format!("i{i}"));
        issue["title"] = json!(title);
        issue["identifier"] = json!(format!("DES-{}", 12 + i));
        issue["assignee"] = people()[i % 2].clone();
        issue["status"] = json!(
            [
                "ongoing",
                "backlog",
                "blocked",
                "notstarted",
                "completed",
                "completed"
            ][i]
        );
        if i % 2 == 1 {
            issue["priority"] = json!("medium")
        }
        if i == 2 {
            issue["blockedByOpen"] = json!(1)
        }
        out.push(issue)
    }
    json!({"issues":out})
}
pub(in crate::screens) async fn load_all(
    api: Api,
    account: String,
    team: String,
    id: String,
) -> client::api::Result<Value> {
    load_issues(api, account, team, id, false).await
}
async fn load_issues(
    api: Api,
    account: String,
    team: String,
    id: String,
    worked: bool,
) -> client::api::Result<Value> {
    let mut data = json!({"issues":[]});
    let mut seen = std::collections::HashSet::new();
    loop {
        let cursor = s(&data["nextCursor"]);
        if !seen.insert(cursor.to_owned()) {
            return Err(Error::Invalid("Repeated issue cursor"));
        }
        let mut req = r::get_teams_team_issues(&team).query("cursor", cursor);
        if worked {
            req = req.query("workedBy", "me")
        }
        if !id.is_empty() {
            req = req.query("project", &id)
        }
        if !account.is_empty() {
            req = req.account(&account)
        }
        let next = serde_json::to_value(req.send(&api).await?)?;
        append(&mut data, "issues", next);
        if s(&data["nextCursor"]).is_empty() {
            return Ok(data);
        }
    }
}
fn matches_issue(
    i: &Value,
    q: &str,
    who: &str,
    priority: &str,
    milestone: &str,
    blocked: bool,
) -> bool {
    (q.is_empty()
        || ["identifier", "title"]
            .iter()
            .any(|k| s(&i[k]).to_lowercase().contains(q)))
        && match who {
            "" => true,
            "unassigned" => s(&i["assignee"]["userId"]).is_empty(),
            _ => s(&i["assignee"]["userId"]) == who,
        }
        && (priority.is_empty() || i["priority"] == priority)
        && (milestone.is_empty() || i["milestoneId"] == milestone)
        && (!blocked || i["blockedByOpen"].as_u64().unwrap_or(0) > 0)
}
fn order_between(before: Option<f64>, after: Option<f64>) -> f64 {
    match (before, after) {
        (Some(a), Some(b)) => (a + b) / 2.,
        (Some(a), None) => a + 1.,
        (None, Some(b)) => b - 1.,
        _ => 0.,
    }
}
#[derive(Clone)]
struct DragIssue {
    status: String,
    id: String,
    version: i64,
    title: String,
    project: String,
    team: String,
    palette: ui::theme::Palette,
}
impl gpui::Render for DragIssue {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Ctx<Self>) -> impl gpui::IntoElement {
        line(self.title.clone(), 13., 18., self.palette.ink)
            .p(px(12.))
            .w(px(172.))
            .bg(rgb(self.palette.line))
            .rounded(px(12.))
            .shadow(ui::theme::shadow_md())
    }
}
fn drop_issue(
    p: &mut Page,
    drag: &DragIssue,
    status: &str,
    before_id: Option<&str>,
    cx: &mut Ctx<Page>,
) {
    if p.busy
        || drag.team != p.segment(2)
        || drag.project != p.segment(4)
        || before_id == Some(drag.id.as_str())
    {
        return;
    }
    let page = if p.choices.get("filter:who").is_some_and(|v| v == "worked") {
        "worked-issues"
    } else {
        "issues"
    };
    let mut others: Vec<_> = list(&p.data[page]["issues"])
        .iter()
        .filter(|i| i["status"] == status && i["id"] != drag.id)
        .collect();
    others.sort_by(|a, b| order(a).total_cmp(&order(b)));
    let pos = others
        .iter()
        .position(|i| Some(s(&i["id"])) == before_id)
        .unwrap_or(others.len());
    let next = order_between(
        pos.checked_sub(1).map(|n| order(others[n])),
        others.get(pos).map(|i| order(i)),
    );
    p.choices
        .insert(format!("filter:board:{status}"), "yes".into());
    let patch = json!({"status":status,"sortOrder":next,"version":drag.version});
    if p.demo {
        if let Some(items) = p.data[page]["issues"].as_array_mut()
            && let Some(i) = items.iter_mut().find(|i| i["id"] == drag.id)
        {
            i["status"] = json!(status);
            i["sortOrder"] = json!(next);
        }
    } else {
        save_issue(&drag.team, p, &drag.id, &patch, cx);
    }
    cx.stop_propagation();
    cx.notify()
}
fn order(i: &Value) -> f64 {
    i["sortOrder"].as_f64().unwrap_or(0.)
}
fn nested<'a>(rows: &[&'a Value], by_status: bool) -> Vec<(&'a Value, bool)> {
    let parents: std::collections::HashMap<_, _> = rows
        .iter()
        .map(|i| (s(&i["id"]), s(&i["parentId"])))
        .collect();
    let mut children = std::collections::HashMap::<&str, Vec<&Value>>::new();
    let mut roots = vec![];
    for &issue in rows {
        let parent = s(&issue["parentId"]);
        if !parent.is_empty()
            && parents
                .get(parent)
                .is_some_and(|&grand| !parents.contains_key(grand))
        {
            children.entry(parent).or_default().push(issue);
        } else {
            roots.push(issue)
        }
    }
    if by_status {
        roots.sort_by_key(|i| {
            STATUS
                .iter()
                .position(|k| i["status"] == *k)
                .unwrap_or(STATUS.len())
        })
    }
    let mut result = Vec::with_capacity(rows.len());
    for issue in roots {
        result.push((issue, false));
        if let Some(subs) = children.remove(s(&issue["id"])) {
            result.extend(subs.into_iter().map(|i| (i, true)))
        }
    }
    result
}
fn milestone_group<'a>(issue: &'a Value, points: &[&Value]) -> &'a str {
    let id = s(&issue["milestoneId"]);
    if points.iter().any(|m| m["id"] == id) {
        id
    } else {
        ""
    }
}
fn visible_issues(count: usize, board: bool, closed: bool, expanded: Option<&str>) -> usize {
    if board {
        if closed && count > 5 && expanded != Some("yes") {
            4
        } else {
            count
        }
    } else if expanded.map_or(closed, |v| v == "no") {
        0
    } else {
        count
    }
}
fn issue_age(date: &str, now: i64) -> String {
    let Ok(at) = chrono::DateTime::parse_from_rfc3339(date) else {
        return String::new();
    };
    let minutes = (now - at.timestamp()).max(0) / 60;
    match minutes {
        0 => "now".into(),
        1..60 => format!("{minutes}m"),
        60..1440 => format!("{}h", minutes / 60),
        1440..43200 => format!("{}d", minutes / 1440),
        _ => at
            .with_timezone(&chrono::Local)
            .format("%b %-d")
            .to_string(),
    }
}
fn person_info(i: &Value) -> (&Value, String) {
    let assigned = &i["assignee"];
    let worker = &i["worker"];
    let name = |v: &Value| {
        v["name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or(v["email"].as_str())
            .unwrap_or("Someone")
            .to_owned()
    };
    if !worker.is_object() {
        return (
            assigned,
            if assigned.is_object() {
                format!("Assigned to {}", name(assigned))
            } else {
                "Unassigned".into()
            },
        );
    }
    let mut label = name(worker);
    for text in [s(&i["workspace"]["name"]), s(&i["agent"])] {
        if !text.is_empty() {
            label.push_str(" · ");
            label.push_str(text)
        }
    }
    if assigned.is_object()
        && (s(&worker["userId"]).is_empty() || worker["userId"] != assigned["userId"])
    {
        label.push_str(&format!(". Assigned to {}", name(assigned)))
    }
    (worker, label)
}
fn blocker_tip(i: &Value) -> String {
    let named = list(&i["openBlockers"])
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    let count = i["blockedByOpen"].as_u64().unwrap_or(0) as usize;
    if named.is_empty() {
        return format!("{count} open blocker{}", if count == 1 { "" } else { "s" });
    }
    let mut tip = format!("Blocked by {}", named.join(", "));
    if count > named.len() {
        tip.push_str(&format!(" +{}", count - named.len()))
    }
    tip
}
fn milestone_icon(p: &Page, m: &Value) -> gpui::Svg {
    let done = m["done"].as_u64().unwrap_or_default() > 0 && m["done"] == m["total"];
    ui::icons::icon(
        if done {
            r#"<path fill="currentColor" d="M12 2L22 12L12 22L2 12Z"/>"#
        } else {
            r#"<path stroke-width="2" d="M12 2L22 12L12 22L2 12Z"/>"#
        },
        14.,
        if !done {
            p.p.muted
        } else if p.dark {
            0xaec477
        } else {
            p.p.quiet
        },
    )
}
#[test]
fn team_issue_groups_keep_orphans_and_limit_nesting_to_one_level() {
    let items = json!([{"id":"c","parentId":"p","status":"backlog"},{"id":"deep","parentId":"c","status":"blocked"},{"id":"p","status":"ongoing","milestoneId":"m"},{"id":"orphan","parentId":"z","status":"backlog","milestoneId":"removed"}]);
    let rows = list(&items).iter().collect::<Vec<_>>();
    let order = nested(&rows, true)
        .into_iter()
        .map(|(i, nested)| (s(&i["id"]), nested))
        .collect::<Vec<_>>();
    assert_eq!(
        order,
        [
            ("orphan", false),
            ("p", false),
            ("c", true),
            ("deep", false)
        ]
    );
    assert!(!nested(&rows[..1], false)[0].1);
    let m = json!({"id":"m"});
    assert_eq!(milestone_group(rows[2], &[&m]), "m");
    assert_eq!(milestone_group(rows[3], &[&m]), "");
    for (n, board, closed, opt, want) in [
        (6, true, true, None, 4),
        (5, true, true, None, 5),
        (6, true, true, Some("yes"), 6),
        (6, false, true, None, 0),
        (6, false, false, Some("no"), 0),
        (6, false, false, None, 6),
    ] {
        assert_eq!(visible_issues(n, board, closed, opt), want)
    }
}
#[test]
fn team_issue_labels_include_the_last_worker_and_assignment() {
    let i = json!({"worker":{"name":"Kai","userId":"1"},"workspace":{"name":"Lab"},"assignee":{"name":"Lee","userId":"2"},"blockedByOpen":3,"openBlockers":["SKY-1","SKY-2"]});
    assert_eq!(person_info(&i).1, "Kai · Lab. Assigned to Lee");
    assert_eq!(person_info(&json!({})).1, "Unassigned");
    assert_eq!(
        person_info(&json!({"assignee":{"email":"team@example.org"}})).1,
        "Assigned to team@example.org"
    );
    assert_eq!(blocker_tip(&i), "Blocked by SKY-1, SKY-2 +1");
    assert_eq!(blocker_tip(&json!({"blockedByOpen":1})), "1 open blocker");
    for (seconds, expected) in [(-5, "now"), (120, "2m"), (3600, "1h"), (86400, "1d")] {
        assert_eq!(issue_age("1970-01-01T00:00:00Z", seconds), expected);
    }
    assert!(issue_age("", 0).is_empty());
}

fn card_target(current: &str, index: usize, key: &str) -> usize {
    let statuses = &STATUS[..6];
    let n = statuses.len();
    let step = if matches!(key, "end" | "up") {
        n - 1
    } else {
        1
    };
    let next = match key {
        "home" => 0,
        "end" => n - 1,
        _ => (index + step) % n,
    };
    if statuses[next] == current {
        (next + step) % n
    } else {
        next
    }
}
fn open_move(p: &mut Page, id: &str, status: &str) {
    p.choices.insert("moving".into(), id.into());
    p.choices.insert(
        "move-target".into(),
        card_target(status, 0, "home").to_string(),
    );
}
fn card_menu(p: &Page, drag: &Rc<DragIssue>, cx: &Ctx<Page>) -> View {
    let active = p
        .choices
        .get("move-target")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or_default();
    let mut menu = col()
        .id(format!("moves-{}", drag.id))
        .role(Role::Menu)
        .aria_label("Move issue")
        .w(px(204.))
        .bg(rgb(p.p.stage))
        .occlude()
        .gap(px(2.))
        .p(px(6.))
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(p.p.line))
        .shadow_lg()
        .on_mouse_down_out(cx.listener(|p, _, _, cx| {
            p.choices.remove("moving");
            cx.notify()
        }));
    for (index, &value) in STATUS[..6].iter().enumerate() {
        let here = value == drag.status;
        let text = format!("Move to {}", label(value));
        let drag = Rc::clone(drag);
        menu = menu.child(
            control(
                p,
                format!("move-{value}"),
                text.clone(),
                cx,
                move |p, cx| {
                    if !here {
                        p.choices.remove("moving");
                        drop_issue(p, &drag, value, None, cx);
                    }
                },
            )
            .role(Role::MenuItem)
            .tab_stop(false)
            .h(px(30.))
            .px(px(8.))
            .when(index == active, |d| d.bg(rgb(p.p.hover)))
            .when(here, |d| d.opacity(0.5))
            .child(status_mark(p, value))
            .child(line(text, 12., 16., p.p.ink))
            .when(here, |d| d.child(p.help("Here now").text_size(px(10.)))),
        );
    }
    col()
        .absolute()
        .top(px(30.))
        .left(px(8.))
        .child(ui::Layer::popup(menu))
}
#[test]
fn team_board_move_keys_skip_the_current_status_and_wrap() {
    assert_eq!(card_target("backlog", 0, "home"), 1);
    assert_eq!(card_target("rejected", 1, "end"), 4);
    assert_eq!(card_target("completed", 5, "up"), 3);
    assert_eq!(card_target("ongoing", 5, "down"), 0);
    assert_eq!(card_target("rejected", 0, "up"), 4);
}
fn issue_row(
    p: &Page,
    i: &Value,
    board: bool,
    milestones: bool,
    nested: bool,
    focus: &gpui::FocusHandle,
    cx: &Ctx<Page>,
) -> View {
    let key = s(&i["identifier"]);
    let id = s(&i["id"]);
    let url = format!(
        "/teams/{}/issues/{}",
        p.segment(2),
        if key.is_empty() { id } else { key }
    );
    let title = s(&i["title"]);
    let status = s(&i["status"]);
    let muted = matches!(status, "completed" | "rejected");
    let (who, tip) = person_info(i);
    let mut meta = row()
        .flex_nowrap()
        .child(priority_mark(p, s(&i["priority"])))
        .child(line(key.to_owned(), 11., 16., p.p.muted));
    if i["blockedByOpen"].as_u64().unwrap_or(0) > 0 {
        meta = meta.child(
            div()
                .id("blocked")
                .tooltip(ui::tooltip::title(blocker_tip(i)))
                .child(ui::icons::icon(
                    r#"<path stroke-width="2" d="M3 7L12 2L21 7V17L12 22L3 17ZM9 9V15M15 9V15"/>"#,
                    12.,
                    0xfe9a00,
                )),
        )
    }
    let mut end = row().flex_nowrap().justify_end();
    let subs = &i["subIssues"];
    let total = subs["total"]
        .as_u64()
        .or_else(|| subs.as_u64())
        .unwrap_or_default();
    if total > 0 {
        let done = subs["completed"]
            .as_u64()
            .or_else(|| i["subIssuesCompleted"].as_u64())
            .unwrap_or_default();
        end = end.child(
            row()
                .gap(px(4.))
                .child(ui::icons::icon(
                    r#"<path stroke-width="2" d="M4 4v9q0 4 4 4h10m-4-4 4 4-4 4"/>"#,
                    12.,
                    p.p.muted,
                ))
                .child(p.help(format!("{done}/{total}")))
                .id("sub-issues")
                .tooltip(ui::tooltip::title(format!(
                    "{done} of {total} sub-issues completed"
                ))),
        )
    }
    if !board && !p.compact && !milestones && !s(&i["milestoneName"]).is_empty() {
        let title = s(&i["milestoneName"]);
        end = end.child(
            row()
                .id("milestone")
                .gap(px(4.))
                .max_w(px(148.))
                .tooltip(ui::tooltip::title(format!("Milestone: {title}")))
                .child(milestone_icon(p, &Value::Null))
                .child(p.help(title.to_owned()).truncate()),
        );
    }
    let tasks = i["tasks"].as_u64().unwrap_or_default();
    let done = i["tasksCompleted"].as_u64().unwrap_or_default();
    let rejected = i["tasksRejected"].as_u64().unwrap_or_default();
    let task_label = || {
        if rejected > 0 {
            format!("{done} of {tasks} tasks completed, {rejected} rejected")
        } else {
            format!("{done} of {tasks} tasks")
        }
    };
    if !board && tasks > 1 {
        end = end.child(
            row()
                .id("task-count")
                .tooltip(ui::tooltip::title(task_label()))
                .w(px(if p.small { 48. } else { 100. }))
                .child(meter(p, done, tasks))
                .when(!p.small, |d| d.child(p.help(format!("{done}/{tasks}")))),
        );
    }
    let agent = s(&i["agent"]);
    end = end.child(
        row()
            .id("issue-person")
            .gap(px(4.))
            .tooltip(ui::tooltip::title(tip))
            .when_else(
                who.is_object(),
                |d| d.child(p.avatar(who, 16., cx)),
                |d| d.child(ui::icons::icon(ui::icons::PERSON, 16., p.p.muted)),
            )
            .when(i["worker"].is_object() && !agent.is_empty(), |d| {
                d.child(ui::agent_logo(agent, 14., p.p, false, false, p.p.stage))
            }),
    );
    if !board {
        let updated = s(&i["updatedAt"]);
        end = end.child(
            p.help(issue_age(updated, chrono::Utc::now().timestamp()))
                .id("issue-age")
                .w(px(46.))
                .text_right()
                .tooltip(ui::tooltip::title(crate::screens::team_issue::moment(
                    updated,
                    cx.try_global::<crate::shell::AccountClock>()
                        .is_some_and(|c| c.0),
                ))),
        );
    }
    let card = control_with_hover(
        p,
        format!("issue-{id}"),
        format!("{key} {title}"),
        cx,
        if board {
            ui::theme::Interaction::Menu
        } else {
            ui::theme::Interaction::ProjectRow
        },
        move |p, cx| p.go(&url, cx),
    )
    .track_focus(focus);
    let title_line = line(
        title.to_owned(),
        13.,
        18.,
        if muted { p.p.muted } else { p.p.ink },
    )
    .min_w_0();
    if !board {
        return div().child(
            card.w_full()
                .h(px(36.))
                .gap(px(12.))
                .px(px(8.))
                .when(nested, |d| d.pl(px(32.)))
                .child(
                    meta.debug_selector(|| format!("issue-start-{id}"))
                        .min_w(px(if p.small { 74. } else { 76. })),
                )
                .child(status_mark(p, status))
                .child(title_line.flex_1().min_w_0().truncate())
                .child(end.debug_selector(|| format!("issue-end-{id}")).flex_none()),
        );
    }
    let drag = Rc::new(DragIssue {
        status: status.to_owned(),
        id: id.to_owned(),
        title: title.to_owned(),
        team: p.segment(2),
        project: p.segment(4),
        version: i["version"].as_i64().unwrap_or_default(),
        palette: p.p,
    });
    let open = p.choices.get("moving").is_some_and(|v| v == id);
    let menu = open.then(|| card_menu(p, &drag, cx));
    let target = Rc::clone(&drag);
    let pointer = Rc::clone(&drag);
    let clicked = Rc::clone(&drag);
    let destination = Rc::clone(&drag);
    let more = header_action(
        p,
        &format!("Move {key}"),
        r#"<path stroke-width="3" stroke-linecap="round" d="M5 12h.1M12 12h.1M19 12h.1"/>"#,
        "issue-card",
        cx,
        move |p, _| {
            if open {
                p.choices.remove("moving");
            } else {
                open_move(p, &clicked.id, &clicked.status)
            }
        },
    )
    .occlude()
    .absolute()
    .right(px(6.))
    .top(px(6.))
    .opener(
        open,
        cx.listener(|p, _, _, cx| {
            p.choices.remove("moving");
            cx.notify()
        }),
    );
    div()
        .relative()
        .group("issue-card")
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(move |p, _, w, cx| {
                if let Some(handle) = p.issue_handles.get(&pointer.id) {
                    w.focus(handle, cx)
                }
                open_move(p, &pointer.id, &pointer.status);
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .capture_key_down(cx.listener(move |p, e: &gpui::KeyDownEvent, w, cx| {
            let key = e.keystroke.key.as_str();
            if key == "contextmenu" || key == "f10" && e.keystroke.modifiers.shift {
                open_move(p, &target.id, &target.status);
            } else if open {
                let selected = p
                    .choices
                    .get("move-target")
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(0);
                match key {
                    "escape" | "tab" => {
                        p.choices.remove("moving");
                        cx.notify();
                        if key == "tab" {
                            return;
                        }
                    }
                    "up" | "down" | "home" | "end" => {
                        p.choices.insert(
                            "move-target".into(),
                            card_target(&target.status, selected, key).to_string(),
                        );
                    }
                    "space" | "enter" => {
                        p.choices.remove("moving");
                        if let Some(&next) = STATUS.get(selected)
                            && next != target.status
                        {
                            drop_issue(p, &target, next, None, cx);
                        }
                    }
                    _ => return,
                }
            } else {
                return;
            }
            w.prevent_default();
            cx.stop_propagation();
            cx.notify()
        }))
        .child(
            card.w_full()
                .flex_col()
                .items_start()
                .gap(px(8.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(rgb(if p.dark { 0x27272a } else { 0xf4f4f5 }))
                .child(meta.min_h(px(16.)).mb(px(2.)))
                .child(title_line.relative().top(px(-3.)))
                .when(tasks > 1, |d| {
                    d.child(
                        col()
                            .w_full()
                            .gap(px(4.))
                            .child(row().child(meter(p, done, tasks)))
                            .child(p.help(task_label())),
                    )
                })
                .child(end.w_full().min_h(px(16.)))
                .cursor_grab()
                .debug_selector(|| format!("issue-{}", drag.id))
                .on_drag(drag, |d, _, _, cx| cx.new(|_| d.as_ref().clone()))
                .on_drop(cx.listener(move |p, d: &Rc<DragIssue>, _, cx| {
                    drop_issue(p, d, &destination.status, Some(&destination.id), cx)
                })),
        )
        .child(more)
        .children(menu)
}

fn remembered_view(explicit: &str, stored: Option<String>) -> String {
    let valid = |v: &str| matches!(v, "list" | "board" | "milestones");
    if valid(explicit) {
        explicit.into()
    } else {
        stored.filter(|v| valid(v)).unwrap_or_else(|| "list".into())
    }
}
#[test]
fn issue_view_uses_route_then_preference() {
    assert_eq!(remembered_view("list", Some("board".into())), "list");
    assert_eq!(remembered_view("", Some("milestones".into())), "milestones");
    assert_eq!(remembered_view("unknown", Some("invalid".into())), "list");
    assert_eq!(remembered_view("", None), "list");
}
fn issue_toolbar(
    p: &mut Page,
    data: &Value,
    tabs: View,
    phone: bool,
    cx: &mut Ctx<Page>,
) -> (View, String) {
    let mut who = vec![
        ("".into(), "Anyone".into()),
        ("mine".into(), "Assigned to me".into()),
        ("worked".into(), "Worked on by me".into()),
        ("unassigned".into(), "Unassigned".into()),
    ];
    who.extend(
        list(&p.data["roster"]["members"])
            .iter()
            .map(|m| (s(&m["userId"]).into(), s(&m["name"]).into())),
    );
    let mut priorities = vec![("".into(), "Any priority".into())];
    priorities.extend(PRIORITY.iter().map(|k| (k.to_string(), label(k))));
    let mut points = vec![("".into(), "Any milestone".into())];
    points.extend(
        list(&data["milestones"])
            .iter()
            .map(|m| (s(&m["id"]).into(), s(&m["name"]).into())),
    );
    let initial = p.query("milestone");
    p.choices
        .entry("filter:milestone".into())
        .or_insert(initial);
    let search = search_editor(p, cx);
    let input = search.clone();
    let q = search.read(cx).value().trim().to_lowercase();
    let mut toolbar =
        row()
            .flex_nowrap()
            .gap(px(if phone { 6. } else { 8. }))
            .child(tabs.flex_none())
            .child(filter_choice(p, "filter:who", who, cx))
            .child(filter_choice(p, "filter:priority", priorities, cx))
            .child(filter_choice(p, "filter:milestone", points, cx))
            .child(
                row()
                    .flex_nowrap()
                    .border_1()
                    .border_color(rgb(p.p.line))
                    .rounded(px(8.))
                    .min_w_0()
                    .bg(rgb(p.p.stage))
                    .when(phone, |d| d.flex_1())
                    .when(!phone, |d| {
                        d.w(px(if p.project_layout == Layout::Columns {
                            224.
                        } else {
                            176.
                        }))
                    })
                    .h(px(32.))
                    .px(px(8.))
                    .child(ui::icons::icon(ui::icons::SEARCH, 14., p.p.muted))
                    .child(div().flex_1().min_w_0().relative().child(input).when(
                        q.is_empty(),
                        |d| {
                            d.child(
                                line("Search", 12., 16., p.p.muted)
                                    .absolute()
                                    .left_0()
                                    .top(px(7.)),
                            )
                        },
                    ))
                    .when(!phone && q.is_empty(), |d| {
                        d.child(
                            line("/", 10., 14., p.p.muted)
                                .px(px(5.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(rgb(p.p.line)),
                        )
                    })
                    .map(|d| ui::editor::Frame(d, search, ui::editor::Feedback::Search(p.p))),
            );
    toolbar = toolbar
        .when(!phone, |d| d.child(div().flex_1()))
        .child(primary(p, "New issue", "issue", cx));
    (toolbar, q)
}

pub(super) fn issues(p: &mut Page, data: &Value, cx: &mut Ctx<Page>) -> View {
    if !roster(p, cx) {
        return p.wait(cx);
    }
    let worked = p.choices.get("filter:who").is_some_and(|x| x == "worked");
    let key = if worked { "worked-issues" } else { "issues" };
    // Page::read returns an owned copy. Borrow the cached list after setting up the toolbar.
    if p.data.get(key).is_none() {
        let team = p.segment(2);
        let id = p.segment(4);
        if p.read(
            key,
            project_issues(),
            move |api, account| load_issues(api, account, team, id, worked),
            cx,
        )
        .is_none()
        {
            return p.wait(cx);
        }
    }
    let query = p.query("view");
    let demo = p.demo;
    let view = p.choices.entry("filter:view".into()).or_insert_with(|| {
        let stored = if demo || !query.is_empty() {
            None
        } else {
            match system::directory()
                .and_then(|dir| std::fs::read_to_string(dir.join("issue-view")))
            {
                Ok(view) => Some(view),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => {
                    eprintln!("Cannot read issue view preference: {}", e.kind());
                    None
                }
            }
        };
        remembered_view(&query, stored)
    });
    let phone = p.small || p.project_layout == Layout::Phone;
    let board = view == "board";
    let milestones = view == "milestones";
    let mut tabs = row()
        .flex_nowrap()
        .gap_0()
        .p(px(3.))
        .bg(rgb(if p.dark { 0x09090b } else { 0xf3f4f6 }))
        .border_1()
        .border_color(rgb(p.p.line))
        .rounded(px(8.));
    for (key, name, active) in [
        ("list", "List", !board && !milestones),
        ("board", "Board", board),
        ("milestones", "Milestones", milestones),
    ] {
        tabs = tabs.child(
            control(p, key, name, cx, move |p, _| {
                p.choices.insert("filter:view".into(), key.into());
                if !p.demo
                    && let Err(e) = system::directory().and_then(|dir| {
                        std::fs::create_dir_all(&dir)?;
                        std::fs::write(dir.join("issue-view"), key)
                    })
                {
                    eprintln!("Cannot save issue view preference: {}", e.kind());
                }
            })
            .px(px(if phone { 11.3 } else { 21. }))
            .h(px(24.))
            .when(active, |d| {
                d.bg(rgb(if p.dark { 0x27272a } else { p.p.stage }))
                    .shadow(ui::theme::shadow_sm())
            })
            .aria_selected(active)
            .when(!phone, |d| {
                d.child(
                    line(name, 10., 15., if active { p.p.accent } else { p.p.quiet })
                        .font_weight(FontWeight::SEMIBOLD),
                )
            })
            .when(phone, |d| {
                let path = match key {
                    "list" => "M4 6h16M4 12h16M4 18h16",
                    "board" => "M4 5h4v14H4zM10 5h4v9h-4zM16 5h4v11h-4z",
                    _ => "M4 5h7M8 9h12M4 14h7M8 18h12",
                };
                d.tooltip(ui::tooltip::title(name)).child(ui::icons::icon(
                    &format!(r#"<path stroke-width="2" d="{path}"/>"#),
                    14.,
                    if active { p.p.ink } else { p.p.quiet },
                ))
            }),
        )
    }
    let (toolbar, q) = issue_toolbar(p, data, tabs, phone, cx);
    let get = |key: &str| p.choices.get(key).map_or("", String::as_str);
    let blocked = get("filter:blocked");
    let who = match get("filter:who") {
        "mine" => match my_member(&p.data) {
            "" => "missing-member",
            id => id,
        },
        "worked" => "",
        v => v,
    };
    let priority = get("filter:priority");
    let milestone = get("filter:milestone");
    let all = list(&p.data[key]["issues"]);
    let mut entries: Vec<_> = all
        .iter()
        .filter(|i| {
            (blocked != "no" || i["blockedByOpen"].as_u64().unwrap_or(0) == 0)
                && matches_issue(i, &q, who, priority, milestone, blocked == "yes")
        })
        .collect();
    entries.sort_by(|a, b| order(a).total_cmp(&order(b)));
    let body = col().gap(px(16.)).child(toolbar);
    if entries.is_empty() {
        return body.child(
            p.help(if all.is_empty() {
                "No issues yet"
            } else {
                "No issues match."
            })
            .text_center()
            .mt(px(64.)),
        );
    }
    let mut points: Vec<&Value> = Vec::new();
    if milestones {
        points.extend(list(&data["milestones"]));
        points.sort_by(|a, b| order(a).total_cmp(&order(b)));
    }
    let mut groups: Vec<(String, String)> = if milestones {
        points
            .iter()
            .map(|m| (s(&m["id"]).to_owned(), s(&m["name"]).to_owned()))
            .chain([(String::new(), "No milestone".into())])
            .collect()
    } else {
        STATUS[..6]
            .iter()
            .map(|k| (k.to_string(), label(k)))
            .collect()
    };
    if !milestones {
        for i in &entries {
            let status = s(&i["status"]);
            if !groups.iter().any(|(key, _)| key == status) {
                groups.push((status.to_owned(), label(status)))
            }
        }
    }
    let mut lanes = div()
        .flex()
        .gap(px(if board { 12. } else { 16. }))
        .when(!board, |d| d.flex_col());
    let mut sets = vec![];
    let mut handles = vec![];
    for (key, name) in groups {
        let items = entries
            .iter()
            .copied()
            .filter(|i| {
                if milestones {
                    milestone_group(i, &points) == key
                } else {
                    s(&i["status"]) == key
                }
            })
            .collect::<Vec<_>>();
        let state = format!(
            "filter:{}:{key}",
            if board {
                "board"
            } else if milestones {
                "points"
            } else {
                "list"
            }
        );
        let count = items.len();
        let visible = visible_issues(
            count,
            board,
            !milestones && matches!(key.as_str(), "completed" | "rejected"),
            p.choices.get(&state).map(String::as_str),
        );
        let rows = if visible == 0 {
            Vec::new()
        } else if board {
            items
                .into_iter()
                .take(visible)
                .map(|i| (i, false))
                .collect()
        } else {
            let mut rows = nested(&items, milestones);
            rows.truncate(visible);
            rows
        };
        for (issue, _) in &rows {
            handles.push(
                p.issue_handles
                    .entry(s(&issue["id"]).into())
                    .or_insert_with(|| cx.focus_handle().tab_stop(true))
                    .clone(),
            );
        }
        sets.push((key, name, state, count, rows))
    }
    let handles = Rc::new(handles);
    let lengths = Rc::new(
        sets.iter()
            .map(|(_, _, _, _, rows)| rows.len())
            .collect::<Vec<_>>(),
    );
    let mut offset = 0;
    for (column, (key, name, state, count, rows)) in sets.into_iter().enumerate() {
        let hidden = count - rows.len();
        let folded = hidden > 0;
        let toggle = state.clone();
        let point = points.iter().find(|m| m["id"] == key);
        if count == 0 && !board {
            continue;
        }
        let mut lane = col()
            .id(format!("lane-{key}"))
            .debug_selector(|| format!("issue-lane-{key}"))
            .flex_none()
            .when(board, |d| {
                d.when_else(
                    phone,
                    |d| d.w(gpui::relative(0.82)),
                    |d| d.flex_grow(1.).min_w(px(172.)),
                )
                .min_h(px(104.))
            })
            .child(
                control(p, format!("group-{key}"), name.clone(), cx, move |p, _| {
                    if !board {
                        p.choices
                            .insert(toggle.clone(), if folded { "yes" } else { "no" }.into());
                    }
                })
                .w_full()
                .h(px(if board { 36. } else { 32. }))
                .when(!board, |d| d.px(px(8.)))
                .tab_stop(!board)
                .aria_expanded(!folded)
                .when(!board, |d| {
                    d.child(ui::icons::icon(
                        if folded {
                            r#"<path stroke-width="2" d="m9 6 6 6-6 6"/>"#
                        } else {
                            r#"<path stroke-width="2" d="m6 9 6 6 6-6"/>"#
                        },
                        12.,
                        p.p.muted,
                    ))
                })
                .when(!milestones, |d| d.child(status_mark(p, &key)))
                .when(milestones && point.is_none(), |d| d.child(div().w(px(14.))))
                .when_some(point, |d, m| d.child(milestone_icon(p, m)))
                .child(section_title(p, &name, count))
                .when_some(point, |d, m| {
                    d.child(
                        row()
                            .ml_auto()
                            .w(px(if p.compact { 112. } else { 176. }))
                            .child(meter(
                                p,
                                m["done"].as_u64().unwrap_or(0),
                                m["total"].as_u64().unwrap_or(0),
                            )),
                    )
                }),
            );
        if count == 0 {
            lane = lane.child(
                p.help("No issues")
                    .text_center()
                    .py(px(24.))
                    .border_1()
                    .border_color(rgb(p.p.line))
                    .border_dashed()
                    .rounded(px(12.)),
            )
        }
        for (index, (i, child)) in rows.into_iter().enumerate() {
            let handles = handles.clone();
            let lengths = lengths.clone();
            let current = offset + index;
            lane = lane.child(
                issue_row(p, i, board, milestones, child, &handles[current], cx)
                    .when(board, |d| d.mb(px(8.)))
                    .on_key_down(move |e, w, cx| {
                        if e.keystroke.modifiers != gpui::Modifiers::default() {
                            return;
                        }
                        if let Some(target) =
                            neighbor(&lengths, column, index, board, &e.keystroke.key)
                        {
                            w.focus(&handles[target], cx);
                            cx.stop_propagation();
                        }
                    }),
            );
        }
        offset += lengths[column];
        if board {
            if hidden > 0 {
                lane = lane.child(
                    control(
                        p,
                        format!("show-{key}"),
                        format!("Show {hidden} more"),
                        cx,
                        move |p, _| {
                            p.choices.insert(state.clone(), "yes".into());
                        },
                    )
                    .w_full()
                    .justify_center()
                    .h(px(28.))
                    .child(p.help(format!("Show {hidden} more"))),
                );
            }
            let bg = p.p.hover;
            lane =
                lane.drag_over::<Rc<DragIssue>>(move |d, _, _, _| d.bg(rgb(bg)))
                    .on_drop(cx.listener(move |p, d: &Rc<DragIssue>, _, cx| {
                        drop_issue(p, d, &key, None, cx)
                    }));
        }
        lanes = lanes.child(lane);
    }
    body.child(
        div()
            .id("issue-scroll")
            // Extend the scroll viewport too, or it clips both hover edges.
            .when_else(board, |d| d.w_full(), |d| d.mx(px(-8.)))
            .overflow_x_scroll()
            .child(lanes),
    )
}
#[test]
fn issue_filters_and_drop_positions() {
    let sample = project_issues();
    let i = &sample["issues"][2];
    assert!(matches_issue(i, "des-14", "u0", "high", "m", true));
    for (q, who, priority, m) in [
        ("other", "", "", ""),
        ("", "unassigned", "", ""),
        ("", "", "low", ""),
        ("", "", "", "other"),
    ] {
        assert!(!matches_issue(i, q, who, priority, m, false));
    }
    assert!(!matches_issue(&sample["issues"][0], "", "", "", "", true));
    assert_eq!(order_between(None, None), 0.);
    assert_eq!(order_between(None, Some(3.)), 2.);
    assert_eq!(order_between(Some(3.), None), 4.);
    assert_eq!(order_between(Some(3.), Some(4.)), 3.5);
}

fn neighbor(lengths: &[usize], lane: usize, row: usize, board: bool, key: &str) -> Option<usize> {
    let offset = lengths[..lane].iter().sum::<usize>();
    let here = offset + row;
    match key {
        "up" | "k" if !board || row > 0 => here.checked_sub(1),
        "down" | "j" if !board || row + 1 < lengths[lane] => {
            (here + 1 < lengths.iter().sum()).then_some(here + 1)
        }
        "left" if board => {
            let prev = lengths[..lane].iter().rfind(|n| **n > 0)?;
            Some(offset - prev + row.min(prev - 1))
        }
        "right" if board => {
            let next = lengths[lane + 1..].iter().find(|n| **n > 0)?;
            Some(offset + lengths[lane] + row.min(next - 1))
        }
        "home" => Some(if board { offset } else { 0 }),
        "end" => Some(if board {
            offset + lengths[lane] - 1
        } else {
            lengths.iter().sum::<usize>() - 1
        }),
        _ => None,
    }
}
#[test]
fn issue_navigation_clamps_short_columns_and_crosses_list_groups() {
    let grid = [3, 1, 0, 2];
    for (lane, row, board, key, target) in [
        (0, 2, true, "right", Some(3)),
        (1, 0, true, "left", Some(0)),
        (1, 0, true, "right", Some(4)),
        (3, 1, true, "left", Some(3)),
        (1, 0, false, "j", Some(4)),
        (3, 0, false, "k", Some(3)),
        (0, 0, true, "up", None),
        (0, 2, true, "down", None),
        (3, 1, true, "home", Some(4)),
        (0, 2, false, "end", Some(5)),
        (3, 1, true, "right", None),
        (0, 0, false, "enter", None),
    ] {
        assert_eq!(neighbor(&grid, lane, row, board, key), target);
    }
}
