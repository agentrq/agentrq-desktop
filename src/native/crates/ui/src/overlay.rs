// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Mount an Overlay as the last child of a window-sized root. Drop it on Outcome.
use crate::{motion, scale::px};

/// Animate the surface itself. The backdrop and focus scope cover the
/// window from the opening click, even while the card is transparent.
pub fn dialog(card: Stateful<Div>) -> impl IntoElement {
    card.with_animation("modal-rise", motion::MODAL.animation(), |d, t| {
        d.relative()
            .top(motion::slide(12., t))
            .w(relative(motion::mix(0.96, 1., t)))
    })
}

pub fn menu(card: Stateful<Div>, width: Pixels) -> impl IntoElement {
    card.with_animation("menu-show", motion::MENU.animation(), move |d, t| {
        d.relative()
            .top(motion::slide(4., t))
            .w(motion::zoom(width, 0.95, t))
            .opacity(t)
    })
}

pub fn fade<E: IntoElement + Styled + 'static>(el: E) -> impl IntoElement {
    el.with_animation("modal-fade", motion::FADE.animation(), |d, t| d.opacity(t))
}

use crate::{
    Next, Previous,
    editor::{Editor, EditorEvent, Mode},
    picker::{Rect, place},
    rows::{button, text},
    theme::Palette,
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Menu(Rect),
    Palette,
    Dialog,
    Drawer,
    Confirm,
    Permission,
}
pub struct Options {
    pub kind: Kind,
    pub title: String,
    pub description: String,
    pub content: Option<AnyView>,
    /// In display order. For a prompt put the safe cancellation action first.
    pub actions: Vec<String>,
}
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Dismissed,
    Chosen(usize),
}
impl EventEmitter<Outcome> for Overlay {}
pub struct Overlay {
    options: Options,
    p: Palette,
    root: FocusHandle,
    previous: Option<FocusHandle>,
    query: Option<Entity<Editor>>,
    matches: Vec<usize>,
    icons: Vec<Option<&'static str>>,
    dots: Vec<(u32, &'static str)>,
    active: usize,
    scroll: ListState,
}

fn filter(items: &[String], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    items
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.to_lowercase().contains(&q).then_some(i))
        .collect()
}
impl Overlay {
    pub fn open(options: Options, p: Palette, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let root = cx.focus_handle();
        let previous = w.focused(cx);
        let matches: Vec<_> = (0..options.actions.len()).collect();
        let query = if options.kind == Kind::Palette {
            let field = cx.new(|cx| {
                let mut field = Editor::new(Mode::Field, options.title.clone(), p, cx);
                field.placeholder = Some(match options.title.as_str() {
                    "New task in workspace" => "New task in which workspace?",
                    "Switch workspace" => "Search workspaces by name",
                    "Application menu" => "Search commands",
                    "Find a task by title or ID" => "Task ID, or part of a recent title",
                    _ => "Search",
                });
                field
            });
            cx.subscribe_in(&field, w, |this, field, event, w, cx| match event {
                EditorEvent::Changed => {
                    this.matches = filter(&this.options.actions, field.read(cx).value());
                    this.active = 0;
                    this.scroll.reset(this.matches.len());
                    cx.notify()
                }
                EditorEvent::Submit(_) => this.accept(w, cx),
                _ => {}
            })
            .detach();
            w.focus(&field.focus_handle(cx), cx);
            Some(field)
        } else {
            w.focus(&root, cx);
            None
        };
        Self {
            root,
            previous,
            scroll: ListState::new(matches.len(), ListAlignment::Top, px(42.)),
            matches,
            icons: Vec::new(),
            dots: Vec::new(),
            query,
            p,
            options,
            active: 0,
        }
    }
    /// The original action index stays stable when the palette is filtered.
    pub fn with_icons(mut self, icons: impl Iterator<Item = Option<&'static str>>) -> Self {
        self.icons = icons.collect();
        self
    }
    pub fn search_field(&self) -> Option<&Entity<Editor>> {
        self.query.as_ref()
    }
    /// Results ranked by the caller, including hits in fields not in the label.
    pub fn results(&mut self, actions: Vec<String>, empty: String, cx: &mut Context<Self>) {
        self.options.actions = actions;
        self.options.description = empty;
        self.matches = (0..self.options.actions.len()).collect();
        self.active = 0;
        self.scroll.reset(self.matches.len());
        cx.notify();
    }
    /// Include context rows without selecting them ahead of the first hit.
    pub fn grouped_results(
        &mut self,
        labels: Vec<String>,
        empty: String,
        first: usize,
        dots: Vec<(u32, &'static str)>,
        icons: Vec<Option<&'static str>>,
        cx: &mut Context<Self>,
    ) {
        self.results(labels, empty, cx);
        self.dots = dots;
        self.icons = icons;
        self.active = first.min(self.matches.len().saturating_sub(1));
    }
    /// Keep selection and scroll stable while more matches arrive.
    pub fn append(&mut self, actions: Vec<String>, cx: &mut Context<Self>) {
        let Some(query) = &self.query else { return };
        let start = self.options.actions.len();
        let old = self.matches.len();
        self.matches.extend(
            filter(&actions, query.read(cx).value())
                .into_iter()
                .map(|i| start + i),
        );
        self.options.actions.extend(actions);
        if old != self.matches.len() {
            self.scroll.splice(old..old, self.matches.len() - old);
            cx.notify();
        }
    }
    fn close(&self, outcome: Outcome, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(handle) = &self.previous {
            w.focus(handle, cx)
        }
        cx.emit(outcome)
    }
    fn accept(&self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = self.matches.get(self.active) {
            self.close(Outcome::Chosen(*i), w, cx)
        }
    }
    fn step(&mut self, back: bool, w: &mut Window, cx: &mut Context<Self>) {
        let n = self.matches.len();
        if n > 0 {
            self.active = if back {
                (self.active + n - 1) % n
            } else {
                (self.active + 1) % n
            };
            self.scroll.scroll_to_reveal_item(self.active);
            cx.notify()
        }
        if let Some(q) = &self.query {
            w.focus(&q.focus_handle(cx), cx)
        } else {
            w.focus(&self.root, cx)
        }
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let mods = e.keystroke.modifiers;
        if mods.control || mods.platform || mods.alt {
            return;
        }
        match e.keystroke.key.as_str() {
            "tab" => self.tab(mods.shift, w, cx),
            "home" | "end" if self.query.is_none() && !self.matches.is_empty() => {
                self.active = if e.keystroke.key == "home" {
                    0
                } else {
                    self.matches.len() - 1
                };
                self.scroll.scroll_to_reveal_item(self.active);
                cx.notify();
            }
            "escape" => self.close(Outcome::Dismissed, w, cx),
            "up" | "left" => self.step(true, w, cx),
            "down" | "right" => self.step(false, w, cx),
            "enter" | "space" if self.root.is_focused(w) => self.accept(w, cx),
            _ => return,
        }
        w.prevent_default();
        cx.stop_propagation()
    }
    fn tab(&mut self, back: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.options.content.is_some() {
            if back {
                w.focus_prev(cx)
            } else {
                w.focus_next(cx)
            }
            if !self.root.contains_focused(w, cx) {
                w.focus(&self.root, cx)
            }
        } else {
            self.step(back, w, cx)
        }
        cx.stop_propagation()
    }
}
impl Render for Overlay {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        let kind = self.options.kind;
        let menu = matches!(kind, Kind::Menu(_));
        let palette = kind == Kind::Palette;
        let vertical = menu || palette;
        let viewport = w.viewport_size();
        let mut backdrop = div()
            .absolute()
            .inset_0()
            .occlude()
            .track_focus(&self.root)
            .on_key_down(cx.listener(Self::key))
            .on_action(cx.listener(|v, _: &Next, w, cx| v.tab(false, w, cx)))
            .on_action(cx.listener(|v, _: &Previous, w, cx| v.tab(true, w, cx)))
            .flex()
            .justify_center()
            .items_center()
            .child(div().absolute().inset_0().on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, _, w, cx| {
                    cx.stop_propagation();
                    v.close(Outcome::Dismissed, w, cx)
                }),
            ));
        if !menu {
            backdrop = backdrop.bg(rgba(0x10182899))
        }
        let mut card = div()
            .id("overlay")
            .occlude()
            .role(if menu { Role::Menu } else { Role::Dialog })
            .aria_label(self.options.title.clone())
            .aria_description(self.options.description.clone())
            .bg(rgb(p.stage))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(if menu {
                8.
            } else if palette {
                12.
            } else {
                4.
            }))
            .shadow(crate::theme::shadow_2xl())
            .flex()
            .flex_col()
            .max_h((viewport.height - px(32.)).max(px(1.)))
            .overflow_y_scroll();
        let mut placement = None;
        card = match kind {
            Kind::Menu(anchor) => {
                let area = place(
                    anchor,
                    Bounds::new(point(px(0.), px(0.)), viewport),
                    size(px(220.), px(10. + 32. * self.matches.len() as f32)),
                    None,
                    false,
                );
                placement = Some(area);
                card.absolute()
                    .left(area.left())
                    .top(area.top())
                    .w(area.size.width)
                    .max_h(area.size.height)
            }
            Kind::Drawer => card
                .absolute()
                .right_0()
                .top_0()
                .w(px(420.))
                .max_w_full()
                .h_full()
                .max_h_full(),
            Kind::Palette => card
                .absolute()
                .top(viewport.height * 0.12)
                .w((viewport.width * 0.92).min(px(576.)))
                .max_h(viewport.height * 0.8),
            _ => card.w((viewport.width - px(32.)).max(px(0.)).min(px(448.))),
        };
        let empty = if palette && !self.options.description.is_empty() {
            self.options.description.clone()
        } else {
            "No results".into()
        };
        if let Some(query) = &self.query {
            // No total: it grows while results are still being read, and each
            // change would read the same selection out again. The options
            // carry their own place in the set.
            let status = self
                .matches
                .get(self.active)
                .map_or(empty.clone(), |&i| self.options.actions[i].clone());
            card = card
                .child(crate::rows::status_message("selection", status, false))
                .child(div().p(px(12.)).child(query.clone()))
        } else if !menu {
            card = card
                .child(
                    div()
                        .flex()
                        .items_center()
                        .px(px(20.))
                        .py(px(16.))
                        .border_b_1()
                        .border_color(rgb(p.line))
                        .child(
                            text(self.options.title.clone(), 15., 22., p.ink)
                                .font_weight(FontWeight::SEMIBOLD)
                                .flex_1(),
                        )
                        .child(
                            button(
                                "close",
                                "Close",
                                p,
                                cx.listener(|v, _, w, cx| v.close(Outcome::Dismissed, w, cx)),
                            )
                            .size(px(24.))
                            .justify_center()
                            .child(text("×", 18., 22., p.quiet)),
                        ),
                )
                .child(text(self.options.description.clone(), 13., 20., p.button).p(px(20.)))
                .children(self.options.content.clone())
        }
        let mut actions = div()
            .id("options")
            .flex()
            .when(vertical, |d| d.flex_col().py(px(4.)).max_h(px(320.)))
            .when(!vertical, |d| {
                d.flex_wrap().justify_end().gap(px(8.)).p(px(16.))
            });
        if palette && self.matches.is_empty() {
            actions = actions.child(text(empty, 12., 16., p.quiet).p(px(16.)))
        }
        let action = move |this: &mut Self, pos: usize, _: &mut Window, cx: &mut Context<Self>| {
            let i = this.matches[pos];
            let label = this.options.actions[i].clone();
            let selected = pos == this.active;
            button(
                i,
                label.clone(),
                p,
                cx.listener(move |v, _, w, cx| v.close(Outcome::Chosen(i), w, cx)),
            )
            .role(if menu { Role::MenuItem } else { Role::Button })
            .aria_selected(selected)
            .aria_position_in_set(pos + 1)
            .aria_size_of_set(this.matches.len())
            .when(selected && this.query.is_none(), |d| {
                d.aria_active_descendant()
            })
            .flex_none()
            .px(px(12.))
            .h(px(if palette { 42. } else { 32. }))
            .when(vertical, |d| d.w_full())
            .when(!vertical, |d| {
                d.border_1()
                    .border_color(rgb(if selected { p.ink } else { p.line }))
            })
            .when(selected, |d| d.bg(p.wash_on(rgb(p.stage))))
            .when_some(this.dots.get(i).copied(), |d, (color, status)| {
                d.aria_description(status)
                    .gap(px(8.))
                    .when(this.icons.get(i).is_some_and(Option::is_some), |d| {
                        d.pl(px(40.))
                    })
                    .child(
                        div()
                            .id(("status", i))
                            .size(px(6.))
                            .rounded_full()
                            .bg(rgb(color))
                            .tooltip(move |_, cx| cx.new(|_| Tooltip(status.into())).into()),
                    )
            })
            .when_some(this.icons.get(i).copied().flatten(), |d, svg| {
                d.gap(px(12.)).child(crate::icons::icon(svg, 16., p.muted))
            })
            .child(
                text(label, if menu { 11. } else { 13. }, 16., p.ink)
                    .font_weight(FontWeight::MEDIUM)
                    .truncate(),
            )
            .into_any_element()
        };
        if vertical && !self.matches.is_empty() {
            let height = if palette { 42. } else { 32. };
            actions = actions.child(
                list(self.scroll.clone(), cx.processor(action))
                    .w_full()
                    .h(px((height * self.matches.len() as f32).min(312.))),
            );
        } else {
            for pos in 0..self.matches.len() {
                actions = actions.child(action(self, pos, w, cx));
            }
        }
        let card = card.child(actions);
        match kind {
            Kind::Menu(_) => {
                let area = placement.unwrap();
                backdrop
                    .child(
                        card.with_animation("menu", motion::MENU.animation(), move |d, t| {
                            d.opacity(t)
                                .top(area.top() + motion::slide(4., t))
                                .w(motion::zoom(area.size.width, 0.95, t))
                        }),
                    )
                    .into_any_element()
            }
            Kind::Palette => backdrop
                .child(card)
                .with_animation("palette-show", motion::PALETTE.animation(), |d, t| {
                    d.opacity(t)
                })
                .into_any_element(),
            Kind::Drawer => fade(backdrop.child(card.with_animation(
                "drawer",
                motion::PANEL.animation(),
                |d, t| d.right(-motion::slide(420., t)),
            )))
            .into_any_element(),
            _ => {
                let width = (viewport.width - px(32.)).max(px(0.)).min(px(448.));
                fade(backdrop.child(card.with_animation(
                    "rise",
                    motion::MODAL.animation(),
                    move |d, t| {
                        d.relative()
                            .top(motion::slide(12., t))
                            .w(motion::zoom(width, 0.96, t))
                    },
                )))
                .into_any_element()
            }
        }
    }
}

