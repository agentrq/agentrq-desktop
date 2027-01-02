// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Presentation only. Supply stable IDs, localized labels and callbacks from the view.
use crate::scale::px;
use crate::{icons::*, theme::*};
use gpui::{prelude::*, *};

/// GPUI exposes the underlying node here even for properties without a Div setter.
pub fn announce(tree: &mut A11ySubtreeBuilder) {
    tree.parent_node().set_live(accesskit::Live::Polite);
}

/// Announce changes immediately to assistive technology.
pub fn alert(tree: &mut A11ySubtreeBuilder) {
    tree.parent_node().set_live(accesskit::Live::Assertive);
}

/// Expose a disabled control to assistive technology.
pub fn disabled(tree: &mut A11ySubtreeBuilder) {
    tree.parent_node().set_disabled();
}

/// Mark the field as invalid in the accessibility tree.
pub fn invalid(tree: &mut A11ySubtreeBuilder) {
    tree.parent_node().set_invalid(accesskit::Invalid::True);
}

/// Create a live region for a polite or urgent status announcement.
pub fn status_message(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    urgent: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .absolute()
        .size(px(1.))
        .role(if urgent { Role::Alert } else { Role::Status })
        .aria_label(label)
        .a11y_synthetic_children(if urgent { alert } else { announce })
}

/// Ring a button inside its edge, so its fill and its layout stay as they are.
/// An outer shadow is painted beneath the whole button, which turns one without
/// a fill into a solid block. Later layers cover earlier ones.
pub fn focus_ring(s: StyleRefinement) -> StyleRefinement {
    s.shadow(vec![
        BoxShadow::new(px(0.), px(0.), rgb(0xffffff).into())
            .spread_radius(px(3.))
            .inset(),
        BoxShadow::new(px(0.), px(0.), rgb(0x1463d6).into())
            .spread_radius(px(2.))
            .inset(),
    ])
}

/// The tabs are consecutive stops. Moving focus does not navigate until activation.
pub fn tab_arrows(index: usize, count: usize) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) {
    move |e, w, cx| {
        if e.keystroke.modifiers != Modifiers::default() {
            return;
        }
        let target = match e.keystroke.key.as_str() {
            "home" => 0,
            "end" => count - 1,
            "left" | "up" => (index + count - 1) % count,
            "right" | "down" => (index + 1) % count,
            _ => return,
        };
        for _ in 0..target.abs_diff(index) {
            if target < index {
                w.focus_prev(cx);
            } else {
                w.focus_next(cx);
            }
        }
        cx.stop_propagation();
    }
}

/// Attach a single activation handler to a labelled pressable control.
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    p: Palette,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    pressable(id, label, p).on_click(once(click))
}

/// First button reached in GPUI's bubbling hit-test order. The test sends
/// a pointer move before the click so a covered row cannot pass by name alone.
#[cfg(any(test, feature = "test-support"))]
#[derive(Default)]
struct PointerTarget(Option<SharedString>);
#[cfg(any(test, feature = "test-support"))]
impl Global for PointerTarget {}

#[cfg(any(test, feature = "test-support"))]
pub fn click_option(win: &mut VisualTestContext, label: &'static str) {
    let bounds = win.debug_bounds(label).expect(label);
    let pos = bounds.center();
    win.update(|w, cx| {
        assert!(
            Bounds::new(Point::default(), w.viewport_size()).contains(&pos),
            "{label} {bounds:?}"
        );
        cx.set_global(PointerTarget::default());
    });
    win.simulate_mouse_move(pos, None, Default::default());
    win.update(|_, cx| {
        assert_eq!(
            cx.global::<PointerTarget>().0.as_deref(),
            Some(label),
            "top button at {pos:?}"
        );
        cx.remove_global::<PointerTarget>();
    });
    win.simulate_click(pos, Default::default());
}

/// Headless windows support pixel capture but lack VisualTestContext::debug_bounds.
/// Record the inner bounds of named controls and the first keyboard event recipient.
#[cfg(any(test, feature = "test-support"))]
#[derive(Default)]
pub struct PaintedTargets {
    pub bounds: Vec<(SharedString, Bounds<Pixels>)>,
    pub focused: Option<SharedString>,
}
#[cfg(any(test, feature = "test-support"))]
impl Global for PaintedTargets {}

