// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use gpui::{Context, HeadlessAppContext, Role, Toggled, Window, div, prelude::*, px, rgb, size};
use std::{env, fs::File, io::BufWriter, sync::Arc};

mod controls;
mod foundations;
mod icons;
mod picker;
mod theme;

gpui::actions!(gallery, [Next, Previous]);

enum Specimen {
    Controls(gpui::Entity<controls::Controls>),
    Foundations(foundations::Sheet),
    Switch,
    Divider {
        vertical: bool,
    },
    Field {
        size: String,
        label: String,
        value: String,
        description: String,
    },
}

struct Gallery {
    specimen: Specimen,
    root: gpui::FocusHandle,
    dark: bool,
    checked: bool,
}

impl Gallery {
    fn palette(&self) -> (u32, u32, u32, u32) {
        // Stage, track, edge and knob. Tailwind v4 sRGB values at the desktop pin.
        match (self.dark, self.checked) {
            (false, false) => (0xffffff, 0xe5e7eb, 0xd1d5dc, 0xffffff),
            (false, true) => (0xffffff, 0x101828, 0x101828, 0xffffff),
            // Chromium resolves Tailwind zinc-700 one blue level above WebKit.
            (true, false) => (
                0x18181b,
                if cfg!(windows) { 0x3f3f47 } else { 0x3f3f46 },
                0x52525c,
                0x9f9fa9,
            ),
            (true, true) => (0x18181b, 0xffffff, 0xffffff, 0x18181b),
        }
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (background, track, border, knob) = self.palette();
        let stage = div()
            .track_focus(&self.root)
            .on_action(cx.listener(|_, _: &Next, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &Previous, window, cx| window.focus_prev(cx)))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(background));
        match &self.specimen {
            Specimen::Controls(view) => stage.child(view.clone()),
            Specimen::Foundations(sheet) => stage.child(sheet.render(self.dark, window)),
            Specimen::Divider { vertical } => {
                let scale = window.scale_factor();
                let rule = div().id("A009").role(Role::Splitter).bg(rgb(if self.dark {
                    0x27272a
                } else {
                    0xe5e7eb
                }));
                let rule = if *vertical {
                    rule.w(px(scale.round() / scale)).h(px(48.))
                } else {
                    // A CSS border snaps down to whole device pixels.
                    rule.w_full().h(px(scale.floor() / scale)).mt(px(4.))
                };
                stage.child(
                    div()
                        .flex()
                        .items_start()
                        .w(px(144.))
                        .h(px(48.))
                        .child(rule),
                )
            }
            Specimen::Field {
                size,
                label,
                value,
                description,
            } => {
                let dark = self.dark;
                let (height, radius, padding, font, line) = match size.as_str() {
                    "compact" => (36., 4., 12., 12., 18.),
                    "chat" => (32., 4., 8., 13., 18.),
                    _ => (42., 8., 12., 14., 20.),
                };
                let scale = window.scale_factor();
                let border = scale.floor() / scale;
                let outer_height = height - 2. + border * 2.;
                // Label and help line boxes plus two 6px gaps. Snap the top
                // edge after centering the complete form, including the half line.
                let total = 16. + 16.5 + 12. + outer_height;
                let top = ((96. - total) * 0.5 * scale).round() / scale;
                let fill = match (dark, size.as_str()) {
                    (true, "readonly") => 0x18181b,
                    (false, "readonly") => 0xf9fafb,
                    (true, _) => 0x09090b,
                    (false, _) => 0xffffff,
                };
                stage.items_start().child(
                    div()
                        .mt(px(top))
                        .font_family("GalleryInter400")
                        .flex()
                        .flex_col()
                        .w(px(160.))
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_family("GalleryInter700")
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(rgb(if dark { 0xe4e4e7 } else { 0x1e2939 }))
                                .child(label.clone()),
                        )
                        .child(
                            div()
                                .id("SL010")
                                .role(Role::TextInput)
                                .aria_label(label.clone())
                                .flex()
                                .items_center()
                                .h(px(outer_height))
                                .px(px(padding))
                                .rounded(px(radius))
                                .border(px(border))
                                .bg(rgb(fill))
                                .border_color(rgb(if dark { track } else { 0xd1d5dc }))
                                .text_size(px(font))
                                .line_height(px(line))
                                .text_color(rgb(if dark { 0xf4f4f5 } else { 0x101828 }))
                                .child(value.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .line_height(px(16.5))
                                .font_family("GalleryInter500")
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgb(if dark { 0x9f9fa9 } else { 0x6a7282 }))
                                .child(description.clone()),
                        ),
                )
            }
            Specimen::Switch => stage.child(
                div()
                    .id("F020")
                    .focusable()
                    .tab_stop(true)
                    .role(Role::Switch)
                    .aria_label("Notifications")
                    .aria_toggled(if self.checked {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .relative()
                    .w(px(44.))
                    .h(px(24.))
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(border))
                    .bg(rgb(track))
                    .child(
                        div()
                            .id("F021")
                            .absolute()
                            .top(px(3.))
                            .left(px(if self.checked { 23. } else { 3. }))
                            .size(px(16.))
                            .rounded_full()
                            .bg(rgb(knob)),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.checked = !this.checked;
                        cx.notify();
                    })),
            ),
        }
    }
}

