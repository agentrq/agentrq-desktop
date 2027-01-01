// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Preview only. The package job owns the loopback fixture, desktop captures
//! and process checks. Drive the same live GPUI window as a normal launch.
use super::*;
use gpui::{AsyncWindowContext, Keystroke, size};
use std::{fs, time::Duration};

const THREAD: &str = "/tasks/active/w3/t3";

use crate::router::sample_routes as routes;

#[test]
fn smoke_visits_concrete_routes() {
    let paths: Vec<_> = routes().collect();
    assert!(paths.contains(&"/tasks/active/w1/t1".into()));
    assert!(paths.iter().all(|s| !s.contains(':')));
}

async fn frame(cx: &mut AsyncWindowContext) {
    let (tx, rx) = async_channel::bounded(1);
    cx.on_next_frame(move |_, _| {
        let _ = tx.try_send(());
    });
    cx.update(|w, _| w.refresh()).unwrap();
    rx.recv().await.unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(100))
        .await;
}

async fn capture(name: &str, cx: &mut AsyncWindowContext) {
    frame(cx).await;
    #[cfg(windows)]
    cx.update(|w, _| {
        let frame = system::frame_bounds(w).get_bounds();
        assert!(
            frame.top() >= px(0.),
            "{name}: title bar off screen {frame:?}"
        );
    })
    .unwrap();
    fs::write("capture", name).unwrap();
    while std::path::Path::new("capture").exists() {
        frame(cx).await;
    }
}

async fn released(cx: &mut AsyncWindowContext) {
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    while !guest::smoke::released() {
        assert!(
            std::time::Instant::now() < deadline,
            "guest view or private store retained"
        );
        frame(cx).await;
    }
}