/// Give custom options and buttons the same test-only hit probe.
#[cfg(any(test, feature = "test-support"))]
pub fn watch_target(control: Stateful<Div>, label: impl Into<SharedString>) -> Stateful<Div> {
    let target = label.into();
    let name = target.clone();
    let focused = target.clone();
    control
        .on_key_down(move |_, _, cx| {
            if cx.has_global::<PaintedTargets>() {
                cx.global_mut::<PaintedTargets>()
                    .focused
                    .get_or_insert_with(|| focused.clone());
            }
        })
        .child(
            canvas(
                move |bounds, _, cx| {
                    if cx.has_global::<PaintedTargets>() {
                        cx.global_mut::<PaintedTargets>()
                            .bounds
                            .push((name, bounds));
                    }
                },
                |_, _, _, _| (),
            )
            .absolute()
            .inset_0(),
        )
        .debug_selector(|| target.to_string())
        .on_mouse_move(move |_, _, cx| {
            if cx.has_global::<PointerTarget>() {
                cx.global_mut::<PointerTarget>()
                    .0
                    .get_or_insert_with(|| target.clone());
            }
        })
}

/// The caller owns the click policy, including controls that accept only a single answer.
pub fn pressable(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    p: Palette,
) -> Stateful<Div> {
    let label = label.into();
    let base = match p.interaction {
        Interaction::Selected | Interaction::Tab => div(),
        _ => crate::motion::control(p, RADIUS),
    };
    let control = crate::scale::target(base, id);
    #[cfg(any(test, feature = "test-support"))]
    let control = watch_target(control, label.clone());
    control
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .flex()
        .items_center()
        .rounded(px(RADIUS))
        .hover(move |s| match p.interaction {
            crate::theme::Interaction::Navigation
            | crate::theme::Interaction::Tab
            | crate::theme::Interaction::Violet
            | crate::theme::Interaction::Danger => s.text_color(rgb(p.hover_ink())),
            _ => s,
        })
        .focus_visible(focus_ring)
}
/// Drops the later clicks of a double click. An answered card goes and the
/// next moves under the pointer, where the second click would answer it too.
pub fn once(
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |e, w, cx| {
        if e.click_count() <= 1 {
            click(e, w, cx)
        } else {
            cx.stop_propagation()
        }
    }
}
/// Style one label with the supplied font size, line height and color.
pub fn text(label: impl Into<SharedString>, size: f32, line: f32, color: u32) -> Div {
    let label = label.into();
    let body = div()
        .text_size(px(size))
        .line_height(px(line))
        .text_color(rgb(color));
    if control_label(&label, size) {
        body.child(letterspaced(&label, size * 0.07))
    } else {
        body.child(label)
    }
}

// Only short, uppercase control labels. Leave mixed case, prose, time
// values, identifiers and scripts that require shaping in one text run.
fn control_label(label: &str, size: f32) -> bool {
    (9.0..=12.0).contains(&size)
        && (3..=36).contains(&label.len())
        && label.bytes().any(|v| v.is_ascii_uppercase())
        && label
            .bytes()
            .all(|v| v.is_ascii_uppercase() || matches!(v, b' ' | b'-' | b'&' | b'+'))
}

#[std::prelude::v1::test]
fn short_control_labels_keep_tracking_out_of_body_text() {
    for s in ["NEW TASK", "ALL EVENTS", "WORKSPACE SETTINGS", "SIGN-IN"] {
        assert!(control_label(s, 10.));
    }
    for s in [
        "A",
        "MD",
        "1H AGO",
        "123",
        "Read me",
        "OWNER_2",
        "X.Y",
        "ÜBERSICHT",
        "two lines\nHERE",
    ] {
        assert!(!control_label(s, 10.));
    }
    assert!(!control_label("TITLE", 18.));
}

// Shape once with the inherited face. Rounding each character's advance
// separately loses kerning and can add a whole word's width to a heading.
#[derive(IntoElement)]
struct SpacedLine {
    label: SharedString,
    spacing: f32,
}

pub(crate) fn space_line(line: &mut ShapedLine, spacing: f32) {
    // Detach the window's cached layout before moving any glyphs.
    let len = line.len();
    *line = std::mem::take(line).with_len(len);
    let layout = std::sync::Arc::get_mut(&mut **line).expect("fresh line layout");
    let mut offset = px(0.);
    for run in &mut layout.runs {
        let mut glyphs = std::mem::take(&mut run.glyphs).into_vec();
        for glyph in &mut glyphs {
            glyph.position.x += offset;
            offset += px(spacing);
        }
        run.glyphs = ShapedGlyphs::from_vec(glyphs);
    }
    layout.width += offset;
}

