// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Draft locally. Only the explicit handoff opens a prefilled issue.
use super::*;
use ui::{
    editor::{Editor, EditorEvent, Mode},
    forms::Action,
};

const LIMIT: usize = 8000;
const KINDS: [(&str, &str, &str, &str); 4] = [
    (
        "bug",
        "Bug",
        "Short summary of what went wrong",
        "**What happened**\n\n\n**Steps to reproduce**\n1. \n2. \n\n**What I expected**\n\n",
    ),
    (
        "enhancement",
        "Feature",
        "Short summary of the idea",
        "**The problem**\n\n\n**What I would like**\n\n",
    ),
    ("question", "Question", "Your question, in one line", ""),
    (
        "documentation",
        "Docs",
        "Which page, and what is missing or wrong",
        "**Page or section**\n\n\n**What is missing or wrong**\n\n",
    ),
];
fn handoff(kind: usize, title: &str, description: &str) -> String {
    let mut body = description.trim().to_owned();
    if !body.is_empty() {
        body.push_str("\n\n");
    }
    body.push_str(concat!(
        "<sub>AgentRQ v",
        env!("CARGO_PKG_VERSION"),
        " · desktop</sub>"
    ));
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("title", title.trim())
        .append_pair("body", &body)
        .append_pair("labels", KINDS[kind].0)
        .finish();
    format!("https://github.com/agentrq/agentrq/issues/new?{query}")
}
fn untouched(description: &str, kind: usize) -> bool {
    description.trim().is_empty() || description == KINDS[kind].3
}
pub(super) struct Report {
    title: Entity<Editor>,
    description: Entity<Editor>,
    kind: usize,
    invalid: bool,
    log: Option<std::path::PathBuf>,
}
fn next_kind(index: usize, key: &str) -> Option<usize> {
    Some(match key {
        "home" => 0,
        "end" => KINDS.len() - 1,
        "up" | "left" => (index + KINDS.len() - 1) % KINDS.len(),
        "down" | "right" => (index + 1) % KINDS.len(),
        _ => return None,
    })
}

#[test]
fn issue_radios_wrap() {
    assert_eq!(next_kind(0, "left"), Some(3));
    assert_eq!(next_kind(3, "down"), Some(0));
    assert_eq!(next_kind(1, "home"), Some(0));
    assert_eq!(next_kind(1, "end"), Some(3));
    assert_eq!(next_kind(2, "tab"), None);
}

