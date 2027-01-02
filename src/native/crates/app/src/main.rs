// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Native desktop entry point. macOS draws the controls over our title bar.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// Keep visible hints and editor accessibility labels on the same platform
// convention. Both modifiers remain accepted by the keyboard handlers.
macro_rules! shortcut_hint {
    ($before:literal, $key:literal, $after:literal) => {
        if cfg!(target_os = "macos") {
            concat!($before, "⌘", $key, $after)
        } else {
            concat!($before, "Ctrl+", $key, $after)
        }
    };
    ($before:literal, enter, $after:literal) => {
        if cfg!(target_os = "macos") {
            shortcut_hint!($before, "Return", $after)
        } else {
            shortcut_hint!($before, "Enter", $after)
        }
    };
}

#[test]
fn hints_match_platform_in_prose_and_keycaps() {
    let labels = [
        shortcut_hint!("(", enter, " to send)"),
        shortcut_hint!("", "K", ""),
        shortcut_hint!("", "S", ""),
    ];
    #[cfg(target_os = "macos")]
    assert_eq!(labels, ["(⌘Return to send)", "⌘K", "⌘S"]);
    #[cfg(not(target_os = "macos"))]
    assert_eq!(labels, ["(Ctrl+Enter to send)", "Ctrl+K", "Ctrl+S"]);
}

mod agent_picker;
mod attachment;
mod conversation;
mod drafts;
mod model;
mod navigation;
mod options;
mod questions;
mod records;
mod router;
mod screens;
mod shell;
mod worker;

use gpui::{Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use shell::Desktop;
fn main() -> std::io::Result<()> {
    let mut link = None;
    let args = std::env::args().skip(1).filter(|s| {
        if system::route(s).is_some() {
            link = Some(s.clone());
        }
        // A link to nothing known still opens the app, not the usage line.
        !system::is_link(s)
    });
    let opts = options::parse(args).unwrap_or_else(|message| {
        eprintln!("{message}");
        std::process::exit(2);
    });
    let viewport = size(px(opts.width.into()), px(opts.height.into()));
    let desktop = Desktop::new(opts.path, opts.demo, opts.dark);
    if let Some(file) = opts.output {
        let mut cx = ui::headless::context();
        let window = cx
            .open_window(viewport, |_, cx| {
                cx.new(|cx| shell::DesktopWindow(cx.new(|_| desktop)))
            })
            .unwrap();
        cx.simulate_window_scale_factor_change(window.into(), 1.);
        return ui::headless::save(&mut cx, window.into(), &file);
    }
    let root = system::directory()?;
    system::install_panic_log(root.join("logs"));
    let (events, inbox) = system::channel();
    if !system::primary(&root, link.as_deref(), events.clone())? {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    if let Err(message) = system::graphics::check() {
        guest::startup_error(message);
        return Err(std::io::Error::other(message));
    }
    let app = guest::application(gpui_platform::application());
    events.attach(&app);
    app.run(move |cx| {
        ui::fonts::install(cx.text_system());
        let updates = system::updates::Settings::installed(opts.demo);
        cx.set_global(updates);
        #[cfg(target_os = "linux")]
        cx.set_global(ui::editor::ClipboardFiles(guest::clipboard_files));
        if updates.enabled {
            system::register_links();
        }
        system::install(cx, events.clone(), updates.enabled);
        cx.set_global(events.clone());
        let logs = root.join("logs");
        cx.on_app_quit(move |_| {
            // A worker may have recovered from a panic before normal quit.
            let _ = system::take_crash_notice(&logs);
            async {}
        })
        .detach();
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let (bounds, display_id) = if opts.demo && system::smoke_directory().is_none() {
            (
                WindowBounds::Windowed(Bounds::centered(None, viewport, cx)),
                None,
            )
        } else {
            system::restore(&root, cx)
        };
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(system::PRODUCT.into()),
                appears_transparent: cfg!(target_os = "macos"),
                traffic_light_position: cfg!(target_os = "macos")
                    .then(|| shell::traffic_lights(px(40.))),
            }),
            app_owns_titlebar_drag: cfg!(target_os = "macos"),
            app_id: Some(
                system::app_icon::launcher_entry_name(system::BINARY)
                    .trim_end_matches(".desktop")
                    .to_owned(),
            ),
            window_bounds: Some(bounds),
            display_id,
            ..Default::default()
        };
        cx.open_window(options, |w, cx| {
            let desktop = cx.new(|cx| {
                #[cfg(feature = "preview")]
                if system::smoke_directory().is_some() {
                    shell::smoke::run(w, cx);
                }
                let mut desktop = desktop;
                desktop.crash_log = system::take_crash_notice(&root.join("logs"));
                desktop.follow_system(w, cx);
                desktop.connect(cx);
                system::listen(
                    w,
                    cx,
                    events,
                    inbox,
                    root,
                    desktop.recent(),
                    Desktop::cancel_voice,
                    |desktop: &mut Desktop, event, cx| match event {
                        system::Event::OpenFailed(target) => desktop.open_failed(target, cx),
                        system::Event::Navigate(path) => desktop.visit(path),
                        system::Event::Menu(system::Command::Action(action)) => {
                            desktop.system_action(action)
                        }
                        system::Event::Menu(
                            cmd @ (system::Command::CopyUrl | system::Command::OpenInBrowser),
                        ) => desktop.page_command(cmd, cx),
                        _ => {}
                    },
                );
                desktop
            });
            cx.new(|_| shell::DesktopWindow(desktop))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    Ok(())
}
