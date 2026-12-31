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
struct Background(#[allow(dead_code)] client::live::Live);
impl gpui::Global for Background {}
struct Account(client::session::Session);
impl gpui::Global for Account {}

fn main() -> std::io::Result<()> {
    let mut link = None;
    let args = std::env::args().skip(1).filter(|s| {
        if system::route(s).is_some() {
            link = Some(s.clone());
            false
        } else {
            true
        }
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
            .open_window(viewport, |_, cx| cx.new(|_| desktop))
            .unwrap();
        cx.simulate_window_scale_factor_change(window.into(), 1.);
        return ui::headless::save(&mut cx, window.into(), &file);
    }
    let root = system::directory()?;
    let (events, inbox) = system::channel();
    if !system::primary(&root, link.as_deref(), events.clone())? {
        return Ok(());
    }
    let app = guest::application(gpui_platform::application());
    events.attach(&app);
    app.run(move |cx| {
        if !opts.demo
            && let Ok(mut profiles) = client::session::Profiles::open(root.clone())
            && let Ok(profile) = profiles.active()
        {
            if let Ok(live) = client::live::Live::start(profile.api.clone()) {
                let mut frames = live.subscribe();
                let sender = events.clone();
                std::thread::spawn(move || {
                    while let Some(frame) = frames.blocking_recv() {
                        for event in &frame.events {
                            sender.task_event(
                                &event.kind,
                                &event.payload,
                                &|id| {
                                    frame
                                        .state
                                        .workspaces
                                        .get(id)
                                        .and_then(|w| w.name.clone())
                                        .unwrap_or_default()
                                },
                                &[],
                            );
                        }
                    }
                });
                cx.set_global(Background(live));
            }
            cx.set_global(terminal::SessionClient(profile.api.clone()));
            cx.set_global(Account(profile));
        }
        let updates=system::updates::Settings::default();
        cx.set_global(updates);
        system::install(cx, events.clone(), updates.enabled);
        cx.set_global(events.clone());
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some("AgentRQ".into()),
                ..Default::default()
            }),
            app_id: Some(
                system::app_icon::launcher_entry_name("agentrq-desktop-native")
                    .trim_end_matches(".desktop")
                    .to_owned(),
            ),
            window_bounds: Some(if opts.demo {
                WindowBounds::Windowed(Bounds::centered(None, viewport, cx))
            } else {
                system::restore(&root, cx)
            }),
            ..Default::default()
        };
        cx.open_window(options, |w, cx| {
            cx.new(|cx| {
                system::listen(
                    w,
                    cx,
                    events,
                    inbox,
                    root,
                    desktop.recent(),
                    |desktop: &mut Desktop, event, cx| match event {
                        system::Event::Navigate(path) => desktop.visit(path),
                        system::Event::Menu(system::Command::Action(system::ActionId::LogOut)) => {
                            desktop.close_guest(cx);
                            if cx.has_global::<Background>() {
                                cx.remove_global::<Background>();
                            }
                            if cx.has_global::<Account>() {
                                let session = cx.remove_global::<Account>().0;
                                cx.remove_global::<terminal::SessionClient>();
                                std::thread::spawn(move || {
                                    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                                        .enable_all()
                                        .build()
                                    {
                                        let _ = rt.block_on(session.sign_out());
                                    }
                                });
                            }
                            desktop.visit("/login".into())
                        }
                        system::Event::Menu(system::Command::Action(action)) => {
                            desktop.system_action(action)
                        }
                        _ => {}
                    },
                );
                desktop
            })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    Ok(())
}
