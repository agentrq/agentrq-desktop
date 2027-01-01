// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Date fields, calendar navigation and date range checks.

use super::*;
use ui::popover::Opener;

use chrono::{Datelike, Days, Months, NaiveDate};

fn move_day(day: NaiveDate, key: &str) -> Option<NaiveDate> {
    match key {
        "left" => day.checked_sub_days(Days::new(1)),
        "right" => day.checked_add_days(Days::new(1)),
        "up" => day.checked_sub_days(Days::new(7)),
        "down" => day.checked_add_days(Days::new(7)),
        "pageup" => day.checked_sub_months(Months::new(1)),
        "pagedown" => day.checked_add_months(Months::new(1)),
        "home" => day.checked_sub_days(Days::new(day.weekday().num_days_from_monday() as u64)),
        "end" => day.checked_add_days(Days::new(6 - day.weekday().num_days_from_monday() as u64)),
        _ => None,
    }
}
fn set_day(p: &mut Page, key: &str, value: &str, cx: &mut Ctx<Page>) {
    if p.mode == "create"
        && matches!(key, "startDate" | "targetDate")
        && !allowed_day(
            &json!({"startDate":p.value("startDate",cx),"targetDate":p.value("targetDate",cx)}),
            key,
            value,
        )
    {
        p.error = "Target date cannot be before the start date.".into();
        return;
    }
    if let Some(version) = p.choices.get("day-version").and_then(|v| v.parse().ok()) {
        if !allowed_day(&p.data["detail"]["project"], key, value) {
            return;
        }
        crate::screens::team_project::save_property(p, key, value, version, cx);
        p.choices.remove("day-version");
    } else if let Some(field) = p.fields.get(key) {
        field.update(cx, |e, cx| e.set_value(value, cx));
    }
    p.choices.remove("calendar");
    p.choices.remove("cursor");
    cx.notify()
}
pub(in crate::screens) fn day_field(
    p: &mut Page,
    key: &'static str,
    title: &str,
    value: &str,
    cx: &mut Ctx<Page>,
) -> View {
    date_control(p, key, title, value, None, cx)
}

fn allowed_day(project: &Value, key: &str, day: &str) -> bool {
    let (start, end) = if key == "startDate" {
        (day, s(&project["targetDate"]))
    } else {
        (s(&project["startDate"]), day)
    };
    start.is_empty() || end.is_empty() || start <= end
}
#[test]
fn project_dates_allow_same_day_and_clearing_but_never_invert() {
    let v = json!({"startDate":"2027-01-05","targetDate":"2027-01-10"});
    for (key, date, ok) in [
        ("startDate", "2027-01-11", false),
        ("startDate", "2027-01-10", true),
        ("targetDate", "2027-01-04", false),
        ("targetDate", "2027-01-05", true),
        ("startDate", "", true),
        ("targetDate", "", true),
    ] {
        assert_eq!(allowed_day(&v, key, date), ok)
    }
    assert!(allowed_day(&Value::Null, "startDate", "2027-05-01"));
}
pub(in crate::screens) fn project_day(
    p: &mut Page,
    key: &'static str,
    title: &str,
    project: &Value,
    cx: &mut Ctx<Page>,
) -> View {
    date_control(
        p,
        key,
        title,
        s(&project[key]),
        project["version"].as_i64(),
        cx,
    )
}

