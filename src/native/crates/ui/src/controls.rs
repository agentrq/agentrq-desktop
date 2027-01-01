// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Interactive specimens. The grid positions belong to the comparison sheet.
//! Keep control styling, activation and popup geometry independent of it.
use crate::scale::px;
use crate::{
    icons::*,
    picker::{Picker, Rect, place, rect},
    theme::*,
};
use gpui::{
    BoxShadow, Context, Div, FocusHandle, MouseButton, Role, ScrollHandle, Stateful, Toggled,
    Window, div, prelude::*, rgb, rgba, size,
};
use std::time::Instant;

pub mod input;
use input::Field;

const CHECK: &str = r#"<path stroke-width="2.5" d="M5 13l4 4L19 7"/>"#;
const WAIT: &str = WAITING_ICON;
const BUTTONS: [&str; 11] = [
    "Save", "Edit", "Cancel", "Actions", "Delete", "Deny", "Send", "Later", "Deny", "Open", "Close",
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Button(usize),
    Check,
    Switch,
    Help,
    Tab(bool),
    Sidebar,
    Picker,
    Wait,
}

pub struct Controls {
    preview: bool,
    dark: bool,
    state: String,
    panel: String,
    last: Option<Action>,
    checked: bool,
    on: bool,
    files: bool,
    fields: [gpui::Entity<Field>; 4],
    picker: Picker,
    trigger: FocusHandle,
    tabs: [FocusHandle; 2],
    list: ScrollHandle,
    blockers: Vec<String>,
    wait_open: bool,
    wait_search: FocusHandle,
    wait_choices: Picker,
    wait_results: ScrollHandle,
    thumb_drag: Option<(gpui::Pixels, gpui::Pixels)>,
    hover_row: bool,
    hover_tool: bool,
    started: Option<Instant>,
}
fn at(x: f32, y: f32) -> Div {
    div().absolute().left(px(x)).top(px(y))
}
fn center() -> Div {
    div().flex().items_center().justify_center()
}
fn toggle(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}
fn ring(p: Palette) -> Vec<BoxShadow> {
    vec![BoxShadow::new(px(0.), px(0.), rgba(p.ring).into()).spread_radius(px(2.))]
}
fn track_text(
    label: &str,
    weight: u16,
    font_size: f32,
    line: f32,
    tracking: f32,
    color: u32,
    window: &Window,
) -> Div {
    let font = face(false, weight);
    let run = gpui::TextRun {
        len: label.len(),
        font: font.clone(),
        color: rgb(color).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped =
        window
            .text_system()
            .shape_line(label.to_owned().into(), px(font_size), &[run], None);
    let spacing = font_size * tracking;
    div()
        .relative()
        .font(font)
        .text_size(px(font_size))
        .line_height(px(line))
        .text_color(rgb(color))
        .w(shaped.width + px(spacing * label.chars().count() as f32))
        .h(px(line))
        .children(label.char_indices().enumerate().map(|(i, (byte, c))| {
            div()
                .absolute()
                .left(shaped.x_for_index(byte) + px(spacing * i as f32))
                .child(c.to_string())
        }))
}

impl Controls {
    pub fn new(
        preview: bool,
        dark: bool,
        state: &str,
        panel: &str,
        cx: &mut Context<Self>,
    ) -> Self {
        let selected = state == "selected";
        let mut picker = Picker::default();
        picker.items = (1..=12)
            .map(|i| {
                if i == 2 {
                    "A very long workspace name that must truncate".into()
                } else {
                    format!("Workspace {i}")
                }
            })
            .collect();
        picker.extra.push("Blocked".into());
        if matches!(panel, "picker" | "tool") && !matches!(state, "disabled" | "selected") {
            picker.show()
        }
        Self {
            preview,
            dark,
            state: state.into(),
            panel: panel.into(),
            last: None,
            checked: selected,
            on: selected,
            files: selected,
            fields: std::array::from_fn(|i| cx.new(|cx| Field::new(i, state, dark, cx))),
            picker,
            trigger: cx.focus_handle().tab_stop(true),
            tabs: std::array::from_fn(|_| cx.focus_handle()),
            list: ScrollHandle::new(),
            blockers: (1..=20).map(|i| format!("Task {i}")).collect(),
            wait_open: panel == "wait",
            wait_search: cx.focus_handle().tab_stop(true),
            wait_choices: Picker::default(),
            wait_results: ScrollHandle::new(),
            thumb_drag: None,
            hover_row: false,
            // The default open comparison leaves the pointer over the trigger.
            hover_tool: panel == "tool" && state == "default",
            started: (state == "live").then(Instant::now),
        }
    }

    fn palette(&self) -> Palette {
        if self.dark { DARK } else { LIGHT }
    }
    fn activate(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        self.last = Some(action);
        match action {
            Action::Check => self.checked = !self.checked,
            Action::Switch => self.on = !self.on,
            Action::Tab(files) => {
                self.files = files;
                window.focus(&self.tabs[files as usize], cx)
            }
            Action::Picker => {
                if self.picker.open {
                    self.picker.open = false
                } else {
                    self.picker.show();
                    self.reveal()
                }
            }
            Action::Wait => {
                self.wait_open = !self.wait_open;
                if self.wait_open && self.blockers.len() < 20 {
                    self.search_tasks(window, cx)
                }
            }
            _ => {}
        }
        cx.notify();
    }

    fn control(
        &self,
        action: Action,
        role: Role,
        name: &'static str,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let p = self.palette();
        let el = center()
            .id(gpui::SharedString::from(format!("{action:?}")))
            .role(role)
            .aria_label(name);
        if self.state == "disabled" && !matches!(action, Action::Help | Action::Sidebar)
            || self.state == "loading" && matches!(action, Action::Button(_))
        {
            let opacity = if matches!(action, Action::Button(_))
                || (action == Action::Picker && self.panel == "tool")
            {
                1.
            } else {
                0.5
            };
            return el
                .opacity(opacity)
                .aria_description(if self.state == "loading" {
                    "Saving"
                } else {
                    "Disabled"
                });
        }
        let el = match action {
            Action::Picker | Action::Wait => el.track_focus(&self.trigger).tab_stop(true),
            // With an explicit handle GPUI ignores the element's tab_stop.
            // A radio group contributes only its currently selected member.
            Action::Tab(value) => el.track_focus(
                &self.tabs[value as usize]
                    .clone()
                    .tab_stop(self.files == value),
            ),
            _ => el.focusable().tab_stop(true),
        };
        el.cursor_pointer()
            .focus_visible(move |s| s.shadow(ring(p)))
            .on_click(cx.listener(move |this, ev, w, cx| {
                if let gpui::ClickEvent::Keyboard(k) = ev {
                    match (action, k.button) {
                        (Action::Check | Action::Tab(_), gpui::KeyboardButton::Enter)
                        | (Action::Help, gpui::KeyboardButton::Space) => return,
                        _ => {}
                    }
                }
                this.activate(action, w, cx)
            }))
    }

    fn button(&self, i: usize, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        let dark = self.dark;
        let coarse = self.state == "touch" && i < 6;
        let chat = (6..=8).contains(&i);
        let compact = i >= 9;
        let scale = window.scale_factor();
        let border = scale.floor() / scale;
        let height = if coarse {
            44.
        } else {
            (if chat {
                23.
            } else if compact {
                34.
            } else {
                36.
            }) + border * 2.
        };
        let edge = if dark { p.rail } else { p.line };
        let faint = if dark { 0x27272a } else { 0xf3f4f6 };
        let strong = if dark { 0x18181b } else { 0xffffff };
        let (bg, ink, line, hover) = match i {
            0 | 6 => (p.accent, strong, p.accent, p.accent),
            2 => (
                p.stage,
                if dark { 0xd4d4d8 } else { 0x4a5565 },
                p.stage,
                faint,
            ),
            4 => (0xe7000b, 0xffffff, 0xe7000b, 0xc10007),
            5 | 8 => {
                if dark {
                    (p.stage, 0xff6467, 0x4d181e, 0x2f1a20)
                } else {
                    (p.stage, 0xe7000b, 0xffc9c9, 0xfef2f2)
                }
            }
            7 | 10 => (
                p.stage,
                if i == 7 { p.ink } else { p.button },
                p.rail,
                if i == 7 { p.stage } else { faint },
            ),
            9 => (
                p.accent,
                if dark { 0 } else { 0xffffff },
                p.accent,
                if dark { 0xf3f4f6 } else { 0x1e2939 },
            ),
            _ => (p.stage, p.button, edge, p.hover),
        };
        // CSS composites the entire disabled button once. Fading GPUI’s
        // individual layers also darkens the label and the border.
        let fade = if matches!(self.state.as_str(), "disabled" | "loading") && !matches!(i, 6 | 7) {
            0.3
        } else if i == 0 && matches!(self.state.as_str(), "hover" | "pressed") {
            0.9
        } else {
            1.
        };
        let mix = |color| {
            let c = rgb(p.stage).blend(rgb(color).alpha(fade));
            let byte = |v: f32| (v * 255.).round() as u32;
            byte(c.r) << 16 | byte(c.g) << 8 | byte(c.b)
        };
        let (bg, ink, line) = (mix(bg), mix(ink), mix(line));
        let name = BUTTONS[i];
        let mut el = self
            .control(Action::Button(i), Role::Button, name, cx)
            .w(px(if i == 3 { height } else { 132. }))
            .h(px(height))
            .rounded(px(4.))
            .bg(rgb(bg))
            .border(px(border))
            .border_color(rgb(line));
        let hot = if line == bg && i != 2 {
            hover
        } else if i == 7 {
            p.muted
        } else {
            line
        };
        if !matches!(self.state.as_str(), "loading" | "disabled") {
            el = el.hover(move |s| {
                s.bg(rgb(hover))
                    .border_color(rgb(hot))
                    .opacity(if i == 0 || i == 6 { 0.9 } else { 1. })
            });
        }
        if i == 0 {
            if self.state == "focus" {
                el = el.shadow(ring(p))
            }
        }
        let label = if self.state == "loading" {
            "Saving…"
        } else {
            name
        };
        if i == 3 {
            el.child(icon(MENU, 20., ink))
        } else if compact {
            el.font(face(false, 600))
                .text_size(px(10.))
                .line_height(px(18.))
                .text_color(rgb(ink))
                .child(label)
        } else {
            el.child(track_text(
                &label.to_uppercase(),
                if chat { 700 } else { 900 },
                if chat { 10. } else { 11. },
                if chat { 15. } else { 20. },
                0.1,
                ink,
                window,
            ))
        }
    }

    fn toggle(&self, cx: &Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        let (bg, border, knob) = match (self.dark, self.on) {
            (_, true) => (
                if self.dark { p.accent } else { p.ink },
                if self.dark { p.accent } else { p.ink },
                p.stage,
            ),
            (true, false) => (p.rail, p.idle, p.quiet),
            (false, false) => (p.line, p.rail, p.stage),
        };
        self.control(Action::Switch, Role::Switch, "Notifications", cx)
            .aria_toggled(toggle(self.on))
            .relative()
            .w(px(44.))
            .h(px(24.))
            .rounded_full()
            .border_1()
            .bg(rgb(bg))
            .border_color(rgb(border))
            .child(
                at(if self.on { 23. } else { 3. }, 3.)
                    .size(px(16.))
                    .rounded_full()
                    .bg(rgb(knob)),
            )
    }

    fn segments(&self, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        div()
            .id("segments")
            .role(Role::RadioGroup)
            .aria_label("View")
            .flex()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(if self.dark { 0x333338 } else { p.line }))
            .bg(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
            .children(["Chat", "Files"].into_iter().enumerate().map(|(i, name)| {
                let selected = self.files == (i == 1);
                self.control(Action::Tab(i == 1), Role::RadioButton, name, cx)
                    .aria_toggled(toggle(selected))
                    .rounded(px(6.))
                    .h(px(23.))
                    .px(px(10.))
                    .when(selected, |e| {
                        e.bg(rgb(if self.dark { p.rail } else { p.stage }))
                            .shadow(crate::theme::shadow_sm())
                    })
                    .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, w, cx| {
                        if matches!(ev.keystroke.key.as_str(), "right" | "down" | "left" | "up") {
                            this.activate(Action::Tab(!this.files), w, cx)
                        }
                    }))
                    .child(track_text(
                        &name.to_uppercase(),
                        700,
                        10.,
                        15.,
                        0.1,
                        if selected { p.accent } else { p.quiet },
                        window,
                    ))
            }))
    }

    fn sidebar(&self, width: f32, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let reduced = cx.reduce_motion() || self.state == "reduce";
        let mut glyphs = at(16., 576.).flex().gap(px(10.));
        for path in [AGENT, PERSON, AGENT] {
            glyphs = glyphs.child(icon(path, 14., p.ink))
        }
        for (i, tone) in TONES.into_iter().enumerate() {
            glyphs = glyphs.child(
                div()
                    .id(("status", i))
                    .role(Role::Image)
                    .aria_label(tone.label())
                    .child(match (tone, self.started.is_some() && !reduced) {
                        (crate::theme::Tone::Ongoing, true) => {
                            crate::motion::spin(mark(tone, p, 0, false))
                        }
                        (crate::theme::Tone::Stalled, true) => {
                            crate::motion::pulse(mark(tone, p, 0, false), 2000, 0.5)
                        }
                        _ => mark(tone, p, 0, reduced).into(),
                    }),
            );
        }
        let visible = metrics(width, false, self.hover_row, false).menu_visible;
        let menu = self
            .control(Action::Sidebar, Role::Button, "Task actions", cx)
            .absolute()
            .top(px(5.))
            .right(px(4.))
            .size(px(18.))
            .rounded(px(4.))
            .opacity(if visible { 1. } else { 0. })
            .focus(|s| s.opacity(1.))
            .hover(|s| s.bg(rgba(p.menu_hover)).opacity(1.))
            .child(icon(
                MENU,
                14.,
                if self.hover_row { p.ink } else { p.muted },
            ));
        at(0., 0.).child(glyphs).child(
            at(16., 604.)
                .id("row")
                .w(px(260.))
                .h(px(28.))
                .on_hover(cx.listener(|this, hover, _, cx| {
                    this.hover_row = *hover;
                    cx.notify()
                }))
                .child(menu),
        )
    }

    fn form(&self, window: &Window, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let error = self.state == "error";
        let mut grid = div().size_full();
        for i in 0..BUTTONS.len() {
            grid = grid.child(
                at(16. + (i % 2) as f32 * 144., 12. + (i / 2) as f32 * 48.)
                    .child(self.button(i, window, cx)),
            );
        }
        grid = grid.child(
            at(16., 302.)
                .font(face(false, 700))
                .text_color(rgb(if self.dark { 0xe4e4e7 } else { p.button }))
                .child("Workspace")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, w, cx| {
                        this.fields[0].update(cx, |field, cx| field.focus(w, cx))
                    }),
                ),
        );
        for (i, field) in self.fields.iter().enumerate() {
            grid = grid.child(
                at(16. + (i % 2) as f32 * 144., 324. + (i / 2) as f32 * 52.).child(field.clone()),
            );
        }
        let helper = at(16., 422.)
            .font(face(false, if error { 700 } else { 500 }))
            .text_size(px(11.))
            .line_height(px(16.5))
            .text_color(rgb(if !error {
                p.quiet
            } else if self.dark {
                0xff6467
            } else {
                0xe7000b
            }))
            .child(if error { "Required" } else { "Choose a name" });
        let check = self
            .control(Action::Check, Role::CheckBox, "Remember", cx)
            .size(px(16.))
            .rounded(px(3.))
            .border_1()
            .border_color(rgb(p.muted))
            .aria_toggled(toggle(self.checked))
            .when(self.checked, |el| {
                el.bg(rgb(0x3584e4)).child(icon(CHECK, 14., 0xffffff))
            });
        grid = grid
            .child(helper)
            .child(at(16., 452.).child(check))
            .child(at(52., 448.).child(self.toggle(cx)))
            .child(
                at(116., 452.).child(
                    self.control(Action::Help, Role::Link, "Help", cx)
                        .underline()
                        .child("Help"),
                ),
            )
            .child(at(16., 484.).child(self.segments(window, cx)));
        for i in 0..2 {
            let (fill, ink) = if i == 1 {
                (rgb(0xfb2c36), 0xffffff)
            } else {
                (
                    p.wash_on(rgb(p.stage)),
                    if self.dark { 0xd4d4d8 } else { 0x4a5565 },
                )
            };
            grid = grid.child(
                at(170. + i as f32 * 30., 452.).child(
                    center()
                        .rounded_full()
                        .min_w(px(16.))
                        .h(px(16.))
                        .px(px(4.))
                        .bg(fill)
                        .text_color(rgb(ink))
                        .font(face(false, 700))
                        .text_size(px(9.))
                        .line_height(px(9.))
                        .child("3"),
                ),
            );
        }
        for (i, (d, fs, name)) in [(14., 7., "?"), (16., 8., "S"), (24., 10., "A")]
            .into_iter()
            .enumerate()
        {
            grid = grid.child(
                at(230. + 24. * i as f32, 460. - d / 2.).child(
                    center()
                        .rounded_full()
                        .size(px(d))
                        .bg(rgb(if self.dark { p.rail } else { p.line }))
                        .text_color(rgb(if self.dark { 0xe4e4e7 } else { 0x4a5565 }))
                        .font(face(false, 600))
                        .text_size(px(fs))
                        .line_height(px(fs))
                        .child(name),
                ),
            );
        }
        grid
    }
}

mod menus;

impl Render for Controls {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let stage = div()
            .relative()
            .size_full()
            .bg(rgb(p.stage))
            .font(face(false, 400))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(rgb(p.ink))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.thumb_drag = None),
            )
            .on_scroll(cx.listener(|_, _, w, cx| {
                cx.notify();
                let view = cx.entity().downgrade();
                w.on_next_frame(move |_, cx| {
                    let _ = view.update(cx, |_, cx| cx.notify());
                });
            }))
            .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, w, cx| {
                if ev.keystroke.key == "escape" && this.wait_open {
                    this.wait_open = false;
                    w.focus(&this.trigger, cx);
                    cx.stop_propagation();
                    cx.notify()
                }
            }));
        match self.panel.as_str() {
            "wait" => stage.child(self.wait(w, cx)),
            "tool" => stage.child(self.picker(true, w, cx)),
            _ => stage
                .child(self.form(w, cx))
                .child(self.picker(false, w, cx))
                .when(self.preview, |el| {
                    el.child(self.sidebar(w.viewport_size().width.into(), cx))
                }),
        }
    }
}

#[cfg(test)]
mod tests;
