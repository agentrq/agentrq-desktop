// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use gpui::{App, IntoElement};
use ui::tooltip::FocusHint;

#[derive(IntoElement)]
pub(super) struct Gauge(pub crate::conversation::usage::Usage, pub Palette);

impl RenderOnce for Gauge {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self(report, p) = self;
        let dark = p.stage == theme::DARK.stage;
        let percent = ui::motion::transition(
            "context-progress",
            report.percent,
            ui::motion::PROGRESS,
            w,
            cx,
        );
        let ink = if percent >= 90. {
            0xfb2c36
        } else if percent >= 75. {
            0xfe9a00
        } else if dark {
            0xd4d4d8
        } else {
            0x6a7282
        };
        let track = if dark { 0x52525c } else { 0xd1d5dc };
        let circle = |dash: &str, color| {
            icon(
                &format!(
                    r#"<circle cx="12" cy="12" r="9.6" stroke-width="4.2" transform="rotate(-90 12 12)" {dash}/>"#
                ),
                14.,
                color,
            )
        };
        let circumference = std::f32::consts::TAU * 9.6;
        let arc = format!(
            r#"stroke-dasharray="{circumference}" stroke-dashoffset="{}""#,
            circumference * (1. - percent / 100.)
        );
        let control = row()
            .id("context-gauge")
            .role(Role::Image)
            .aria_label(report.label.clone())
            .focus_visible(ui::rows::focus_ring)
            .size(px(24.))
            .flex_none()
            .justify_center()
            .rounded(px(2.))
            .bg(rgba(if dark { 0x3f3f4680 } else { 0xf3f4f6ff }))
            .child(
                div()
                    .relative()
                    .size(px(14.))
                    .child(circle("", track))
                    .when(percent > 0., |d| {
                        d.child(circle(&arc, ink).absolute().inset_0())
                    }),
            );
        FocusHint {
            id: "usage-focus".into(),
            control,
            label: report.label.into(),
            side: Side::Top,
            palette: p,
        }
    }
}