impl RenderOnce for SpacedLine {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let style = window.text_style();
        let size = style.font_size.to_pixels(window.rem_size());
        let height = style.line_height_in_pixels(window.rem_size());
        let shape = |label: SharedString| {
            let run = style.to_run(label.len());
            window.text_system().shape_line(label, size, &[run], None)
        };
        let mut line = shape(self.label);
        space_line(&mut line, self.spacing);
        let dots = shape("…".into());
        let width = line.width();
        div().w(width).max_w_full().h(height).child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let paint = |line: &ShapedLine, x, window: &mut Window, cx: &mut App| {
                        let _ = line.paint(
                            point(x, bounds.top()),
                            height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    };
                    if bounds.size.width >= width.floor() {
                        paint(&line, bounds.left(), window, cx);
                    } else {
                        let end = line
                            .index_for_x((bounds.size.width - dots.width()).max(px(0.)))
                            .unwrap_or(0);
                        let (prefix, _) = line.split_at(end);
                        paint(&prefix, bounds.left(), window, cx);
                        paint(&dots, bounds.left() + prefix.width(), window, cx);
                    }
                },
            )
            .size_full(),
        )
    }
}

/// Add tracking while preserving shaping and kerning across the label.
pub fn letterspaced(label: &str, spacing: f32) -> Div {
    let body = div().flex().items_center().overflow_hidden();
    // Leave joining scripts, combining marks and multiline prose in GPUI's
    // regular text layout. These must never be split at a glyph boundary.
    if label.is_empty()
        || !label
            .chars()
            .all(|c| c.is_ascii_graphic() || matches!(c, ' ' | '←' | '→' | '·' | '⌘'))
    {
        return body.child(label.to_owned());
    }
    body.child(SpacedLine {
        label: label.to_owned().into(),
        spacing,
    })
}

#[cfg(all(test, target_os = "linux"))]
#[std::prelude::v1::test]
fn tracking_changes_advances_without_mutating_the_cached_line() {
    let cx = crate::headless::context();
    let original = WindowTextSystem::new(cx.text_system().clone()).shape_line(
        "AVATAR".into(),
        px(24.),
        &[TextStyle::default().to_run(6)],
        None,
    );
    for spacing in [-0.6, 1.1] {
        let mut line = original.clone();
        space_line(&mut line, spacing);
        assert!((line.width() - original.width() - px(6. * spacing)).abs() < px(0.001));
        for i in 0..6 {
            assert!(
                (line.x_for_index(i) - original.x_for_index(i) - px(i as f32 * spacing)).abs()
                    < px(0.001)
            );
        }
    }
}

fn title(label: &str, color: u32) -> Div {
    text(label.to_owned(), 12., 16., color)
        .flex_1()
        .min_w_0()
        .truncate()
}
/// Short labels with tracking expressed in pixels between glyphs.
pub fn tracked(label: &str, size: f32, spacing: f32, color: u32, weight: FontWeight) -> Div {
    letterspaced(label, spacing)
        .font_weight(weight)
        .text_color(rgb(color))
        .text_size(px(size))
        .line_height(px(size * 1.5))
}

/// Draw a task state indicator using the current palette.
pub fn task_dot(tone: Tone, p: Palette) -> Div {
    let color = tone.color(p);
    div()
        .flex_none()
        .size(px(6.))
        .rounded_full()
        .when_else(
            tone == Tone::Ongoing,
            |d| d.child(crate::motion::pulse_dot(6., color)),
            |d| d.bg(rgb(color)),
        )
        .when(
            matches!(tone, Tone::Ongoing | Tone::Blocked | Tone::Pending),
            |d| {
                d.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), rgba((color << 8) | 0x66).into())
                        .blur_radius(px(4.)),
                ])
            },
        )
}

/// The renderer's generic dashed border is almost continuous at a width of 1px.
pub fn dashed_outline(color: u32, radius: f32) -> impl IntoElement {
    dashed_corners(color, radius, radius)
}

