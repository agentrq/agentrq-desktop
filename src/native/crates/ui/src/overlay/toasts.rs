// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Notification cards and their position in the window.
use super::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Toast {
    pub title: String,
    pub message: String,
    pub copy_label: Option<&'static str>,
    pub workspace: String,
    pub path: Option<String>,
    pub kind: &'static str,
    pub tone: &'static str,
    pub from: String,
    pub to: String,
}
impl Toast {
    /// Return the dismissal delay in milliseconds for this kind of notification.
    pub fn duration(&self) -> u64 {
        if self.tone == "error" {
            20000
        } else if self.kind.is_empty() {
            4000
        } else {
            6000
        }
    }
    fn dot(&self, dark: bool, paused: bool) -> Div {
        let pick = |l, d| if dark { d } else { l };
        let dim = pick(0xc2c8c0, 0x52524e);
        let muted = pick(0x737971, 0xa1a1aa);
        let green = pick(0x3d5a42, 0x9cc3a2);
        let live = pick(0x3d5a42, 0x6b9a72);
        let kind = match self.kind {
            "status" => self.to.as_str(),
            "" | "notice" => self.tone,
            s => s,
        };
        let (edge, ink, glyph) = match kind {
            "blocked" | "failed" | "permission" | "error" => {
                (pick(0xfca5a5, 0x7f1d1d), pick(0xdc2626, 0xf87171), "!")
            }
            "warning" => (pick(0xfcd34d, 0x78350f), pick(0xd97706, 0xfbbf24), "!"),
            "completed" | "success" => (pick(0x86efac, 0x166534), pick(0x16a34a, 0x4ade80), "✓"),
            "created" => (live, green, "→"),
            "scheduled" | "cron" => (live, green, "↻"),
            "reply" => (dim, green, "↩"),
            "connected" => (live, green, ""),
            "disconnected" => (dim, dim, ""),
            "ongoing" => (pick(0x737971, 0x71717a), 0xca8a04, ""),
            "rejected" => (dim, muted, "×"),
            "notstarted" => (dim, muted, ""),
            _ => (dim, muted, "i"),
        };
        let ring = crate::icons::icon(
            if kind == "notstarted" {
                r#"<circle cx="12" cy="12" r="11" stroke-dasharray="4 3"/>"#
            } else {
                r#"<circle cx="12" cy="12" r="11"/>"#
            },
            18.,
            edge,
        );
        let new = matches!(kind, "created" | "scheduled" | "cron");
        div()
            .flex_none()
            .relative()
            .mt(px(1.))
            .flex()
            .items_center()
            .justify_center()
            .size(px(18.))
            .rounded_full()
            .when(new, |d| d.bg(rgb(pick(0xe8f2ea, 0x2a342b))))
            .child(div().absolute().inset_0().child(if new && !paused {
                motion::pulse(ring, motion::TOAST_NEW_MS, 0.45)
            } else {
                ring.into()
            }))
            .when(!glyph.is_empty(), |d| {
                d.child(
                    text(glyph, 10., 10., ink)
                        .font_weight(FontWeight::BOLD)
                        .when(glyph == "i", |d| d.italic()),
                )
            })
            .when(
                matches!(kind, "ongoing" | "connected" | "disconnected"),
                |d| {
                    let dot = crate::icons::icon(
                        r#"<circle cx="12" cy="12" r="12" fill="black" stroke="none"/>"#,
                        6.,
                        ink,
                    );
                    d.child(if paused || kind == "disconnected" {
                        dot.into()
                    } else {
                        motion::pulse(dot, motion::TOAST_LIVE_MS, 0.45)
                    })
                },
            )
    }
    fn pill(status: &str, was: bool, dark: bool) -> Div {
        let (label, tone) = match status {
            "created" => ("New", "new"),
            "scheduled" => ("Scheduled", "new"),
            "cron" => ("Scheduled", ""),
            "permission" => ("Approval", "blocked"),
            "failed" => ("Failed", "blocked"),
            "connected" => ("Live", "new"),
            "disconnected" => ("Offline", "neutral"),
            "reply" => ("Reply", "neutral"),
            "notice" => ("Notice", "neutral"),
            "notstarted" => ("Not started", ""),
            "completed" => ("Done", "completed"),
            _ => (status, status),
        };
        let (bg, fg) = match (tone, dark) {
            ("ongoing", false) => (0xfefce8, 0xa16207),
            ("ongoing", true) => (0x3b341b, 0xfacc15),
            ("blocked", false) => (0xfef2f2, 0xb91c1c),
            ("blocked", true) => (0x3e2524, 0xf87171),
            ("completed", false) => (0xf0fdf4, 0x15803d),
            ("completed", true) => (0x203629, 0x4ade80),
            ("new", false) => (0xe8f2ea, 0x3d5a42),
            ("new", true) => (0x2a342b, 0x9cc3a2),
            (_, true) => (
                0x2c2c2b,
                if tone == "neutral" {
                    0xd4d4d8
                } else {
                    0xa1a1aa
                },
            ),
            (_, false) => (
                0xf6f4ec,
                if tone == "neutral" {
                    0x424842
                } else {
                    0x737971
                },
            ),
        };
        div()
            .flex_none()
            .px(px(7.))
            .py(px(2.))
            .rounded(px(2.))
            .bg(rgb(bg))
            .when(was, |d| d.opacity(0.55))
            .child(
                crate::rows::tracked(&label.to_uppercase(), 9.5, 0.76, fg, FontWeight::BOLD)
                    .font_family(crate::fonts::MONO)
                    .line_height(px(14.)),
            )
    }
    /// Render one notification with its action and dismissal target.
    pub fn card(
        &self,
        id: usize,
        p: Palette,
        paused: bool,
        dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let dark = p.stage == crate::theme::DARK.stage;
        let pick = |l, d| if dark { d } else { l };
        let green = pick(0x3d5a42, 0x9cc3a2);
        let ink = pick(0x131314, 0xf4f4f5);
        let linked = self.path.is_some();
        let solo = self.title.is_empty();
        let lines = if self.tone != "error" {
            2
        } else if linked {
            6
        } else {
            4
        };
        let mut content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .when(self.kind.is_empty(), |d| d.pr(px(22.)));
        if !solo || !self.kind.is_empty() {
            let mut line = div().flex().items_start().gap(px(10.)).min_h(px(20.));
            if !solo {
                line = line.child(
                    text(self.title.clone(), 14., 20., ink)
                        .id(("toast-title", id))
                        // Leave a word space clear before the trailing pills.
                        .when(!self.kind.is_empty(), |d| d.pr(px(3.)))
                        .font_weight(FontWeight::BOLD)
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .line_clamp(2)
                        .overflow_hidden()
                        .tooltip(crate::tooltip::title(self.title.clone())),
                );
            }
            if !self.kind.is_empty() {
                let status = if self.kind == "status" {
                    &self.to
                } else {
                    self.kind
                };
                line = line.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .mt(px(1.))
                        .gap(px(5.))
                        .when(!self.from.is_empty(), |d| {
                            d.child(Self::pill(&self.from, true, dark)).child(
                                text("→", 11., 16.5, 0x737971).font_family(crate::fonts::MONO),
                            )
                        })
                        .child(Self::pill(status, false, dark)),
                );
            }
            content = content.child(line);
        }
        content = content
            .child(
                text(
                    self.message.clone(),
                    if solo { 14. } else { 13. },
                    if solo { 20. } else { 19. },
                    if solo { ink } else { pick(0x424842, 0xa1a1aa) },
                )
                .id(("toast-body", id))
                .whitespace_normal()
                .line_clamp(lines)
                .overflow_hidden()
                .when(!solo, |d| d.mt(px(2.)))
                .tooltip(crate::tooltip::title(self.message.clone())),
            )
            .when_some(self.copy_label, |d, label| {
                d.child(
                    crate::copy::button(("toast-copy", id), label, self.message.clone(), p)
                        .caption(label)
                        .text_color(rgb(ink))
                        .mt(px(6.))
                        .h(px(26.))
                        .px(px(6.))
                        .self_start(),
                )
            })
            .when(linked, |d| {
                d.child(
                    crate::rows::tracked("VIEW TASK →", 10., 1.2, green, FontWeight::BOLD)
                        .mt(px(8.))
                        .font_family(crate::fonts::MONO)
                        .group_hover("toast", |d| d.underline()),
                )
            });
        let hover = pick(0xc9c6b8, 0x5a5a54);
        let close_hover = pick(0xf6f4ec, 0x3a3a36);
        div()
            .id(("toast", id))
            .group("toast")
            .role(if linked { Role::Button } else { Role::Status })
            .aria_label(format!(
                "{} {} {} {} {}",
                self.workspace, self.title, self.from, self.to, self.message
            ))
            .a11y_synthetic_children(crate::rows::announce)
            .relative()
            .occlude()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .overflow_hidden()
            .bg(rgb(pick(0xffffff, 0x1f1f1e)))
            .border_1()
            .border_color(rgb(pick(0xe8e6dc, 0x3a3a36)))
            .rounded(px(8.))
            .shadow(vec![
                BoxShadow::new(px(4.), px(4.), rgba(pick(0xe8e6dcb3, 0x00000059)).into()),
                BoxShadow::new(px(0.), px(10.), rgba(pick(0x1313142e, 0x000000b3)).into())
                    .blur_radius(px(14.))
                    .spread_radius(px(-12.)),
            ])
            .px(px(14.))
            .pt(px(12.))
            .pb(px(14.))
            .when(linked, |d| {
                d.cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(crate::rows::focus_ring)
                    .hover(move |s| s.border_color(rgb(hover)))
            })
            .when(!self.kind.is_empty(), |d| {
                d.child(
                    crate::rows::tracked(
                        &if self.workspace.is_empty() {
                            "AgentRQ".into()
                        } else {
                            self.workspace.clone()
                        }
                        .to_uppercase(),
                        10.,
                        1.4,
                        green,
                        FontWeight::BOLD,
                    )
                    .font_family(crate::fonts::MONO)
                    .mr(px(26.))
                    .mb(px(8.))
                    .line_height(px(14.)),
                )
            })
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .child(self.dot(dark, paused))
                    .child(content),
            )
            .child(
                div()
                    .id(("dismiss-toast", id))
                    .role(Role::Button)
                    .aria_label("Dismiss")
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(crate::rows::focus_ring)
                    .cursor_pointer()
                    .absolute()
                    .top(px(10.))
                    .right(px(10.))
                    .rounded(px(4.))
                    .p(px(2.))
                    .hover(|s| s)
                    .child(crate::motion::feedback(close_hover, 1., 4.))
                    .child(crate::icons::icon(
                        r#"<path stroke-width="2.25" d="M6 6l12 12M18 6 6 18"/>"#,
                        16.,
                        pick(0x737971, 0xa1a1aa),
                    ))
                    .on_click(move |e, w, cx| {
                        cx.stop_propagation();
                        dismiss(e, w, cx)
                    }),
            )
    }
}
/// Position a stack of notifications within the current window.
pub fn toast_stack(w: &Window) -> Div {
    let width = w.viewport_size().width;
    let small = width <= px(640.);
    div()
        .absolute()
        .flex()
        .flex_col_reverse()
        .gap(px(12.))
        .bottom(px(if width < px(768.) { 52. } else { 24. }))
        .right(px(if small { 12. } else { 24. }))
        .w(if small {
            (width - px(24.)).max(px(0.))
        } else {
            px(400.)
        })
}
/// Display a single dismissible text notification.
pub fn toast(
    label: &str,
    w: &Window,
    p: Palette,
    dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    toast_stack(w).child(
        Toast {
            message: label.into(),
            ..Default::default()
        }
        .card(0, p, false, dismiss),
    )
}
