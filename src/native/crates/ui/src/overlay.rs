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

/// Ordinary popovers are already placed at their final bounds.
pub fn menu(card: Stateful<Div>, width: Pixels) -> Stateful<Div> {
    card.w(width)
}

/// Only the sidebar account popover has a transition.
pub fn account_menu(card: Stateful<Div>, width: Pixels, exit: Option<f32>) -> AnyElement {
    if let Some(t) = exit {
        return card
            .relative()
            .top(motion::slide(4., t))
            .w(motion::zoom(width, 0.95, t))
            .opacity(t)
            .child(div().absolute().inset_0().occlude())
            .into_any_element();
    }
    card.with_animation("menu-show", motion::ACCOUNT_IN.animation(), move |d, t| {
        d.relative()
            .top(motion::slide(4., t))
            .w(motion::zoom(width, 0.95, t))
            .opacity(t)
    })
    .into_any_element()
}

/// Fade in the supplied overlay content.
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
#[derive(Default)]
enum MenuStyle {
    #[default]
    Standard,
    Titled,
    Swatches {
        fills: Vec<u32>,
        checked: Option<usize>,
    },
}

impl MenuStyle {
    fn area(&self, anchor: Rect, viewport: Size<Pixels>, count: usize) -> Rect {
        let window = Bounds::new(point(px(0.), px(0.)), viewport);
        let (width, height) = match self {
            Self::Standard => {
                return place(
                    anchor,
                    window,
                    size(px(220.), px(10. + 32. * count as f32)),
                    None,
                    false,
                );
            }
            Self::Titled => (224., (35.5 + count.max(1) as f32 * 28.).min(256.)),
            Self::Swatches { .. } => (12. + count as f32 * 26., 38.),
        };
        let mut area = place(anchor, window, size(px(width), px(height)), None, true);
        let above = anchor.top() - area.size.height - px(4.);
        let below = anchor.bottom() + px(4.);
        let fits_above = above >= px(8.);
        let fits_below = below + area.size.height <= viewport.height - px(8.);
        if fits_above && (!fits_below || matches!(self, Self::Swatches { .. })) {
            area.origin.y = above;
        } else if fits_below {
            area.origin.y = below;
        }
        area
    }
}

pub struct SearchResult {
    pub title: String,
    pub detail: String,
    pub status: String,
}

pub struct WorkspaceResult {
    pub label: String,
    pub dot: (u32, &'static str),
    pub running: bool,
    pub matched: bool,
    pub nested: bool,
    pub parent: Option<String>,
    pub current: bool,
}

const FOLDER: &str = r#"<path stroke-width="2" d="M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z"/>"#;
const WORKSPACE_HEIGHT: f32 = 39.5;

// Each list item is laid out on its own. Snap the edges of the whole
// sequence so the half pixel in the line height isn't lost on every row.
fn workspace_height(index: usize) -> Pixels {
    let height = px(WORKSPACE_HEIGHT);
    let top = height * index as f32;
    (top + height).round() - top.round()
}

fn workspace_row(
    item: Stateful<Div>,
    row: &WorkspaceResult,
    continues: bool,
    index: usize,
    p: Palette,
) -> Stateful<Div> {
    let (color, status) = row.dot;
    let height = workspace_height(index);
    let rail = || {
        div()
            .absolute()
            .left(px(18.))
            .border_l_2()
            .border_color(rgb(p.rail))
    };
    let marker = div()
        .id(("status", index))
        .flex_none()
        .size(px(6.))
        .rounded_full()
        .tooltip(crate::tooltip::title(status))
        .when_else(
            row.running,
            |d| d.child(motion::pulse_dot(6., color)),
            |d| d.bg(rgb(color)),
        )
        .when(color != p.rail && color != p.idle, |d| {
            d.shadow(vec![
                BoxShadow::new(px(0.), px(0.), rgba((color << 8) | 0x66).into())
                    .blur_radius(px(8.)),
            ])
        });
    item.relative()
        .aria_description(status)
        .h(height)
        .pl(px(if row.nested { 40. } else { 16. }))
        .pr(px(16.))
        .gap(px(12.))
        .when(continues, |d| {
            d.child(
                rail()
                    .top(if row.nested {
                        px(0.)
                    } else {
                        height * 0.5 + px(5.)
                    })
                    .bottom_0(),
            )
        })
        .when(row.nested, |d| {
            d.child(
                rail()
                    .top_0()
                    .h(relative(0.5))
                    .w(px(16.))
                    .border_b_2()
                    .rounded_bl(px(4.)),
            )
        })
        .child(marker)
        .when(row.nested, |d| {
            d.child(div().flex_none().ml(px(-6.)).child(crate::icons::icon(
                crate::icons::FORK,
                12.,
                p.muted,
            )))
        })
        .child(
            text(
                row.label.clone(),
                13.,
                19.5,
                if row.matched { p.ink } else { p.quiet },
            )
            .font_weight(FontWeight::MEDIUM)
            .min_w_0()
            .flex_1()
            .truncate(),
        )
        .when_some(row.parent.as_ref(), |d, name| {
            d.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .max_w(relative(0.4))
                    .min_w_0()
                    .child(crate::icons::icon(crate::icons::FORK, 12., p.muted))
                    .child(text(name.clone(), 10., 15., p.muted).truncate()),
            )
        })
        .when(row.current, |d| {
            d.child(
                crate::rows::tracked("CURRENT", 9., 0.9, p.muted, FontWeight::BLACK).flex_none(),
            )
        })
}

