// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Desktop notices stay inside the window even when the OS title is hidden.
use super::*;
use system::updates::Notice;

const CLOSE: &str = r#"<path stroke-linecap="round" stroke-width="2.5" d="M6 18L18 6M6 6l12 12"/>"#;
const UPDATE: &str = r#"<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15"/>"#;

impl Desktop {
    pub(super) fn crash_notice(
        top: gpui::Pixels,
        width: f32,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let label = "AgentRQ closed unexpectedly last time.";
        let actions = row()
            .gap(px(8.))
            .child(
                button("crash-folder", "Open log folder", p, cx, |t, _, cx| {
                    if let Some(path) = &t.crash_log {
                        system::open::reveal(cx, path);
                    }
                })
                .p(px(6.))
                .child("Open log folder"),
            )
            .child(
                button("crash-report", "Report an issue", p, cx, move |t, w, cx| {
                    t.crash_log = None;
                    t.open_report(p, w, cx);
                })
                .p(px(6.))
                .child("Report an issue"),
            )
            .child(
                button("crash-dismiss", "Dismiss crash notice", p, cx, |t, _, _| {
                    t.crash_log = None
                })
                .p(px(6.))
                .child(icon(CLOSE, 14., p.quiet)),
            );
        row()
            .absolute()
            .top(top + px(10.))
            .right(px(10.))
            .max_w(px(width - 20.))
            .when(width < 580., |d| d.flex_col().items_start())
            .gap(px(6.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(8.))
            .occlude()
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.stage))
            .shadow(theme::shadow_lg())
            .child(
                text(label, 12., 18., p.ink)
                    .id("crash-message")
                    .role(Role::Status)
                    .aria_label(label),
            )
            .child(actions)
    }
    pub(super) fn update_banner(
        notice: Notice,
        top: gpui::Pixels,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let bar = row()
            .absolute()
            .top(top)
            .left_0()
            .w_full()
            .h(px(44.))
            .px(px(16.))
            .gap(px(8.))
            .bg(rgb(0))
            .text_color(rgb(0xffffff))
            .font_weight(FontWeight::MEDIUM)
            .occlude()
            .shadow(theme::shadow_lg())
            .child(if matches!(notice, Notice::Progress { .. }) {
                ui::motion::spin(icon(UPDATE, 14., 0x4ade80))
            } else {
                icon(UPDATE, 14., 0x4ade80).into()
            });
        match notice {
            Notice::Offer(sender) => {
                let decline = sender.clone();
                bar.child(
                    div()
                        .flex_1()
                        .truncate()
                        .child("A new version of AgentRQ is available."),
                )
                .child(
                    answer("accept-update", "Update now", p, cx, move |_, _, _| {
                        let _ = sender.try_send(true);
                    })
                    .px(px(12.))
                    .h(px(24.))
                    .bg(rgb(0xffffff))
                    .rounded(px(8.))
                    .child(text("UPDATE NOW", 10., 16., 0).font_weight(FontWeight::BLACK)),
                )
                .child(
                    answer("dismiss-update", "Dismiss", p, cx, move |_, _, _| {
                        let _ = decline.try_send(false);
                    })
                    .p(px(2.))
                    .child(icon(CLOSE, 14., 0x9ca3af)),
                )
            }
            Notice::Progress { label, percent } => {
                let fill = div().h_full().bg(rgb(0x4ade80));
                let progress = if let Some(value) = percent {
                    let fraction = ui::motion::transition(
                        "update-percent",
                        f32::from(value) / 100.,
                        ui::motion::DOWNLOAD,
                        w,
                        cx,
                    );
                    fill.w(gpui::relative(fraction)).into_any_element()
                } else if cx.reduce_motion() {
                    fill.w(gpui::relative(1. / 3.)).into_any_element()
                } else {
                    fill.relative()
                        .w(gpui::relative(1. / 3.))
                        .with_animation(
                            "update-sweep",
                            ui::motion::SWEEP.animation().repeat(),
                            |d, t| d.left(gpui::relative((4. * t - 1.) / 3.)),
                        )
                        .into_any_element()
                };
                bar.child(div().flex_1().truncate().child(label)).child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .w_full()
                        .h(px(2.))
                        .overflow_hidden()
                        .bg(rgba(0xffffff26))
                        .child(progress),
                )
            }
        }
    }

    pub(super) fn show_download(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        // Dropping the old task cancels its timer when another download finishes.
        let timeout = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(10))
                .await;
            let _ = this.update(cx, |t, cx| {
                t.saved = None;
                cx.notify();
            });
        });
        self.saved = Some((path, timeout));
        cx.notify();
    }

    pub(super) fn download_notice(
        path: &std::path::Path,
        top: gpui::Pixels,
        p: Palette,
        cx: &Context<Self>,
    ) -> Div {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let label = format!("Downloaded {name}");
        column()
            .absolute()
            .top(top + px(16.))
            .right(px(16.))
            .w(px(336.))
            .max_w(gpui::relative(0.9))
            .p(px(12.))
            .gap(px(4.))
            .rounded(px(8.))
            .occlude()
            .bg(rgb(p.stage))
            .shadow(theme::shadow_lg())
            .child(
                row()
                    .child(
                        text(label, 12., 16., p.ink)
                            .flex_1()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(
                        button("dismiss-download", "Dismiss", p, cx, |t, _, _| {
                            t.saved = None
                        })
                        .p(px(4.))
                        .child(icon(CLOSE, 14., p.quiet)),
                    ),
            )
            .child(text(path.display().to_string(), 12., 16., p.quiet).truncate())
            .child(
                button("show-download", "Show in folder", p, cx, move |t, _, cx| {
                    if let Some((path, _)) = t.saved.take() {
                        if path.is_file() {
                            system::open::reveal(cx, &path);
                        } else {
                            t.toast = Some(format!("{name} has been moved or deleted."));
                        }
                    }
                })
                .py(px(4.))
                .child("Show in folder"),
            )
    }
}