pub struct Tooltip(pub String);
impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("tooltip")
            .role(Role::Tooltip)
            .aria_label(self.0.clone())
            .bg(rgb(0x101828))
            .rounded(px(4.))
            .px(px(8.))
            .py(px(4.))
            .child(text(self.0.clone(), 11., 16., 0xffffff))
            .with_animation("tip-in", motion::MENU.animation(), |d, t| d.opacity(t))
    }
}
pub fn toast(
    label: &str,
    w: &Window,
    p: Palette,
    dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let narrow = w.viewport_size().width <= px(640.);
    let margin = px(if narrow { 12. } else { 24. });
    div()
        .absolute()
        .bottom(margin)
        .right(margin)
        .id("toast")
        .role(Role::Status)
        .aria_label(label.to_owned())
        .w(if narrow {
            (w.viewport_size().width - margin * 2.).max(px(0.))
        } else {
            px(400.)
        })
        .bg(rgb(0xffffff))
        .border_1()
        .border_color(rgb(0xe8e6dc))
        .rounded(px(8.))
        .shadow(crate::theme::shadow_md())
        .px(px(14.))
        .py(px(12.))
        .flex()
        .items_center()
        .child(text(label.to_owned(), 13., 20., 0x131314).flex_1())
        .child(button("dismiss", "Dismiss", p, dismiss).child(text("×", 16., 20., 0x131314)))
        .with_animation("toast-in", motion::PANEL.animation(), move |d, t| {
            d.opacity(t).bottom(margin - motion::slide(12., t))
        })
}

#[cfg(test)]
mod tests {
    use super::{Kind, Options, Overlay, filter};
    #[gpui::test]
    fn palette_navigation(cx: &mut gpui::TestAppContext) {
        let (view, cx) = cx.add_window_view(|w, cx| {
            Overlay::open(
                Options {
                    kind: Kind::Palette,
                    title: "Find".into(),
                    description: String::new(),
                    content: None,
                    actions: vec!["Red".into(), "Blue".into(), "Green".into()],
                },
                crate::theme::LIGHT,
                w,
                cx,
            )
        });
        cx.update(|w, app| {
            view.update(app, |v, cx| {
                let query = v.search_field().unwrap().read(cx);
                assert_eq!(query.value(), "");
                assert_eq!(query.placeholder, Some("Search"));
                assert_eq!(filter(&v.options.actions, " Re "), vec![0, 2]);
                v.step(true, w, cx);
                assert_eq!(v.active, 2);
                v.step(false, w, cx);
                assert_eq!(v.active, 0);
                v.matches.clear();
                v.step(false, w, cx);
                v.accept(w, cx)
            })
        })
    }
}