impl Desktop {
    fn select_report_kind(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(r) = &mut self.report {
            let (_, _, placeholder, template) = KINDS[i];
            if untouched(r.description.read(cx).value(), r.kind) && r.kind != i {
                r.description.update(cx, |e, cx| e.set_value(template, cx));
            }
            r.kind = i;
            r.title.update(cx, |e, cx| {
                e.placeholder = Some(placeholder);
                cx.notify()
            });
            cx.notify();
        }
    }
    pub(super) fn open_report(&mut self, p: Palette, w: &mut Window, cx: &mut Context<Self>) {
        self.dismiss();
        let title = cx.new(|cx| {
            let mut e = Editor::new(Mode::Field, "Title", p, cx);
            e.placeholder = Some(KINDS[0].2);
            e.allow_empty = true;
            e
        });
        let description = cx.new(|cx| {
            let mut e = Editor::new(
                Mode::TextArea(9),
                "Description",
                Palette {
                    stage: if self.dark { 0x09090b } else { p.stage },
                    ..p
                },
                cx,
            );
            e.inline = Some(ui::editor::Inline {
                size: 14.,
                weight: FontWeight::MEDIUM,
                line: 20.,
                height: 180.,
            });
            e.set_value(KINDS[0].3, cx);
            e
        });
        cx.subscribe(&title, |t, field, ev, cx| match ev {
            EditorEvent::Changed => {
                if let Some(report) = &mut t.report {
                    report.invalid = false
                }
                if field.read(cx).value().chars().count() > 200 {
                    let value = field.read(cx).value().chars().take(200).collect::<String>();
                    field.update(cx, |e, cx| e.set_value(&value, cx));
                }
                cx.notify()
            }
            EditorEvent::Submit(_) => t.send_report(cx),
            _ => {}
        })
        .detach();
        cx.observe(&description, |_, _, cx| cx.notify()).detach();
        let handle = title.read(cx).focus_handle(cx);
        w.on_next_frame(move |w, _| {
            w.on_next_frame(move |w, cx| {
                if handle.is_rendered(w) {
                    w.focus(&handle, cx)
                }
            });
            w.refresh();
        });
        self.report = Some(Report {
            title,
            description,
            kind: 0,
            invalid: false,
            log: system::directory()
                .ok()
                .and_then(|root| system::existing_crash_log(&root.join("logs"))),
        });
        self.popup = Some(Popup::Report);
    }
    fn send_report(&mut self, cx: &mut Context<Self>) {
        let Some(r) = &mut self.report else { return };
        let title = r.title.read(cx).value();
        if title.trim().is_empty() {
            r.invalid = true;
            cx.notify();
            return;
        }
        let url = handoff(r.kind, title, r.description.read(cx).value());
        if url.len() <= LIMIT {
            system::open::url(cx, &url);
            self.dismiss();
            cx.notify()
        }
    }
    pub(super) fn report_dialog(
        &self,
        scope: &FocusHandle,
        p: Palette,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let Some(r) = &self.report else { return div() };
        let small = w.viewport_size().width < px(640.);
        let dark = self.dark;
        let over = handoff(
            r.kind,
            r.title.read(cx).value(),
            r.description.read(cx).value(),
        )
        .len()
        .saturating_sub(LIMIT);
        let label = |s: &'static str| {
            text(s, 12., 16., if dark { 0xe4e4e7 } else { p.button }).font_weight(FontWeight::BOLD)
        };
        let help = |s: &'static str| text(s, 11., 16.5, p.quiet).font_weight(FontWeight::MEDIUM);
        let mut kinds = row()
            .id("report-kind")
            .role(Role::RadioGroup)
            .aria_label("Kind")
            .h(px(40.))
            .p(px(4.))
            .bg(rgb(if dark { 0x09090b } else { 0xf3f4f6 }))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(p.line));
        for (i, &(_, name, _, _)) in KINDS.iter().enumerate() {
            let active = r.kind == i;
            kinds = kinds.child(
                button(name, name, p, cx, move |t, _, cx| {
                    t.select_report_kind(i, cx)
                })
                .role(Role::RadioButton)
                .aria_toggled(if active {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
                .on_key_down(cx.listener(move |t, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.modifiers != gpui::Modifiers::default() {
                        return;
                    }
                    let Some(next) = next_kind(i, &e.keystroke.key) else {
                        return;
                    };
                    ui::rows::tab_arrows(i, KINDS.len())(e, w, cx);
                    t.select_report_kind(next, cx);
                }))
                .flex_1()
                .h_full()
                .justify_center()
                .rounded(px(6.))
                .when(active, |d| {
                    d.bg(rgb(if dark { p.line } else { p.stage }))
                        .border_1()
                        .border_color(rgb(if dark { p.rail } else { p.line }))
                        .shadow(theme::shadow_sm())
                })
                .child(
                    text(
                        name,
                        10.,
                        15.,
                        if active {
                            p.ink
                        } else if dark {
                            p.muted
                        } else {
                            p.quiet
                        },
                    )
                    .font_weight(FontWeight::SEMIBOLD),
                ),
            );
        }
        let info= row().size(px(40.)).flex_none().justify_center().rounded(px(8.)).border_1().border_color(rgb(if dark{p.rail}else{0xf3f4f6})).bg(rgb(p.hover))
            .child(icon(r#"<path stroke-width="1.5" d="M21 12a9 9 0 11-18 0 9 9 0 0118 0zM13.5 12a1.5 1.5 0 11-3 0 1.5 1.5 0 013 0z"/>"#,20.,if dark{0xd4d4d8}else{0x364153}));
        let body=column().min_w_0().when(!small,|d|d.flex_1().pt(px(2.))).gap(px(if small{16.25}else{17.5}))
            .child(column().gap(px(8.)).child(ui::rows::tracked("Report an issue",20.,-0.5,p.ink,FontWeight::BOLD).line_height(px(if small{32.}else{28.})))
              .child(text("Write it here; GitHub opens in a new tab with everything filled in, for you to check and post.",14.,22.75,p.quiet).font_weight(FontWeight::MEDIUM)))
            .child(column().gap(px(6.)).child(label("Kind")).child(kinds))
            .child(column().gap(px(6.)).child(row().child(label("Title")).child(text(" *",12.,16.,0xfb2c36))).child(r.title.clone())
                .when(r.invalid,|d|d.child(text("Give the issue a title",11.,16.5,0xe7000b))))
            .child(column().gap(px(6.)).child(row().justify_between().child(label("Description")).child(help("Optional").text_color(rgb(p.muted))))
              .child(div().border_1().border_color(rgb(p.rail)).rounded(px(8.)).bg(rgb(if dark{0x09090b}else{p.stage})).p(px(10.)).px(px(12.)).child(r.description.clone()).map(|d| ui::editor::Frame(d, r.description.clone(), ui::editor::Feedback::Field(dark))))
              .when(over>0,|d|d.child(text(format!("Too long for a GitHub link: shorten it by about {over} characters."),11.,16.5,0xe7000b)))
              .child(match r.log.clone() {
                  Some(log) => button("report-log","Show crash log in folder",p,cx,move |_,_,cx| system::open::reveal(cx, &log))
                      .aria_description("Saved in logs/panic.log. Nothing is attached.")
                      .mt(px(6.)).w_full().min_w_0().child(help("Crash log saved in logs/panic.log. Nothing is attached. Show in folder.").w_full().min_w_0().underline()).into_any_element(),
                  None => help("Screenshots: drag or paste them into GitHub's editor once it opens.").mt(px(6.)).into_any_element(),
              }));
        let footer = row()
            .gap(px(if small { 8. } else { 12. }))
            .justify_end()
            .py(px(12.))
            .px(px(if small { 16. } else { 20. }))
            .border_t_1()
            .border_color(rgb(if dark { p.line } else { 0xf3f4f6 }))
            .bg(rgb(if dark { 0x121215 } else { 0xfbfcfd }))
            .when(small, |d| d.flex_col_reverse().items_stretch())
            .child(Action::Cancel.render(
                "report-cancel",
                "Cancel",
                p,
                false,
                cx.listener(|t, _, _, cx| {
                    t.dismiss();
                    cx.notify()
                }),
            ))
            .child(Action::Primary.render(
                "report-submit",
                "Continue on GitHub",
                p,
                over > 0,
                cx.listener(|t, _, _, cx| t.send_report(cx)),
            ));
        let card = column()
            .id("report-dialog")
            .role(Role::Dialog)
            .aria_label("Report an issue")
            .track_focus(scope)
            .relative()
            .w_full()
            .max_w(px(if w.viewport_size().width >= px(1024.) {
                768.
            } else {
                512.
            }))
            .max_h_full()
            .overflow_y_scroll()
            .occlude()
            .rounded(px(4.))
            .shadow(theme::shadow_2xl())
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.stage))
            .child(
                div()
                    .flex()
                    .items_start()
                    .flex_none()
                    .gap(px(16.))
                    .p(px(32.))
                    .pb(px(28.))
                    .when(small, |d| {
                        d.flex_col().items_stretch().p(px(24.)).pt(px(28.))
                    })
                    .when(r.log.is_some(), |d| d.pb(px(if small { 29. } else { 31. })))
                    .child(info)
                    .child(body),
            )
            .child(footer.flex_none())
            .child(
                button("report-close", "Close", p, cx, |t, _, _| t.dismiss())
                    .absolute()
                    .top(px(if small { 30. } else { 34. }))
                    .right(px(if small { 16. } else { 20. }))
                    .p(px(6.))
                    .child(icon(
                        r#"<path stroke-width="2" d="M6 18 18 6M6 6l12 12"/>"#,
                        16.,
                        p.muted,
                    )),
            )
            .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                t.dismiss();
                cx.notify()
            }));
        column()
            .absolute()
            .inset_0()
            .p(px(16.))
            .justify_center()
            .items_center()
            .bg(rgba(0x10182899))
            .occlude()
            .child(ui::overlay::dialog(card))
    }
}

