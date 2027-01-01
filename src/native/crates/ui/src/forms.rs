// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Standalone fields and controlled toggles. Schedule values are local wall times.
//! The owner supplies today's date and handles timezone conversion on submit.
use crate::scale::px;
use crate::{
    editor::{Editor, EditorEvent, Mode},
    icons::{AGENT, icon},
    picker::{Picker, place},
    rows::{button, text},
    theme::{DARK, Interaction, Palette},
};
use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use gpui::{prelude::*, *};
use std::{rc::Rc, time::Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Primary,
    Secondary,
    Import,
    Export,
    Cancel,
    QuietDanger,
    Danger,
}
#[derive(Clone, Copy)]
pub struct Colors {
    pub fill: u32,
    pub ink: u32,
    pub edge: u32,
    pub hover: u32,
}
impl Action {
    pub fn colors(self, p: Palette) -> Colors {
        let dark = p.stage == DARK.stage;
        match self {
            Self::Primary => Colors {
                fill: p.accent,
                ink: p.stage,
                edge: p.accent,
                hover: p.accent,
            },
            Self::Import | Self::Export | Self::Secondary => Colors {
                fill: p.stage,
                ink: p.button,
                edge: if dark { p.rail } else { p.line },
                hover: p.hover,
            },
            Self::Cancel => Colors {
                fill: p.stage,
                ink: if dark { 0xd4d4d8 } else { 0x4a5565 },
                edge: p.stage,
                hover: if dark { p.hover } else { 0xf3f4f6 },
            },
            Self::QuietDanger => Colors {
                fill: p.stage,
                ink: if dark { 0xff6467 } else { 0xe7000b },
                edge: if dark { 0x4d181b } else { 0xffc9c9 },
                hover: if dark { 0x2f1a1e } else { 0xfef2f2 },
            },
            Self::Danger => Colors {
                fill: 0xe7000b,
                ink: 0xffffff,
                edge: 0xe7000b,
                hover: 0xc10007,
            },
        }
    }
    fn appearance(self, p: Palette, disabled: bool) -> (Colors, f32) {
        let mut colors = self.colors(p);
        if !disabled {
            return (colors, 1.);
        }
        if self == Self::Primary {
            // GPUI applies opacity to each primitive. A translucent label on
            // an already faded fill would be blended against the fill twice.
            colors.fill = crate::motion::tint(p.stage, colors.fill, 0.3);
            (colors, 1.)
        } else {
            (colors, 0.3)
        }
    }
    pub fn render(
        self,
        id: impl Into<ElementId>,
        label: &str,
        p: Palette,
        disabled: bool,
        click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let (c, opacity) = self.appearance(p, disabled);
        crate::scale::target(div(), id)
            .role(Role::Button)
            .aria_label(label.to_owned())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .max_w_full()
            .flex_none()
            .h(px(38.))
            .px(px(if self == Self::Cancel { 16. } else { 20. }))
            .rounded(px(4.))
            .border_1()
            .when(self != Self::Cancel, |d| {
                d.bg(rgb(c.fill)).when(matches!(self,Self::Secondary|Self::Import|Self::Export|Self::QuietDanger),|d|d.border_color(rgb(c.edge)))
            })
            .when(disabled, |d| d.opacity(opacity).aria_description("Disabled").a11y_synthetic_children(crate::rows::disabled))
            .when(!disabled, |d| {
                d.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .hover(|s|s)
                    .child(if self==Self::Primary {
                        crate::motion::feedback(p.stage,0.1,4.)
                    } else {
                        crate::motion::feedback(c.hover,1.,4.)
                    })
                    .active(|s| s.opacity(0.95))
                    .focus_visible(crate::rows::focus_ring)
                    .on_click(crate::rows::once(click))
            })
            .when(self==Self::Export,|d|d.child(icon(r#"<path stroke-width="2" d="M4 16v2a2 2 0 002 2h12a2 2 0 002-2v-2M7 10l5 5m0 0l5-5m-5 5V4"/>"#,14.,c.ink)))
            .when(self==Self::Import,|d|d.child(icon(r#"<path stroke-width="2" d="M4 16v2a2 2 0 002 2h12a2 2 0 002-2v-2M17 9l-5-5m0 0L7 9m5-5v12"/>"#,14.,c.ink)))
            .child(
                crate::typography::Style::Button
                    .text(label.to_uppercase(), p)
                    .text_color(rgb(c.ink)),
            )
    }
}
#[::core::prelude::v1::test]
fn disabled_primary_keeps_the_label_at_full_contrast() {
    for p in [crate::theme::LIGHT, DARK] {
        let (off, opacity) = Action::Primary.appearance(p, true);
        assert_eq!(opacity, 1.);
        assert_eq!(off.ink, p.stage);
        assert_eq!(off.fill, crate::motion::tint(p.stage, p.accent, 0.3));
        assert_eq!(Action::Primary.appearance(p, false).0.fill, p.accent);
        assert_eq!(Action::Secondary.appearance(p, true).1, 0.3);
    }
}
#[::core::prelude::v1::test]
fn danger_is_solid_only_at_confirmation() {
    for p in [crate::theme::LIGHT, DARK] {
        let first = Action::QuietDanger.colors(p);
        let last = Action::Danger.colors(p);
        assert_eq!(first.fill, p.stage);
        assert_ne!(first.ink, p.ink);
        assert_ne!(first.edge, p.line);
        assert_ne!(first.fill, first.hover);
        assert_eq!(
            (last.fill, last.ink, last.hover),
            (0xe7000b, 0xffffff, 0xc10007)
        );
        assert_eq!(Action::Primary.colors(p).ink, p.stage);
        assert_eq!(Action::Import.colors(p).hover, p.hover);
        assert_eq!(
            Action::Export.colors(p).edge,
            Action::Secondary.colors(p).edge
        );
        assert_ne!(Action::Cancel.colors(p).ink, p.stage);
    }
}

fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}
/// The same switch face for a standalone toggle and a clickable settings row.
pub fn switch_track(on: bool, p: Palette) -> Div {
    let dark = p.stage == DARK.stage;
    let accent = if dark { p.accent } else { p.ink };
    div()
        .relative()
        .w(px(44.))
        .h(px(24.))
        .rounded_full()
        .border_1()
        .border_color(rgb(if on {
            accent
        } else if dark {
            p.idle
        } else {
            p.rail
        }))
        .bg(rgb(if on {
            accent
        } else if dark {
            p.rail
        } else {
            p.line
        }))
        .child(crate::motion::Thumb(
            on,
            if dark && !on { p.quiet } else { p.stage },
        ))
}

pub enum Toggle {
    Switch,
    CheckBox,
}
impl Toggle {
    pub fn render(
        self,
        id: impl Into<ElementId>,
        label: &str,
        on: bool,
        p: Palette,
        change: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let dark = p.stage == DARK.stage;
        let accent = if dark { p.accent } else { p.ink };
        let (role, control) = match self {
            Self::Switch => (Role::Switch, switch_track(on, p)),
            Self::CheckBox => (
                Role::CheckBox,
                div()
                    .size(px(16.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(if on { accent } else { p.rail }))
                    .when(on, |d| {
                        d.bg(rgb(accent))
                            .child(icon(r#"<path d="M5 13l4 4L19 7"/>"#, 14., p.stage))
                    }),
            ),
        };
        button(id, label.to_owned(), p, move |_, w, cx| change(!on, w, cx))
            .role(role)
            .aria_toggled(toggled(on))
            .gap(px(8.))
            .min_h(px(28.))
            .child(control)
            .child(text(label.to_owned(), 13., 20., p.ink))
    }
}

pub fn radios(
    id: impl Into<ElementId>,
    label: &str,
    choices: &[&str],
    selected: usize,
    p: Palette,
    change: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let change = Rc::new(change);
    let n = choices.len();
    div()
        .id(id)
        .role(Role::RadioGroup)
        .aria_label(label.to_owned())
        .flex()
        .flex_wrap()
        .gap(px(12.))
        .children(choices.iter().enumerate().map(|(i, name)| {
            let select = change.clone();
            let arrow = change.clone();
            let on = selected == i;
            button(i, name.to_string(), p, move |_, w, cx| select(i, w, cx))
                .role(Role::RadioButton)
                .aria_toggled(toggled(on))
                .gap(px(6.))
                .min_h(px(28.))
                .on_key_down(move |e, w, cx| {
                    let j = match e.keystroke.key.as_str() {
                        "left" | "up" => {
                            if i == 0 {
                                for _ in 1..n {
                                    w.focus_next(cx)
                                }
                            } else {
                                w.focus_prev(cx)
                            }
                            (i + n - 1) % n
                        }
                        "right" | "down" => {
                            if i + 1 == n {
                                for _ in 1..n {
                                    w.focus_prev(cx)
                                }
                            } else {
                                w.focus_next(cx)
                            }
                            (i + 1) % n
                        }
                        _ => return,
                    };
                    arrow(j, w, cx);
                    cx.stop_propagation()
                })
                .child(
                    div()
                        .size(px(16.))
                        .rounded_full()
                        .border_1()
                        .border_color(rgb(if on { p.ink } else { p.rail }))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(on, |d| {
                            d.child(div().size(px(8.)).rounded_full().bg(rgb(p.ink)))
                        }),
                )
                .child(text(name.to_string(), 13., 20., p.ink))
        }))
}

/// One entry of a segmented control.
#[derive(Clone, Default)]
pub struct Segment {
    pub label: String,
    pub disabled: bool,
}
impl From<&str> for Segment {
    fn from(label: &str) -> Self {
        Self {
            label: label.into(),
            disabled: false,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SegmentStyle {
    /// The app's segmented pills.
    Default,
    /// The smaller uppercase toggle of the task chat and its cards.
    Chat,
    /// The app's pills in equal shares of their parent's width.
    Stretch,
}

/// The entry an arrow, Home or End moves to, stepping over disabled ones.
pub fn segment_step(choices: &[Segment], from: usize, key: &str) -> Option<usize> {
    let n = choices.len();
    let on = |i: &usize| !choices[*i].disabled;
    let found = match key {
        "left" | "up" => (1..n).map(|d| (from + n - d) % n).find(on),
        "right" | "down" => (1..n).map(|d| (from + d) % n).find(on),
        "home" => (0..n).find(on),
        "end" => (0..n).rev().find(on),
        _ => None,
    };
    found.filter(|i| *i != from)
}

/// State is keyed by position within the group so reversing a selection
/// continues from the current fill. The radio value changes immediately.
#[derive(IntoElement)]
struct Pill {
    index: usize,
    selected: bool,
    disabled: bool,
    chat: bool,
    palette: Palette,
    control: Stateful<Div>,
}

fn pill_ink(p: Palette, chat: bool, disabled: bool, hover: f32, selected: f32) -> u32 {
    let dark = p.stage == DARK.stage;
    let idle = if disabled {
        if dark { 0x52525c } else { p.muted }
    } else if dark && !chat {
        p.muted
    } else {
        p.quiet
    };
    let over = if dark {
        if chat { 0xe4e4e7 } else { 0xd4d4d8 }
    } else {
        0x1e2939
    };
    let active = if chat || dark { p.accent } else { p.ink };
    let text = crate::motion::tint(idle, over, if disabled { 0. } else { hover });
    crate::motion::tint(text, active, selected)
}

impl RenderOnce for Pill {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette;
        let dark = p.stage == DARK.stage;
        let amount = crate::motion::transition(
            ("segment-fill", self.index),
            f32::from(self.selected),
            crate::motion::CONTROL,
            w,
            cx,
        );
        let fill = if !dark {
            p.stage
        } else if self.chat {
            p.rail
        } else {
            p.line
        };
        let edge = if dark { p.rail } else { p.line };
        let ring = if !self.chat && p.ring == DARK.ring {
            0xffffff33
        } else {
            p.ring
        };
        crate::motion::Hover(("segment-ink", self.index).into(), move |t| {
            self.control
                .text_color(rgb(pill_ink(p, self.chat, self.disabled, t, amount)))
                .focus_visible(move |d| d.shadow(crate::theme::ring(ring, 2.)))
                .when(amount > 0., |d| {
                    let mut shadow = crate::theme::shadow_sm();
                    for layer in &mut shadow {
                        layer.color.a *= amount;
                    }
                    d.bg(rgb(fill).alpha(amount))
                        .shadow(shadow)
                        .when(!self.chat, |d| d.border_color(rgb(edge).alpha(amount)))
                })
        })
    }
}

#[::core::prelude::v1::test]
fn pill_ink_keeps_disabled_and_selected_colours() {
    let light = crate::theme::LIGHT;
    for chat in [true, false] {
        for p in [light, DARK] {
            for active in [0., 1.] {
                assert_eq!(
                    pill_ink(p, chat, true, 0., active),
                    pill_ink(p, chat, true, 1., active)
                );
            }
            assert_eq!(
                pill_ink(p, chat, false, 0., 1.),
                pill_ink(p, chat, false, 1., 1.)
            );
        }
    }
    assert_eq!(pill_ink(light, false, false, 1., 0.), 0x1e2939);
    assert_eq!(pill_ink(DARK, false, false, 1., 0.), 0xd4d4d8);
    assert_eq!(pill_ink(DARK, true, false, 1., 0.), 0xe4e4e7);
    assert_eq!(pill_ink(DARK, false, false, 0., 0.), DARK.muted);
}

/// The shared segmented control: a radio group on a grey track, the picked
/// pill raised. Arrows, Home and End pick and move focus.
pub fn segmented(
    id: impl Into<ElementId>,
    label: &str,
    choices: Vec<Segment>,
    selected: usize,
    style: SegmentStyle,
    p: Palette,
    change: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let dark = p.stage == DARK.stage;
    let chat = style == SegmentStyle::Chat;
    let stretch = style == SegmentStyle::Stretch;
    let change = Rc::new(change);
    let choices = Rc::new(choices);
    div()
        .id(id)
        .role(Role::RadioGroup)
        .aria_label(label.to_owned())
        .flex()
        .flex_wrap()
        .flex_none()
        .when_else(stretch, |d| d.self_stretch(), |d| d.self_start())
        .max_w_full()
        .gap(px(if chat { 2. } else { 0. }))
        .p(px(if chat { 2. } else { 4. }))
        .rounded(px(8.))
        .border_1()
        .border_color(if dark && chat {
            rgb(p.rail).alpha(0.5)
        } else {
            rgb(p.line)
        })
        .bg(rgb(if !dark {
            0xf3f4f6
        } else if chat {
            p.line
        } else {
            0x09090b
        }))
        .children((0..choices.len()).map(|i| {
            let on = selected == i;
            let off = choices[i].disabled;
            let name = choices[i].label.clone();
            let pick = change.clone();
            let arrow = change.clone();
            let all = choices.clone();
            // Pill owns the crossfade. Suppress the generic button wash.
            let surface = p.on(Interaction::Selected);
            let shown = if chat {
                name.to_uppercase()
            } else {
                name.clone()
            };
            let control = button(i, name, surface, move |_, w, cx| {
                if !off && !on {
                    pick(i, w, cx)
                }
            })
            .role(Role::RadioButton)
            .aria_toggled(toggled(on))
            .justify_center()
            // Equal-width options already have space from flex. Fixed insets
            // otherwise force the last option below short rows.
            .when(stretch, |d| d.flex_1().min_w_0())
            .px(px(if stretch {
                6.
            } else if chat {
                10.
            } else {
                20.
            }))
            .py(px(if chat { 4. } else { 6. }))
            .rounded(px(6.))
            .when(!chat, |d| d.border_1().border_color(rgba(0)))
            .when(off, |d| {
                d.when(chat, |d| d.opacity(0.5))
                    .cursor_default()
                    .tab_stop(false)
                    .a11y_synthetic_children(crate::rows::disabled)
            })
            .on_key_down(move |e, w, cx| {
                if e.keystroke.modifiers != Modifiers::default() {
                    return;
                }
                let Some(j) = segment_step(&all, i, e.keystroke.key.as_str()) else {
                    return;
                };
                // Disabled pills are not tab stops, so count the ones between.
                let stops = all[i.min(j)..i.max(j)]
                    .iter()
                    .filter(|c| !c.disabled)
                    .count();
                for _ in 0..stops {
                    if j < i {
                        w.focus_prev(cx)
                    } else {
                        w.focus_next(cx)
                    }
                }
                arrow(j, w, cx);
                cx.stop_propagation()
            })
            .child(
                if chat {
                    crate::rows::letterspaced(&shown, 1.)
                } else {
                    div().child(shown)
                }
                .text_size(px(10.))
                .line_height(px(15.))
                .font_weight(if chat {
                    FontWeight::BOLD
                } else {
                    FontWeight::SEMIBOLD
                }),
            );
            Pill {
                index: i,
                selected: on,
                disabled: off,
                chat,
                palette: p,
                control,
            }
        }))
}

/// The chat toggle of which several may be on at once.
pub fn toggles(
    id: impl Into<ElementId>,
    label: &str,
    choices: &[String],
    on: &[bool],
    disabled: bool,
    p: Palette,
    press: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let dark = p.stage == DARK.stage;
    let press = Rc::new(press);
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(label.to_owned())
        .flex()
        .flex_wrap()
        .flex_none()
        .self_start()
        .max_w_full()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(8.))
        .border_1()
        .border_color(if dark {
            rgb(p.rail).alpha(0.5)
        } else {
            rgb(p.line)
        })
        .bg(rgb(if dark { p.line } else { 0xf3f4f6 }))
        .children(choices.iter().enumerate().map(|(i, name)| {
            let press = press.clone();
            let selected = on.get(i) == Some(&true);
            let off = disabled && !selected;
            let surface = p.on(Interaction::Selected);
            let control = button(i, name.clone(), surface, move |_, w, cx| {
                if !disabled {
                    press(i, w, cx)
                }
            })
            .aria_toggled(toggled(selected))
            .justify_center()
            .px(px(10.))
            .py(px(4.))
            .rounded(px(6.))
            .when(off, |d| d.opacity(0.5))
            .when(disabled, |d| d.cursor_default())
            .child(
                crate::rows::letterspaced(&name.to_uppercase(), 1.)
                    .text_size(px(10.))
                    .line_height(px(15.))
                    .font_weight(FontWeight::BOLD),
            );
            Pill {
                index: i,
                selected,
                disabled: off,
                chat: true,
                palette: p,
                control,
            }
        }))
}

/// The small capital buttons of the task chat. With a drawing it is a chip
/// of it alone, as tall as the words beside it, and the label is its name.
pub fn chat_button(
    id: impl Into<ElementId>,
    label: &str,
    drawing: Option<&'static str>,
    primary: bool,
    p: Palette,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (fill, ink, edge) = if primary {
        (p.accent, p.stage, p.accent)
    } else {
        (p.stage, p.ink, p.rail)
    };
    button(id, label.to_owned(), p, click)
        .flex_none()
        .justify_center()
        .px(px(10.))
        .py(px(4.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(edge))
        .bg(rgb(fill))
        .child(match drawing {
            Some(path) => div()
                .h(px(15.))
                .flex()
                .items_center()
                .child(icon(path, 12., ink)),
            None => crate::rows::letterspaced(&label.to_uppercase(), 1.)
                .text_color(rgb(ink))
                .text_size(px(10.))
                .line_height(px(15.))
                .font_weight(FontWeight::BOLD),
        })
}

/// The browser's radio or check box, 14 pixels.
pub fn mark(on: bool, multi: bool, disabled: bool, p: Palette) -> Div {
    let dark = p.stage == DARK.stage;
    let fill = if disabled {
        if dark { 0x71717a } else { 0x808080 }
    } else {
        p.accent
    };
    let mark = div()
        .flex_none()
        .size(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .when_else(multi, |d| d.rounded(px(3.)), |d| d.rounded_full());
    if !on {
        return mark
            .border_1()
            .border_color(rgb(if dark { 0x52525b } else { 0xd1d1d1 }))
            .bg(rgb(if dark { 0x27272a } else { 0xffffff }));
    }
    let within = p.stage;
    mark.bg(rgb(fill)).child(if multi {
        icon(
            r#"<path stroke-width="4" d="M5 13l4 4L19 7"/>"#,
            12.,
            within,
        )
        .into_any_element()
    } else {
        div()
            .size(px(5.))
            .rounded_full()
            .bg(rgb(within))
            .into_any_element()
    })
}

/// A choice of a chat card as a full-width bordered row: radios, or check
/// boxes when several may be picked.
pub fn choice_rows(
    id: impl Into<ElementId>,
    label: &str,
    names: &[String],
    checked: &[bool],
    multi: bool,
    disabled: bool,
    p: Palette,
    change: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let dark = p.stage == DARK.stage;
    let change = Rc::new(change);
    let n = names.len();
    div()
        .id(id)
        .role(if multi { Role::Group } else { Role::RadioGroup })
        .aria_label(label.to_owned())
        .flex()
        .flex_col()
        .gap(px(6.))
        .children(names.iter().enumerate().map(|(i, name)| {
            let pick = change.clone();
            let arrow = change.clone();
            let on = checked.get(i) == Some(&true);
            let (edge, fill, ink) = match (on, dark) {
                (true, false) => (p.ink, 0xf9fafb, p.ink),
                (true, true) => (0xe4e4e7, 0x232326, 0xffffff),
                (false, false) => (p.rail, 0xffffff, 0x364153),
                (false, true) => (p.rail, 0x09090b, 0xd4d4d8),
            };
            button(i, name.clone(), p, move |_, w, cx| {
                if !disabled {
                    pick(i, w, cx)
                }
            })
            .role(if multi {
                Role::CheckBox
            } else {
                Role::RadioButton
            })
            .aria_toggled(toggled(on))
            .w_full()
            .gap(px(10.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(edge))
            .bg(rgb(fill))
            .when(disabled, |d| d.cursor_default())
            .when(disabled && !on, |d| d.opacity(0.5))
            .when(!multi, |d| {
                d.on_key_down(move |e, w, cx| {
                    let forward = match e.keystroke.key.as_str() {
                        "right" | "down" => true,
                        "left" | "up" => false,
                        _ => return,
                    };
                    let j = (i + if forward { 1 } else { n - 1 }) % n;
                    for _ in 0..j.abs_diff(i) {
                        if j > i {
                            w.focus_next(cx)
                        } else {
                            w.focus_prev(cx)
                        }
                    }
                    if !disabled {
                        arrow(j, w, cx)
                    }
                    cx.stop_propagation()
                })
            })
            .child(mark(on, multi, disabled, p))
            .child(
                text(name.clone(), 13., 18., ink)
                    .min_w_0()
                    .when(on, |d| d.font_weight(FontWeight::MEDIUM)),
            )
        }))
}

/// A card's check box and its label.
pub fn check_row(
    id: impl Into<ElementId>,
    label: &str,
    on: bool,
    disabled: bool,
    p: Palette,
    change: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    button(id, label.to_owned(), p, move |_, w, cx| {
        if !disabled {
            change(w, cx)
        }
    })
    .role(Role::CheckBox)
    .aria_toggled(toggled(on))
    .self_start()
    .gap(px(8.))
    .min_h(px(20.))
    .rounded(px(4.))
    .when(disabled, |d| d.cursor_default())
    .child(mark(on, true, disabled, p))
    .child(text(label.to_owned(), 13., 18., p.ink).min_w_0())
}

/// Where a key moves a range, both as fractions of it.
pub fn range_key(key: &str, fraction: f32, step: f32) -> Option<f32> {
    let page = step.max(0.1);
    let moved = match key {
        "left" | "down" => fraction - step,
        "right" | "up" => fraction + step,
        "pagedown" => fraction - page,
        "pageup" => fraction + page,
        "home" => 0.,
        "end" => 1.,
        _ => return None,
    };
    Some(moved.clamp(0., 1.))
}

const THUMB: f32 = 18.;

struct RangeDrag(ElementId);

/// A range as the browser draws it: a thin track filled up to a round
/// handle, clicked, dragged or moved with the keys.
pub fn range(
    id: impl Into<ElementId>,
    label: &str,
    value: String,
    fraction: f32,
    step: f32,
    disabled: bool,
    p: Palette,
    set: impl Fn(f32, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let dark = p.stage == DARK.stage;
    let id = id.into();
    let bounds = Rc::new(std::cell::Cell::new(gpui::Bounds::<gpui::Pixels>::default()));
    let region = bounds.clone();
    let set = Rc::new(set);
    let to = |x: gpui::Pixels, b: gpui::Bounds<gpui::Pixels>| {
        let travel = b.size.width - px(THUMB);
        (travel > px(0.)).then(|| ((x - b.left() - px(THUMB / 2.)) / travel).clamp(0., 1.))
    };
    let (fill, rest, thumb, edge) = match (disabled, dark) {
        (false, false) => (p.accent, 0xd1d1d1, 0xffffff, 0xc4c4c4),
        (false, true) => (p.accent, 0x3a3a3f, 0xd4d4d4, 0xa1a1aa),
        (true, false) => (0x808080, 0xe6e6e6, 0xf2f2f2, 0xd1d1d1),
        (true, true) => (0x71717a, 0x2c2c30, 0x52525b, 0x52525b),
    };
    let (down, drag, keys) = (set.clone(), set.clone(), set);
    let own = id.clone();
    div()
        .on_children_prepainted(move |children, _, _| {
            if let Some(b) = children.first() {
                region.set(*b)
            }
        })
        .id(id.clone())
        .role(Role::Slider)
        .aria_label(label.to_owned())
        .aria_value(value)
        .w_full()
        .child(
            div()
                .relative()
                .w_full()
                .h(px(16.))
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(5.))
                        .h(px(6.))
                        .rounded_full()
                        .bg(rgb(rest))
                        .child(
                            div()
                                .w(gpui::relative(fraction))
                                .h_full()
                                .rounded_full()
                                .bg(rgb(fill)),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(-1.))
                        .left(gpui::relative(fraction))
                        .ml(px(-THUMB * fraction))
                        .size(px(THUMB))
                        .rounded_full()
                        .border_1()
                        .border_color(rgb(edge))
                        .bg(rgb(thumb)),
                ),
        )
        .when(disabled, |d| {
            d.a11y_synthetic_children(crate::rows::disabled)
        })
        .when(!disabled, |d| {
            d.focusable()
                .tab_stop(true)
                .cursor_pointer()
                .rounded_full()
                .focus_visible(move |d| {
                    let ring = if dark { 0xffffff40 } else { 0x10182833 };
                    d.shadow(crate::theme::ring(ring, 2.))
                })
                .on_mouse_down(gpui::MouseButton::Left, move |e, w, cx| {
                    if let Some(f) = to(e.position.x, bounds.get()) {
                        down(f, w, cx)
                    }
                })
                .on_drag(RangeDrag(own.clone()), |_, _, _, cx| {
                    cx.new(|_| gpui::Empty)
                })
                .on_drag_move::<RangeDrag>(move |e, w, cx| {
                    if e.drag(cx).0 == own
                        && let Some(f) = to(e.event.position.x, e.bounds)
                    {
                        drag(f, w, cx)
                    }
                })
                .on_key_down(move |e, w, cx| {
                    if e.keystroke.modifiers != Modifiers::default() {
                        return;
                    }
                    if let Some(f) = range_key(e.keystroke.key.as_str(), fraction, step) {
                        keys(f, w, cx);
                        w.prevent_default();
                        cx.stop_propagation()
                    }
                })
        })
}

#[::core::prelude::v1::test]
fn range_keys_step_and_stop_at_the_ends() {
    assert_eq!(range_key("right", 0.5, 0.25), Some(0.75));
    assert_eq!(range_key("down", 0.5, 0.25), Some(0.25));
    assert_eq!(range_key("pageup", 0.5, 0.01), Some(0.6));
    assert_eq!(range_key("pagedown", 0.5, 0.25), Some(0.25));
    assert_eq!(range_key("left", 0., 0.25), Some(0.));
    assert_eq!(range_key("home", 0.5, 0.25), Some(0.));
    assert_eq!(range_key("end", 0.5, 0.25), Some(1.));
    assert_eq!(range_key("a", 0.5, 0.25), None);
}

#[::core::prelude::v1::test]
fn segment_arrows_skip_disabled_entries() {
    let mut three: Vec<Segment> = ["a", "b", "c"].map(Segment::from).into();
    assert_eq!(segment_step(&three, 0, "right"), Some(1));
    assert_eq!(segment_step(&three, 0, "left"), Some(2));
    assert_eq!(segment_step(&three, 2, "down"), Some(0));
    assert_eq!(segment_step(&three, 2, "home"), Some(0));
    assert_eq!(segment_step(&three, 0, "end"), Some(2));
    assert_eq!(segment_step(&three, 0, "home"), None);
    assert_eq!(segment_step(&three, 0, "x"), None);
    three[1].disabled = true;
    assert_eq!(segment_step(&three, 0, "right"), Some(2));
    assert_eq!(segment_step(&three, 2, "up"), Some(0));
    three[2].disabled = true;
    assert_eq!(segment_step(&three, 0, "right"), None);
}

#[derive(Clone, Copy, PartialEq)]
pub enum SelectKind {
    Select,
    Agent,
    Model,
}
#[derive(Clone)]
pub struct Choice {
    pub id: String,
    pub name: String,
    pub detail: String,
}
#[derive(Debug, PartialEq)]
pub struct Picked(pub String);
impl EventEmitter<Picked> for Select {}
pub struct Select {
    compact: bool,
    paired_arrows: bool,
    /// The text size of a select drawn as its value alone.
    bare: Option<f32>,
    kind: SelectKind,
    label: String,
    items: Vec<Choice>,
    picker: Picker,
    handle: FocusHandle,
    search: Entity<Editor>,
    anchor: Bounds<Pixels>,
    scroll: ScrollHandle,
    p: Palette,
}
impl Select {
    pub fn new(
        kind: SelectKind,
        label: &str,
        items: Vec<Choice>,
        selected: &str,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| Editor::new(Mode::Field, format!("Search {label}"), p, cx));
        cx.subscribe(&search, |this, search, event, cx| {
            if matches!(event, EditorEvent::Changed) {
                this.picker.query = search.read(cx).value().to_owned();
                this.picker.active = (!this.picker.rows().is_empty()).then_some(0);
                this.scroll.set_offset(Default::default());
                cx.notify()
            }
        })
        .detach();
        let mut picker = Picker::default();
        picker.items = items.iter().map(|item| item.name.clone()).collect();
        picker.selected = items
            .iter()
            .position(|item| item.id == selected)
            .unwrap_or(items.len());
        Self {
            compact: false,
            paired_arrows: false,
            bare: None,
            kind,
            label: label.into(),
            items,
            picker,
            handle: cx.focus_handle().tab_stop(true),
            search,
            anchor: Default::default(),
            scroll: ScrollHandle::new(),
            p,
        }
    }
    /// Lists these choices but never picks them.
    pub fn disabling(mut self, ids: &[String]) -> Self {
        self.picker.disabled = (0..self.items.len())
            .filter(|i| ids.contains(&self.items[*i].id))
            .collect();
        self
    }
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }
    pub fn paired_arrows(mut self) -> Self {
        self.paired_arrows = true;
        self
    }
    /// The value alone, as text of this size in a box its owner draws. Typing
    /// picks a choice, with no search field.
    pub fn bare(mut self, size: f32) -> Self {
        self.compact = true;
        self.bare = Some(size);
        self
    }
    pub fn selected(&self) -> Option<&Choice> {
        self.items.get(self.picker.selected)
    }
    /// Shows a choice its owner made: nothing is said back.
    pub fn choose(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(i) = self.items.iter().position(|item| item.id == id) {
            self.picker.selected = i;
            cx.notify()
        }
    }
    fn searchable(&self) -> bool {
        self.bare.is_none() && (self.picker.searchable() || self.kind != SelectKind::Select)
    }
    fn toggle(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.picker.open {
            self.picker.open = false;
            w.focus(&self.handle, cx)
        } else {
            self.picker.show();
            self.search.update(cx, |s, cx| s.set_value("", cx));
            crate::virtual_list::reveal(
                &self.scroll,
                self.picker.active.unwrap_or(0) as f32 * 38.,
                38.,
            );
            if self.searchable() {
                w.focus(&self.search.focus_handle(cx), cx)
            } else {
                w.focus(&self.handle, cx)
            }
        }
        cx.notify()
    }
    fn pick(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        if self.picker.disabled.contains(&i) {
            return;
        }
        self.picker.pick(i);
        w.focus(&self.handle, cx);
        cx.emit(Picked(self.items[i].id.clone()));
        cx.notify()
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = e.keystroke.key.as_str();
        if self.searchable() && e.keystroke.modifiers != gpui::Modifiers::default() {
            return;
        }
        if !self.picker.open {
            if !matches!(k, "up" | "down") {
                return;
            }
            self.toggle(w, cx)
        } else {
            match k {
                "escape" => self.toggle(w, cx),
                "enter" => {
                    if let Some((i, _)) = self
                        .picker
                        .active
                        .and_then(|a| self.picker.rows().get(a).copied())
                    {
                        self.pick(i, w, cx)
                    }
                }
                "up" | "down" => {
                    self.picker.key(k, Instant::now());
                    crate::virtual_list::reveal(
                        &self.scroll,
                        self.picker.active.unwrap_or(0) as f32 * 38.,
                        38.,
                    )
                }
                _ if !self.searchable() && k != "space" => {
                    self.picker.key(k, Instant::now());
                    crate::virtual_list::reveal(
                        &self.scroll,
                        self.picker.active.unwrap_or(0) as f32 * 38.,
                        38.,
                    )
                }
                _ => return,
            }
        }
        cx.stop_propagation();
        w.prevent_default();
        cx.notify()
    }
}
impl Render for Select {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        let view = cx.entity();
        let wide_arrows =
            self.compact && self.paired_arrows && w.viewport_size().width >= px(1100.);
        let mut root = div()
            .id("select")
            .relative()
            .when(self.bare.is_none(), |d| d.w_full())
            .capture_key_down(cx.listener(Self::key))
            .on_action(cx.listener(|v, _: &crate::Next, _, cx| {
                v.picker.open = false;
                cx.notify();
                cx.propagate()
            }))
            .on_action(cx.listener(|v, _: &crate::Previous, _, cx| {
                v.picker.open = false;
                cx.notify();
                cx.propagate()
            }))
            .child(
                button(
                    "trigger",
                    self.label.clone(),
                    p,
                    cx.listener(|v, _, w, cx| v.toggle(w, cx)),
                )
                .track_focus(&self.handle)
                .role(Role::ComboBox)
                .aria_expanded(self.picker.open)
                .aria_value(self.picker.label())
                .when(self.bare.is_none(), |d| d.w_full())
                .when(self.bare.is_some(), |d| d.h(px(15.)).rounded(px(2.)))
                .when(self.compact && self.bare.is_none(), |d| {
                    d.h(px(28.))
                        .px(px(if wide_arrows { 8. } else { 6. }))
                        .rounded(px(6.))
                        .gap(px(2.))
                })
                .when(!self.compact, |d| {
                    d.h(px(42.))
                        .when(self.paired_arrows, |d| {
                            d.bg(rgb(if p.stage == DARK.stage {
                                0x09090b
                            } else {
                                p.stage
                            }))
                        })
                        .px(px(12.))
                        .border_1()
                        .border_color(rgb(p.rail))
                        .rounded(px(8.))
                        .gap(px(8.))
                })
                .when(self.kind == SelectKind::Agent, |d| {
                    d.child(icon(AGENT, 16., p.quiet))
                })
                .child(
                    text(
                        if self.bare.is_some() && self.selected().is_none() {
                            "--".into()
                        } else {
                            self.picker.label()
                        },
                        self.bare.unwrap_or(if wide_arrows {
                            11.
                        } else if self.compact {
                            10.
                        } else {
                            14.
                        }),
                        if self.bare.is_some() { 15. } else { 20. },
                        p.ink,
                    )
                    .when(self.compact, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .when(self.bare.is_some(), |d| d.font_weight(FontWeight::NORMAL))
                    .when(self.bare.is_none(), |d| d.flex_1().truncate()),
                )
                .when(self.bare.is_none(), |d| {
                    let path = if self.paired_arrows {
                        r#"<path stroke-width="2" d="m6 9 6-6 6 6m-12 6 6 6 6-6"/>"#
                    } else {
                        r#"<path d="M6 9l6 6 6-6"/>"#
                    };
                    d.child(icon(path, 14., p.quiet).when(self.paired_arrows, |d| d.flex_none()))
                }),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, _, cx| {
                        view.update(cx, |v, cx| {
                            if v.anchor != bounds {
                                v.anchor = bounds;
                                if v.picker.open {
                                    cx.notify()
                                }
                            }
                        })
                    },
                )
                .absolute()
                .size_full(),
            );
        if self.picker.open {
            let rows = self.picker.rows();
            let search = self.searchable();
            let area = place(
                self.anchor,
                Bounds::new(point(px(0.), px(0.)), w.viewport_size()),
                size(
                    px(if search {
                        320.
                    } else if self.bare.is_some() {
                        72.
                    } else {
                        180.
                    }),
                    px(16. + if search { 42. } else { 0. } + rows.len().max(1) as f32 * 38.),
                ),
                None,
                false,
            );
            let mut list = div()
                .id("choices")
                .role(Role::ListBox)
                .aria_label(self.label.clone())
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .min_h_0();
            if rows.is_empty() {
                list = list.child(text("No match", 11., 18., p.muted))
            }
            let (range, above, below) = crate::virtual_list::menu_rows(
                &self.scroll,
                rows.len(),
                38.,
                crate::scale::units(area.size.height),
                None,
            );
            list = list.when(above > px(0.), |d| d.child(div().h(above).flex_none()));
            for pos in range {
                let (i, label) = rows[pos];
                let item = &self.items[i];
                list = list.child(
                    button(
                        i,
                        item.name.clone(),
                        p,
                        cx.listener(move |v, _, w, cx| v.pick(i, w, cx)),
                    )
                    .role(Role::ListBoxOption)
                    .aria_selected(self.picker.selected == i)
                    .tab_stop(false)
                    .when(self.picker.disabled.contains(&i), |d| {
                        d.opacity(0.5)
                            .cursor_default()
                            .a11y_synthetic_children(crate::rows::disabled)
                    })
                    .when(Some(pos) == self.picker.active, |d| {
                        d.bg(p.wash_on(rgb(p.stage)))
                    })
                    .px(px(8.))
                    .h(px(38.))
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                text(label.to_owned(), 11., 16., p.ink)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate(),
                            )
                            .when(!item.detail.is_empty(), |d| {
                                d.child(text(item.detail.clone(), 10., 14., p.quiet).truncate())
                            }),
                    )
                    .when(self.picker.selected == i, |d| {
                        d.child(text("●", 9., 14., p.ink))
                    }),
                )
            }
            list = list.when(below > px(0.), |d| d.child(div().h(below).flex_none()));
            let panel = div()
                .id("popup")
                .occlude()
                .flex()
                .flex_col()
                .w(area.size.width)
                .max_h(area.size.height)
                .bg(rgb(p.stage))
                .border_1()
                .border_color(rgb(p.line))
                .rounded(px(12.))
                .shadow(crate::theme::shadow_lg())
                .p(px(8.))
                .on_mouse_down_out(cx.listener(|v, e: &MouseDownEvent, _, cx| {
                    if !v.anchor.contains(&e.position) {
                        v.picker.open = false;
                        cx.notify()
                    }
                }))
                .when(search, |d| d.child(self.search.clone()))
                .child(list);
            root = root.child(deferred(
                anchored()
                    .position(area.origin)
                    .snap_to_window()
                    .child(panel),
            ))
        }
        root
    }
}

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
        .aria_expanded(self.open)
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
                d.child(deferred(
                    anchored()
                        .position(below)
                        .snap_to_window_with_margin(px(8.))
                        .child(self.panel(cx)),
                ))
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

#[cfg(test)]
mod navigation {
    use super::{Choice, Select, SelectKind};
    #[gpui::test]
    fn searchable_models(cx: &mut gpui::TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            Select::new(
                SelectKind::Model,
                "Model",
                ["Fast", "Default"]
                    .into_iter()
                    .map(|name| Choice {
                        id: name.into(),
                        name: name.into(),
                        detail: String::new(),
                    })
                    .collect(),
                "Fast",
                crate::theme::LIGHT,
                cx,
            )
        });
        cx.update(|w, app| w.draw(app).clear(app));
        cx.simulate_click(
            gpui::point(gpui::px(12.), gpui::px(12.)),
            Default::default(),
        );
        cx.update(|w, app| w.draw(app).clear(app));
        cx.update(|_, app| assert!(view.read(app).picker.open));
        cx.simulate_input("def");
        cx.update(|_, app| assert_eq!(view.read(app).picker.rows(), vec![(1, "Default")]));
        cx.simulate_keystrokes("enter");
        cx.update(|_, app| {
            let v = view.read(app);
            assert_eq!(v.selected().unwrap().id, "Default");
            assert!(!v.picker.open)
        })
    }
}

#[cfg(test)]
mod segments {
    use super::{Segment, SegmentStyle, segmented};
    use gpui::{Context, IntoElement, Render, Window};

    struct View(usize);
    impl Render for View {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            segmented(
                "pills",
                "Pills",
                ["One", "Two", "Three"].map(Segment::from).into(),
                self.0,
                SegmentStyle::Chat,
                crate::theme::LIGHT,
                cx.processor(|v, i, _, cx| {
                    v.0 = i;
                    cx.notify()
                }),
            )
        }
    }

    #[gpui::test]
    fn a_click_and_the_arrows_pick(cx: &mut gpui::TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| View(2));
        cx.update(|w, app| w.draw(app).clear(app));
        cx.simulate_click(
            gpui::point(gpui::px(12.), gpui::px(12.)),
            Default::default(),
        );
        cx.update(|_, app| assert_eq!(view.read(app).0, 0));
        // The click left focus on the first pill.
        cx.update(|w, app| w.draw(app).clear(app));
        cx.simulate_keystrokes("right");
        cx.update(|_, app| assert_eq!(view.read(app).0, 1));
    }
}