pub fn run(w: &Window, cx: &mut Context<Desktop>) {
    cx.spawn_in(w, async move |app, cx| {
        macro_rules! view {
            ($f:expr) => {
                app.update_in(cx, $f).unwrap()
            };
        }
        macro_rules! key {
            ($s:expr) => {{
                cx.update(|w, cx| w.dispatch_keystroke(Keystroke::parse($s).unwrap(), cx))
                    .unwrap();
                frame(cx).await;
            }};
        }
        let phase = std::env::var("AGENTRQ_SMOKE_PHASE").unwrap();
        let url = std::env::var("AGENTRQ_SERVER_URL").unwrap();
        assert!(
            url.strip_prefix("http://127.0.0.1:")
                .unwrap()
                .parse::<u16>()
                .is_ok()
        );
        frame(cx).await;
        if matches!(phase.as_str(), "password" | "provider") {
            while !view!(|d, _, _| d.connection.locked) {
                frame(cx).await;
            }
            view!(|d, _, cx| d.probe_server(cx));
            while !view!(|d, _, _| d.connection.config.is_some()) {
                frame(cx).await;
            }
            if phase == "password" {
                view!(
                    |d, w, cx| w.focus(&d.connection.secret.as_ref().unwrap().focus_handle(cx), cx)
                );
                frame(cx).await;
                for k in ["s", "m", "o", "k", "e", "enter"] {
                    key!(k);
                }
            } else {
                view!(|d, _, cx| d.login(Some("oauth2/local"), cx));
            }
            while !view!(|d, _, _| {
                assert!(
                    d.connection.busy || d.connection.signed,
                    "sign-in ended before verification: {:?}",
                    d.toast
                );
                d.connection.signed
            }) {
                frame(cx).await;
            }
            let deadline = std::time::Instant::now() + Duration::from_secs(12);
            while !view!(|d, _, _| d.account_picture().is_some()) {
                assert!(
                    std::time::Instant::now() < deadline,
                    "profile picture missing after sign-in"
                );
                frame(cx).await;
            }
            if phase == "provider" {
                released(cx).await;
            }
            capture(&phase, cx).await;
        } else {
            let local = client::local::Local::open(
                &system::directory().unwrap(),
                "default",
                &url,
                "demo",
                "",
            )
            .unwrap();
            view!(|d, _, cx| {
                d.connection.drafts =
                    crate::drafts::Drafts::start(local, async_channel::unbounded().0);
                d.visit(THREAD.into());
                cx.notify();
            });
            frame(cx).await;
            let task = Key::from_path(THREAD).unwrap();
            let field = view!(|d, w, cx| {
                let f = d.threads[&task].editor.clone().unwrap();
                w.focus(&f.focus_handle(cx), cx);
                f
            });
            frame(cx).await;
            if phase == "start" {
                for letter in ["d", "r", "a", "f", "t"] {
                    key!(letter);
                }
            }
            assert_eq!(view!(|_, _, cx| field.read(cx).value().to_owned()), "draft");
            if phase.starts_with("restart") {
                capture("restored", cx).await;
            } else {
                for route in routes() {
                    eprintln!("visit {route}");
                    view!(|d, _, cx| {
                        d.visit(route);
                        cx.notify();
                    });
                    frame(cx).await;
                }
                // The Windows runner has a 1024 × 720 work area including the frame.
                let (wide, height) = if cfg!(windows) {
                    (1000., 670.)
                } else {
                    (1050., 720.)
                };
                for (dark, width) in [(true, 420.), (false, wide)] {
                    view!(|d, w, cx| {
                        d.visit(THREAD.into());
                        d.dark = dark;
                        w.resize(size(px(width), px(height)));
                        w.focus(d.focus.as_ref().unwrap(), cx);
                        cx.notify();
                    });
                    capture(if dark { "narrow" } else { "wide" }, cx).await;
                    assert_eq!(
                        view!(|_, w, _| w.viewport_size().width.as_f32() < 768.),
                        dark
                    );
                }
                key!("f1");
                assert!(view!(|d, _, _| d.popup == Some(Popup::Help)));
                capture("help", cx).await;
                key!("escape");
                assert!(view!(|d, _, _| d.popup.is_none()));
                // A page nobody serves says so instead of loading forever.
                #[cfg(target_os = "macos")]
                {
                    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                    let port = free.local_addr().unwrap().port();
                    drop(free);
                    view!(|d, _, cx| {
                        d.panel_url = Some(format!("http://127.0.0.1:{port}/"));
                        d.panel = true;
                        cx.notify();
                    });
                    frame(cx).await;
                    let panel = view!(|d, _, _| d.guest.clone().unwrap());
                    let deadline = std::time::Instant::now() + Duration::from_secs(10);
                    while !view!(|_, _, cx| panel.read(cx).load_failed()) {
                        assert!(
                            std::time::Instant::now() < deadline,
                            "no word about an unreachable page"
                        );
                        frame(cx).await;
                    }
                    view!(|d, _, cx| d.close_guest(cx));
                    released(cx).await;
                }
                for name in ["browser", "timer", "socket", "audio", "html", "pdf", "png"] {
                    view!(|d, _, cx| {
                        if name == "browser" {
                            d.connection.drafts.browser.page = format!("{url}/browser");
                            d.panel = true;
                        } else if matches!(name, "timer" | "socket" | "audio") {
                            d.panel_url = Some(format!("{url}/{name}"));
                            d.panel = true;
                        } else {
                            let file = format!("sample.{name}");
                            let bytes = fs::read(&file).unwrap();
                            d.show_file(&task, d.request, crate::attachment::open(file, "", bytes));
                        }
                        cx.notify();
                    });
                    frame(cx).await;
                    let panel = view!(|d, _, _| d.guest.clone().unwrap());
                    while !view!(|_, _, cx| panel.read(cx).smoke_ready(true)) {
                        frame(cx).await;
                    }
                    #[cfg(target_os = "macos")]
                    if name == "browser" {
                        // Autofocus can run after the load callback. Give the
                        // normal panel poll time to return focus to the app.
                        let deadline = std::time::Instant::now() + Duration::from_secs(2);
                        while view!(|_, _, cx| panel.read(cx).page_holds_keyboard()) {
                            assert!(
                                std::time::Instant::now() < deadline,
                                "restored page kept the keyboard for two seconds"
                            );
                            frame(cx).await;
                        }
                    }
                    view!(|_, _, cx| panel.read(cx).focus_page());
                    capture(name, cx).await;
                    if name == "browser" {
                        // A click beside the page brings the keyboard back.
                        #[cfg(target_os = "macos")]
                        {
                            assert!(view!(|_, _, cx| panel.read(cx).page_holds_keyboard()));
                            cx.update(|w, cx| {
                                let position = gpui::point(px(8.), px(300.));
                                w.dispatch_event(
                                    gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
                                        position,
                                        click_count: 1,
                                        ..Default::default()
                                    }),
                                    cx,
                                );
                                w.dispatch_event(
                                    gpui::PlatformInput::MouseUp(gpui::MouseUpEvent {
                                        position,
                                        click_count: 1,
                                        ..Default::default()
                                    }),
                                    cx,
                                );
                            })
                            .unwrap();
                            assert!(!view!(|_, _, cx| panel.read(cx).page_holds_keyboard()));
                        }
                        key!("f10");
                        assert!(view!(|d, _, _| d.commands.is_some()));
                        while !view!(|_, _, cx| panel.read(cx).smoke_ready(false)) {
                            frame(cx).await;
                        }
                        capture("palette", cx).await;
                        key!("escape");
                        assert!(view!(|d, _, _| d.commands.is_none()));
                    }
                    view!(|d, _, cx| d.close_guest(cx));
                    let now = || {
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_millis()
                    };
                    let closed = now();
                    fs::write(format!("{name}.closing"), closed.to_string()).unwrap();
                    fs::rename(format!("{name}.closing"), format!("{name}.closed")).unwrap();
                    released(cx).await;
                    eprintln!("{name} closed={closed} released={}", now());
                    capture(&format!("after-{name}"), cx).await;
                }
                // Leave room on a 1024x768 runner for the title bar, menu and dock.
                view!(|_, w, _| w.resize(size(px(980.), px(620.))));
                capture("closed", cx).await;
            }
            let bounds = view!(|_, w, _| system::frame_bounds(w).get_bounds());
            fs::write(format!("{phase}.bounds"), format!("{bounds:?}")).unwrap();
        }
        fs::write(format!("{phase}.done"), "ok").unwrap();
        cx.update(|_, cx| cx.quit()).unwrap();
    })
    .detach();
}
