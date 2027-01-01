// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Local wall time, calendar controls and recurrence.
use super::*;

/// One part of a time of day changed. On a 12-hour clock the hour keeps its
/// half of the day.
pub fn time_part(time: NaiveTime, clock24: bool, part: &str, value: u32) -> NaiveTime {
    match part {
        "Minute" => time.with_minute(value),
        "AM or PM" => time.with_hour(time.hour() % 12 + value * 12),
        _ if clock24 => time.with_hour(value),
        _ => time.with_hour(time.hour() / 12 * 12 + value % 12),
    }
    .unwrap_or(time)
}
/// The parts of a time on the account's clock: each one's name, its choices
/// and the chosen one. No time yet chooses no hour and no minute.
fn clock_parts(
    time: Option<NaiveTime>,
    clock24: bool,
) -> Vec<(&'static str, Vec<Choice>, Option<u32>)> {
    let choice = |value: u32, name: String| Choice {
        id: value.to_string(),
        name,
        detail: String::new(),
    };
    let two = |value: u32| choice(value, format!("{value:02}"));
    let hour = time.map(|time| match (clock24, time.hour() % 12) {
        (true, _) => time.hour(),
        (false, 0) => 12,
        (false, hour) => hour,
    });
    let hours = if clock24 {
        (0..24).map(two).collect()
    } else {
        std::iter::once(12).chain(1..12).map(two).collect()
    };
    let mut parts = vec![
        ("Hour", hours, hour),
        (
            "Minute",
            (0..60).map(two).collect(),
            time.map(|time| time.minute()),
        ),
    ];
    if !clock24 {
        let halves = vec![choice(0, "AM".into()), choice(1, "PM".into())];
        let half = time.map_or(0, |time| time.hour() / 12);
        parts.push(("AM or PM", halves, Some(half)));
    }
    parts
}
/// A time of day picked on the account's clock: hour, minute and, on a
/// 12-hour clock, AM or PM.
pub struct ClockInput {
    time: Option<NaiveTime>,
    pub clock24: bool,
    parts: Vec<Entity<Select>>,
    size: f32,
    p: Palette,
}
#[derive(Debug, PartialEq)]
pub struct Clocked(pub NaiveTime);
impl EventEmitter<Clocked> for ClockInput {}
impl ClockInput {
    /// Create a local time picker using either a 12-hour or 24-hour clock.
    pub fn new(
        time: Option<NaiveTime>,
        clock24: bool,
        size: f32,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Self {
        let parts = clock_parts(time, clock24)
            .into_iter()
            .map(|(label, choices, current)| {
                let select = cx.new(|cx| {
                    Select::new(
                        SelectKind::Select,
                        label,
                        choices,
                        &current.map_or_else(String::new, |value| value.to_string()),
                        p,
                        cx,
                    )
                    .bare(size)
                });
                cx.subscribe(&select, move |clock, _, picked: &Picked, cx| {
                    if let Ok(value) = picked.0.parse() {
                        let time =
                            time_part(clock.time.unwrap_or_default(), clock.clock24, label, value);
                        // A part picked first shows the rest of the time it makes.
                        if clock.time.replace(time).is_none() {
                            clock.show(cx)
                        }
                        cx.emit(Clocked(time));
                        cx.notify()
                    }
                })
                .detach();
                select
            })
            .collect();
        Self {
            time,
            clock24,
            parts,
            size,
            p,
        }
    }
    /// Whether a clock part is being picked in a child list.
    pub fn is_open(&self, cx: &App) -> bool {
        self.parts.iter().any(|part| part.read(cx).is_open())
    }
    /// Follows the value and the colours of what holds it.
    pub fn follow(&mut self, time: Option<NaiveTime>, p: Palette, cx: &mut Context<Self>) {
        if self.p.stage != p.stage {
            self.p = p;
            for part in &self.parts {
                part.update(cx, |part, cx| {
                    part.p = p;
                    cx.notify()
                });
            }
            cx.notify()
        }
        if self.time != time && time.is_some() {
            self.time = time;
            self.show(cx);
            cx.notify()
        }
    }
    fn show(&mut self, cx: &mut Context<Self>) {
        for (part, (_, _, current)) in self.parts.iter().zip(clock_parts(self.time, self.clock24)) {
            if let Some(current) = current {
                part.update(cx, |part, cx| part.choose(&current.to_string(), cx))
            }
        }
    }
}
impl Render for ClockInput {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut clock = div()
            .id("clock")
            .role(Role::Group)
            .aria_label("Time")
            .flex()
            .items_center()
            .gap(px(2.));
        for (i, part) in self.parts.iter().enumerate() {
            if i == 1 {
                clock = clock.child(text(":", self.size, 15., self.p.ink));
            }
            clock = clock.child(div().when(i == 2, |d| d.ml(px(4.))).child(part.clone()));
        }
        clock
    }
}