pub fn dashed_corners(color: u32, radius: f32, bottom_right: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            let left = bounds.left() + px(0.5);
            let right = bounds.right() - px(0.5);
            let top = bounds.top() + px(0.5);
            let bottom = bounds.bottom() - px(0.5);
            let r = px((radius - 0.5).max(0.))
                .min(bounds.size.width / 2.)
                .min(bounds.size.height / 2.);
            let mut path = PathBuilder::stroke(px(1.)).dash_array(&[px(3.), px(3.)]);
            path.move_to(point(left + r, top));
            let br = px(bottom_right - 0.5).max(px(0.)).min(r);
            for (end, corner, radius) in [
                (point(right - r, top), point(right, top + r), r),
                (point(right, bottom - br), point(right - br, bottom), br),
                (point(left + r, bottom), point(left, bottom - r), r),
                (point(left, top + r), point(left + r, top), r),
            ] {
                path.line_to(end);
                path.arc_to(point(radius, radius), px(0.), false, true, corner);
            }
            if let Ok(path) = path.build() {
                w.paint_path(path, rgb(color))
            }
        },
    )
    .absolute()
    .inset_0()
}
/// Render the compact count badge.
pub fn badge(count: usize, p: Palette) -> Div {
    let dark = p.stage == DARK.stage;
    text(
        count.to_string(),
        9.,
        6.,
        if dark { 0xd4d4d8 } else { 0x4a5565 },
    )
    .font_weight(FontWeight::BOLD)
    .min_w(px(16.))
    .p(px(4.))
    .flex_none()
    .rounded_full()
    .text_center()
    .bg(rgb(p.line))
}
/// Draw the supplied picture or a fallback based on the display name.
pub fn avatar(name: &str, p: Palette, size: f32, picture: Option<ImageSource>) -> Stateful<Div> {
    let initial = name
        .trim()
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    let dark = p.stage == DARK.stage;
    let base = div()
        .id("avatar")
        .role(Role::Image)
        .aria_label(name.to_owned())
        .size(px(size))
        .flex_none()
        .rounded_full()
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(if dark { p.rail } else { p.line }))
        .text_color(rgb(if dark { 0xe4e4e7 } else { 0x4a5565 }))
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(size / 2.))
        .line_height(px(size));
    match picture {
        Some(src) => base.child(
            img(src)
                .size_full()
                .rounded_full()
                .object_fit(ObjectFit::Cover),
        ),
        None => base.child(initial),
    }
}

#[derive(Clone, Copy)]
pub enum Assignee {
    Person,
    Agent,
}
impl Assignee {
    /// Render the assignee symbol for this row.
    pub fn mark(self, p: Palette) -> Stateful<Div> {
        let (name, path) = match self {
            Self::Person => ("Member", PERSON),
            Self::Agent => ("Agent", AGENT),
        };
        div()
            .id("assignee")
            .role(Role::Image)
            .aria_label(name)
            .flex_none()
            .child(icon(path, 14., p.quiet))
    }
}
/// Create a task status indicator at the supplied animation time.
pub fn status(tone: Tone, p: Palette, ms: u32, reduced: bool) -> Stateful<Div> {
    div()
        .id("status")
        .role(Role::Image)
        .aria_label(tone.label())
        .flex_none()
        .child(mark(tone, p, ms, reduced))
}

