// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use gpui::{Context, HeadlessAppContext, Role, Toggled, Window, div, prelude::*, px, rgb, size};
use std::{env, fs::File, io::BufWriter, sync::Arc};

gpui::actions!(gallery, [Next, Previous]);

struct Switch {
    root: gpui::FocusHandle,
    dark: bool,
    checked: bool,
}

impl Switch {
    fn palette(&self) -> (u32, u32, u32, u32) {
        // Stage, track, edge and knob. Tailwind v4 sRGB values at the desktop pin.
        match (self.dark, self.checked) {
            (false, false) => (0xffffff, 0xe5e7eb, 0xd1d5dc, 0xffffff),
            (false, true) => (0xffffff, 0x101828, 0x101828, 0xffffff),
            (true, false) => (0x18181b, 0x3f3f46, 0x52525c, 0x9f9fa9),
            (true, true) => (0x18181b, 0xffffff, 0xffffff, 0x18181b),
        }
    }
}

impl Render for Switch {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (background, track, border, knob) = self.palette();
        div()
            .track_focus(&self.root)
            .on_action(cx.listener(|_, _: &Next, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &Previous, window, cx| window.focus_prev(cx)))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(background))
            .child(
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
            )
    }
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    if args
        .first()
        .is_some_and(|arg| arg == "--window" || arg == "--smoke")
    {
        let smoke = args[0] == "--smoke";
        gpui_platform::application().run(move |cx| {
            cx.bind_keys([
                gpui::KeyBinding::new("tab", Next, None),
                gpui::KeyBinding::new("shift-tab", Previous, None),
            ]);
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
                    Switch {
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
    let [path, theme, state, scale] = args.as_slice() else {
        panic!("Expected output.png light|dark off|on 1|1.5|2 or --window")
    };
    let scale: f32 = scale.parse().unwrap();
    assert!([1., 1.5, 2.].contains(&scale));
    assert!(matches!(theme.as_str(), "light" | "dark") && matches!(state.as_str(), "off" | "on"));
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_platform(true).text_system(),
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
    let window = cx
        .open_window(size(px(192.), px(96.)), |_, cx| {
            cx.new(|cx| Switch {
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