/// A month's days by week, Sunday first, with the blanks before its first.
fn month_days(month: NaiveDate) -> Vec<Option<NaiveDate>> {
    let first = month.with_day(1).unwrap_or(month);
    let mut days = vec![None; first.weekday().num_days_from_sunday() as usize];
    days.extend(
        first
            .iter_days()
            .take_while(|day| day.month() == first.month())
            .map(Some),
    );
    days
}
/// Where a key moves the day the calendar is on.
fn day_key(key: &str, day: NaiveDate) -> Option<NaiveDate> {
    let months = |forward: bool| {
        let one = chrono::Months::new(1);
        if forward {
            day.checked_add_months(one)
        } else {
            day.checked_sub_months(one)
        }
    };
    let days = |n: i64| day.checked_add_signed(chrono::Duration::days(n));
    match key {
        "left" => days(-1),
        "right" => days(1),
        "up" => days(-7),
        "down" => days(7),
        "pageup" => months(false),
        "pagedown" => months(true),
        _ => None,
    }
}
#[::core::prelude::v1::test]
fn a_calendar_lays_out_and_walks_a_month() {
    let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
    let days = month_days(day(2027, 1, 20));
    // January 2027 starts on a Friday.
    assert_eq!(days.len(), 5 + 31);
    assert_eq!((days[4], days[5]), (None, Some(day(2027, 1, 1))));
    assert_eq!(day_key("left", day(2027, 1, 1)), Some(day(2026, 12, 31)));
    assert_eq!(day_key("down", day(2027, 1, 1)), Some(day(2027, 1, 8)));
    assert_eq!(
        day_key("pagedown", day(2027, 1, 31)),
        Some(day(2027, 2, 28))
    );
    assert_eq!(day_key("pageup", day(2027, 1, 1)), Some(day(2026, 12, 1)));
    assert_eq!(day_key("a", day(2027, 1, 1)), None);
}
/// A date picked from a month's calendar, shown as month/day/year.
pub struct DateInput {
    date: Option<NaiveDate>,
    /// The day the open calendar is on.
    on: NaiveDate,
    open: bool,
    anchor: Bounds<Pixels>,
    size: f32,
    p: Palette,
    trigger: FocusHandle,
    calendar: FocusHandle,
}
#[derive(Debug, PartialEq)]
pub struct Dated(pub NaiveDate);
impl EventEmitter<Dated> for DateInput {}
impl DateInput {
    /// Create a date field with an optional initial selection.
    pub fn new(date: Option<NaiveDate>, size: f32, p: Palette, cx: &mut Context<Self>) -> Self {
        Self {
            date,
            on: date.unwrap_or_else(|| chrono::Local::now().date_naive()),
            open: false,
            anchor: Default::default(),
            size,
            p,
            trigger: cx.focus_handle().tab_stop(true),
            calendar: cx.focus_handle(),
        }
    }
    /// A click in the calendar is outside whatever holds the field.
    pub fn is_open(&self) -> bool {
        self.open
    }
    /// Synchronize the selected day and palette with the enclosing form.
    pub fn follow(&mut self, date: Option<NaiveDate>, p: Palette, cx: &mut Context<Self>) {
        if self.date != date || self.p.stage != p.stage {
            self.date = date;
            self.p = p;
            cx.notify()
        }
    }
    fn toggle(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.open = !self.open;
        if self.open {
            if let Some(date) = self.date {
                self.on = date;
            }
            w.focus(&self.calendar, cx)
        } else {
            w.focus(&self.trigger, cx)
        }
        cx.notify()
    }
    fn pick(&mut self, day: NaiveDate, w: &mut Window, cx: &mut Context<Self>) {
        self.date = Some(day);
        self.on = day;
        self.toggle(w, cx);
        cx.emit(Dated(day))
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if e.keystroke.modifiers != Modifiers::default() {
            return;
        }
        match e.keystroke.key.as_str() {
            "escape" | "tab" => self.toggle(w, cx),
            "enter" | "space" => self.pick(self.on, w, cx),
            key => {
                let Some(day) = day_key(key, self.on) else {
                    return;
                };
                self.on = day;
                cx.notify()
            }
        }
        w.prevent_default();
        cx.stop_propagation()
    }
    fn panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        let mut header = div().flex().items_center().justify_between();
        for (id, label, sign, key) in [
            ("previous-month", "Previous month", "‹", "pageup"),
            ("next-month", "Next month", "›", "pagedown"),
        ] {
            let turn = button(
                id,
                label,
                p,
                cx.listener(move |v, _, _, cx| {
                    if let Some(day) = day_key(key, v.on) {
                        v.on = day;
                        cx.notify()
                    }
                }),
            )
            .tab_stop(false)
            .size(px(28.))
            .justify_center()
            .rounded(px(6.))
            .child(text(sign, 14., 20., p.ink));
            if key == "pageup" {
                header = header.child(turn).child(
                    text(self.on.format("%B %Y").to_string(), 12., 16., p.ink)
                        .font_weight(FontWeight::BOLD),
                );
            } else {
                header = header.child(turn);
            }
        }
        let cell = || div().w(px(28.)).h(px(28.)).flex().items_center();
        let mut grid = div().flex().flex_wrap().w(px(196.));
        for name in ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] {
            grid = grid.child(cell().justify_center().child(text(name, 10., 15., p.muted)));
        }
        for (i, day) in month_days(self.on).into_iter().enumerate() {
            let Some(day) = day else {
                grid = grid.child(cell());
                continue;
            };
            let chosen = self.date == Some(day);
            grid = grid.child(
                button(
                    ("day", i),
                    day.to_string(),
                    p,
                    cx.listener(move |v, _, w, cx| v.pick(day, w, cx)),
                )
                .tab_stop(false)
                .aria_selected(chosen)
                .size(px(28.))
                .justify_center()
                .rounded(px(6.))
                .when(day == self.on, |d| d.bg(rgb(p.hover)))
                .when(chosen, |d| d.bg(rgb(p.accent)))
                .child(text(
                    day.day().to_string(),
                    11.,
                    16.,
                    if chosen { p.stage } else { p.ink },
                )),
            );
        }
        div()
            .id("calendar")
            .role(Role::Dialog)
            .aria_label("Choose date")
            .track_focus(&self.calendar)
            .on_key_down(cx.listener(Self::key))
            .occlude()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(8.))
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(8.))
            .shadow(crate::theme::shadow_lg())
            .on_mouse_down_out(cx.listener(|v, e: &MouseDownEvent, _, cx| {
                if !v.anchor.contains(&e.position) {
                    v.open = false;
                    cx.notify()
                }
            }))
            .child(header)
            .child(grid)
    }
}
impl Render for DateInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        let (shown, ink) = match self.date {
            Some(date) => (date.format("%m/%d/%Y").to_string(), p.ink),
            None => ("mm/dd/yyyy".to_owned(), p.muted),
        };
        let view = cx.entity().downgrade();
        let trigger = button(
            "date",
            "Choose date",
            p,
            cx.listener(|v, _, w, cx| v.toggle(w, cx)),
        )
        .track_focus(&self.trigger)
        .opener(
            self.open,
            cx.listener(|v, _, w, cx| {
                v.open = false;
                w.focus(&v.trigger, cx);
                cx.notify()
            }),
        )
        .aria_value(shown.clone())
        .justify_start()
        .w_full()
        .child(text(shown, self.size, self.size + 4., ink).font_weight(FontWeight::SEMIBOLD));
        div()
            .relative()
            .on_children_prepainted(move |children, _, cx| {
                if let Some(bounds) = children.first() {
                    let _ = view.update(cx, |v, _| v.anchor = *bounds);
                }
            })
            .child(trigger)
            .when(self.open, |d| {
                let below = point(self.anchor.left(), self.anchor.bottom() + px(4.));
                d.child(crate::Layer::Popup.at(below, self.panel(cx)))
            })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Schedule {
    None,
    Once(NaiveDateTime),
    Daily(NaiveTime),
    Weekly { time: NaiveTime, days: [bool; 7] },
}
#[derive(Debug, Clone, PartialEq)]
pub enum Invalid {
    Date,
    Time,
    Days,
}
pub struct ScheduleInput {
    pub date: Entity<Editor>,
    pub time: Entity<Editor>,
    pub today: NaiveDate,
    frequency: usize,
    days: [bool; 7],
    p: Palette,
}
pub type ScheduleValue = Result<Schedule, Invalid>;
impl EventEmitter<ScheduleValue> for ScheduleInput {}
fn schedule(
    date: &str,
    time: &str,
    today: NaiveDate,
    frequency: usize,
    days: [bool; 7],
) -> ScheduleValue {
    if frequency == 0 {
        return Ok(Schedule::None);
    }
    let time = if time.is_empty() {
        NaiveTime::MIN
    } else {
        NaiveTime::parse_from_str(time, "%H:%M").map_err(|_| Invalid::Time)?
    };
    match frequency {
        1 => {
            let date = if date.is_empty() {
                today
            } else {
                date.parse().map_err(|_| Invalid::Date)?
            };
            Ok(Schedule::Once(date.and_time(time)))
        }
        2 => Ok(Schedule::Daily(time)),
        _ if days.contains(&true) => Ok(Schedule::Weekly { time, days }),
        _ => Err(Invalid::Days),
    }
}
impl ScheduleInput {
    /// Populate the schedule editor using the caller’s local date.
    pub fn new(value: Schedule, today: NaiveDate, p: Palette, cx: &mut Context<Self>) -> Self {
        let mut days = [false, true, true, true, true, true, false];
        let (frequency, date, time) = match value {
            Schedule::None => (0, None, None),
            Schedule::Once(t) => (1, Some(t.date()), Some(t.time())),
            Schedule::Daily(t) => (2, None, Some(t)),
            Schedule::Weekly {
                time,
                days: selected,
            } => {
                days = selected;
                (3, None, Some(time))
            }
        };
        let date = cx.new(|cx| {
            let mut v = Editor::new(Mode::Field, "Date", p, cx);
            if let Some(d) = date {
                v.set_value(&d.to_string(), cx)
            }
            v
        });
        let time = cx.new(|cx| {
            let mut v = Editor::new(Mode::Field, "Time", p, cx);
            if let Some(t) = time {
                v.set_value(&t.format("%H:%M").to_string(), cx)
            }
            v
        });
        for field in [&date, &time] {
            cx.subscribe(field, |v, _, event, cx| {
                if matches!(event, EditorEvent::Changed) {
                    v.changed(cx)
                }
            })
            .detach()
        }
        Self {
            date,
            time,
            today,
            frequency,
            days,
            p,
        }
    }
    /// Read the current schedule in local wall time.
    ///
    /// # Errors
    /// Returns [`Invalid::Time`] or [`Invalid::Date`] for malformed fields,
    /// or [`Invalid::Days`] for a weekly schedule without a selected day.
    pub fn value(&self, cx: &App) -> ScheduleValue {
        schedule(
            self.date.read(cx).value(),
            self.time.read(cx).value(),
            self.today,
            self.frequency,
            self.days,
        )
    }
    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(self.value(cx));
        cx.notify()
    }
}
impl Render for ScheduleInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let p = self.p;
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(radios(
                "frequency",
                "Schedule",
                &["None", "Once", "Daily", "Weekly"],
                self.frequency,
                p,
                move |i, _, cx| {
                    entity.update(cx, |v, cx| {
                        v.frequency = i;
                        v.changed(cx)
                    })
                },
            ))
            .when(self.frequency > 0, |d| {
                d.child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .when(self.frequency == 1, |d| {
                            d.child(
                                div()
                                    .flex_1()
                                    .child(text("Date (YYYY-MM-DD)", 12., 18., p.quiet))
                                    .child(self.date.clone()),
                            )
                        })
                        .child(
                            div()
                                .flex_1()
                                .child(text("Time (HH:MM)", 12., 18., p.quiet))
                                .child(self.time.clone()),
                        ),
                )
            })
            .when(self.frequency == 3, |d| {
                d.child(
                    div().flex().flex_wrap().gap(px(8.)).children(
                        ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
                            .into_iter()
                            .enumerate()
                            .map(|(i, name)| {
                                let entity = cx.entity();
                                Toggle::CheckBox.render(
                                    i,
                                    name,
                                    self.days[i],
                                    p,
                                    move |on, _, cx| {
                                        entity.update(cx, |v, cx| {
                                            v.days[i] = on;
                                            v.changed(cx)
                                        })
                                    },
                                )
                            }),
                    ),
                )
            })
            .when_some(self.value(cx).err(), |d, e| {
                d.child(text(
                    match e {
                        Invalid::Date => "Enter a valid date",
                        Invalid::Time => "Enter a valid time",
                        Invalid::Days => "Select a day",
                    },
                    12.,
                    18.,
                    0xfb2c36,
                ))
            })
    }
}
#[cfg(test)]
mod tests {
    use super::{Invalid, NaiveDate, NaiveTime, Schedule, Timelike, schedule};
    use super::{clock_parts, time_part};
    #[test]
    fn a_time_is_picked_on_either_clock() {
        let at = |h, m| NaiveTime::from_hms_opt(h, m, 0).unwrap();
        let names = |time, clock24| {
            clock_parts(time, clock24)
                .into_iter()
                .map(|(_, choices, current)| {
                    current.map_or("--".into(), |current| {
                        let mut choices = choices.into_iter();
                        choices.find(|c| c.id == current.to_string()).unwrap().name
                    })
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(names(Some(at(0, 5)), false), ["12", "05", "AM"]);
        assert_eq!(names(Some(at(21, 30)), false), ["09", "30", "PM"]);
        assert_eq!(names(Some(at(21, 30)), true), ["21", "30"]);
        assert_eq!(names(None, false), ["--", "--", "AM"]);
        assert_eq!(names(None, true), ["--", "--"]);
        assert_eq!(clock_parts(None, false)[0].1[0].name, "12");
        let midnight = time_part(at(12, 55), false, "AM or PM", 0);
        assert_eq!(midnight.hour(), 0);
        assert_eq!(time_part(midnight, false, "AM or PM", 1), at(12, 55));
        assert_eq!(time_part(at(12, 55), false, "Hour", 1).hour(), 13);
        assert_eq!(time_part(midnight, false, "Hour", 12), midnight);
        assert_eq!(time_part(at(12, 55), true, "Hour", 1).hour(), 1);
        assert_eq!(time_part(at(12, 55), true, "Minute", 9).minute(), 9);
    }
    #[test]
    fn wall_time() {
        let today = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
        let days = [false; 7];
        let parse = |d, t, f| schedule(d, t, today, f, days);
        assert_eq!(parse("", "", 0), Ok(Schedule::None));
        assert_eq!(
            parse("", "", 1),
            Ok(Schedule::Once(today.and_time(NaiveTime::MIN)))
        );
        assert_eq!(parse("2025-02-29", "", 1), Err(Invalid::Date));
        assert_eq!(parse("", "24:00", 2), Err(Invalid::Time));
        assert_eq!(parse("", "00:00", 2), Ok(Schedule::Daily(NaiveTime::MIN)));
        assert_eq!(parse("", "12:01", 3), Err(Invalid::Days));
        assert!(matches!(
            schedule("", "12:01", today, 3, [true; 7]),
            Ok(Schedule::Weekly { .. })
        ))
    }
}
