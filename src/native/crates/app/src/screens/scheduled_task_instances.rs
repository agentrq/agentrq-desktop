// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V023 · A schedule owns instances in its workspace even when opened from a filtered list.
use super::*;
use chrono::{DateTime, Datelike, Days, Local, Utc};

// The form sends five numeric UTC fields. Expand lists, strides and ranges
// once so a yearly schedule need only walk dates, not hundreds of thousands of minutes.
fn values(field: &str, lo: u32, hi: u32) -> Option<Vec<u32>> {
    let mut set = std::collections::BTreeSet::new();
    for item in field.split(',') {
        let (range, step) = item.split_once('/').unwrap_or((item, "1"));
        let step = step.parse::<usize>().ok().filter(|&v| v > 0)?;
        let (start, end) = if range == "*" {
            (lo, hi)
        } else if let Some((a, b)) = range.split_once('-') {
            (a.parse().ok()?, b.parse().ok()?)
        } else {
            let n = range.parse().ok()?;
            (n, if item.contains('/') { hi } else { n })
        };
        if start < lo || end > hi || end < start {
            return None;
        }
        set.extend((start..=end).step_by(step));
    }
    Some(set.into_iter().collect())
}
fn next_run(schedule: &str, after: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let fields = schedule.split_whitespace().collect::<Vec<_>>();
    let [min, hour, dom, month, dow] = fields.as_slice() else {
        return None;
    };
    let (minutes, hours, dates, months, weekdays) = (
        values(min, 0, 59)?,
        values(hour, 0, 23)?,
        values(dom, 1, 31)?,
        values(month, 1, 12)?,
        values(dow, 0, 7)?,
    );
    for i in 0..=366 * 8 {
        let day = after.date_naive().checked_add_days(Days::new(i))?;
        if !months.contains(&day.month()) {
            continue;
        }
        let weekday = day.weekday().num_days_from_sunday();
        let by_week = weekdays.contains(&weekday) || weekday == 0 && weekdays.contains(&7);
        let by_date = dates.contains(&day.day());
        let matches = if dom.starts_with('*') || dow.starts_with('*') {
            by_date && by_week
        } else {
            by_date || by_week
        };
        if matches {
            for &h in &hours {
                for &m in &minutes {
                    let run = day.and_hms_opt(h, m, 0)?.and_utc();
                    if run > after {
                        return Some(run);
                    }
                }
            }
        }
    }
    None
}
pub(super) fn one_time(s: &str) -> bool {
    let fields = s.split_whitespace().collect::<Vec<_>>();
    let [min, hour, day, month, "*" | "?"] = fields.as_slice() else {
        return false;
    };
    [min, hour, day].iter().all(|v| v.parse::<u32>().is_ok())
        && (month.parse::<u32>().is_ok()
            || [
                "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
            ]
            .contains(&month.to_ascii_lowercase().as_str()))
}
pub(super) async fn clock_24(api: &Api) -> bool {
    r::get_account_settings()
        .send(api)
        .await
        .ok()
        .is_some_and(|data| json!(data)["settings"]["display"]["timeFormat"] == "24h")
}
fn clock_format(full: bool) -> &'static str {
    if full {
        "%b %-d, %H:%M"
    } else {
        "%b %-d, %I:%M %p"
    }
}
pub(super) fn description(s: &str, full: bool) -> String {
    if one_time(s) {
        return "One-time".into();
    }
    match s {
        "0 * * * *" => return "Hourly".into(),
        "*/15 * * * *" => return "Every 15m".into(),
        "*/30 * * * *" => return "Every 30m".into(),
        _ => {}
    }
    let Some(next) = next_run(s, Utc::now()) else {
        return s.into();
    };
    let next = next.with_timezone(&Local);
    let time = next.format(if full { "%H:%M" } else { "%I:%M %p" });
    let fields = s.split_whitespace().collect::<Vec<_>>();
    let number = |s: &str| s.parse::<u32>().is_ok();
    match fields.as_slice() {
        [m, h, "*", "*", "*"] if number(m) => {
            if let Some(n) = h.strip_prefix("*/") {
                return format!("Every {n}h");
            }
            if !h.split(',').all(number) {
                return s.into();
            }
            match h.split(',').count() {
                1 => format!("Daily at {time}"),
                2 => "Twice daily".into(),
                n => format!("{n}× daily"),
            }
        }
        [m, h, d, "*", "*"] if number(m) && number(h) && number(d) => {
            format!("Monthly (Day {}) at {time}", next.day())
        }
        [m, h, "*", "*", dow] if number(m) && number(h) && !dow.contains('/') => {
            if dow.contains([',', '-']) {
                format!("Weekly at {time}")
            } else {
                format!("Weekly ({}) at {time}", next.format("%a"))
            }
        }
        _ => s.into(),
    }
}
#[test]
fn readable_schedules() {
    for (s, label) in [
        ("0 9 1 JAN ?", "One-time"),
        ("0 * * * *", "Hourly"),
        ("*/15 * * * *", "Every 15m"),
        ("*/30 * * * *", "Every 30m"),
        ("0 */2 * * *", "Every 2h"),
        ("0 2,14 * * *", "Twice daily"),
        ("0 1,2,3 * * *", "3× daily"),
        ("0 1-2 * * *", "0 1-2 * * *"),
        ("bad", "bad"),
        ("0 1 * 2 *", "0 1 * 2 *"),
    ] {
        assert_eq!(description(s, false), label);
    }
    for (s, prefix) in [
        ("0 9 * * *", "Daily at"),
        ("0 9 * * 1-5", "Weekly at"),
        ("0 9 * * 1", "Weekly ("),
        ("0 9 1 * *", "Monthly (Day"),
    ] {
        assert!(description(s, true).starts_with(prefix));
    }
    assert!(!one_time("0 9 1 * *"));
    assert!(one_time("0 9 1 3 *"));
}