fn bind_navigation(cx: &mut gpui::App) {
    cx.bind_keys([
        gpui::KeyBinding::new("tab", Next, None),
        gpui::KeyBinding::new("shift-tab", Previous, None),
    ]);
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    if args
        .first()
        .is_some_and(|arg| arg == "--controls" || arg == "--window" || arg == "--smoke")
    {
        let controls = args[0] == "--controls";
        let panel = args.get(1).cloned().unwrap_or_else(|| "form".into());
        let smoke = args[0] == "--smoke";
        gpui_platform::application().run(move |cx| {
            bind_navigation(cx);
            cx.open_window(Default::default(), move |window, cx| {
                if smoke {
                    window.on_next_frame(|window, cx| {
                        println!(
                            "GPUI frame at {}x on {:?}",
                            window.scale_factor(),
                            window.gpu_specs()
                        );
                        cx.quit();
                    });
                }
                cx.new(|cx| {
                    let root = cx.focus_handle();
                    window.focus(&root, cx);
                    Gallery {
                        specimen: if controls {
                            Specimen::Controls(
                                cx.new(|cx| {
                                    controls::Controls::new(true, false, "live", &panel, cx)
                                }),
                            )
                        } else {
                            Specimen::Switch
                        },
                        root,
                        dark: false,
                        checked: false,
                    }
                })
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
        return;
    }
    let [path, theme, state, scale, extra @ ..] = args.as_slice() else {
        panic!(
            "Expected output.png light|dark state 1|1.5|2 [font label value description] or --window"
        )
    };
    let scale: f32 = scale.parse().unwrap();
    assert!([1., 1.5, 2.].contains(&scale));
    assert!(matches!(theme.as_str(), "light" | "dark"));
    let mut cx = HeadlessAppContext::with_platform(
        // GPUI 0.3 uses NoopTextSystem on headless Windows. Initialize
        // DirectWrite while keeping the rendering surface offscreen.
        gpui_platform::current_platform(!cfg!(windows)).text_system(),
        Arc::new(()),
        || {
            #[cfg(target_os = "windows")]
            return Ok(Some(Box::new(
                gpui_renderer_wgpu::WgpuHeadlessRenderer::new()?,
            )));
            #[cfg(not(target_os = "windows"))]
            gpui_platform::current_headless_renderer()
        },
    );
    let mut viewport = size(px(192.), px(96.));
    let specimen = match (state.as_str(), extra) {
        ("theme" | "controls", [track, width, interaction, face_or_panel, path]) => {
            let width: f32 = width.parse().unwrap();
            viewport = size(px(width), px(if state == "controls" { 648. } else { 580. }));
            let fonts = cx.text_system();
            let names = theme::INTER.map(|w| w.to_string()).into_iter().chain(
                theme::MONO
                    .into_iter()
                    .flat_map(|w| [format!("Monolatin{w}"), format!("Monogreek{w}")]),
            );
            fonts
                .add_fonts(
                    names
                        .map(|name| {
                            std::fs::read(std::path::Path::new(path).join(format!("{name}.ttf")))
                                .unwrap()
                                .into()
                        })
                        .collect(),
                )
                .unwrap();
            println!(
                "Theme {} transition {}ms",
                theme::VERSION,
                theme::TRANSITION_MS
            );
            if state == "controls" {
                Specimen::Controls(cx.new(|cx| {
                    controls::Controls::new(
                        track == "preview",
                        theme == "dark",
                        interaction,
                        face_or_panel,
                        cx,
                    )
                }))
            } else {
                Specimen::Foundations(foundations::Sheet {
                    width,
                    track: track.clone(),
                    state: interaction.clone(),
                    monospace: face_or_panel.clone(),
                })
            }
        }
        ("on" | "off", []) => Specimen::Switch,
        ("horizontal" | "vertical", []) => Specimen::Divider {
            vertical: state == "vertical",
        },
        ("form" | "chat" | "compact" | "readonly", [path, label, value, description]) => {
            let fonts = cx.text_system();
            let weights = [400, 500, 700];
            let faces = weights.map(|weight| {
                let file = std::path::Path::new(path).join(format!("{weight}.ttf"));
                std::fs::read(file).unwrap().into()
            });
            fonts.add_fonts(Vec::from(faces)).unwrap();
            let names = fonts.all_font_names();
            for weight in weights {
                assert!(
                    names.contains(&format!("GalleryInter{weight}")),
                    "Missing Inter {weight}"
                );
            }
            Specimen::Field {
                size: state.clone(),
                label: label.clone(),
                value: value.clone(),
                description: description.clone(),
            }
        }
        _ => panic!("Unknown fixture state or missing inputs"),
    };
    let window = cx
        .open_window(viewport, |_, cx| {
            cx.new(|cx| Gallery {
                specimen,
                root: cx.focus_handle(),
                dark: theme == "dark",
                checked: state == "on",
            })
        })
        .unwrap();
    cx.simulate_window_scale_factor_change(window.into(), scale);
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
        .unwrap();
    let image = cx.capture_screenshot(window.into()).unwrap();
    let mut png = png::Encoder::new(
        BufWriter::new(File::create(path).unwrap()),
        image.width(),
        image.height(),
    );
    png.set_color(png::ColorType::Rgba);
    png.write_header()
        .unwrap()
        .write_image_data(&image)
        .unwrap();
}

#[cfg(test)]
mod tests;
