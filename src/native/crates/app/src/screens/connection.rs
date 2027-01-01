// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! V002 · Native first-run connection. Probe before asking for credentials.
use super::*;
pub(super) const MARK: &str = r#"<path stroke-width="2" d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16zM12 7l-3.5 8M12 7l3.5 8M9.5 12h5"/>"#;
pub(super) fn address_field(p: Palette, cx: &mut Context<Editor>) -> Editor {
    let mut e = Editor::new(Mode::Field, "https://app.agentrq.com", p, cx);
    e.centered = true;
    e.unframed();
    e.inline = Some(ui::editor::Inline {
        size: 16.,
        line: 24.,
        height: 24.,
        weight: FontWeight::NORMAL,
    });
    e
}

pub(super) fn brand(p: Palette, subtitle: &str) -> Div {
    let dark = p.stage == theme::DARK.stage;
    column()
        .items_center()
        .text_center()
        .child(
            row()
                .size(px(64.))
                .rounded(px(16.))
                .justify_center()
                .shadow(ui::theme::shadow_xl())
                .child(icon(
                    r#"<rect x="1.3333" y="1.3333" width="21.3333" height="21.3333" rx="5.3333" fill="black" stroke="none" transform="rotate(3 12 12)"/>"#,
                    72.,
                    if dark { 0xffffff } else { 0 },
                ).absolute().left(px(-4.)).top(px(-4.)))
                .child(icon(&format!(r#"<g transform="rotate(3 12 12)">{MARK}</g>"#), 40., if dark { 0 } else { 0xffffff })),
        )
        .child(
            ui::typography::Style::Brand.text("AgentRQ", p)
                .mt(px(24.)),
        )
        .child(text(subtitle.to_owned(), 14., 22.75, p.quiet).mt(px(8.)))
}
impl Desktop {
    pub(super) fn probe_server(&mut self, cx: &mut Context<Self>) {
        if self.connection.busy {
            return;
        }
        let Some(addr) = self.connection.address.clone() else {
            return;
        };
        let url = addr.read(cx).value().trim().to_owned();
        if url.is_empty() {
            self.toast = Some("Enter the server URL".into());
            return;
        }
        if self.demo {
            self.visit("/login".into());
            return;
        }
        self.toast = None;
        self.connection.busy = true;
        addr.update(cx, |e, cx| {
            e.disabled = true;
            cx.notify()
        });
        cx.spawn(async move |view, cx| {
            let server = url.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let api = client::api::Api::new(&url)?;
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?
                        .block_on(client::session::probe(&api))
                })
                .await;
            let _ = view.update(cx, |t, cx| {
                if t.connection.signed || t.connection.address.as_ref() != Some(&addr) {
                    return;
                }
                t.connection.busy = false;
                addr.update(cx, |e, cx| {
                    e.disabled = t.connection.locked;
                    cx.notify()
                });
                match result {
                    Ok(config) => t.connection.config = Some(config),
                    Err(client::api::Error::Maintenance(body))
                        if body["error"]["reason"] == "maintenance" =>
                    {
                        t.connection.busy = true;
                        t.dispatch(Command::ProbeMaintenance(server, body));
                    }
                    Err(client::api::Error::Network(_) | client::api::Error::Timeout) => {
                        t.toast = Some(
                            "Could not reach the server. Check the address and your connection."
                                .into(),
                        )
                    }
                    Err(err) => t.toast = Some(err.to_string()),
                }
                cx.notify()
            });
        })
        .detach()
    }
    pub(crate) fn server_form(
        &mut self,
        p: Palette,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let addr = self
            .connection
            .address
            .get_or_insert_with(|| cx.new(|cx| address_field(p, cx)))
            .clone();
        if !self.connection.locked && !self.connection.busy {
            let editor = addr.clone();
            w.use_keyed_state(
                ("server-url-initial", self.connection.address_generation),
                cx,
                move |w, cx| {
                    editor.update(cx, |e, cx| {
                        if e.value().is_empty() {
                            e.set_value("https://app.agentrq.com", cx);
                        }
                        e.select_all(cx);
                    });
                    w.focus(&editor.focus_handle(cx), cx);
                },
            );
        }
        let disabled = self.connection.busy || addr.read(cx).value().trim().is_empty();
        if addr.read(cx).error != self.toast {
            addr.update(cx, |field, cx| {
                field.error = self.toast.clone();
                cx.notify();
            });
        }
        let mut card = column()
            .w_full()
            .max_w(px(448.))
            .p(px(32.))
            .bg(rgb(p.stage))
            .rounded(px(24.))
            .border_1()
            .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
            .shadow(ui::theme::shadow_2xl())
            .child(brand(p, "Connect to your workspace server").mb(px(40.)))
            .child(
                column()
                    .h(px(58.))
                    .justify_center()
                    .px(px(16.))
                    .rounded(px(16.))
                    .border_1()
                    .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                    .bg(rgb(if self.dark { 0x202023 } else { 0xf9fafb }))
                    .when(addr.focus_handle(cx).is_focused(w), |d| {
                        d.border_color(rgb(if self.dark { 0xffffff } else { 0 }))
                            .shadow(ui::theme::ring(
                                if self.dark { 0xffffff1a } else { 0x0000000d },
                                4.,
                            ))
                    })
                    .child(addr),
            );
        if let Some(message) = &self.toast {
            card = card.child(
                text(message.clone(), 14., 20., 0xef4444)
                    .id("connection-error")
                    .role(Role::Alert)
                    .aria_label(message.clone())
                    .a11y_synthetic_children(ui::rows::alert)
                    .mt(px(16.)),
            )
        }
        card = card.child(
            button("connect", "Connect", p, cx, move |t, _, cx| {
                if !disabled {
                    t.probe_server(cx)
                }
            })
            .when(disabled, |d| {
                d.opacity(0.5)
                    .cursor_default()
                    .a11y_synthetic_children(ui::rows::disabled)
            })
            .mt(px(16.))
            .h(px(56.))
            .rounded(px(16.))
            .justify_center()
            .bg(rgb(if self.dark { p.line } else { p.ink }))
            .child(
                text(
                    if self.connection.busy {
                        "Connecting..."
                    } else {
                        "Connect"
                    },
                    16.,
                    24.,
                    0xffffff,
                )
                .font_weight(FontWeight::BOLD),
            ),
        );
        if self.connection.can_cancel {
            card = card.child(
                button("cancel-add", "Cancel", p, cx, |t, _, _| {
                    t.cancel_add();
                })
                .mt(px(16.))
                .h(px(58.))
                .rounded(px(16.))
                .border_1()
                .border_color(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                .justify_center()
                .when(self.connection.busy, |d| d.opacity(0.5))
                .child(
                    text(
                        if self.connection.cancelling {
                            "Going back..."
                        } else {
                            "Cancel"
                        },
                        16.,
                        24.,
                        if self.dark { p.quiet } else { 0x4a5565 },
                    )
                    .font_weight(FontWeight::BOLD),
                ),
            );
        } else if self.connection.profiles.len() > 1 {
            card = card.child(self.profile_list(p, cx))
        }
        card=card.child(text("Point this at the AgentRQ server you run — on this machine, your network, or a hosted instance. If it has regions, you choose yours when you sign in.",12.,19.5,p.quiet).mt(px(24.)).text_center())
      .child(row().justify_between().border_t_1().border_color(rgb(p.line)).pt(px(24.)).mt(px(32.)).child(text("Desktop",11.,16.,p.quiet)).child(text("© 2026 AgentRQ",11.,16.,p.muted)));
        column().size_full().child(
            ui::scale::scroll(
                column().id("connect-scroll"),
                self.scrolls.entry("connect".into()).or_default(),
            )
            .size_full()
            .overflow_y_scroll()
            .items_center()
            .child(card.my_auto().flex_shrink_0()),
        )
    }
}

#[gpui::test]
fn server_form_prefills_selects_and_respects_a_cleared_address(cx: &mut gpui::TestAppContext) {
    let (app, cx) = cx.add_window_view(|_, _| Desktop::new("/connection".into(), true, false));
    cx.simulate_resize(gpui::size(px(800.), px(680.)));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let field = app.read(cx).connection.address.as_ref().unwrap().read(cx);
        assert!(field.centered);
        assert_eq!(field.value(), "https://app.agentrq.com");
        assert_eq!(field.selection(), 0..field.value().len());
    });
    cx.update(|w, cx| {
        app.update(cx, |t, cx| {
            t.receive(Update::Profiles(String::new(), vec![], false), cx)
        });
        w.draw(cx).clear(cx);
        let field = app.read(cx).connection.address.as_ref().unwrap().read(cx);
        assert_eq!(field.value(), "https://app.agentrq.com");
        assert_eq!(field.selection(), 0..field.value().len());
    });
    cx.simulate_keystrokes("backspace");
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let d = app.read(cx);
        assert!(
            d.connection
                .address
                .as_ref()
                .unwrap()
                .read(cx)
                .value()
                .is_empty()
        );
    });
}