pub struct Overlay {
    exit_opacity: Option<f32>,
    workspaces: Option<(Vec<WorkspaceResult>, String)>,
    searching: bool,
    search_results: Option<(Vec<SearchResult>, String)>,
    menu_style: MenuStyle,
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
    /// Build a dialog, anchored menu or command palette and initialize focus.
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
                if matches!(
                    options.title.as_str(),
                    "Find a task by title or ID" | "Switch workspace" | "New task in workspace"
                ) {
                    field.inline = Some(crate::editor::Inline {
                        size: 14.,
                        line: 21.,
                        height: 21.,
                        weight: FontWeight::NORMAL,
                    });
                }
                field
            });
            cx.subscribe_in(&field, w, |this, field, event, w, cx| match event {
                EditorEvent::Changed => {
                    // Ranked pickers replace the rows and reset selection themselves.
                    if this.workspaces.is_some() || this.search_results.is_some() {
                        return;
                    }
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
            exit_opacity: None,
            searching: false,
            search_results: None,
            workspaces: None,
            menu_style: MenuStyle::Standard,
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
    /// Keep navigation independent from the checked value as the user arrows through colors.
    pub fn with_swatches(mut self, fills: Vec<u32>, checked: Option<usize>) -> Self {
        assert_eq!(fills.len(), self.options.actions.len());
        self.active = checked.filter(|i| *i < fills.len()).unwrap_or(0);
        self.menu_style = MenuStyle::Swatches { fills, checked };
        self
    }

    /// Show the title above the menu choices.
    pub fn with_menu_heading(mut self) -> Self {
        self.menu_style = MenuStyle::Titled;
        self
    }

    /// The original action index stays stable when the palette is filtered.
    pub fn with_icons(mut self, icons: impl Iterator<Item = Option<&'static str>>) -> Self {
        self.icons = icons.collect();
        self
    }
    /// Apply opacity inside the deferred layer after focus and actions have
    /// returned to the owner. This entity is discarded at the end of the fade.
    pub fn fade_out(&mut self, opacity: f32) {
        self.exit_opacity = Some(opacity);
    }

    /// Report whether this overlay is a searchable command palette.
    pub fn is_palette(&self) -> bool {
        self.options.kind == Kind::Palette
    }
    /// Borrow the palette’s search editor when present.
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
    /// Two-line results share the keyboard and selection handling of the plain palette.
    pub fn search_results(
        &mut self,
        rows: Vec<SearchResult>,
        empty: Option<String>,
        reach: String,
        cx: &mut Context<Self>,
    ) {
        let labels = rows
            .iter()
            .map(|r| format!("{}, {}, {}", r.title, r.detail, r.status))
            .collect();
        self.searching = empty.is_none();
        self.results(labels, empty.unwrap_or_default(), cx);
        self.search_results = Some((rows, reach));
    }
    /// Replace workspace rows and their corresponding actions together.
    pub fn workspace_results(
        &mut self,
        rows: Vec<WorkspaceResult>,
        total: usize,
        query: &str,
        cx: &mut Context<Self>,
    ) {
        let empty = if !rows.is_empty() {
            String::new()
        } else if total == 0 {
            "No workspaces yet.\nCreate one from the overview to switch between them.".into()
        } else {
            format!(
                "No workspace matches “{query}”.\nNames are matched anywhere, so a fragment like “api” finds “payments-api”."
            )
        };
        let count = match total {
            0 => String::new(),
            1 => "1 workspace".into(),
            _ => format!("{total} workspaces"),
        };
        let first = rows.iter().position(|r| r.matched).unwrap_or(0);
        self.results(rows.iter().map(|r| r.label.clone()).collect(), empty, cx);
        self.active = first;
        self.workspaces = Some((rows, count));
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
        let titled = matches!(self.menu_style, MenuStyle::Titled);
        let keyboard = w.last_input_was_keyboard();
        // A child reached by Tab owns focus directly. GPUI rejects an active
        // descendant pointing at the focused node itself.
        let root_focused = self.root.is_focused(w);
        let dark = p.stage == crate::theme::DARK.stage;
        let vertical = menu || palette;
        let switcher = self.workspaces.is_some();
        let finder = switcher || self.search_results.is_some();
        let divider = if dark { p.line } else { 0xf3f4f6 };
        let viewport = w.viewport_size();
        let mut backdrop = div()
            .absolute()
            .inset_0()
            .when(!menu, |d| d.occlude().track_focus(&self.root))
            .on_key_down(cx.listener(Self::key))
            .on_action(cx.listener(|v, _: &Next, w, cx| v.tab(false, w, cx)))
            .on_action(cx.listener(|v, _: &Previous, w, cx| v.tab(true, w, cx)))
            .flex()
            .justify_center()
            .items_center()
            .when(!menu, |d| {
                d.child(div().absolute().inset_0().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|v, _, w, cx| {
                        cx.stop_propagation();
                        v.close(Outcome::Dismissed, w, cx)
                    }),
                ))
            });
        if !menu {
            backdrop = backdrop.bg(rgba(0x10182899))
        }
        let mut card = div()
            .id("overlay")
            .when(menu, |d| {
                // The destination of this press owns focus. Only keyboard
                // dismissal and picking an item should restore the trigger.
                d.track_focus(&self.root)
                    .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(Outcome::Dismissed)))
            })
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
        if kind == Kind::Confirm {
            use crate::{
                confirmation::{Confirmation, Variant},
                forms::Action,
            };
            let prompt = Confirmation::new(
                Variant::Danger,
                self.options.title.clone(),
                p,
                crate::scale::units(viewport.width) < 640.,
            );
            let mut footer = prompt.footer();
            for (i, label) in self.options.actions.iter().enumerate() {
                let action = if i == 0 {
                    Action::Cancel
                } else if i + 1 == self.options.actions.len() {
                    prompt.variant.action()
                } else {
                    Action::Secondary
                };
                footer = footer.child(
                    action
                        .render(
                            i,
                            label,
                            p,
                            false,
                            cx.listener(move |v, _, w, cx| v.close(Outcome::Chosen(i), w, cx)),
                        )
                        .when(root_focused && i == self.active, |d| {
                            d.aria_active_descendant()
                                .when(keyboard, |d| d.border_color(rgb(p.accent)))
                        }),
                );
            }
            let body = div()
                .child(self.options.description.clone())
                .children(self.options.content.clone());
            let inner = prompt.render(
                body,
                footer,
                cx.listener(|v, _, w, cx| v.close(Outcome::Dismissed, w, cx)),
            );
            return crate::Layer::Confirmation
                .wrap(fade(
                    backdrop
                        .p(px(16.))
                        .child(dialog(card.max_w(px(448.)).child(inner))),
                ))
                .into_any_element();
        }

        card = match kind {
            Kind::Menu(anchor) => {
                let area = self.menu_style.area(anchor, viewport, self.matches.len());
                if !matches!(self.menu_style, MenuStyle::Standard) {
                    card =
                        card.shadow(vec![])
                            .border_color(rgb(if dark { p.rail } else { p.line }));
                }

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
                .top(relative(0.12))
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
                .child(if finder {
                    div()
                        .flex()
                        .items_center()
                        .px(px(16.))
                        .py(px(12.))
                        .gap(px(12.))
                        .border_b_1()
                        .border_color(rgb(divider))
                        .child(crate::icons::icon(
                            if switcher {
                                FOLDER
                            } else {
                                crate::icons::SEARCH
                            },
                            16.,
                            p.muted,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .child(query.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .h(px(20.))
                                .px(px(6.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(rgb(p.line))
                                .child(crate::rows::tracked(
                                    "ESC",
                                    9.,
                                    0.9,
                                    p.muted,
                                    FontWeight::BLACK,
                                )),
                        )
                } else {
                    div().p(px(12.)).child(query.clone())
                })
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
        if titled {
            actions = actions.max_h(px(254.)).child(
                crate::rows::tracked(
                    &self.options.title.to_uppercase(),
                    9.,
                    0.9,
                    p.muted,
                    FontWeight::BLACK,
                )
                .px(px(12.))
                .py(px(6.))
                .flex_none(),
            );
            if self.matches.is_empty() {
                actions = actions.child(
                    text(self.options.description.clone(), 11., 16., p.quiet)
                        .px(px(12.))
                        .py(px(6.)),
                );
            }
        }
        if palette && self.matches.is_empty() {
            actions = if self.searching {
                actions.child(
                    crate::loading::pending("task-search", p)
                        .flex_none()
                        .h(px(58.)),
                )
            } else if finder {
                let (message, hint) = empty.split_once('\n').unwrap_or((&empty, ""));
                actions.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .px(px(16.))
                        .py(px(20.))
                        .text_center()
                        .child(text(message.to_owned(), 12., 18., p.quiet))
                        .when(!hint.is_empty(), |d| {
                            d.child(text(hint.to_owned(), 12., 18., p.muted))
                        }),
                )
            } else {
                actions.child(text(empty, 12., 16., p.quiet).p(px(16.)))
            }
        }
        let action = move |this: &mut Self, pos: usize, _: &mut Window, cx: &mut Context<Self>| {
            let i = this.matches[pos];
            let label = this.options.actions[i].clone();
            let selected = pos == this.active && (!titled || keyboard);
            let item = button(
                i,
                label.clone(),
                p.on(if selected {
                    crate::theme::Interaction::Selected
                } else {
                    crate::theme::Interaction::Menu
                }),
                cx.listener(move |v, _, w, cx| v.close(Outcome::Chosen(i), w, cx)),
            )
            .role(if menu { Role::MenuItem } else { Role::Button })
            .aria_selected(selected)
            .aria_position_in_set(pos + 1)
            .aria_size_of_set(this.matches.len())
            .when(root_focused && selected && this.query.is_none(), |d| {
                d.aria_active_descendant()
            })
            .flex_none()
            .px(px(12.))
            .h(px(if palette {
                42.
            } else if titled {
                28.
            } else {
                32.
            }))
            .when(titled, |d| d.rounded(px(0.)))
            .when(vertical, |d| d.w_full())
            .when(!vertical, |d| {
                d.border_1()
                    .border_color(rgb(if selected { p.ink } else { p.line }))
            })
            .when(selected && !finder, |d| d.bg(p.wash_on(rgb(p.stage))))
            .when(finder, |d| {
                d.rounded(px(0.))
                    .when(selected, |d| d.bg(rgb(p.hover)))
                    .on_hover(cx.listener(move |v, inside, _, cx| {
                        if *inside && v.active != pos && pos < v.matches.len() {
                            v.active = pos;
                            cx.notify();
                        }
                    }))
            })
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
                            .tooltip(crate::tooltip::title(status)),
                    )
            })
            .when_some(this.icons.get(i).copied().flatten(), |d, svg| {
                d.gap(px(12.)).child(crate::icons::icon(svg, 16., p.muted))
            });
            if let Some((rows, _)) = &this.workspaces {
                let continues = rows.get(i + 1).is_some_and(|next| next.nested);
                return workspace_row(item, &rows[i], continues, i, p).into_any_element();
            }
            if let Some(row) = this
                .search_results
                .as_ref()
                .and_then(|(rows, _)| rows.get(i))
            {
                return item
                    .h(px(56.))
                    .px(px(16.))
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .flex_1()
                            .child(
                                text(row.title.clone(), 13., 19.5, p.ink)
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate(),
                            )
                            .child(text(row.detail.clone(), 10., 15., p.muted).truncate()),
                    )
                    .child(crate::rows::tracked(
                        &row.status.to_uppercase(),
                        9.,
                        0.9,
                        p.muted,
                        FontWeight::BLACK,
                    ))
                    .into_any_element();
            }
            item.child(
                text(
                    label,
                    if titled {
                        12.
                    } else if menu {
                        11.
                    } else {
                        13.
                    },
                    16.,
                    if titled {
                        if dark { 0xe4e4e7 } else { 0x364153 }
                    } else {
                        p.ink
                    },
                )
                .when(!titled, |d| d.font_weight(FontWeight::MEDIUM))
                .truncate(),
            )
            .into_any_element()
        };
        if let MenuStyle::Swatches { fills, checked } = &self.menu_style {
            actions = actions.flex_row().p(px(8.)).gap(px(6.)).overflow_x_scroll();
            for (i, &color) in fills.iter().enumerate() {
                let label = self.options.actions[i].clone();
                let selected = *checked == Some(i);
                let swatch = div().id(i);
                #[cfg(any(test, feature = "test-support"))]
                let swatch = crate::rows::watch_target(swatch, label.clone());
                actions = actions.child(
                    swatch
                        .role(Role::RadioButton)
                        .aria_label(label.clone())
                        .tooltip(crate::tooltip::title(label))
                        .aria_toggled(if selected {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                        .size(px(20.))
                        .flex_none()
                        .rounded_full()
                        .bg(rgb(color))
                        .border_1()
                        .border_color(rgba(0x0000001a))
                        .cursor_pointer()
                        .when(selected, |d| {
                            d.shadow(vec![
                                BoxShadow::new(px(0.), px(0.), rgb(p.accent).into())
                                    .spread_radius(px(3.)),
                                BoxShadow::new(px(0.), px(0.), rgb(p.stage).into())
                                    .spread_radius(px(1.)),
                            ])
                        })
                        .when(root_focused && i == self.active, |d| {
                            d.aria_active_descendant()
                                .when(keyboard, |d| d.border_color(rgb(p.accent)))
                        })
                        .on_click(
                            cx.listener(move |v, _, w, cx| v.close(Outcome::Chosen(i), w, cx)),
                        ),
                );
            }
        } else if vertical && !self.matches.is_empty() {
            let height = if switcher {
                WORKSPACE_HEIGHT
            } else if self.search_results.is_some() {
                56.
            } else if palette {
                42.
            } else if titled {
                28.
            } else {
                32.
            };
            actions = actions.child(list(self.scroll.clone(), cx.processor(action)).w_full().h(
                px((height * self.matches.len() as f32).min(if titled { 220.5 } else { 312. })),
            ));
        } else {
            for pos in 0..self.matches.len() {
                actions = actions.child(action(self, pos, w, cx));
            }
        }
        let footer = if let Some((_, count)) = &self.workspaces {
            let key = if self.options.title == "New task in workspace" {
                "NEW TASK"
            } else {
                "SWITCH"
            };
            Some((key, count, p.muted))
        } else {
            self.search_results
                .as_ref()
                .map(|(_, reach)| ("OPEN", reach, p.quiet))
        };
        let card = card
            .child(actions)
            .when_some(footer, |d, (action, detail, color)| {
                let key = |symbol: &'static str, label: &str| {
                    div()
                        .flex()
                        .items_center()
                        .flex_none()
                        .gap(px(4.))
                        .child(text(symbol, 9., 13.5, p.muted).font_weight(FontWeight::BLACK))
                        .child(crate::rows::tracked(
                            label,
                            9.,
                            0.9,
                            p.muted,
                            FontWeight::BLACK,
                        ))
                };
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(16.))
                        .px(px(16.))
                        .py(px(8.))
                        .border_t_1()
                        .border_color(rgb(divider))
                        .rounded_b(px(11.))
                        .bg(rgba(if dark { 0x27272a4d } else { 0xf9fafb80 }))
                        .child(key("↑↓", "NAVIGATE"))
                        .child(key("↵", action))
                        .child(
                            text(detail.clone(), 9., 13.5, color)
                                .flex_1()
                                .min_w_0()
                                .text_right()
                                .truncate(),
                        ),
                )
            });
        let layer = match kind {
            Kind::Menu(_) => crate::Layer::Popup,
            Kind::Permission | Kind::Confirm => crate::Layer::Confirmation,
            _ => crate::Layer::Dialog,
        };
        let surface = match kind {
            Kind::Menu(_) | Kind::Drawer => backdrop.child(card).into_any_element(),
            Kind::Palette if self.exit_opacity.is_some() => backdrop
                .opacity(self.exit_opacity.unwrap())
                .child(card)
                .child(div().absolute().inset_0().occlude())
                .into_any_element(),
            Kind::Palette => backdrop
                .child(card)
                .with_animation("palette-show", motion::PALETTE.animation(), |d, t| {
                    d.opacity(t)
                })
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
        };
        layer.wrap(surface).into_any_element()
    }
}

