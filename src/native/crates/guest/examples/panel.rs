// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use gpui::{prelude::*, *};
use guest::{Attachment, Guest, Panel};
struct Example(Entity<Panel>, bool);
impl Render for Example {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .justify_end()
            .bg(rgb(if self.1 { 0x09090b } else { 0xf4f4f5 }))
            .child(self.0.clone())
    }
}
fn main() -> std::io::Result<()> {
    let dark = std::env::args().any(|s| s == "--dark");
    let arg = std::env::args()
        .skip(1)
        .find(|arg| arg != "--dark")
        .unwrap_or_default();
    let guest = if arg == "--html" {
        let body = b"<h1>Attachment preview</h1><script>document.body.innerText='FAIL'</script>";
        Guest::Attachment(Attachment::new(
            "preview.html".into(),
            "text/html",
            body.to_vec(),
        ))
    } else if let Some(path) = arg.strip_prefix("--pdf=") {
        Guest::Attachment(Attachment::new(
            "preview.pdf".into(),
            "application/pdf",
            std::fs::read(path)?,
        ))
    } else {
        Guest::SidePanel(arg)
    };
    guest::application(gpui_platform::application()).run(move |cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some("AgentRQ".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.open_window(options, move |w, cx| {
            let dir = std::env::temp_dir().join("guest-example");
            let panel = cx.new(|cx| Panel::new(guest, dir, "example".into(), dark, w, cx));
            cx.subscribe(&panel, |_, _: &guest::Closed, cx| cx.quit())
                .detach();
            cx.new(|_| Example(panel, dark))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    Ok(())
}
