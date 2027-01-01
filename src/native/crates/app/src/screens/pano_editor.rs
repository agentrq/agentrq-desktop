// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Draft formatting, preview and save controls.
use super::*;

use super::reader::markdown_files;
use std::ops::Range;
/// A list or checklist button starts every line the selection touches, as on
/// the web, not only the selected part of it: the bytes to replace, and with what.
fn prefixed(text: &str, selection: Range<usize>, prefix: &str) -> (Range<usize>, String) {
    let start = text[..selection.start].rfind('\n').map_or(0, |i| i + 1);
    let selected = &text[start..selection.end];
    let mut lines = String::with_capacity(selected.len() + prefix.len());
    for (i, line) in selected.split('\n').enumerate() {
        if i > 0 {
            lines.push('\n');
        }
        lines.push_str(prefix);
        lines.push_str(line);
    }
    (start..selection.end, lines)
}
#[test]
fn list_buttons_start_the_lines() {
    let text = "one\nbuy é milk\nlast";
    for (selection, range, block) in [
        (10..10, 4..10, "- buy é"),
        (4..4, 4..4, "- "),
        (1..8, 0..8, "- one\n- buy "),
        (0..0, 0..0, "- "),
    ] {
        assert_eq!(prefixed(text, selection, "- "), (range, block.to_owned()));
    }
    assert_eq!(prefixed("", 0..0, "- [ ] ").1, "- [ ] ");
}
fn inline_format(style: &str, selected: &str, start: usize) -> (String, Range<usize>) {
    let (wrap, placeholder) = match style {
        "Bold" => ("**", "bold"),
        "Italic" => ("_", "italic"),
        _ => ("`", "code"),
    };
    let inner = if selected.is_empty() {
        placeholder
    } else {
        selected
    };
    let at = start + wrap.len();
    (format!("{wrap}{inner}{wrap}"), at..at + inner.len())
}
#[test]
fn inline_placeholders_and_selection() {
    for (style, example, inside) in [
        ("Bold", "**bold**", 2..6),
        ("Italic", "_italic_", 1..7),
        ("Code", "`code`", 1..5),
    ] {
        assert_eq!(inline_format(style, "", 0), (example.to_owned(), inside));
    }
    assert_eq!(inline_format("Italic", "é", 3), ("_é_".into(), 4..6));
}
fn format_field(field: &Entity<Editor>, style: &str, w: &mut Window, cx: &mut Cx) {
    field.update(cx, |e, cx| {
        if matches!(style, "Bold" | "Italic" | "Code") {
            let range = e.selection();
            let (next, inside) = inline_format(style, &e.value()[range.clone()], range.start);
            e.type_over(range, &next, cx);
            e.select_range(inside, cx);
        } else {
            let prefix = if style == "List" { "- " } else { "- [ ] " };
            let (range, next) = prefixed(e.value(), e.selection(), prefix);
            e.type_over(range, &next, cx);
        }
        w.focus(&e.focus_handle(cx), cx)
    })
}