pub struct TaskRow<'a> {
    pub title: &'a str,
    pub workspace: &'a str,
    pub time: &'a str,
    pub tone: Tone,
    pub assignee: Assignee,
    pub selected: bool,
    pub wide: bool,
}
impl TaskRow<'_> {
    /// Build the task row and attach its interaction handlers.
    pub fn render(
        self,
        id: impl Into<ElementId>,
        p: Palette,
        click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let wide = self.wide;
        button(
            id,
            format!(
                "{}, {}, {}, {}",
                self.title,
                self.tone.label(),
                self.workspace,
                self.time
            ),
            p.selectable(self.selected, Interaction::TaskRow),
            click,
        )
        .aria_selected(self.selected)
        .w_full()
        .min_h(px(40.))
        .flex_col()
        .justify_center()
        .py(px(6.))
        .px(px(if wide { 12. } else { 8. }))
        .when(self.selected, |d| {
            d.bg(rgb(if p.stage == DARK.stage {
                p.line
            } else {
                0xf3f4f6
            }))
        })
        .child(
            div()
                .flex()
                .items_center()
                .w_full()
                .gap(px(if wide { 12. } else { 10. }))
                .child(task_dot(self.tone, p))
                .when(wide && !self.workspace.is_empty(), |d| {
                    d.child(
                        text(self.workspace.to_uppercase(), 10., 15., p.quiet)
                            .w(px(160.))
                            .px(px(6.))
                            .py(px(2.))
                            .bg(rgb(p.hover))
                            .rounded(px(4.))
                            .truncate(),
                    )
                })
                .child(self.assignee.mark(p))
                .child(
                    text(self.title.to_owned(), 13., 20., p.button)
                        .font_weight(FontWeight::MEDIUM)
                        .min_w_0()
                        .flex_1()
                        .truncate(),
                )
                .child(
                    text(
                        if wide {
                            self.time.to_uppercase()
                        } else {
                            self.time.into()
                        },
                        if wide { 10. } else { 11. },
                        16.,
                        p.quiet,
                    )
                    .font_weight(FontWeight::MEDIUM),
                ),
        )
        .when(!wide && !self.workspace.is_empty(), |d| {
            d.child(
                text(self.workspace.to_owned(), 11., 16., p.quiet)
                    .w_full()
                    .pl(px(16.))
                    .truncate(),
            )
        })
    }
}

fn circle(size: f32, p: Palette, child: impl IntoElement) -> Div {
    let dark = p.stage == DARK.stage;
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .border_1()
        .border_color(rgb(if dark { p.rail } else { p.line }))
        .bg(rgb(if dark { p.line } else { p.stage }))
        .child(child)
}

pub struct WorkspaceRow<'a> {
    pub name: &'a str,
    pub working: usize,
    pub total: usize,
    pub queued: usize,
    pub open: bool,
}
impl WorkspaceRow<'_> {
    /// Build the workspace row with its activity and selection state.
    pub fn render(
        self,
        id: impl Into<ElementId>,
        p: Palette,
        leading: impl IntoElement,
        click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let dark = p.stage == DARK.stage;
        let detail = format!("{} of {} working", self.working, self.total);
        let color = if self.open {
            p.accent
        } else if dark {
            0xe4e4e7
        } else {
            p.button
        };
        button(
            id,
            self.name.to_owned(),
            p.selectable(self.open, Interaction::Navigation),
            click,
        )
        .role(Role::Link)
        .aria_selected(self.open)
        .min_h(px(28.))
        .py(px(4.))
        .px(px(6.))
        .gap(px(8.))
        .when(self.open, |d| d.bg(rgb(p.line)))
        .child(circle(20., p, leading))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    text(self.name.to_owned(), 12., 16., color)
                        .font_weight(FontWeight::MEDIUM)
                        .truncate(),
                )
                .when(self.total > 1, |d| {
                    d.child(
                        text(
                            detail,
                            10.5,
                            14.,
                            match (self.working > 0, dark) {
                                (true, true) => 0x05df72,
                                (true, false) => 0x008236,
                                (false, true) => p.muted,
                                _ => p.quiet,
                            },
                        )
                        .truncate(),
                    )
                }),
        )
        .when(self.queued > 0, |d| d.child(badge(self.queued, p)))
    }
}
pub struct MemberRow<'a> {
    pub name: &'a str,
    pub task: &'a str,
    pub tone: Tone,
    pub queued: usize,
    pub first: bool,
    pub last: bool,
    pub open: bool,
}
impl MemberRow<'_> {
    /// Build a member row with its controls.
    pub fn render(
        self,
        id: impl Into<ElementId>,
        p: Palette,
        leading: impl IntoElement,
        mark: impl IntoElement,
        click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Div {
        let label = if self.task.is_empty() {
            self.name
        } else {
            self.task
        };
        let top = if self.first { 5. } else { 1. };
        let color = if self.task.is_empty() || self.tone == Tone::Completed && !self.open {
            p.muted
        } else if self.open {
            p.accent
        } else {
            p.quiet
        };
        div()
            .relative()
            .mt(px(1.))
            .pl(px(30.))
            .child(
                div()
                    .absolute()
                    .left(px(16.))
                    .top(px(-top))
                    .w(px(10.))
                    .h(px(14. + top))
                    .border_l_1()
                    .border_b_1()
                    .rounded_bl(px(6.))
                    .border_color(rgb(p.rail)),
            )
            .when(!self.last, |d| {
                d.child(
                    div()
                        .absolute()
                        .left(px(16.))
                        .top(px(-1.))
                        .bottom_0()
                        .border_l_1()
                        .border_color(rgb(p.rail)),
                )
            })
            .child(
                button(
                    id,
                    format!("{}, {}, {}", self.name, self.task, self.tone.label()),
                    p.selectable(self.open, Interaction::Navigation),
                    click,
                )
                .role(Role::Link)
                .aria_selected(self.open)
                .h(px(28.))
                .gap(px(6.))
                .pl(px(4.))
                .pr(px(8.))
                .when(self.open, |d| {
                    d.bg(rgb(p.line)).font_weight(FontWeight::MEDIUM)
                })
                .child(
                    circle(18., p, leading)
                        .id("workspace-name")
                        .tooltip(crate::tooltip::title(self.name.to_owned())),
                )
                .child(
                    title(label, color)
                        .id("task-name")
                        .tooltip(crate::tooltip::title(label.to_owned())),
                )
                .when(self.queued > 0, |d| {
                    let label = format!("{} queued for the agent", self.queued);
                    d.child(
                        badge(self.queued, p)
                            .id("queued")
                            .aria_label(label.clone())
                            .tooltip(crate::tooltip::title(label.clone())),
                    )
                })
                .child(mark),
            )
    }
}