mod toasts;
pub use toasts::{Toast, toast, toast_stack};
#[cfg(test)]
mod tests {
    use super::{Kind, Options, Overlay, filter};
    #[test]
    fn compact_menu_placement() {
        use super::MenuStyle;
        use crate::{picker::rect, scale::px};
        let viewport = gpui::size(px(400.), px(360.));
        let anchor = rect(300., 100., 24., 24.);
        let colors = MenuStyle::Swatches {
            fills: vec![],
            checked: None,
        };
        assert_eq!(colors.area(anchor, viewport, 7), rect(130., 58., 194., 38.));
        assert_eq!(
            colors.area(rect(0., 0., 24., 24.), viewport, 7),
            rect(8., 28., 194., 38.)
        );
        let menu = MenuStyle::Titled;
        assert_eq!(menu.area(anchor, viewport, 0), rect(100., 128., 224., 63.5));
        assert_eq!(
            menu.area(rect(300., 310., 24., 24.), viewport, 20),
            rect(100., 50., 224., 256.)
        );
    }

    #[gpui::test]
    fn delete_starts_on_cancel_and_cycles_back(cx: &mut gpui::TestAppContext) {
        let (view, cx) = cx.add_window_view(|w, cx| {
            Overlay::open(
                Options {
                    kind: Kind::Confirm,
                    title: "Delete Doc".into(),
                    description: "This cannot be undone.".into(),
                    content: None,
                    actions: vec!["Cancel".into(), "Delete".into()],
                },
                crate::theme::DARK,
                w,
                cx,
            )
        });
        cx.update(|w, app| {
            view.update(app, |v, cx| {
                assert_eq!(v.matches[v.active], 0);
                v.step(false, w, cx);
                assert_eq!(v.matches[v.active], 1);
                v.step(false, w, cx);
                assert_eq!(v.matches[v.active], 0);
            })
        })
    }