fn date_control(
    p: &mut Page,
    key: &'static str,
    title: &str,
    value: &str,
    version: Option<i64>,
    cx: &mut Ctx<Page>,
) -> View {
    // The day button owns keyboard entry. The same draft value feeds the save as the other fields.
    let inline = version.is_some();
    let current = if inline {
        value.to_owned()
    } else {
        let (field, _) = p.input_editor(key, title, value, ui::editor::Mode::Field, cx);
        field.read(cx).value().trim().to_owned()
    };
    // The underlying project and a milestone draft share a targetDate key.
    // Only the inline calendar owns a version for immediate saves.
    let open = p.choices.get("calendar").is_some_and(|k| k == key)
        && inline == p.choices.contains_key("day-version");
    let selected = current.parse::<NaiveDate>().ok();
    let today = chrono::Local::now().date_naive();
    let day = p
        .choices
        .get("cursor")
        .and_then(|v| v.parse::<NaiveDate>().ok())
        .or(selected)
        .unwrap_or(today);
    let caption = selected.map_or_else(|| title.to_owned(), |d| d.format("%b %-d, %Y").to_string());
    let project_form = !inline && matches!(key, "targetDate" | "startDate");
    let trigger = control(
        p,
        format!("date-{key}"),
        format!(
            "{title}: {}",
            if selected.is_some() {
                caption.as_str()
            } else {
                "none"
            }
        ),
        cx,
        move |p, _| {
            p.choices.remove("cursor");
            if open {
                p.choices.remove("calendar");
            } else {
                p.project_menu = None;
                p.choices.remove("day-version");
                if let Some(version) = version {
                    p.choices.insert("day-version".into(), version.to_string());
                }
                p.choices.remove("menu");
                p.choices.insert("calendar".into(), key.into());
            }
        },
    )
    .debug_selector(|| {
        if inline {
            title.to_string()
        } else {
            format!("form-{title}")
        }
    })
    .opener(
        open,
        cx.listener(|p, _, _, cx| {
            p.choices.remove("calendar");
            p.choices.remove("day-version");
            cx.notify()
        }),
    )
    .when(inline, |d| {
        let late = key == "targetDate"
            && selected.is_some_and(|v| v < today)
            && STATUS[..4].contains(&s(&p.data["detail"]["project"]["status"]));
        let ink = if late {
            if p.dark { 0xff6467 } else { 0xe7000b }
        } else if selected.is_none() {
            p.p.muted
        } else if p.dark {
            0xd4d4d8
        } else {
            0x364153
        };
        let text = if selected.is_none() {
            title.trim_end_matches(" date").to_owned()
        } else {
            display_day(&current)
        };
        let tip = selected.map_or_else(
            || title.to_owned(),
            |v| {
                format!(
                    "{title}: {}{}",
                    if v == today { "today, " } else { "" },
                    v.format("%a, %b %-d, %Y")
                )
            },
        );
        d.h(px(28.))
            .mx(px(-2.))
            .px(px(6.))
            .tooltip(ui::tooltip::title(tip))
            .child(line(text, 12., 16., ink).font(ui::theme::tabular(400)))
    })
    .when(project_form, |d| {
        d.h(px(44.))
            .w_full()
            .px(px(12.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(p.p.rail))
            .bg(rgb(if p.dark { 0x09090b } else { p.p.stage }))
            .when(selected.is_some(), |d| {
                d.child(line(caption.clone(), 14., 20., p.p.ink))
            })
    })
    .when(!inline && !project_form, |d| {
        d.h(px(38.))
            .w_full()
            .px(px(10.))
            .border_1()
            .border_color(rgb(p.p.line))
            .child(icon(
                r#"<path stroke-width="1.75" d="M3 5h18v16H3zM3 10h18M8 3v4m8-4v4"/>"#,
                16.,
                p.p.quiet,
            ))
            .child(line(
                caption,
                13.,
                18.,
                if selected.is_some() {
                    p.p.ink
                } else {
                    p.p.muted
                },
            ))
    })
    .on_key_down(cx.listener(move |p, e: &KeyDownEvent, _, cx| {
        if !open && matches!(e.keystroke.key.as_str(), "delete" | "backspace") {
            if let Some(version) = version {
                crate::screens::team_project::save_property(p, key, "", version, cx)
            } else {
                set_day(p, key, "", cx)
            }
            cx.stop_propagation();
        }
    }));
    let mut body = col()
        .when(project_form, |d| {
            d.gap(px(6.)).child(form_caption(p, title, true))
        })
        .when(!inline && !project_form, |d| {
            d.gap(px(6.)).child(p.heading(title))
        })
        .child(trigger);
    if !open {
        return body;
    }
    let limits = if project_form {
        json!({"startDate":p.value("startDate",cx),"targetDate":p.value("targetDate",cx)})
    } else {
        Value::Null
    };
    let mut head = row().justify_between();
    for (direction, name) in [("pageup", "Previous month"), ("pagedown", "Next month")] {
        if direction == "pagedown" {
            head = head.child(p.heading(day.format("%B %Y").to_string()))
        }
        head = head.child(
            control(p, direction, name, cx, move |p, _| {
                if let Some(next) = move_day(day, direction) {
                    p.choices.insert("cursor".into(), next.to_string());
                }
            })
            .size(px(28.))
            .justify_center()
            .child(if direction == "pageup" { "‹" } else { "›" }),
        )
    }
    let first = day.with_day(1).expect("every month has a first day");
    let start = move_day(first, "home").unwrap_or(first);
    let mut calendar = col()
        .p(px(10.))
        .gap(px(2.))
        .border_1()
        .border_color(rgb(p.p.line))
        .rounded(px(8.))
        .w(px(246.))
        .child(head);
    let mut days = row().gap_0();
    for name in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
        days = days.child(p.help(name).text_center().w(px(32.)))
    }
    calendar = calendar.child(days);
    for week in 0..6 {
        let mut days = row().gap_0().flex_nowrap();
        for n in 0..7 {
            let Some(date) = start.checked_add_days(Days::new(week * 7 + n)) else {
                continue;
            };
            let iso = date.to_string();
            if (inline && !allowed_day(&p.data["detail"]["project"], key, &iso))
                || (project_form && !allowed_day(&limits, key, &iso))
            {
                days = days.child(
                    p.help(date.day().to_string())
                        .opacity(0.4)
                        .text_center()
                        .w(px(32.))
                        .h(px(28.))
                        .pt(px(6.)),
                );
                continue;
            }
            let active = date == day;
            let color = if active {
                p.p.stage
            } else if date.month() == day.month() {
                p.p.ink
            } else {
                p.p.muted
            };
            days = days.child(
                control(p, format!("day-{date}"), iso, cx, move |p, cx| {
                    set_day(p, key, &date.to_string(), cx)
                })
                .tab_stop(active)
                .aria_selected(selected == Some(date))
                .w(px(32.))
                .h(px(28.))
                .justify_center()
                .when(active, |d| d.bg(rgb(p.p.accent)))
                .when(date == today, |d| d.border_1().border_color(rgb(p.p.quiet)))
                .child(line(date.day().to_string(), 12., 16., color)),
            );
        }
        calendar = calendar.child(days);
    }
    let popup = calendar
        .id("calendar")
        .mt(px(if inline { 36. } else { 66. }))
        .on_mouse_down_out(cx.listener(|p, _, _, cx| {
            p.choices.remove("calendar");
            p.choices.remove("day-version");
            cx.notify()
        }))
        .role(Role::Group)
        .aria_label(title.to_owned())
        .bg(rgb(p.p.stage))
        .shadow_lg()
        .occlude()
        .child(
            row()
                .justify_between()
                .child(
                    control(p, "today", "Today", cx, move |p, cx| {
                        set_day(p, key, &today.to_string(), cx)
                    })
                    .child(p.help("Today")),
                )
                .child(
                    control(p, "clear-day", "Clear", cx, move |p, cx| {
                        set_day(p, key, "", cx)
                    })
                    .child(p.help("Clear")),
                ),
        );
    body = body.child(ui::Layer::popup(popup));
    body.capture_key_down(cx.listener(move |p, e: &KeyDownEvent, _, cx| {
        let k = e.keystroke.key.as_str();
        match k {
            "escape" => {
                p.choices.remove("calendar");
            }
            "tab" => {
                p.choices.remove("calendar");
                cx.notify();
                return;
            }
            "enter" | "space" => set_day(p, key, &day.to_string(), cx),
            "backspace" | "delete" => set_day(p, key, "", cx),
            _ => {
                if let Some(next) = move_day(day, k) {
                    p.choices.insert("cursor".into(), next.to_string());
                } else {
                    return;
                }
            }
        }
        cx.stop_propagation();
        cx.notify()
    }))
}
#[test]
fn calendar_keys_cross_leap_and_year_boundaries() {
    let day = "2024-02-29".parse().unwrap();
    for (key, to) in [
        ("up", "2024-02-22"),
        ("down", "2024-03-07"),
        ("left", "2024-02-28"),
        ("right", "2024-03-01"),
        ("home", "2024-02-26"),
        ("end", "2024-03-03"),
        ("pageup", "2024-01-29"),
        ("pagedown", "2024-03-29"),
    ] {
        assert_eq!(move_day(day, key).unwrap().to_string(), to);
    }
    assert_eq!(
        move_day("2025-01-31".parse().unwrap(), "pagedown")
            .unwrap()
            .to_string(),
        "2025-02-28"
    );
    assert!(move_day(day, "tab").is_none());
}
