// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::{Card, Status, V, View, edit, json, string, valid_date};
use chrono::{Datelike, Duration, Months, NaiveDate, NaiveTime};
use gpui::{
    App, Context, Entity, Subscription, Window, anchored, deferred, div, point, prelude::*, rgb,
};
use std::{cell::RefCell, rc::Rc};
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
            for (id, minutes) in [("−1h", -60), ("−1m", -1), ("+1m", 1), ("+1h", 60)] {
                if minutes == 1 {
                    clock = clock.child(self.time.format("%H:%M").to_string())
                }
                clock = clock.child(
                    button(
                        id,
                        id,
                        p,
                        cx.listener(move |t, _, _, cx| {
                            t.time += Duration::minutes(minutes);
                            cx.notify()
                        }),
                    )
                    .p(px(6.))
                    .child(id),
                )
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
    let n = card.nodes.get(i)?;
    let picker = n.props["component"] == "DateTimeInput";
    if let Some((_, body, _)) = &dialog.open {
        body.update(cx, |body, _| body.card = card.clone());
    } else {
        let (day, time) = parts(&n.props, chrono::Utc::now().date_naive());
        let view = View {
            dialog: Default::default(),
            ..v.clone()
        };
        let body = cx.new(|_| Body {
            card: card.clone(),
            view,
            index: i,
            day,
            time,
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
                send(a, w, cx)
            }
            w.refresh()
        });
        dialog.open = Some((overlay, body, sub));
    }
    let viewport = w.viewport_size();
    Some(deferred(
        anchored().position(point(px(0.), px(0.))).child(
            div()
                .w(viewport.width)
                .h(viewport.height)
                .child(dialog.open.as_ref()?.0.clone()),
        ),
    ))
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
