// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::{Card, Status, V, View, edit, json, string, valid_date};
use chrono::{Datelike, Duration, Months, NaiveDate, NaiveTime, Timelike};
use gpui::{App, Context, Entity, Subscription, Window, div, point, prelude::*, rgb};
use std::{cell::RefCell, rc::Rc};
use ui::forms::{Choice, Select, SelectKind, time_part};
use ui::scale::px;
use ui::{
    overlay::{Kind, Options, Outcome, Overlay},
    rows::button,
};

pub(crate) type DialogSlot = Rc<RefCell<Option<Dialog>>>;
pub(crate) struct Dialog {
    index: usize,
    open: Option<(Entity<Overlay>, Entity<Body>, Subscription)>,
}
pub(super) fn request(slot: &DialogSlot, index: usize, w: &mut Window, cx: &mut App) {
    slot.replace(Some(Dialog { index, open: None }));
    w.refresh();
    cx.stop_propagation()
}

struct Body {
    card: Card,
    view: View,
    index: usize,
    day: NaiveDate,
    time: NaiveTime,
    clock: Vec<Entity<Select>>,
}
fn parts(c: &V, today: NaiveDate) -> (NaiveDate, NaiveTime) {
    let raw = string(&c["value"]);
    let raw = if raw.is_empty() {
        string(&c["min"])
    } else {
        raw
    };
    (
        raw.get(..10).and_then(|s| s.parse().ok()).unwrap_or(today),
        raw.rsplit('T')
            .next()
            .and_then(|s| s.get(..5))
            .and_then(|s| NaiveTime::parse_from_str(s, "%H:%M").ok())
            .unwrap_or_default(),
    )
}
fn allowed_day(c: &V, day: NaiveDate) -> bool {
    let bound = |key: &str| c[key].as_str()?.get(..10)?.parse::<NaiveDate>().ok();
    bound("min").is_none_or(|min| day >= min) && bound("max").is_none_or(|max| day <= max)
}
#[test]
fn date_bounds() {
    let c = json!({"min":"2028-02-29T01:15","max":"2028-03-01T22:59"});
    for (d, yes) in [
        ("2028-02-28", false),
        ("2028-02-29", true),
        ("2028-03-01", true),
        ("2028-03-02", false),
    ] {
        assert_eq!(allowed_day(&c, d.parse().unwrap()), yes);
    }
}
impl Card {
    /// Whether the component at `i` is the one `other` has there.
    fn same_node(&self, other: &Card, i: usize) -> bool {
        let key = |card: &Card| {
            let node = card.nodes.get(i)?;
            let kind = node.props["component"].clone();
            Some((node.id.clone(), node.path.clone(), kind))
        };
        key(self).is_some() && key(self) == key(other)
    }
}
#[test]
fn a_dialog_stays_with_its_own_field() {
    let card = |fields: &[&str]| {
        let mut components = vec![json!({"id":"root","component":"Column","children":fields})];
        components.extend(fields.iter().map(
            |id| json!({"id":id,"component":"DateTimeInput","value":{"@path":format!("/{id}")}}),
        ));
        super::Surface {
            id: "form".into(),
            components,
            model: json!({"start":"2027-01-04"}),
            status: Status::Ready,
        }
        .compile()
    };
    let before = card(&["start", "end"]);
    assert!(before.same_node(&card(&["start", "end"]), 1));
    assert!(!card(&["end", "start"]).same_node(&before, 1));
    assert!(!card(&["start"]).same_node(&before, 2));
}
impl Body {
    fn value(&self) -> Option<String> {
        let mut props = self.card.nodes[self.index].props.clone();
        let value = match (props["enableTime"] == true, props["enableDate"] == true) {
            (true, true) => format!("{}T{}", self.day, self.time.format("%H:%M")),
            (true, false) => self.time.format("%H:%M").to_string(),
            _ => self.day.to_string(),
        };
        props["value"] = json!(value);
        valid_date(&props).then_some(value)
    }
}
impl Render for Body {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.view.palette;
        let c = &self.card.nodes[self.index].props;
        let mut root = div()
            .px(px(16.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .text_color(rgb(p.ink));
        if c["component"] != "DateTimeInput" {
            let nested = layer(&self.card, &self.view, w, cx);
            return root
                .child(self.card.draw(self.index, &self.view, cx))
                .children(nested);
        }
        if c["enableTime"] != true || c["enableDate"] == true {
            let mut header = div().flex().items_center().justify_between();
            for prev in [true, false] {
                header = header.child(
                    button(
                        if prev { "prev" } else { "next" },
                        if prev { "Previous month" } else { "Next month" },
                        p,
                        cx.listener(move |t, _, _, cx| {
                            let date = if prev {
                                t.day.checked_sub_months(Months::new(1))
                            } else {
                                t.day.checked_add_months(Months::new(1))
                            };
                            if let Some(d) = date {
                                t.day = d;
                                cx.notify()
                            }
                        }),
                    )
                    .p(px(8.))
                    .child(if prev { "‹" } else { "›" }),
                );
                if prev {
                    header = header.child(self.day.format("%B %Y").to_string())
                }
            }
            root = root.child(header);
            let first = self.day.with_day(1).unwrap();
            let start = first.weekday().num_days_from_sunday() as i64;
            let mut week = div().flex();
            for name in ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] {
                week = week.child(div().flex_1().text_center().child(name))
            }
            root = root.child(week);
            for r in 0..6 {
                let mut week = div().flex();
                for col in 0..7 {
                    let i = r * 7 + col;
                    if let Some(day) = first
                        .checked_add_signed(Duration::days(i - start))
                        .filter(|d| d.month() == first.month())
                    {
                        if !allowed_day(c, day) {
                            week = week.child(
                                div()
                                    .flex_1()
                                    .h(px(30.))
                                    .line_height(px(30.))
                                    .text_center()
                                    .opacity(0.4)
                                    .child(day.day().to_string()),
                            );
                            continue;
                        }
                        week = week.child(
                            button(
                                i as usize,
                                day.to_string(),
                                p,
                                cx.listener(move |t, _, _, cx| {
                                    t.day = day;
                                    cx.notify()
                                }),
                            )
                            .flex_1()
                            .justify_center()
                            .h(px(30.))
                            .when(day == self.day, |d| {
                                d.bg(rgb(p.ink)).text_color(rgb(p.stage))
                            })
                            .child(day.day().to_string()),
                        )
                    } else {
                        week = week.child(div().flex_1())
                    }
                }
                root = root.child(week)
            }
        }
        if c["enableTime"] == true {
            let mut clock = div().flex().items_center().justify_center().gap(px(6.));
            for (i, select) in self.clock.iter().enumerate() {
                if i == 1 {
                    clock = clock.child(":");
                }
                clock = clock.child(div().w(px(68.)).child(select.clone()));
            }
            root = root.child(clock)
        }
        root.child(
            self.value()
                .unwrap_or_else(|| "Outside the allowed range".into()),
        )
    }
}
pub(super) fn layer(
    card: &Card,
    v: &View,
    w: &mut Window,
    cx: &mut App,
) -> Option<impl IntoElement + use<>> {
    let mut slot = v.dialog.borrow_mut();
    let dialog = slot.as_mut()?;
    let i = dialog.index;
    // A card that changed under its dialog can have another component here.
    // The dialog closes instead of writing into that one.
    if let Some((_, body, _)) = &dialog.open
        && !card.same_node(&body.read(cx).card, i)
    {
        *slot = None;
        return None;
    }
    let n = card.nodes.get(i)?;
    let picker = n.props["component"] == "DateTimeInput";
    if let Some((_, body, _)) = &dialog.open {
        body.update(cx, |body, _| body.card = card.clone());
    } else {
        let (day, time) = parts(&n.props, chrono::Local::now().date_naive());
        let view = View {
            dialog: Default::default(),
            ..v.clone()
        };
        let body = cx.new(|cx: &mut Context<Body>| {
            let mut clock = Vec::new();
            if picker && n.props["enableTime"] == true {
                let full = view.clock24;
                let mut parts = vec![
                    (
                        "Hour",
                        if full { 24 } else { 12 },
                        if full { time.hour() } else { time.hour() % 12 },
                    ),
                    ("Minute", 60, time.minute()),
                ];
                if !full {
                    parts.push(("AM or PM", 2, time.hour() / 12));
                }
                for (label, count, current) in parts {
                    let items = (0..count)
                        .map(|value| Choice {
                            id: value.to_string(),
                            detail: String::new(),
                            name: match label {
                                "AM or PM" => if value == 0 { "AM" } else { "PM" }.to_owned(),
                                "Hour" if !full && value == 0 => "12".to_owned(),
                                _ => format!("{value:02}"),
                            },
                        })
                        .collect();
                    let select = cx.new(|cx| {
                        Select::new(
                            SelectKind::Select,
                            label,
                            items,
                            &current.to_string(),
                            view.palette,
                            cx,
                        )
                        .compact()
                    });
                    cx.subscribe(&select, move |body, _, picked, cx| {
                        if let Ok(value) = picked.0.parse() {
                            body.time = time_part(body.time, full, label, value);
                            cx.notify()
                        }
                    })
                    .detach();
                    clock.push(select);
                }
            }
            Body {
                card: card.clone(),
                view,
                index: i,
                day,
                time,
                clock,
            }
        });
        let options = Options {
            kind: Kind::Dialog,
            title: if picker {
                "Choose date or time".into()
            } else {
                "Details".into()
            },
            description: String::new(),
            content: Some(body.clone().into()),
            actions: if picker {
                vec!["Cancel".into(), "Clear".into(), "Apply".into()]
            } else {
                vec![]
            },
        };
        let overlay = cx.new(|cx| Overlay::open(options, v.palette, w, cx));
        let weak = Rc::downgrade(&v.dialog);
        let child = body.clone();
        let sub = w.subscribe(&overlay, cx, move |_, outcome: &Outcome, w, cx| {
            let body = child.read(cx);
            let node = &body.card.nodes[i];
            let action = match outcome {
                Outcome::Chosen(1) => Some(edit(node, json!(""))),
                Outcome::Chosen(2) => {
                    let Some(value) = body.value() else { return };
                    Some(edit(node, json!(value)))
                }
                _ => None,
            };
            let send = body.view.send.clone();
            let ready = body.card.status == Status::Ready;
            if let Some(slot) = weak.upgrade() {
                slot.replace(None);
            }
            if ready && let Some(a) = action {
                body.view
                    .touched
                    .borrow_mut()
                    .insert((node.id.clone(), node.path.clone()));
                send(a, w, cx)
            }
            w.refresh()
        });
        dialog.open = Some((overlay, body, sub));
    }
    let viewport = w.viewport_size();
    Some(
        ui::Layer::Dialog.at(
            point(px(0.), px(0.)),
            div()
                .w(viewport.width)
                .h(viewport.height)
                .child(dialog.open.as_ref()?.0.clone()),
        ),
    )
}

#[test]
fn split_iso_and_defaults() {
    let today = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
    assert_eq!(
        parts(&json!({"value":"11:35"}), today),
        (today, NaiveTime::from_hms_opt(11, 35, 0).unwrap())
    );
    assert_eq!(
        parts(&json!({"min":"2028-02-29T18:30:00Z"}), today)
            .0
            .to_string(),
        "2028-02-29"
    );
    assert_eq!(
        parts(&json!({"value":"bad"}), today),
        (today, NaiveTime::default())
    );
}