#[gpui::test]
fn crash_report_opens_a_local_draft(cx: &mut gpui::TestAppContext) {
    let (app, win) = cx.add_window_view(|_, _| {
        let mut d = Desktop::new("/login".into(), true, false);
        d.crash_log = Some("logs/panic.log".into());
        d
    });
    win.simulate_resize(gpui::size(px(420.), px(820.)));
    win.run_until_parked();
    assert!(win.debug_bounds("Open log folder").is_some());
    let at = win.debug_bounds("Report an issue").unwrap().center();
    win.simulate_click(at, Default::default());
    win.run_until_parked();
    app.read_with(win, |d, _| {
        assert!(d.crash_log.is_none() && d.report.is_some())
    });
}
#[gpui::test]
fn update_decision_and_download_timeout(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/tasks/active".into(), true, false));
    cx.simulate_resize(gpui::size(px(1050.), px(720.)));
    for (x, accept) in [(1025., false), (967., true)] {
        let (tx, rx) = async_channel::bounded(1);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            cx.set_global(Notice::Offer(tx));
            w.draw(cx).clear(cx);
        });
        cx.simulate_click(gpui::point(px(x), px(22.)), Default::default());
        assert_eq!(rx.try_recv(), Ok(accept));
    }
    cx.update(|w, cx| {
        cx.remove_global::<Notice>();
        app.update(cx, |t, cx| t.show_download("old.txt".into(), cx));
        w.draw(cx).clear(cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(6));
    cx.update(|_, cx| app.update(cx, |t, cx| t.show_download("new.txt".into(), cx)));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(6));
    cx.update(|_, cx| assert!(app.read(cx).saved.is_some()));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(5));
    cx.update(|_, cx| assert!(app.read(cx).saved.is_none()));
}