fn local_date(s: &str, full: bool) -> String {
    DateTime::parse_from_rfc3339(s)
        .map(|d| {
            d.with_timezone(&Local)
                .format(clock_format(full))
                .to_string()
        })
        .unwrap_or_else(|_| s.to_string())
}

fn paths(url: &str, parent: &str) -> Option<(Key, String, String)> {
    let path = base(url).strip_suffix("/instances")?;
    let key = Key::from_path(path)?;
    let team = path
        .strip_prefix("/teams/")
        .and_then(|v| v.split_once('/'))
        .map_or("", |p| p.0);
    let prefix = if team.is_empty() {
        String::new()
    } else {
        format!("/teams/{team}")
    };
    let back = if path.contains("/workspaces/") {
        format!(
            "{prefix}/workspaces/{}",
            if parent.is_empty() {
                &key.space
            } else {
                parent
            }
        )
    } else {
        path.rsplitn(3, '/').nth(2)?.to_string()
    };
    let suffix = url.split_once('?').map_or("", |(_, q)| q);
    Some((
        key,
        format!("{back}{}{suffix}", if suffix.is_empty() { "" } else { "?" }),
        team.into(),
    ))
}
fn strip_note(s: &str) -> &str {
    for (i, _) in s.match_indices("\n\n") {
        let line = s[i + 2..]
            .lines()
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
            .to_ascii_lowercase()
            .replace('-', " ");
        if line.starts_with("self learning loop note") || line.starts_with("self learning loop:") {
            return s[..i].trim();
        }
    }
    s
}
fn run_task(item: &Value) -> Task {
    serde_json::from_value(item.clone())
        .ok()
        .and_then(crate::records::summary)
        .unwrap_or_else(|| Task {
            status: string(item, "status").to_owned(),
            ..Default::default()
        })
}
fn run_suffix(id: &str) -> &str {
    &id[id.char_indices().rev().nth(3).map_or(0, |(index, _)| index)..]
}
fn recent<'a>(data: &'a Value, id: &str) -> Vec<&'a Value> {
    let mut items = list(data, "tasks")
        .iter()
        .filter(|v| string(v, "parentId") == id)
        .collect::<Vec<_>>();
    items.sort_by_cached_key(|v| {
        std::cmp::Reverse(DateTime::parse_from_rfc3339(string(v, "createdAt")).ok())
    });
    items.truncate(24);
    items
}
pub(super) fn render(t: &mut Desktop, p: Palette, small: bool, cx: &mut Cx) -> Div {
    let Some((key, _, team)) = paths(&t.path, "") else {
        return hint("Schedule not found", p);
    };
    let ws = t.board.space(&key.space);
    let parent = ws.map_or("", |s| &s.parent);
    let (_, back, _) = paths(&t.path, parent).unwrap();
    let name = ws.map_or(&key.space, |s| &s.name).clone();
    let demo = if key.id == "t0" {
        json!({"tasks":[{"id":"t0","title":"Compare nightly observations"}]})
    } else {
        json!({"tasks":[{"id":key.id,"title":"Compare nightly observations","cronSchedule":"0 9 * * *","body":"Check the northern field for outliers before the next calibration."},
    {"id":"t2","parentId":key.id,"status":"completed","createdAt":"2026-12-30T09:00:00Z"},{"id":"t3","parentId":key.id,"status":"ongoing","createdAt":"2026-12-31T09:00:00Z"}]})
    };
    let space = key.space.clone();
    let scope = team.clone();
    let Some(data) = t.load(
        demo,
        move |api| async move {
            let mut data = if scope.is_empty() {
                json!(r::get_workspaces_id_tasks(&space).send(&api).await?)
            } else {
                json!(r::get_teams_team_id_tasks(&scope).send(&api).await?)
            };
            data["clock24"] = json!(clock_24(&api).await);
            Ok(data)
        },
        cx,
    ) else {
        return t.pending(p);
    };
    let inset = px(if small { 24. } else { 16. });
    let mut page = scroll("instances")
        .px(inset)
        .pt(crate::screens::page_top(32.))
        .pb(px(32.))
        .gap(px(4.));
    let back_button = button("back", "Back to tasks", p, cx, move |t, _, _| {
        t.visit(back.clone())
    })
    .h(px(28.))
    .child(icon(
        r#"<path stroke-width="2.5" d="M15 19l-7-7 7-7"/>"#,
        18.,
        p.quiet,
    ));
    let Some(task) = list(&data, "tasks")
        .iter()
        .find(|v| string(v, "id") == key.id)
    else {
        return column().child(page.child(back_button).child(hint("Schedule not found", p)));
    };
    let schedule = string(task, "cronSchedule");
    let full = data["clock24"] == true;
    let clock = r#"<circle cx="12" cy="12" r="9"/><path d="M12 8v4l3 3"/>"#;
    let next = if let Some(missed) = task["missedAt"].as_str().filter(|v| !v.is_empty()) {
        format!("Missed {}", local_date(missed, full))
    } else {
        let when = next_run(schedule, Utc::now())
            .map(|d| {
                d.with_timezone(&Local)
                    .format(clock_format(full))
                    .to_string()
            })
            .unwrap_or_default();
        format!("Next run: {when}")
    };
    let mut meta = actions().gap(px(8.)).child(icon(
        r#"<path stroke-width="2" d="M8 7V3m8 4V3m-9 8h10M5 21h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z"/>"#,
        14.,
        if t.dark {p.muted} else {p.quiet},
    ));
    if task["status"] == "paused" {
        meta = meta.child(link(
            "Paused, as somebody left the account. An admin can start it again.",
            "/tasks/paused",
            p,
            cx,
        ))
    } else {
        meta = meta.child(ui::rows::tracked(
            &next.to_uppercase(),
            9.,
            0.45,
            if t.dark { p.muted } else { p.quiet },
            FontWeight::BOLD,
        ))
    }
    meta = meta
        .child(div().ml(px(8.)).child(icon(
            r#"<path stroke-width="2" d="M7 20l4-16m2 16l4-16"/>"#,
            14.,
            if t.dark { p.muted } else { p.quiet },
        )))
        .child(ui::rows::tracked(
            &name.to_uppercase(),
            9.,
            0.45,
            if t.dark { p.muted } else { p.quiet },
            FontWeight::BOLD,
        ));
    page = page
        .child(
            row()
                .gap(px(16.))
                .child(back_button)
                .child(
                    text(
                        string(task, "title").to_owned(),
                        if small { 18. } else { 20. },
                        25.,
                        p.button,
                    )
                    .font_weight(FontWeight::BLACK)
                    .flex_1()
                    .debug_selector(|| "page-heading".into())
                    .min_w_0()
                    .truncate(),
                )
                .child(
                    row()
                        .h(px(32.))
                        .px(px(16.))
                        .gap(px(8.))
                        .rounded(px(4.))
                        .bg(rgb(if t.dark { 0x27272a } else { 0xf3f4f6 }))
                        .border_1()
                        .border_color(rgb(if t.dark { 0x27272a } else { 0xf3f4f6 }))
                        .flex_none()
                        .child(icon(clock, 14., p.button))
                        .child(
                            text(
                                format!("RUNS {}", description(schedule, full).to_uppercase()),
                                10.,
                                14.,
                                p.button,
                            )
                            .font_weight(FontWeight::BLACK),
                        ),
                ),
        )
        .child(meta);
    let body = strip_note(string(task, "body")).to_owned();
    if !body.is_empty() {
        if t.work.get("show") != "yes" {
            page = page.child(
                button("body", "Expand description", p, cx, |t, _, _| {
                    t.work.set("show", "yes")
                })
                .mt(px(4.))
                .py(px(4.))
                .child(text(body, 11., 16.5, p.quiet).truncate()),
            )
        } else {
            let raw = t.work.get("raw") == "yes";
            let display = document(&body, raw, p, cx);
            page = page.child(
                card(p)
                    .p(px(12.))
                    .gap(px(10.))
                    .child(
                        actions()
                            .child(chip("MD", !raw, p, cx, move |t, _, _| {
                                t.work.set("raw", if raw { "" } else { "yes" })
                            }))
                            .child(
                                ui::copy::button("copy-raw", "Copy raw text", body.clone(), p)
                                    .caption("Copy raw text")
                                    .h(px(27.))
                                    .px(px(10.))
                                    .text_size(px(11.)),
                            )
                            .child(chip("Collapse", false, p, cx, |t, _, _| {
                                t.work.set("show", "")
                            })),
                    )
                    .child(display),
            );
        }
    }
    let mut files = actions();
    for a in list(task, "attachments") {
        let file = Attachment {
            id: string(a, "id").into(),
            filename: string(a, "filename").into(),
            mime: string(a, "mimeType").into(),
            ..Default::default()
        };
        let owner = key.clone();
        files = files.child(chip(
            file.filename.clone(),
            false,
            p,
            cx,
            move |t, _, cx| t.file(owner.clone(), file.clone(), cx),
        ))
    }
    let items = recent(&data, &key.id);
    page = page
        .when(!list(task, "attachments").is_empty(), |d| d.child(files))
        .child(
            row()
                .gap(px(12.))
                .mt(px(28.))
                .mb(px(28.))
                .child(
                    ui::rows::tracked("RECENT INSTANCES", 12., 1.2, p.ink, FontWeight::BLACK)
                        .line_height(px(16.)),
                )
                .child(badge(items.len(), p)),
        );
    if items.is_empty() {
        page = page.child(
            card(p)
                .shadow_none()
                .bg(if t.dark {
                    rgba(0x18181b80)
                } else {
                    rgba(0xf9fafb80)
                })
                .relative()
                .border_0()
                .child(ui::rows::dashed_outline(p.line,24.))
                .rounded(px(24.))
                .h(px(263.))
                .items_center()
                .justify_center()
                .gap(px(8.))
                .opacity(0.8)
                .child(icon(r#"<path stroke-width="1.5" d="M12 6v6h4m6 0a9 9 0 11-18 0 9 9 0 0118 0z"/>"#, 40., if t.dark {0x52525c} else {p.rail}).mb(px(8.)))
                .child(text("No instances yet",14.,20.,if t.dark {p.muted} else {p.quiet}).font_weight(FontWeight::BOLD))
                .child(text("This scheduled task hasn't run yet.",11.,16.5,if t.dark {p.muted} else {p.quiet})),
        )
    }
    let columns = if t.work.compact {
        1
    } else if small {
        2
    } else if t.work.stack {
        3
    } else {
        4
    };
    for group in items.chunks(columns) {
        let first = string(group[0], "id").to_owned();
        let mut cards = row()
            .debug_selector(move || format!("runs-{first}"))
            .gap(px(8.))
            .flex_none()
            .mb(px(4.));
        for item in group {
            let id = string(item, "id");
            let route = if team.is_empty() {
                format!("/workspaces/{}/tasks/{id}", key.space)
            } else {
                format!("/teams/{team}/tasks/active/{}/{id}", key.space)
            };
            let date = local_date(string(item, "createdAt"), full)
                .replace(',', "")
                .to_uppercase();
            let selector = format!("run-{id}");
            let run = run_task(item);
            let status = &run.status;
            let dot = task_list::status_dot(&run, false, t.dark, p);
            // Give filled and empty cells the same flex basis. Padding on a flex
            // item itself would widen cards in the last, incomplete row.
            cards = cards.child(
                fill().child(
                    button(
                        route.clone(),
                        format!("Open {id}, {status}, {date}"),
                        p,
                        cx,
                        move |t, _, _| t.visit(route.clone()),
                    )
                    .debug_selector(move || selector.clone())
                    .w_full()
                    .min_w_0()
                    .p(px(12.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgba(if t.dark { 0x27272a80 } else { 0xf3f4f6ff }))
                    .bg(rgba(if t.dark { 0x18181b4d } else { 0xf9fafb4d }))
                    .gap(px(8.))
                    .child(dot.size(px(8.)).mr(px(4.)))
                    .child(
                        text(date, 11., 16.5, p.button)
                            .font_weight(FontWeight::BOLD)
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(
                        text(format!("#{}", run_suffix(id)), 9., 13.5, p.muted)
                            .font_weight(FontWeight::BLACK)
                            .flex_none(),
                    )
                    .child(icon(
                        r#"<path stroke-width="2" d="M9 5l7 7-7 7"/>"#,
                        12.,
                        p.rail,
                    )),
                ),
            );
        }
        for _ in group.len()..columns {
            cards = cards.child(fill());
        }
        page = page.child(cards);
    }
    column().min_h_0().flex_1().child(page)
}
#[gpui::test]
fn partial_row_keeps_the_full_grid_column_width(cx: &mut gpui::TestAppContext) {
    let (_, cx) = cx
        .add_window_view(|_, _| Desktop::new("/tasks/active/w1/t1/instances".into(), true, false));
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let row = cx.debug_bounds("runs-t3").unwrap();
    let first = cx.debug_bounds("run-t3").unwrap();
    let second = cx.debug_bounds("run-t2").unwrap();
    assert!((first.size.width * 4. + px(24.) - row.size.width).abs() <= px(2.));
    assert_eq!(second.left() - first.right(), px(8.));
}
#[test]
fn recent_run_cards() {
    let mut human = json!({"id":"a","workspaceId":"w","assignee":"human","status":"notstarted"});
    assert!(run_task(&human).pending);
    human["status"] = json!("completed");
    assert!(!run_task(&human).pending);
    assert_eq!(run_task(&json!({"status":"blocked"})).status, "blocked");
    assert_eq!(run_suffix("t1"), "t1");
    assert_eq!(run_suffix("prefix_1234"), "1234");
    assert_eq!(run_suffix("run_éabc"), "éabc");
    let data = json!({"tasks":(0..26).map(|i|json!({"id":i,"parentId":"p","createdAt":format!("2027-01-01T04:00:{i:02}Z")})).collect::<Vec<_>>()});
    let runs = recent(&data, "p");
    assert_eq!(runs.len(), 24);
    assert_eq!(runs[0]["id"], 25);
    assert_eq!(runs[23]["id"], 2);
}
#[test]
fn schedule_paths() {
    let (k, back, team) = paths("/teams/a/tasks/scheduled/b/c/instances?sort=date", "").unwrap();
    assert_eq!(
        (k.space.as_str(), k.id.as_str(), team.as_str()),
        ("b", "c", "a")
    );
    assert_eq!(back, "/teams/a/tasks/scheduled?sort=date");
    assert_eq!(
        paths("/workspaces/f/tasks/x/instances", "w").unwrap().1,
        "/workspaces/w"
    );
    assert!(paths("/tasks/active", "").is_none());
    assert_eq!(strip_note("Run\n\n[Self-Learning Loop Note]\nText"), "Run");
    assert_eq!(strip_note("Run\n\nNow"), "Run\n\nNow");
    let data = json!({"tasks":[{"id":"1","parentId":"w","createdAt":"2027-01-01T06:00:00+03:00"},{"parentId":"z"},{"id":"2","parentId":"w","createdAt":"2027-01-01T04:00:00Z"}]});
    assert_eq!(recent(&data, "w").len(), 2);
    assert_eq!(recent(&data, "w")[0]["id"], "2");
}

#[test]
fn schedule_boundaries() {
    let start = "2026-12-31T23:59:00Z".parse().unwrap();
    for (spec, stamp) in [
        ("*/15 * * * *", "2027-01-01T00:00:00Z"),
        ("0 9,21 * * 1-5", "2027-01-01T09:00:00Z"),
        ("0 0 29 2 *", "2028-02-29T00:00:00Z"),
        ("0 0 * * 7", "2027-01-03T00:00:00Z"),
    ] {
        assert_eq!(next_run(spec, start), Some(stamp.parse().unwrap()))
    }
    for invalid in [
        "*/0 * * * *",
        "bad",
        "0 25 * * *",
        "0 0 31 2 *",
        "0 1 * * 6-1",
    ] {
        assert!(next_run(invalid, start).is_none())
    }
    assert_eq!(local_date("unknown", false), "unknown");
    let data = json!({"tasks":vec![json!({"parentId":"p"});30]});
    assert_eq!(recent(&data, "p").len(), 24)
}

pub(super) fn due(item: &Value) -> Option<DateTime<Utc>> {
    due_at(
        string(item, "cronSchedule"),
        string(item, "missedAt"),
        Utc::now(),
    )
}

fn due_at(schedule: &str, missed: &str, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(missed)
        .ok()
        .map(|d| d.to_utc())
        .or_else(|| next_run(schedule, now))
}

impl Task {
    pub(in crate::shell) fn due(&self, now: DateTime<Utc>) -> DateTime<Utc> {
        due_at(&self.schedule, &self.missed_at, now).unwrap_or(DateTime::<Utc>::MAX_UTC)
    }
    pub(in crate::shell) fn cadence(&self) -> String {
        if one_time(&self.schedule)
            && let Some(next) = next_run(&self.schedule, Utc::now())
        {
            return format!(
                "Once, {}",
                next.with_timezone(&Local).format("%b %-d, %H:%M")
            );
        }
        description(&self.schedule, false)
    }
    pub(in crate::shell) fn run_label(&self) -> String {
        run_label(&self.schedule, &self.missed_at)
    }
}

pub(super) fn relative_due(item: &Value) -> String {
    run_label(string(item, "cronSchedule"), string(item, "missedAt"))
}
fn run_label(schedule: &str, missed: &str) -> String {
    if !missed.is_empty() {
        return format!("MISSED {}", local_date(missed, false).to_uppercase());
    }
    let now = Utc::now();
    let Some(next) = next_run(schedule, now) else {
        return String::new();
    };
    let mins = (next - now).num_minutes();
    remaining(mins)
}
fn remaining(mins: i64) -> String {
    match mins {
        1440.. => format!(
            "IN {} DAY{}",
            mins / 1440,
            if mins < 2880 { "" } else { "S" }
        ),
        60.. if mins % 60 == 0 => {
            format!("IN {} HOUR{}", mins / 60, if mins == 60 { "" } else { "S" })
        }
        60.. => format!("IN {}H {}M", mins / 60, mins % 60),
        1.. => format!("IN {mins} MIN{}", if mins == 1 { "" } else { "S" }),
        _ => "SOON".into(),
    }
}

#[test]
fn relative_schedule_labels() {
    for (n, label) in [
        (0, "SOON"),
        (1, "IN 1 MIN"),
        (15, "IN 15 MINS"),
        (60, "IN 1 HOUR"),
        (61, "IN 1H 1M"),
        (120, "IN 2 HOURS"),
        (1440, "IN 1 DAY"),
        (2880, "IN 2 DAYS"),
    ] {
        assert_eq!(remaining(n), label);
    }
    assert_eq!(relative_due(&json!({})), "");
    assert!(relative_due(&json!({"missedAt":"2026-01-02T04:05:00Z"})).starts_with("MISSED "));
}
