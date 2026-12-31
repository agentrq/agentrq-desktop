// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Native desktop entry point. The OS owns the title bar and window controls.
mod model;
mod options;
mod router;
mod screens;
mod shell;

use gpui::{Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use shell::Desktop;

fn main() -> std::io::Result<()> {
    let opts = options::parse(std::env::args().skip(1)).unwrap_or_else(|message| {
        eprintln!("{message}");
        std::process::exit(2);
    });
    let viewport = size(px(opts.width.into()), px(opts.height.into()));
    let desktop = Desktop::new(opts.path, opts.demo, opts.dark);
    if let Some(file) = opts.output {
        let mut cx = ui::headless::context();
        let window = cx
            .open_window(viewport, |_, cx| cx.new(|_| desktop))
            .unwrap();
        cx.simulate_window_scale_factor_change(window.into(), 1.);
        return ui::headless::save(&mut cx, window.into(), &file);
    }
    guest::application(gpui_platform::application()).run(move |cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some("AgentRQ".into()),
                ..Default::default()
            }),
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, viewport, cx))),
            ..Default::default()
        };
        cx.open_window(options, |_, cx| cx.new(|_| desktop))
            .detach_and_log_err(cx);
        cx.activate(true);
    });
    Ok(())
}