/// Create a labelled sidebar section.
pub fn sidebar_group(label: &str, p: Palette) -> Stateful<Div> {
    div()
        .id(SharedString::from(label.to_owned()))
        .role(Role::Group)
        .aria_label(label.to_owned())
        .child(
            text(label.to_uppercase(), 10., 16., p.quiet)
                .font_weight(FontWeight::SEMIBOLD)
                .px(px(6.)),
        )
}
/// Render a sidebar destination with its icon and selection state.
pub fn navigation(
    id: impl Into<ElementId>,
    label: &str,
    path: &str,
    active: bool,
    p: Palette,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    button(
        id,
        label.to_owned(),
        p.selectable(active, Interaction::Navigation),
        click,
    )
    .role(Role::Link)
    .aria_selected(active)
    .h(px(28.))
    .px(px(6.))
    .gap(px(8.))
    .when(active, |d| d.bg(rgb(p.line)))
    .child(icon(path, 16., p.quiet))
    .child(title(label, p.ink))
}
/// Create a compact action for a title bar.
pub fn title_control(
    id: impl Into<ElementId>,
    label: &str,
    path: &str,
    p: Palette,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    button(id, label.to_owned(), p, click)
        .size(px(28.))
        .justify_center()
        .child(icon(path, 16., p.quiet))
}
/// Render a labelled set of page tabs.
pub fn tabs(
    id: impl Into<ElementId>,
    name: &str,
    items: &[&str],
    selected: usize,
    p: Palette,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let choose = std::rc::Rc::new(choose);
    let n = items.len();
    div()
        .id(id)
        .role(Role::TabList)
        .aria_label(name.to_owned())
        .flex()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(6.))
        .bg(rgb(p.hover))
        .children(items.iter().enumerate().map(|(i, label)| {
            let click = choose.clone();
            let key = choose.clone();
            let color = p.selectable(i == selected, Interaction::Tab);
            button(i, label.to_string(), color, move |_, w, cx| click(i, w, cx))
                .role(Role::Tab)
                .aria_selected(i == selected)
                .on_key_down(move |ev, w, cx| {
                    let j = match ev.keystroke.key.as_str() {
                        "left" if i > 0 => {
                            w.focus_prev(cx);
                            i - 1
                        }
                        "right" if i + 1 < n => {
                            w.focus_next(cx);
                            i + 1
                        }
                        _ => return,
                    };
                    key(j, w, cx);
                    cx.stop_propagation()
                })
                .when(i == selected, |d| {
                    d.bg(rgb(p.stage)).shadow(crate::theme::shadow_sm())
                })
                .px(px(10.))
                .h(px(24.))
                .text_color(rgb(if i == selected { p.ink } else { p.quiet }))
                .text_size(px(12.))
                .line_height(px(16.))
                .child(label.to_string())
        }))
}
pub enum Feedback {
    Empty,
    Loading,
    Error,
}
impl Feedback {
    /// Render an empty, loading or error message with the corresponding accessible role.
    pub fn render(self, label: &str, p: Palette) -> Stateful<Div> {
        let error = matches!(self, Self::Error);
        div()
            .id("feedback")
            .role(if error { Role::Alert } else { Role::Status })
            .aria_label(label.to_owned())
            .flex()
            .justify_center()
            .items_center()
            .gap(px(6.))
            .py(px(12.))
            .when(matches!(self, Self::Empty), |d| {
                d.relative().child(dashed_outline(p.line, 12.))
            })
            .when(matches!(self, Self::Loading), |d| {
                d.child(crate::motion::spinner(p.quiet))
            })
            .child(text(
                label.to_owned(),
                13.,
                20.,
                if error { 0xfb2c36 } else { p.quiet },
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::{focus_ring, once};
    use gpui::{ClickEvent, MouseClickEvent, MouseDownEvent, MouseUpEvent};
    #[test]
    fn a_focus_ring_stays_inside_the_button() {
        let ring = focus_ring(Default::default()).box_shadow.unwrap();
        assert!(!ring.is_empty() && ring.iter().all(|layer| layer.inset));
        // The last layer is on top, so the contrast line must come first.
        assert!(ring[0].spread_radius > ring[1].spread_radius);
    }
    #[gpui::test]
    fn a_double_click_answers_once(cx: &mut gpui::TestAppContext) {
        let count = std::rc::Rc::new(std::cell::Cell::new(0));
        let seen = count.clone();
        let click = once(move |_, _, _| seen.set(seen.get() + 1));
        let cx = cx.add_empty_window();
        for clicks in [1, 2, 3] {
            let event = ClickEvent::Mouse(MouseClickEvent {
                down: MouseDownEvent {
                    click_count: clicks,
                    ..Default::default()
                },
                up: MouseUpEvent {
                    click_count: clicks,
                    ..Default::default()
                },
            });
            cx.update(|w, app| click(&event, w, app));
        }
        assert_eq!(count.get(), 1);
    }
}

/// Bound the decoded dimensions as well as the transfer. Pre-crop the first
/// frame once at twice the largest native avatar size, in GPUI's BGRA order.
pub fn picture(bytes: &[u8]) -> Option<std::sync::Arc<gpui::RenderImage>> {
    decode_picture(bytes, true)
}

/// Decode a bounded attachment without the avatar's square crop.
pub fn poster(bytes: &[u8]) -> Option<std::sync::Arc<gpui::RenderImage>> {
    decode_picture(bytes, false)
}

fn decode_picture(bytes: &[u8], crop: bool) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    if !matches!(
        reader.format()?,
        image::ImageFormat::Jpeg
            | image::ImageFormat::Png
            | image::ImageFormat::WebP
            | image::ImageFormat::Gif
    ) {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    let side = image.width().min(image.height());
    if side == 0 {
        return None;
    }
    let mut pixels = if crop {
        image
            .crop_imm(
                (image.width() - side) / 2,
                (image.height() - side) / 2,
                side,
                side,
            )
            .resize_exact(112, 112, image::imageops::FilterType::Lanczos3)
    } else {
        image
    }
    .to_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(std::sync::Arc::new(gpui::RenderImage::new(vec![
        image::Frame::new(pixels),
    ])))
}

#[std::prelude::v1::test]
fn avatar_decoding_is_bounded_and_cropped() {
    use image::{ImageFormat::*, Rgb, RgbImage};
    for format in [Jpeg, Png, WebP, Gif] {
        let mut out = std::io::Cursor::new(Vec::new());
        let sample = RgbImage::from_fn(192, 96, |x, _| {
            if (48..144).contains(&x) {
                Rgb([250, 0, 0])
            } else {
                Rgb([0, 0, 250])
            }
        });
        sample.write_to(&mut out, format).unwrap();
        assert_eq!(
            poster(out.get_ref()).unwrap().as_bytes(0).unwrap().len(),
            192 * 96 * 4
        );
        let img = picture(out.get_ref()).unwrap();
        let bytes = img.as_bytes(0).unwrap();
        assert_eq!(bytes.len(), 112 * 112 * 4);
        assert!(bytes[2] > 220 && bytes[0] < 25);
    }
    let mut out = std::io::Cursor::new(Vec::new());
    RgbImage::new(4097, 1).write_to(&mut out, Png).unwrap();
    assert!(picture(out.get_ref()).is_none());
    assert!(picture(b"not a photo").is_none());
}
