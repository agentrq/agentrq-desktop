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
fn main() {
    guest::application(gpui_platform::application()).run(|cx|{
        cx.on_window_closed(|cx,_|cx.quit()).detach();
        cx.open_window(WindowOptions{titlebar:Some(TitlebarOptions{title:Some("AgentRQ".into()),..Default::default()}),..Default::default()},|w,cx|{
            let dark=std::env::args().any(|s|s=="--dark");
            let arg=std::env::args().skip(1).find(|arg|arg!="--dark").unwrap_or_default();
            let guest=if arg=="--html"{Guest::Attachment(Attachment::new("preview.html".into(),"text/html",b"<h1>Attachment preview</h1><script>document.body.innerText='FAIL'</script>".to_vec()))}else{Guest::SidePanel(arg)};
            let panel=cx.new(|cx|Panel::new(guest,std::env::temp_dir().join("guest-example"),"example".into(),dark,w,cx));
            cx.subscribe(&panel,|_,_:&guest::Closed,cx|cx.quit()).detach();
            cx.new(|_|Example(panel,dark))
        }).detach_and_log_err(cx);
        cx.activate(true);
    });
}
