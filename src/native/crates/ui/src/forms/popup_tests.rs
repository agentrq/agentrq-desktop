// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::{Choice, Select, SelectKind};
use crate::{Layer, rows::click_option, theme::LIGHT};
use gpui::{
    AnyView, Context, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};

struct Dialog(AnyView);
impl Render for Dialog {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Layer::Dialog.wrap(
            div()
                .occlude()
                .size_full()
                .flex()
                .items_end()
                .p(px(8.))
                .child(Layer::Popup.wrap(div().w_full().child(self.0.clone()))),
        )
    }
}

fn draw(win: &mut VisualTestContext) {
    win.update(|w, cx| w.draw(cx).clear(cx))
}

#[gpui::test]
fn nested_list_scrolls_to_the_last_choice_at_the_bottom_edge(cx: &mut TestAppContext) {
    for kind in [SelectKind::Select, SelectKind::Model, SelectKind::Agent] {
        for count in [0, 1, 200] {
            let field = cx.new(|cx| {
                Select::new(
                    kind,
                    "Picker",
                    (0..count)
                        .map(|i| Choice {
                            name: format!("Choice {i}"),
                            id: i.to_string(),
                            detail: String::new(),
                        })
                        .collect(),
                    "",
                    LIGHT,
                    cx,
                )
            });
            let (_, win) = cx.add_window_view(|_, _| Dialog(field.clone().into()));
            win.simulate_resize(size(px(320.), px(278.)));
            win.simulate_accessibility_activation();
            draw(win);
            let trigger = win.debug_bounds("Picker").unwrap();
            assert!(trigger.bottom() > px(250.));
            win.simulate_click(trigger.center(), Default::default());
            draw(win);
            let panel = win.debug_bounds("select-panel").unwrap();
            assert!(
                panel.left() >= px(0.)
                    && panel.right() <= px(320.)
                    && panel.top() >= px(0.)
                    && panel.bottom() <= trigger.top(),
                "{panel:?}"
            );
            if count == 0 {
                win.update(|w, _| {
                    assert!(
                        w.debug_a11y_tree_json()
                            .unwrap()
                            .contains("No choices available")
                    )
                });
                win.simulate_keystrokes("enter");
                win.update(|_, cx| assert!(field.read(cx).selected().is_none()));
            } else {
                click_option(win, "Choice 0");
                win.update(|_, cx| assert_eq!(field.read(cx).selected().unwrap().id, "0"));
                if count == 200 {
                    for (dy, label, id) in
                        [(-3800., "Choice 100", "100"), (-5000., "Choice 199", "199")]
                    {
                        draw(win);
                        win.simulate_click(trigger.center(), Default::default());
                        draw(win);
                        win.simulate_mouse_move(panel.center(), None, Default::default());
                        win.simulate_event(gpui::ScrollEvent {
                            position: panel.center(),
                            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(dy))),
                            modifiers: Default::default(),
                            touch_phase: gpui::TouchPhase::Moved,
                            source: gpui::ScrollSource::Pointer,
                        });
                        draw(win);
                        click_option(win, label);
                        win.update(|_, cx| assert_eq!(field.read(cx).selected().unwrap().id, id));
                    }
                }
                draw(win);
                win.simulate_keystrokes("down");
                draw(win);
                win.simulate_keystrokes("down enter");
                win.update(|_, cx| {
                    assert!(!field.read(cx).picker.open);
                    assert_eq!(field.read(cx).selected().unwrap().id, "0");
                });
            }
            win.update(|w, _| w.remove_window());
        }
    }
}

#[gpui::test]
fn nested_calendar_and_clock_emit_the_chosen_day_and_time(cx: &mut TestAppContext) {
    use super::{ClockInput, Clocked, DateInput, Dated};
    use chrono::{NaiveDate, NaiveTime};
    use std::{cell::Cell, rc::Rc};

    let start = NaiveDate::from_ymd_opt(2027, 1, 10).unwrap();
    let date = cx.new(|cx| DateInput::new(Some(start), 14., LIGHT, cx));
    let selected = Rc::new(Cell::new(start));
    let output = selected.clone();
    let (_, win) = cx.add_window_view(|_, cx| {
        cx.subscribe(&date, move |_, _, picked: &Dated, _| output.set(picked.0))
            .detach();
        Dialog(date.clone().into())
    });
    win.simulate_resize(size(px(320.), px(340.)));
    for label in ["2027-01-01", "2027-01-16", "2027-01-31"] {
        draw(win);
        click_option(win, "Choose date");
        draw(win);
        click_option(win, label);
        assert_eq!(selected.get().to_string(), label);
    }
    draw(win);
    win.simulate_keystrokes("enter");
    win.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    draw(win);
    win.simulate_keystrokes("left enter");
    assert_eq!(selected.get().to_string(), "2027-01-30");
    win.update(|w, _| w.remove_window());

    let clock = cx.new(|cx| ClockInput::new(None, false, 14., LIGHT, cx));
    let selected = Rc::new(Cell::new(NaiveTime::default()));
    let output = selected.clone();
    let (_, win) = cx.add_window_view(|_, cx| {
        cx.subscribe(&clock, move |_, _, picked: &Clocked, _| {
            output.set(picked.0)
        })
        .detach();
        Dialog(clock.clone().into())
    });
    win.simulate_resize(size(px(320.), px(340.)));
    for (part, choice) in [("Hour", "03"), ("Minute", "04"), ("AM or PM", "PM")] {
        draw(win);
        click_option(win, part);
        draw(win);
        click_option(win, choice);
    }
    assert_eq!(selected.get(), NaiveTime::from_hms_opt(15, 4, 0).unwrap());
    draw(win);
    win.simulate_keystrokes("down up enter");
    assert_eq!(selected.get(), NaiveTime::from_hms_opt(3, 4, 0).unwrap());
}