    #[test]
    fn workspace_rows_keep_the_half_pixel_between_lines() {
        let mut bottom = gpui::px(0.);
        for i in 0..10 {
            bottom += super::workspace_height(i);
            assert_eq!(bottom, gpui::px((39.5 * (i + 1) as f32).round()));
        }
    }

    #[gpui::test]
    fn switcher_counts_all_workspaces_and_skips_context(cx: &mut gpui::TestAppContext) {
        let (view, cx) = cx.add_window_view(|w, cx| {
            Overlay::open(
                Options {
                    kind: Kind::Palette,
                    title: "Switch workspace".into(),
                    description: String::new(),
                    content: None,
                    actions: vec![],
                },
                crate::theme::LIGHT,
                w,
                cx,
            )
        });
        cx.update(|w, app| {
            view.update(app, |v, cx| {
                let row = |matched| super::WorkspaceResult {
                    label: "Sky".into(),
                    dot: (0, "Offline"),
                    running: false,
                    matched,
                    nested: matched,
                    parent: None,
                    current: false,
                };
                v.workspace_results(vec![row(false), row(true)], 12, "sky", cx);
                assert_eq!(v.workspaces.as_ref().unwrap().1, "12 workspaces");
                assert_eq!(v.active, 1);
                v.step(true, w, cx);
                assert_eq!(v.active, 0);
                v.workspace_results(vec![], 1, "sun", cx);
                assert!(v.matches.is_empty());
                assert!(v.options.description.contains("“sun”"));
                assert_eq!(v.workspaces.as_ref().unwrap().1, "1 workspace");
                v.workspace_results(vec![], 0, "", cx);
                assert!(v.options.description.starts_with("No workspaces yet."));
                assert!(v.workspaces.as_ref().unwrap().1.is_empty());
            });
        });
    }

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