impl Desktop {
    pub(crate) fn note_shortcut(&mut self, key: &str, cmd: bool, cx: &mut Cx) -> bool {
        let path = base(&self.path);
        if self.commands.is_some()
            || self.popup.is_some()
            || self.preview.is_some()
            || !self.pages.articles.get(path).is_some_and(|a| a.editing)
        {
            return false;
        }
        if key == "escape" {
            self.cancel_edit();
            true
        } else if cmd && key == "s" {
            let id = path.rsplit('/').next().unwrap_or_default().to_owned();
            self.save_draft(&id, cx);
            true
        } else {
            false
        }
    }
    fn cancel_edit(&mut self) {
        if self.article().busy {
            return;
        }
        if base(&self.path) == "/pano/new" {
            self.pages.articles.remove("/pano/new");
            self.visit("/pano".into())
        } else {
            let a = self.article();
            a.editing = false;
            a.files.clear();
            a.error = None;
            a.conflict = false;
            a.revision = None;
            self.path = base(&self.path).into()
        }
    }
    pub(super) fn note_editor(
        &mut self,
        d: Doc,
        width: f32,
        p: Palette,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Div {
        let d = std::rc::Rc::new(d);
        let id = d.id.clone().unwrap_or_default();
        let a = self.article();
        let color = paper(&a.color);
        let preview = a.preview;
        let disabled = a.busy;
        let files = a.files.clone();
        let n = &mut self.pages.notes;
        let field = |label: &str| n.fields[&(id.clone(), label.into())].clone();
        let title = field("Title");
        let md = field("Write in markdown");
        let ttl = field("Lives for");
        if !ttl.read(cx).numeric {
            ttl.update(cx, |e, _| {
                e.numeric = true;
                e.placeholder = Some("Default".into());
            });
        }
        for f in [&title, &md, &ttl] {
            if f.read(cx).disabled != disabled {
                f.update(cx, |e, cx| {
                    e.disabled = disabled;
                    cx.notify()
                })
            }
        }
        let head = row()
            .px(px(20.))
            .h(px(72.))
            .gap(px(12.))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                row()
                    .size(px(36.))
                    .justify_center()
                    .bg(rgb(if self.dark {0x27272a} else {0xf3f4f6}))
                    .rounded(px(8.))
                    .child(icon(
                        r#"<path stroke-width="1.75" d="m16.862 4.487 1.687-1.688a1.875 1.875 0 1 1 2.652 2.652L10.582 16.07a4.5 4.5 0 0 1-1.897 1.13L6 18l.8-2.685a4.5 4.5 0 0 1 1.13-1.897l8.932-8.931Zm0 0L19.5 7.125M18 14v4.75A2.25 2.25 0 0 1 15.75 21H5.25A2.25 2.25 0 0 1 3 18.75V8.25A2.25 2.25 0 0 1 5.25 6H10"/>"#,
                        20.,
                        p.quiet,
                    )),
            )
            .child(
                column()
                    .flex_1()
                    .child(
                        text(
                            if id == "new" { "New note" } else { "Edit note" },
                            18.,
                            22.,
                            p.button,
                        )
                        .font_weight(FontWeight::BLACK),
                    )
                    .child(
                        text(
                            format!(
                                "Pano · {}",
                                d.title.as_deref().unwrap_or("every workspace can read it")
                            ),
                            11.,
                            16.5,
                            p.quiet,
                        )
                        .truncate(),
                    ),
            )
            .child(
                button("close-note", "Cancel", p, cx, |t, _, _| t.cancel_edit()).tooltip(ui::tooltip::title("Cancel (Esc)"))
                    .size(px(36.))
                    .justify_center()
                    .child(icon(r#"<path stroke-width="1.75" d="M6 18 18 6M6 6l12 12"/>"#,20.,p.quiet)),
            );
        let weak = cx.weak_entity();
        let choices = ui::forms::segmented(
            "note-mode",
            "Note surface",
            vec!["Write".into(), "Preview".into()],
            usize::from(preview),
            ui::forms::SegmentStyle::Default,
            p,
            move |i, _, cx| {
                let _ = weak.update(cx, |t, cx| {
                    t.article().preview = i == 1;
                    cx.notify()
                });
            },
        );
        let tabs = row()
            .child(caps("Note surface", p.muted).font_weight(FontWeight::BOLD))
            .child(fill())
            .child(choices);
        let mut surface = sheet(color, self.dark)
            .flex_none()
            .gap(px(12.))
            .px(px(if width >= 640. { 20. } else { 12. }))
            .pt(px(22.))
            .pb(px(16.))
            .w_full()
            .max_w(px(672.))
            .min_h(px(if preview { 407. } else { 445. }));
        for f in [&title, &md] {
            f.update(cx, |e, _| {
                e.palette = Palette {
                    stage: color.bg,
                    button: color.ink,
                    ink: color.ink,
                    line: color.bg,
                    rail: color.bg,
                    ..p
                }
            })
        }
        use ui::editor::Inline;
        title.update(cx, |e, _| {
            e.inline = Some(Inline {
                size: 24.,
                weight: FontWeight::BLACK,
                line: 33.,
                height: 33.,
            })
        });
        md.update(cx, |e, _| {
            e.inline = Some(Inline {
                size: 14.,
                weight: FontWeight::NORMAL,
                line: 22.75,
                height: 288.,
            })
        });
        surface = surface
            .pt(px(36.))
            .px(px(if width >= 640. { 32. } else { 20. }))
            .child(div().relative().child(title.clone()).when(
                title.read(cx).value().is_empty(),
                |v| {
                    v.child(
                        text("Title", 24., 33., 0)
                            .opacity(0.3)
                            .font_weight(FontWeight::BLACK)
                            .absolute()
                            .top_0(),
                    )
                },
            ))
            .child(div().border_t_1().border_color(rgba(0x00000019)));
        surface = if preview {
            let body = md.read(cx).value().to_owned();
            surface.child(if body.trim().is_empty() {
                text("Nothing written yet.", 14., 23., color.body).italic()
            } else {
                markdown_files(&files, &body, color, p, Some(&d), 0, w, cx)
            })
        } else {
            surface.child(div().relative().child(md.clone()).when(md.read(cx).value().is_empty(),|v|v.child(text("Write in markdown. - [ ] starts a checklist item.\n\nFiles you add are linked here, like ![chart](chart.png).",14.,22.75,0).opacity(0.35).absolute().inset_0())))
        };
        let mut tools = row()
            .flex_wrap()
            .gap(px(4.))
            .p(px(4.))
            .rounded(px(8.))
            .bg(rgb(p.hover));
        for (label, path) in [
            (
                "Bold",
                "M6.75 3.744h-.753v8.25h7.125a4.125 4.125 0 0 0 0-8.25H6.75Zm0 0v.38m0 16.122h6.747a4.5 4.5 0 0 0 0-9.001h-7.5v9h.753Zm0 0v-.37m0-15.751h6a3.75 3.75 0 1 1 0 7.5h-6m0-7.5v7.5m0 0v8.25m0-8.25h6.375a4.125 4.125 0 0 1 0 8.25H6.75m.747-15.38h4.875a3.375 3.375 0 0 1 0 6.75H7.497v-6.75Zm0 7.5h5.25a3.75 3.75 0 0 1 0 7.5h-5.25v-7.5Z",
            ),
            (
                "Italic",
                "M5.248 20.246H9.05m0 0h3.696m-3.696 0 5.893-16.502m0 0h-3.697m3.697 0h3.803",
            ),
            (
                "List",
                "M8.25 6.75h12M8.25 12h12m-12 5.25h12M3.75 6.75h.007v.008H3.75V6.75Zm.375 0a.375.375 0 1 1-.75 0 .375.375 0 0 1 .75 0ZM3.75 12h.007v.008H3.75V12Zm.375 0a.375.375 0 1 1-.75 0 .375.375 0 0 1 .75 0Zm-.375 5.25h.007v.008H3.75v-.008Zm.375 0a.375.375 0 1 1-.75 0 .375.375 0 0 1 .75 0Z",
            ),
            (
                "Checklist item",
                "M9 12.75 11.25 15 15 9.75M4.5 4.5h15v15h-15z",
            ),
            (
                "Code",
                "M17.25 6.75 22.5 12l-5.25 5.25m-10.5 0L1.5 12l5.25-5.25m7.5-3-4.5 16.5",
            ),
            (
                "Add a file",
                "m18.375 12.739-7.693 7.693a4.5 4.5 0 0 1-6.364-6.364l10.94-10.94A3 3 0 1 1 19.5 7.372L8.552 18.32m.009-.01-.01.01m5.699-9.941-7.81 7.81a1.5 1.5 0 0 0 2.112 2.13",
            ),
        ] {
            if label == "Add a file" {
                tools = tools.child(div().w(px(1.)).mx(px(4.)).h(px(20.)).bg(rgb(p.rail)));
            }
            let f = md.clone();
            let path = format!(r#"<path stroke-width="1.75" d="{path}"/>"#);
            tools = tools.child(
                button(label, label, p, cx, move |t, w, cx| {
                    if t.article().busy {
                        return;
                    }
                    if label == "Add a file" {
                        t.note_files(true, cx)
                    } else {
                        t.article().preview = false;
                        format_field(&f, label, w, cx)
                    }
                })
                .tooltip(ui::tooltip::title(label))
                .size(px(36.))
                .justify_center()
                .child(icon(&path, 16., p.quiet)),
            )
        }
        let mut uploads = column().gap(px(4.));
        for (i, f) in files.iter().enumerate() {
            uploads = uploads.child(chip(
                ("remove", i),
                format!("{} ×", f.filename.as_deref().unwrap_or_default()),
                p,
                cx,
                move |t, _, _| {
                    let a = t.article();
                    if a.busy || i >= a.files.len() {
                        return;
                    }
                    a.files.remove(i);
                },
            ))
        }
        let mut colors = row()
            .id("paper-colors")
            .role(Role::RadioGroup)
            .aria_label("Color")
            .gap(px(8.));
        for s in PAPERS {
            let selected = color.name == s.name;
            let control = paper_card::link(s.name, s.label, cx, move |t, _, _| {
                if !t.article().busy {
                    t.article().color = s.name.into();
                }
            })
            .role(Role::RadioButton)
            .aria_toggled(if selected {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .tooltip(ui::tooltip::title(s.label))
            .flex_1()
            .relative()
            .h(px(44.));
            colors = colors.child(ui::motion::Hover(
                format!("swatch-{}", s.name).into(),
                move |t: f32| {
                    let scale = 1. + t * 0.05;
                    control.child(
                        row()
                            .absolute()
                            .left(gpui::relative((1. - scale) * 0.5))
                            .top(px(22. * (1. - scale)))
                            .w(gpui::relative(scale))
                            .h(px(44. * scale))
                            .justify_center()
                            .rounded(px(8.))
                            .bg(rgb(s.swatch))
                            .border_1()
                            .border_color(rgba(0x0000001a))
                            .when(selected, |d| {
                                d.shadow(vec![
                                    gpui::BoxShadow::new(px(0.), px(0.), rgb(p.accent).into())
                                        .spread_radius(px(4.)),
                                    gpui::BoxShadow::new(px(0.), px(0.), rgb(p.stage).into())
                                        .spread_radius(px(2.)),
                                ])
                                .child(icon(
                                    r#"<path stroke-width="3" d="m4.5 12.75 6 6 9-13.5"/>"#,
                                    16. * scale,
                                    s.ink,
                                ))
                            }),
                    )
                },
            ));
        }
        let save_label = if id == "new" {
            "Post note"
        } else {
            "Save changes"
        };
        let actions = row()
            .gap(px(8.))
            .flex_wrap()
            .when(id != "new", |v| {
                let dark = p.stage == ui::theme::DARK.stage;
                v.child(button("delete","Delete",p,cx,move |t,w,cx| {
                    if !t.article().busy {t.delete_note((*d).clone(),p,w,cx)}
                }).size(px(38.)).rounded(px(4.)).justify_center().border_1()
                .border_color(rgb(if dark {0x5a2024} else {0xffc9c9}))
                .child(icon(r#"<path stroke-width="1.75" d="m14.74 9-.346 9m-4.788 0L9.26 9m9.968-3.21c.342.052.682.107 1.022.166m-1.022-.165L18.16 19.673a2.25 2.25 0 0 1-2.244 2.077H8.084a2.25 2.25 0 0 1-2.244-2.077L4.772 5.79m14.456 0a48.108 48.108 0 0 0-3.478-.397m-12 .562c.34-.059.68-.114 1.022-.165m0 0a48.11 48.11 0 0 1 3.478-.397m7.5 0v-.916c0-1.18-.91-2.164-2.09-2.201a51.964 51.964 0 0 0-3.32 0c-1.18.037-2.09 1.022-2.09 2.201v.916m7.5 0a48.667 48.667 0 0 0-7.5 0"/>"#,20.,if dark {0xff6467} else {0xe7000b})))
            })
            .child(fill())
            .child(
                button("cancel", "Cancel", p, cx, |t, _, _| t.cancel_edit())
                    .h(px(38.)).px(px(17.))
                    .child(ui::rows::tracked("CANCEL", 11., 1.1, p.quiet, FontWeight::BLACK)),
            )
            .child(
                button("save", save_label, p, cx, move |t, _, cx| {
                    t.save_draft(&id, cx)
                })
                .h(px(38.))
                .px(px(20.))
                .bg(rgb(p.accent))
                .child(ui::rows::tracked(&save_label.to_uppercase(), 11., 1.1, p.stage, FontWeight::BLACK))
                .when(
                    disabled
                        || title.read(cx).value().trim().is_empty()
                        || md.read(cx).value().trim().is_empty(),
                    |s| s.opacity(0.5),
                ),
            );
        let label = |s: &'static str| text(s, 13., 19.5, p.button).font_weight(FontWeight::BLACK);
        let wide = width >= 1024.;
        let keycap = |key: &'static str| {
            text(key, 10., 15., p.muted)
                .px(px(4.))
                .rounded(px(4.))
                .bg(rgb(if self.dark { p.line } else { 0xf3f4f6 }))
                .font_family(ui::fonts::system_mono())
        };
        let aside=column().min_w_0().gap(px(24.)).p(px(if width>=640.{24.}else{20.}))
            .when(wide,|s|s.w(px(340.)).flex_none().border_l_1())
            .when(!wide,|s|s.border_t_1()).border_color(rgb(p.line))
            .child(column().gap(px(8.)).child(row().child(label("Paper")).child(fill()).child(text(color.label,11.,16.5,p.quiet).font_weight(FontWeight::BOLD))).child(colors))
            .child(column().gap(px(8.)).child(label("Formatting")).child(tools)
                .child(text("A file is linked from the note as you add it, and dropped on save once nothing links it.",11.,16.5,p.muted))
                .when(!files.is_empty(),|d|d.child(uploads)))
            .child(column().gap(px(8.)).child(label("Lives for")).child(row().gap(px(8.)).child(div().w(px(96.)).child(ttl)).child(text("days after each save",12.,16.,p.quiet))))
            .child(column().gap(px(8.)).pt(px(8.)).child(actions).child(row().justify_end().gap(px(3.)).child(keycap(shortcut_hint!("", "S", ""))).child(text("to save ·",10.,15.,p.muted)).child(keycap("Esc")).child(text("to cancel",10.,15.,p.muted))));
        let surface_area = column()
            .min_w_0()
            .when(wide, |s| s.flex_1())
            .p(px(if width >= 640. { 32. } else { 20. }))
            .gap(px(24.))
            .bg(rgb(if self.dark { 0x121214 } else { 0xfbfcfd }))
            .child(tabs)
            .child(row().justify_center().child(surface));
        column()
            .rounded(px(12.))
            .bg(rgb(if self.dark { 0x18181b } else { p.stage }))
            .border_1()
            .border_color(rgb(p.line))
            .child(head)
            .child(
                (if wide {
                    row().items_stretch()
                } else {
                    column()
                })
                .child(surface_area)
                .child(aside),
            )
    }
}
