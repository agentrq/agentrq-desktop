// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! The new task's schedule: its cron, its words and its date and time inputs.
use super::*;

pub(super) fn cron(value: Schedule) -> Result<String, &'static str> {
    let now = Local::now();
    let (stamp, days) = match value {
        Schedule::None => return Ok(String::new()),
        Schedule::Once(dt) => {
            let utc = Local
                .from_local_datetime(&dt)
                .single()
                .ok_or("Choose an unambiguous local time.")?
                .to_utc();
            return Ok(utc.format("%-M %-H %-d %-m *").to_string());
        }
        Schedule::Daily(t) => (t, None),
        Schedule::Weekly { time, days } => (time, Some(days)),
    };
    let local = now.date_naive().and_time(stamp);
    let utc = Local
        .from_local_datetime(&local)
        .single()
        .ok_or("Choose an unambiguous local time.")?
        .to_utc();
    let delta = (utc.date_naive() - local.date()).num_days();
    let suffix = days.map_or("*".to_string(), |days| {
        (0..7)
            .filter(|&i| days[i])
            .map(|i| (i as i64 + delta).rem_euclid(7).to_string())
            .collect::<Vec<_>>()
            .join(",")
    });
    if suffix.is_empty() {
        return Err("Select a weekday.");
    }
    Ok(format!("{} {} * * {suffix}", utc.minute(), utc.hour()))
}
pub(super) const FREQUENCIES: [(&str, &str); 10] = [
    ("15min", "Every 15 mins"),
    ("30min", "Every 30 mins"),
    ("hourly", "Hourly"),
    ("2hour", "Bi-hourly"),
    ("12hour", "Twice a day"),
    ("daily", "Daily"),
    ("weekly", "Weekly"),
    ("monthly", "Monthly"),
    ("custom", "Custom..."),
    ("saved", "As saved"),
];
pub(super) fn strategy(saved: &str) -> &'static str {
    if saved.is_empty() {
        "none"
    } else if scheduled_task_instances::one_time(saved) {
        "onetime"
    } else {
        "repeated"
    }
}
pub(super) fn frequency_line(
    preset: &str,
    time: &str,
    days: &str,
    saved: &str,
    now: chrono::DateTime<Local>,
) -> Option<String> {
    match preset {
        "saved" => return Some(saved.to_owned()),
        "15min" => return Some("*/15 * * * *".into()),
        "30min" => return Some("*/30 * * * *".into()),
        "hourly" => return Some("0 * * * *".into()),
        "2hour" => return Some("0 */2 * * *".into()),
        _ => {}
    }
    let stamp = chrono::NaiveTime::parse_from_str(time, "%H:%M").ok()?;
    let local = now.date_naive().and_time(stamp);
    let utc = |dt| Local.from_local_datetime(&dt).single().map(|d| d.to_utc());
    let first = utc(local)?;
    let h = first.hour();
    let minute = first.minute();
    let tail = match preset {
        "12hour" => {
            let h2 = utc(local.checked_add_signed(chrono::Duration::hours(12))?)?.hour();
            format!("{},{} * * *", h.min(h2), h.max(h2))
        }
        "weekly" => format!("{h} * * {}", first.weekday().num_days_from_sunday()),
        "monthly" => format!("{h} {} * *", utc(local.with_day(1)?)?.day()),
        "daily" => format!("{h} * * *"),
        "custom" => {
            let mut selected = std::collections::BTreeSet::new();
            for weekday in days.chars() {
                let offset = i64::from(weekday.to_digit(10)?)
                    - i64::from(local.weekday().num_days_from_sunday());
                let date = utc(local.checked_add_signed(chrono::Duration::days(offset))?)?;
                selected.insert(date.weekday().num_days_from_sunday().to_string());
            }
            if selected.is_empty() {
                return None;
            }
            format!(
                "{h} * * {}",
                selected.into_iter().collect::<Vec<_>>().join(",")
            )
        }
        _ => return None,
    };
    Some(format!("{minute} {tail}"))
}
/// The date and time typed for one run. A date picked before a time starts
/// at midnight.
pub(super) fn one_time_value(date: &str, time: &str) -> String {
    let time = if time.is_empty() { "00:00" } else { time };
    format!("{date}T{time}")
}
#[test]
fn a_date_alone_starts_at_midnight() {
    assert_eq!(one_time_value("2027-01-02", ""), "2027-01-02T00:00");
    assert_eq!(one_time_value("2027-01-02", "09:30"), "2027-01-02T09:30");
    assert_eq!(one_time_value("", ""), "T00:00");
}
pub(super) fn schedule_line(t: &Desktop, original: &Value, cx: &Cx) -> Option<String> {
    let saved = string(original, "cronSchedule");
    let form = base(&t.path);
    match t.work.get("schedule-mode") {
        "none" => Some(String::new()),
        "onetime" => {
            let raw = one_time_value(
                &t.work.value("Launch date", cx),
                &t.work.value("Launch time", cx),
            );
            let date = chrono::NaiveDateTime::parse_from_str(&raw, "%Y-%m-%dT%H:%M").ok()?;
            if strategy(saved) == "onetime"
                && scheduled_task_instances::due(original).is_some_and(|v| {
                    v.with_timezone(&Local).format("%Y-%m-%dT%H:%M").to_string() == raw
                })
            {
                return Some(saved.into());
            }
            let mut result = cron(Schedule::Once(date)).ok()?;
            if !string(original, "missedAt").is_empty() && result == saved {
                result.pop();
                result.push('?');
            }
            Some(result)
        }
        "repeated" => {
            let preset = &t.work.schedules.get(form)?.read(cx).selected()?.id;
            frequency_line(
                preset,
                &t.work.value("Repeat time", cx),
                t.work.or("active-days", "12345"),
                saved,
                Local::now(),
            )
        }
        _ => Some(saved.to_owned()),
    }
}
pub(super) fn toggle_day(days: &str, day: char) -> String {
    if !days.contains(day) {
        format!("{days}{day}")
    } else if days.len() == 1 {
        days.into()
    } else {
        days.replace(day, "")
    }
}
#[test]
fn task_schedule_strategies() {
    assert_eq!(strategy(""), "none");
    assert_eq!(strategy("30 5 1 2 *"), "onetime");
    assert_eq!(strategy("0 9 * * *"), "repeated");
    assert_eq!(toggle_day("1", '1'), "1");
    assert_eq!(toggle_day("12", '1'), "2");
    assert_eq!(toggle_day("12", '3'), "123");
    let now = Local.with_ymd_and_hms(2026, 5, 6, 12, 0, 0).unwrap();
    let line = |preset, time, days| frequency_line(preset, time, days, "0 11 * * MON", now);
    assert_eq!(line("saved", "", "").unwrap(), "0 11 * * MON");
    for (i, (id, _)) in FREQUENCIES.iter().enumerate() {
        let result = line(id, "09:00", "135").unwrap();
        assert_eq!(result.split_whitespace().count(), 5);
        if i < 4 {
            assert_eq!(
                result,
                ["*/15 * * * *", "*/30 * * * *", "0 * * * *", "0 */2 * * *"][i]
            )
        }
        if *id == "custom" {
            assert_eq!(result.matches(',').count(), 2)
        }
        if *id == "12hour" {
            assert_eq!(result.matches(',').count(), 1)
        }
    }
    assert_eq!(line("daily", "25:00", ""), None);
    assert_eq!(line("custom", "09:00", ""), None);
    assert_eq!(line("bad", "09:00", ""), None);
}
pub(super) fn preview_label(mut label: String) -> String {
    if let Some(rest) = label.get_mut(1..) {
        rest.make_ascii_lowercase();
    }
    label
}
#[test]
fn relative_preview_keeps_short_time_units() {
    assert_eq!(preview_label("IN 3H 5M".into()), "In 3h 5m");
    assert_eq!(preview_label("SOON".into()), "Soon");
    assert_eq!(preview_label(String::new()), "");
}
/// A schedule's time box, on the account's clock. The picked time is kept in
/// the form's field of that name, as "HH:MM".
pub(super) fn clock_input(
    t: &mut Desktop,
    name: &'static str,
    initial: &str,
    size: f32,
    p: Palette,
    cx: &mut Cx,
) -> Entity<ClockInput> {
    let field = t.field(name, initial, 1, p, cx);
    let clock24 = cx
        .try_global::<AccountClock>()
        .copied()
        .unwrap_or_else(|| AccountClock::new("browser"))
        .0;
    let key = t.work.key(name);
    if let Some(clock) = t.work.clocks.get(&key)
        && clock.read(cx).clock24 == clock24
    {
        return clock.clone();
    }
    let time = chrono::NaiveTime::parse_from_str(field.read(cx).value(), "%H:%M").ok();
    let clock = cx.new(|cx| ClockInput::new(time, clock24, size, p, cx));
    cx.subscribe(&clock, move |t, _, picked: &Clocked, cx| {
        field.update(cx, |field, cx| {
            field.set_value(&picked.0.format("%H:%M").to_string(), cx)
        });
        // A time picked before a date is for today.
        if name == "Launch time" && t.work.value("Launch date", cx).is_empty() {
            let today = Local::now().format("%Y-%m-%d").to_string();
            t.work.replace("Launch date", &today, cx)
        }
        t.work.set("option", "Schedule");
        cx.notify()
    })
    .detach();
    t.work.clocks.insert(key, clock.clone());
    clock
}
/// The calendar over the typed value of a date field.
pub(super) fn date_input(
    t: &mut Desktop,
    name: &'static str,
    initial: &str,
    size: f32,
    p: Palette,
    cx: &mut Cx,
) -> Entity<DateInput> {
    let field = t.field(name, initial, 1, p, cx);
    let date = field.read(cx).value().parse().ok();
    let key = t.work.key(name);
    if let Some(input) = t.work.dates.get(&key) {
        let input = input.clone();
        input.update(cx, |input, cx| input.follow(date, p, cx));
        return input;
    }
    let input = cx.new(|cx| DateInput::new(date, size, p, cx));
    cx.subscribe(&input, move |t, _, picked: &Dated, cx| {
        field.update(cx, |field, cx| field.set_value(&picked.0.to_string(), cx));
        t.work.set("option", "Schedule");
        cx.notify()
    })
    .detach();
    t.work.dates.insert(key, input.clone());
    input
}