#[gpui::test]
fn the_log_link_wraps_in_a_narrow_report(cx: &mut gpui::TestAppContext) {
    let (app, win) = cx.add_window_view(|_, _| Desktop::new("/login".into(), true, false));
    win.simulate_resize(gpui::size(px(420.), px(820.)));
    win.update(|w, cx| {
        cx.set_reduce_motion(true);
        app.update(cx, |d, cx| {
            d.open_report(theme::LIGHT, w, cx);
            d.report.as_mut().unwrap().log = Some("logs/panic.log".into());
            cx.notify();
        });
    });
    win.run_until_parked();
    let link = win.debug_bounds("Show crash log in folder").unwrap();
    assert!(
        link.size.height >= px(32.) && link.right() <= px(380.),
        "{link:?}"
    );
}

#[std::prelude::v1::test]
fn templates_preserve_drafts_and_limit_the_encoded_url() {
    let url = handoff(0, "Crash", KINDS[0].3);
    assert!(!url.contains("panic.log"));
    assert!(untouched(KINDS[0].3, 0));
    assert!(untouched(" ", 1));
    assert!(!untouched("notes", 1));
    let url = handoff(2, "  Help & #1 ", " ");
    assert!(url.contains("title=Help+%26+%231&body=%3Csub%3EAgentRQ"));
    assert!(url.ends_with("&labels=question"));
    assert!(handoff(3, "a", &"é".repeat(1500)).len() > LIMIT);
    assert!(handoff(0, "a", " text ").contains("body=text%0A%0A"));
}
