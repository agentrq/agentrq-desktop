// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use crate::{icons::*, theme::*};
use gpui::{BoxShadow, Div, div, prelude::*, px, rgb, rgba};

pub struct Sheet {
    pub width: f32,
    pub track: String,
    pub state: String,
    pub monospace: String,
}

fn at(x: f32, y: f32) -> Div {
    div().absolute().left(px(x)).top(px(y))
}

impl Sheet {
    pub fn render(&self, dark: bool, window: &gpui::Window) -> Div {
        let scale = window.scale_factor();
        let shift = baseline_shift(scale);
        let p = if dark { DARK } else { LIGHT };
        let preview = self.track == "preview";
        let reduced = self.state == "reduce";
        let ms = if reduced || self.state == "motion" {
            250
        } else {
            0
        };
        let mut sheet = div()
            .relative()
            .size_full()
            .bg(rgb(p.stage))
            .text_color(rgb(p.ink))
            .font(face(false, 400))
            .text_size(px(12.))
            .line_height(px(LINE_HEIGHT));
        for (i, color) in [
            rgb(p.accent),
            p.wash_on(rgb(p.stage)),
            rgb(p.ink),
            rgb(p.quiet),
            rgb(p.line),
        ]
        .into_iter()
        .enumerate()
        {
            sheet = sheet.child(at(16. + i as f32 * 34., 16.).size(px(24.)).bg(color));
        }
        for (i, w) in INTER.into_iter().enumerate() {
            sheet = sheet.child(
                at(16., 48. + shift + i as f32 * LINE_HEIGHT)
                    .font(face(false, w))
                    .child(format!("Inter {w} Ag 019 fi → …")),
            );
        }
        for (i, w) in MONO.into_iter().enumerate() {
            // Fontsource ships Greek separately and leaves box drawing to the OS.
            let mut greek = face(true, w);
            greek.family = format!("GalleryMonogreek{w}").into();
            sheet = sheet.child(
                at(16., 128. + i as f32 * LINE_HEIGHT)
                    .flex()
                    .font(face(true, w))
                    .child(format!("Mono {w} "))
                    .child(div().font_family(self.monospace.clone()).child("├─"))
                    .child(" ")
                    .child(div().font(greek).child("λ"))
                    .child(" 012"),
            );
        }
        let mut glyphs = at(16., 168.)
            .flex()
            .gap(px(10.))
            .child(icon(FORK, MARK, p.ink));
        if preview {
            for path in [AGENT, PERSON, AGENT] {
                glyphs = glyphs.child(icon(path, MARK, p.quiet));
            }
            for tone in TONES {
                glyphs = glyphs.child(mark(tone, p, ms, reduced));
            }
        }
        sheet = sheet.child(glyphs);
        for (x, breaks) in [(16., true), (self.width / 2., self.track == "pins")] {
            sheet = sheet.child(at(x, 192.).line_height(px(12. * MARKDOWN_LEADING)).child(
                if breaks {
                    "First line\nNext line"
                } else {
                    "First line Next line"
                },
            ));
        }
        let hover = self.state == "hover";
        let focus = self.state == "focus";
        let m = metrics(
            self.width,
            self.state == "touch",
            hover,
            self.state == "menu-focus",
        );
        let border = scale.floor() / scale;
        if self.track != "pins" {
            sheet = sheet.child(self.action(&m, p, dark, window, focus));
        }
        if preview {
            for (i, tone) in TONES.into_iter().enumerate() {
                let active = i == 0 && hover;
                let link_hover = i == 0 && self.state == "link-hover";
                let row = metrics(
                    self.width,
                    false,
                    active || link_hover,
                    i == 0 && self.state == "menu-focus",
                );
                let y = 360. + ROW_GAP + i as f32 * (ROW_HEIGHT + ROW_GAP);
                let offset = if i == 0 { 5. } else { ROW_GAP };
                let elbow = at(32., y - offset)
                    .w(px(10.))
                    .h(px(ROW_HEIGHT / 2. + offset))
                    .border_l(px(border))
                    .border_b(px(border))
                    .rounded_bl(px(RADIUS))
                    .border_color(rgb(p.rail));
                sheet = sheet.child(elbow);
                if i + 1 < TONES.len() {
                    sheet = sheet.child(
                        at(32., y - ROW_GAP)
                            .w(px(border))
                            .h(px(ROW_HEIGHT + ROW_GAP))
                            .bg(rgb(p.rail)),
                    );
                }
                let muted = matches!(tone, Tone::Completed | Tone::Idle);
                let label = match tone {
                    Tone::Ongoing => "An ongoing task with a long title that must truncate".into(),
                    Tone::Idle => "No task".into(),
                    _ => format!("{tone:?}").to_lowercase(),
                };
                sheet = sheet.child(
                    at(46., y)
                        .w(px(230.))
                        .h(px(ROW_HEIGHT))
                        .rounded(px(RADIUS))
                        .when(link_hover, |el| el.bg(rgb(p.line)))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .pl(px(4.))
                        .pr(px(if row.compact { 48. } else { 28. }))
                        .child(
                            div()
                                .flex_none()
                                .size(px(18.))
                                .rounded_full()
                                .border(px(border))
                                .border_color(rgb(if dark { p.rail } else { p.line }))
                                .bg(rgb(if dark { p.line } else { p.stage }))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(FORK, 10., p.muted)),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .relative()
                                .top(px(shift))
                                .text_color(rgb(if link_hover {
                                    p.ink
                                } else if muted {
                                    p.muted
                                } else {
                                    p.quiet
                                }))
                                .child(label),
                        ),
                );
                if row.mark_visible {
                    sheet = sheet.child(
                        at(if row.compact { 236. } else { 254. }, y + 7.)
                            .id(("mark", i))
                            .aria_label(tone.label())
                            .child(mark(tone, p, ms, reduced)),
                    );
                }
                if row.menu_visible {
                    if i == 0 && self.state == "menu-focus" && cfg!(target_os = "linux") {
                        // WebKitGTK system outline, sampled separately from the CSS action ring.
                        sheet = sheet.child(
                            at(252., y + 3.)
                                .size(px(22.))
                                .rounded(px(6.))
                                .border(px(2.))
                                .border_color(rgb(if dark { 0x2e6ebb } else { 0x5c9ce9 })),
                        );
                    }
                    sheet = sheet.child(
                        at(254., y + 5.)
                            .size(px(18.))
                            .rounded(px(4.))
                            .p(px(2.))
                            .when(active, |el| el.bg(rgba(p.menu_hover)))
                            .child(icon(MENU, MARK, if active { p.ink } else { p.muted })),
                    );
                }
            }
        }
        sheet
    }

    fn action(
        &self,
        m: &Metrics,
        p: Palette,
        dark: bool,
        window: &gpui::Window,
        focus: bool,
    ) -> Div {
        let scale = window.scale_factor();
        let border = scale.floor() / scale;
        let label = "EXPORT";
        let font = face(false, 900);
        let run = gpui::TextRun {
            len: label.len(),
            font: font.clone(),
            color: rgb(p.button).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line(label.into(), px(11.), &[run], None);
        // Use cumulative advances so device snapping doesn't compound per letter.
        let text = div()
            .relative()
            .w(shaped.width + px(TRACKING * label.len() as f32))
            .h(px(20.))
            .font(font)
            .text_color(rgb(p.button))
            .text_size(px(11.))
            .line_height(px(20.))
            .children(label.char_indices().map(|(i, c)| {
                div()
                    .absolute()
                    .left(shaped.x_for_index(i) + px(TRACKING * i as f32))
                    .child(c.to_string())
            }));
        let button = div()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .px(px(20.))
            .h(px(if m.action_height == 44. {
                44.
            } else {
                36. + 2. * border
            }))
            .rounded(px(4.))
            .border(px(border))
            .border_color(rgb(if dark { p.rail } else { p.line }))
            .bg(rgb(if self.state == "action-hover" {
                p.hover
            } else {
                p.stage
            }))
            .when(focus, |el| {
                el.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), rgba(p.ring).into())
                        .spread_radius(px(FOCUS_RING)),
                ])
            })
            .child(icon(EXPORT, MARK, p.button))
            .child(text);
        at(16., 256.)
            .right(px(16.))
            .flex()
            .gap(px(m.gap))
            .when(m.stacked, |el| el.flex_col().items_end())
            .when(!m.stacked, |el| el.items_center())
            .child(
                div()
                    .relative()
                    .top(px(baseline_shift(scale)))
                    .when(m.stacked, |el| el.w_full())
                    .when(!m.stacked, |el| el.flex_1())
                    .child("Download a copy of your workspace data and settings."),
            )
            .child(button)
    }
}
