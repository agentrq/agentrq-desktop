// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! A note's surface owns hover. Links inside it must leave its ink and paper intact.
use super::*;
use gpui::{App, Bounds, BoxShadow, IntoElement, PathBuilder, Pixels, canvas, point};
use ui::motion::{PAPER, mix, transition};

#[derive(Clone, Copy)]
pub(in super::super) enum Board {
    Personal,
    MenuOpen,
    Team,
}

impl Board {
    fn targets(self, hovered: bool, focused: bool) -> (f32, f32) {
        (
            f32::from(hovered || focused || matches!(self, Self::MenuOpen)),
            f32::from(hovered && !matches!(self, Self::Team)),
        )
    }
}

pub(super) fn tape(paper: Paper) -> u32 {
    if paper.name == "amber" {
        0xfcd34d
    } else {
        paper.swatch
    }
}

fn tilt(id: &str) -> f32 {
    const ANGLES: [f32; 6] = [-2., -1.4, -0.8, 0.7, 1.3, 1.9];
    let hash = id.chars().fold(0u32, |h, c| {
        h.wrapping_mul(31)
            .wrapping_add(c.encode_utf16(&mut [0; 2])[0] as u32)
    });
    ANGLES[hash as usize % ANGLES.len()]
}

fn shadows(dark: bool, t: f32) -> Vec<BoxShadow> {
    let layer = |a: (f32, f32, f32), b: (f32, f32, f32), spread: f32| {
        BoxShadow::new(
            px(0.),
            px(mix(a.0, b.0, t)),
            rgb(0).alpha(mix(a.2, b.2, t)).into(),
        )
        .blur_radius(px(mix(a.1, b.1, t) * 0.5))
        .spread_radius(px(spread))
    };
    vec![
        layer(
            if dark { (2., 4., 0.3) } else { (1., 2., 0.06) },
            (1., 2., 0.08),
            0.,
        ),
        layer(
            if dark {
                (16., 32., 0.45)
            } else {
                (10., 20., 0.25)
            },
            (14., 28., 0.35),
            -12.,
        ),
    ]
}

pub(super) fn paper_shape(color: u32, angle: f32, radius: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, (), w, _| {
            let (sin, cos) = angle.to_radians().sin_cos();
            let center = bounds.center();
            let rotate =
                |x: Pixels, y: Pixels| center + point(x * cos - y * sin, x * sin + y * cos);
            // Tape is translucent. Only the paper needs a second fill for its rim.
            for inset in [0., 1.] {
                if radius <= 2. && inset > 0. {
                    break;
                }
                let x = bounds.size.width * 0.5 - px(inset);
                let y = bounds.size.height * 0.5 - px(inset);
                if x <= px(0.) || y <= px(0.) {
                    return;
                }
                let r = px(radius - inset).min(x).min(y);
                let mut path = PathBuilder::fill();
                path.move_to(rotate(-x + r, -y));
                for (a, b, c) in [
                    (rotate(x - r, -y), rotate(x, -y), rotate(x, -y + r)),
                    (rotate(x, y - r), rotate(x, y), rotate(x - r, y)),
                    (rotate(-x + r, y), rotate(-x, y), rotate(-x, y - r)),
                    (rotate(-x, -y + r), rotate(-x, -y), rotate(-x + r, -y)),
                ] {
                    path.line_to(a);
                    path.curve_to(c, b);
                }
                path.close();
                if let Ok(path) = path.build() {
                    let fill = if inset == 0. && radius > 2. {
                        rgb(color).blend(rgba(0x0000000f))
                    } else {
                        rgb(color)
                    };
                    w.paint_path(path, fill);
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

#[derive(IntoElement)]
struct PaperCard {
    board: Board,
    id: String,
    paper: Paper,
    dark: bool,
    body: Div,
    raise: bool,
}

impl RenderOnce for PaperCard {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = w.use_keyed_state(format!("paper-{}", self.id), cx, |_, cx| {
            (false, cx.focus_handle())
        });
        let (hovered, scope) = state.read(cx).clone();
        let (straight, lifted) = self.board.targets(hovered, scope.contains_focused(w, cx));
        let t = transition(format!("tilt-{}", self.id), straight, PAPER, w, cx);
        let shadow = transition(format!("shadow-{}", self.id), lifted, PAPER, w, cx);
        let angle = tilt(&self.id) * (1. - t);
        let surface = column()
            .id(format!("card-{}", self.id))
            .track_focus(&scope)
            .on_hover(move |inside, _, cx| {
                state.update(cx, |s, cx| {
                    s.0 = *inside;
                    cx.notify()
                })
            })
            .relative()
            .size_full()
            .rounded(px(6.))
            .shadow(shadows(self.dark, shadow))
            .child(paper_shape(self.paper.bg, angle, 6.))
            .child(
                div()
                    .absolute()
                    .top(px(-10.))
                    .left(gpui::relative(0.5))
                    .ml(px(-40. + angle.to_radians().sin() * 144.))
                    .w(px(80.))
                    .h(px(20.))
                    .opacity(0.8)
                    .child(paper_shape(tape(self.paper), angle - 2., 2.)),
            )
            .child(self.body.p(px(1.)));
        // Deferring a focused card moves its controls to the end of the tab
        // order mid-traversal and can strand focus before the window menu.
        if hovered && self.raise {
            ui::Layer::Page.wrap(surface).into_any_element()
        } else {
            surface.into_any_element()
        }
    }
}

pub(in super::super) fn card(
    board: Board,
    id: &str,
    paper: Paper,
    dark: bool,
    body: Div,
    raise: bool,
) -> Div {
    column().flex_1().min_w_0().h(px(288.)).child(PaperCard {
        board,
        id: id.into(),
        paper,
        dark,
        body,
        raise,
    })
}

pub(in super::super) fn link(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &Cx,
    act: impl Fn(&mut Desktop, &mut Window, &mut Cx) + 'static,
) -> Stateful<Div> {
    let label = label.into();
    let target = ui::scale::target(row(), id);
    #[cfg(test)]
    let target = ui::rows::watch_target(target, label.clone());
    target
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .focus_visible(ui::rows::focus_ring)
        .on_click(cx.listener(move |d, _, w, cx| {
            act(d, w, cx);
            cx.notify()
        }))
}

#[test]
fn card_states_and_tape() {
    assert_eq!(Board::MenuOpen.targets(false, false), (1., 0.));
    for board in [Board::Personal, Board::Team] {
        assert_eq!(board.targets(false, false), (0., 0.));
        assert_eq!(board.targets(false, true), (1., 0.));
    }
    for focused in [true, false] {
        assert_eq!(Board::Personal.targets(true, focused), (1., 1.));
        assert_eq!(Board::Team.targets(true, focused), (1., 0.));
    }
    assert_eq!(
        PAPERS.map(tape),
        [
            0xfef08a, 0xfbcfe8, 0xbbf7d0, 0xbfdbfe, 0xfecdd3, 0xe9d5ff, 0xfcd34d
        ]
    );
}

#[test]
fn stable_angles_and_shadows() {
    for (id, angle) in [
        ("0", -2.),
        ("1", -1.4),
        ("2", -0.8),
        ("3", 0.7),
        ("4", 1.3),
        ("5", 1.9),
        ("d0", 1.3),
    ] {
        assert_eq!(tilt(id), angle);
    }
    for dark in [true, false] {
        assert_eq!(shadows(dark, 1.)[1].blur_radius, px(14.));
        assert_eq!(
            shadows(dark, 0.)[1].blur_radius,
            px(if dark { 16. } else { 10. })
        );
    }
}
