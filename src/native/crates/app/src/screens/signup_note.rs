// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Optional public disclosure shared by login and invitation provider buttons.
use gpui::*;

const NOTICE: &str =
    "We may email you about AgentRQ: news, tips\nand questions. You can unsubscribe at any time.";

#[derive(IntoElement)]
pub(crate) struct SignUpNote {
    pub server: String,
    pub dark: bool,
}

impl RenderOnce for SignUpNote {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Keep this read out of both forms' busy and error paths. A region
        // change drops the old state even if its reply is still in flight.
        let offered = window.use_keyed_state(
            format!("signup-emails-{}", self.server),
            cx,
            |_, cx: &mut Context<bool>| {
                cx.spawn(async move |state, cx| {
                    let show = cx
                        .background_executor()
                        .spawn(async move {
                            let api = client::api::Api::new(&self.server).ok()?;
                            tokio::runtime::Builder::new_current_thread()
                                .enable_all()
                                .build()
                                .ok()?
                                .block_on(
                                    client::routes::get_public_addons_stripe_emails().send(&api),
                                )
                                .ok()?
                                .offered
                        })
                        .await;
                    if show == Some(true) {
                        let _ = state.update(cx, |offered, cx| {
                            *offered = true;
                            cx.notify();
                        });
                    }
                })
                .detach();
                false
            },
        );
        if !*offered.read(cx) {
            return div().hidden().id("signup-emails");
        }
        // Keep the two lines balanced at the normal text size, like text-balance.
        ui::rows::text(
            NOTICE,
            11.,
            16.5,
            if self.dark { 0x9f9fa9 } else { 0x6a7282 },
        )
        .text_center()
        .whitespace_normal()
        .id("signup-emails")
        .role(Role::Paragraph)
        .aria_label(NOTICE.replace('\n', " "))
    }
}
